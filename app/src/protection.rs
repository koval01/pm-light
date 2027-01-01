//! What a program can do for itself against the rest of the machine. It cannot stop an administrator
//! or the kernel, and a webview's memory belongs to the system.

#[cfg(any(target_os = "windows", test))]
use crate::startup::HIDDEN;

/// Goes first: everything after this runs with the protections in place. The journal has not
/// started yet, so what did not take is handed back to be written there.
#[cfg_attr(
    all(target_os = "macos", not(debug_assertions)),
    expect(unsafe_code, reason = "a debt, counted in tests/structure.rs: no crate here keeps debuggers out")
)]
pub fn harden_process() -> Vec<&'static str> {
    #[cfg(not(target_os = "windows"))]
    let mut missing = Vec::new();
    #[cfg(unix)]
    {
        use rustix::process::{Resource, Rlimit, setrlimit};

        // A crash must not leave a file holding tokens and mail.
        let none = Rlimit { current: Some(0), maximum: Some(0) };
        if setrlimit(Resource::Core, none).is_err() {
            missing.push("core files could not be turned off");
        }
    }
    // Debug builds stay debuggable.
    #[cfg(all(target_os = "macos", not(debug_assertions)))]
    // Safety: a request about this process alone, with no address to read or write.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    if unsafe { libc::ptrace(libc::PT_DENY_ATTACH, 0, std::ptr::null_mut(), 0) } != 0 {
        missing.push("debuggers could not be kept out");
    }
    // Linux keeps the process dumpable: the desktop's portal names a caller by `/proc/<pid>/root`, which a process
    // that is not dumpable gives to root alone, and then refuses it everything, from the theme to the file dialogs.
    #[cfg(target_os = "windows")]
    return windows::harden();
    #[cfg(not(target_os = "windows"))]
    missing
}

/// WebView2's loader takes another engine, more arguments for it or another folder from variables of this prefix, over
/// what the program asked for. Whoever starts the program could so have their own library loaded into it, or open the
/// mail's page to a debugger. Windows does not tell the case of a variable's name apart.
#[cfg(any(target_os = "windows", test))]
fn changes_the_engine(variable: &std::ffi::OsStr) -> bool {
    const PREFIX: &[u8] = b"WEBVIEW2_";
    variable.as_encoded_bytes().get(..PREFIX.len()).is_some_and(|start| start.eq_ignore_ascii_case(PREFIX))
}

/// This program once more, as it was started, without those variables. What the system said of this start, as the Store
/// does of one at sign-in, the next copy is not told: that it is to stay hidden goes as a word.
#[cfg(any(target_os = "windows", test))]
fn without_them(program: &std::path::Path, variables: &[std::ffi::OsString], hidden: bool) -> std::process::Command {
    let mut again = std::process::Command::new(program);
    again.args(crate::program::arguments().filter(|word| word != HIDDEN));
    if hidden {
        again.arg(HIDDEN);
    }
    for variable in variables {
        again.env_remove(variable);
    }
    again
}

/// Starts the program again where such a variable is set, and says whether it did: this copy then has nothing more to
/// do. The new copy has none of them, so it goes on. Where it cannot be started, no copy runs.
#[cfg(target_os = "windows")]
pub fn started_again_without_them() -> std::io::Result<bool> {
    let named: Vec<_> = std::env::vars_os().map(|(name, _)| name).filter(|name| changes_the_engine(name)).collect();
    if named.is_empty() {
        return Ok(false);
    }
    let program = crate::program::file().ok_or(std::io::ErrorKind::NotFound)?;
    without_them(&program, &named, crate::startup::started_hidden()).spawn()?;
    Ok(true)
}

