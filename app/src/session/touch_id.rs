//! Touch ID, held by the Mac's Secure Enclave: the key that opens the session is sealed to a key made in the chip, which
//! never leaves it and works only for the fingers the system knew when it was made.
//!
//! What is kept is of no use without the chip and the finger. The keychain has a guard like it, but only for a program
//! with a paid signature. So the chip's key is kept here, wrapped by the chip for itself alone, and handed back to it
//! as the attribute `toid`: `SecKeyCopyAttributes` gives it under that name, which Apple's headers leave out.

#![expect(unsafe_code, reason = "a debt, counted in tests/structure.rs: Touch ID by calls marked unsafe")]

use super::Refusal;
use core_foundation::{
    base::{CFType, TCFType},
    data::CFData,
    dictionary::CFDictionary,
    error::CFError,
    string::CFString,
};
use objc2::rc::Retained;
use objc2_foundation::NSString;
use objc2_local_authentication::{LAContext, LAPolicy};
use pm_light_core::vault::{KEY_BYTES, VaultKey};
use security_framework::{
    access_control::{ProtectionMode, SecAccessControl},
    key::{Algorithm, GenerateKeyOptions, KeyType, SecKey, Token},
};
use security_framework_sys::{
    access_control::{kSecAccessControlBiometryCurrentSet, kSecAccessControlPrivateKeyUsage},
    item::{
        kSecAttrKeyClass, kSecAttrKeyClassPrivate, kSecAttrKeyType, kSecAttrKeyTypeECSECPrimeRandom, kSecAttrTokenID,
        kSecAttrTokenIDSecureEnclave, kSecUseAuthenticationContext,
    },
    key::SecKeyCreateWithData,
};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

const POLICY: LAPolicy = LAPolicy::DeviceOwnerAuthenticationWithBiometrics;
/// Sealed by the chip's public key, which asks for no finger; opened by its private one, which does.
const WAY: Algorithm = Algorithm::ECIESEncryptionCofactorVariableIVX963SHA256AESGCM;
const WRAPPED: &str = "toid";
const ASKING: &str = "com.apple.LocalAuthentication";

/// What the keychain keeps.
#[derive(Deserialize, Serialize)]
struct Kept {
    /// The chip's key, wrapped by the chip.
    chip: Vec<u8>,
    sealed: Vec<u8>,
}

pub fn available() -> bool {
    // Safety: a fresh context, queried on this thread.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    unsafe { LAContext::new().canEvaluatePolicy_error(POLICY).is_ok() }
}

/// Seals `key` to a new key of the chip, without asking for a finger.
pub fn seal(key: &VaultKey) -> Option<String> {
    let flags = kSecAccessControlPrivateKeyUsage | kSecAccessControlBiometryCurrentSet;
    let guard =
        SecAccessControl::create_with_protection(Some(ProtectionMode::AccessibleWhenUnlockedThisDeviceOnly), flags)
            .inspect_err(|_| log::error!("the guard of a key could not be made"))
            .ok()?;
    let mut wanted = GenerateKeyOptions::default();
    wanted
        .set_key_type(KeyType::ec_sec_prime_random())
        .set_size_in_bits(256)
        .set_token(Token::SecureEnclave)
        .set_access_control(guard);
    let made = SecKey::new(&wanted).map_err(|error| refused("the chip made no key", &error)).ok()?;
    let sealed = made
        .public_key()?
        .encrypt_data(WAY, key.as_slice())
        .map_err(|error| refused("the chip sealed nothing", &error))
        .ok()?;
    serde_json::to_string(&Kept { chip: wrapped(&made)?, sealed }).ok()
}

/// The system asks for the finger itself, with `reason`, and the fingerprint never reaches this program.
pub fn open(kept: &str, reason: &str) -> Result<VaultKey, Refusal> {
    // Safety: a fresh context, used on this thread alone.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    let context = unsafe {
        let context = LAContext::new();
        context.setLocalizedReason(&NSString::from_str(reason));
        context
    };
    open_with(kept, &context)
}

fn open_with(kept: &str, context: &Retained<LAContext>) -> Result<VaultKey, Refusal> {
    let kept: Kept = serde_json::from_str(kept).map_err(|_| Refusal::ForGood)?;
    let key = taken_back(&kept.chip, context)?;
    let plain = key.decrypt_data(WAY, &kept.sealed).map(Zeroizing::new).map_err(|error| refused("no key", &error))?;
    <[u8; KEY_BYTES]>::try_from(plain.as_slice()).map(Zeroizing::new).map_err(|_| Refusal::ForGood)
}

/// The journal gets who refused and a number, and no text of the system's.
fn refused(what: &str, error: &CFError) -> Refusal {
    let asking = error.domain() == ASKING;
    let error_code = error.code();
    log::warn!("Touch ID, {what}: {} {error_code}", if asking { "the question" } else { "the chip" });
    if asking { Refusal::NotNow } else { Refusal::ForGood }
}

/// The chip's key as the chip wrapped it for itself.
fn wrapped(key: &SecKey) -> Option<Vec<u8>> {
    // Safety: the attributes of a key are a dictionary of strings to objects, and its count is raised for this view.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    let all = unsafe { CFDictionary::<CFString, CFType>::wrap_under_get_rule(key.attributes().as_concrete_TypeRef()) };
    let found = all.find(CFString::from_static_string(WRAPPED))?.downcast::<CFData>()?;
    Some(found.to_vec())
}

/// Asks for nothing yet: the chip looks at the finger once the key is used.
fn taken_back(chip: &[u8], context: &Retained<LAContext>) -> Result<SecKey, Refusal> {
    // Safety: constants of the system's, and a context that lives longer than the call; each count is raised.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    let known = unsafe {
        let name = |constant| CFString::wrap_under_get_rule(constant);
        [
            (name(kSecAttrTokenID), name(kSecAttrTokenIDSecureEnclave).as_CFType()),
            (name(kSecAttrKeyType), name(kSecAttrKeyTypeECSECPrimeRandom).as_CFType()),
            (name(kSecAttrKeyClass), name(kSecAttrKeyClassPrivate).as_CFType()),
            (CFString::from_static_string(WRAPPED), CFData::from_buffer(chip).as_CFType()),
            (name(kSecUseAuthenticationContext), CFType::wrap_under_get_rule(Retained::as_ptr(context).cast())),
        ]
    };
    let (known, nothing) = (CFDictionary::from_CFType_pairs(&known), CFData::from_buffer(&[]));
    let mut error = std::ptr::null_mut();
    // Safety: both arguments live to the end of the call. It gives a key, or none and an error, to be let go of here.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    unsafe {
        let key = SecKeyCreateWithData(nothing.as_concrete_TypeRef(), known.as_concrete_TypeRef(), &raw mut error);
        match (key.is_null(), error.is_null()) {
            (false, _) => Ok(SecKey::wrap_under_create_rule(key)),
            (true, false) => Err(refused("the chip's key", &CFError::wrap_under_create_rule(error))),
            (true, true) => Err(Refusal::ForGood),
        }
    }
}

#[cfg(test)]
mod tests;