#[cfg(target_os = "windows")]
#[expect(unsafe_code, reason = "a debt, counted in tests/structure.rs: no crate here has these protections")]
mod windows {
    use std::ffi::c_void;
    use windows_sys::Win32::System::{
        ErrorReporting::{WER_FAULT_REPORTING_FLAG_NOHEAP, WerSetFlags},
        LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories},
        SystemServices::{PROCESS_MITIGATION_EXTENSION_POINT_DISABLE_POLICY, PROCESS_MITIGATION_IMAGE_LOAD_POLICY},
        Threading::{
            PROCESS_MITIGATION_POLICY, ProcessExtensionPointDisablePolicy, ProcessImageLoadPolicy,
            SetProcessMitigationPolicy,
        },
    };

    /// No libraries from a network share or from a low-integrity folder, and system ones first.
    const NO_REMOTE_IMAGES: u32 = 1;
    const NO_LOW_LABEL_IMAGES: u32 = 1 << 1;
    const PREFER_SYSTEM32_IMAGES: u32 = 1 << 2;
    /// None of the old ways by which Windows puts another program's library into this one.
    const DISABLE_EXTENSION_POINTS: u32 = 1;

    // Either policy is 32 bits of switches and nothing else.
    const _: () = assert!(size_of::<PROCESS_MITIGATION_IMAGE_LOAD_POLICY>() == size_of::<u32>());
    const _: () = assert!(size_of::<PROCESS_MITIGATION_EXTENSION_POINT_DISABLE_POLICY>() == size_of::<u32>());

    /// Whether Windows took these switches of a policy.
    fn takes(policy: PROCESS_MITIGATION_POLICY, switches: u32) -> bool {
        let buffer = (&raw const switches).cast::<c_void>();
        // Safety: the buffer is ours, of the size given and of the policy's own (above), and alive for the call.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        unsafe { SetProcessMitigationPolicy(policy, buffer, size_of::<u32>()) != 0 }
    }

    pub fn harden() -> Vec<&'static str> {
        let mut missing = Vec::new();
        // A library asked for later by name comes from System32 alone, never from the program's folder or the
        // current one: the build's flag does this for those named in the program itself.
        // Safety: a plain call with a defined flag.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        if unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) } == 0 {
            missing.push("libraries could not be kept to the system's folder");
        }
        // A crash report goes to Microsoft or a local dump with the heap left out: that is where
        // tokens and mail would be.
        // Safety: a plain call with a defined flag.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        if unsafe { WerSetFlags(WER_FAULT_REPORTING_FLAG_NOHEAP) } < 0 {
            missing.push("crash reports could not be kept from the heap");
        }
        let images = NO_REMOTE_IMAGES | NO_LOW_LABEL_IMAGES | PREFER_SYSTEM32_IMAGES;
        if !takes(ProcessImageLoadPolicy, images) {
            missing.push("the library loading policy was not taken");
        }
        if !takes(ProcessExtensionPointDisablePolicy, DISABLE_EXTENSION_POINTS) {
            missing.push("the old ways to put a library in were not closed");
        }
        missing
    }
}

#[cfg(not(target_os = "windows"))]
#[expect(clippy::unnecessary_wraps, reason = "on Windows the new start may fail")]
pub const fn started_again_without_them() -> std::io::Result<bool> {
    Ok(false)
}

/// macOS naps hidden apps and stretches their timers by minutes, which would delay notifications.
#[cfg(target_os = "macos")]
#[expect(
    clippy::mem_forget,
    reason = "the system's token, which holds nothing of the person's: let go, the nap returns"
)]
pub fn keep_awake_in_background() {
    use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};

    let reason = NSString::from_str("Checking for new mail");
    let activity = NSProcessInfo::processInfo()
        .beginActivityWithOptions_reason(NSActivityOptions::UserInitiatedAllowingIdleSystemSleep, &reason);
    // Held for the life of the process. The machine itself may still go to sleep.
    std::mem::forget(activity);
}

#[cfg(not(target_os = "macos"))]
pub const fn keep_awake_in_background() {}

#[cfg(test)]
mod tests;
