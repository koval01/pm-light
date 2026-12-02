use super::*;

#[test]
fn a_proof_goes_with_the_code_when_there_is_one() {
    let body = proof_fields("p", "e", "s", Some("123456"), json!({}));
    assert_eq!(body, json!({"ClientProof": "p", "ClientEphemeral": "e", "SRPSession": "s", "TwoFactorCode": "123456"}));
}

#[test]
fn a_proof_without_a_code_says_nothing_of_one() {
    assert!(proof_fields("p", "e", "s", None, json!({})).get("TwoFactorCode").is_none());
}

#[test]
fn what_a_call_adds_cannot_be_lost() {
    assert_eq!(proof_fields("p", "e", "s", None, json!({"Email": "a@b.c"})).get("Email"), Some(&json!("a@b.c")));
}

#[test]
fn an_account_name_cannot_break_out_of_the_uri() {
    let uri = totp_uri("a b?c@d.e", "SECRET");
    assert!(uri.starts_with("otpauth://totp/a"));
    assert_eq!(uri.matches('?').count(), 1);
}

const CHANGES: [&str; 6] = [
    "/core/v4/settings/email",
    "/core/v4/settings/phone",
    "/core/v4/settings/email/reset",
    "/core/v4/settings/phone/reset",
    "/core/v4/settings/logauth",
    "/core/v4/settings/highsecurity",
];

/// Proton as far as the password's proof, which it answers with `server_proof`: a server that does not know the
/// password cannot give the right one.
fn proton(version: u8, server_proof: &'static str) -> crate::test_server::Server {
    let vectors: Value = serde_json::from_str(include_str!("../../crypto/test_vectors.json")).unwrap();
    let info = json!({
        "Code": 1000, "Version": version, "Modulus": vectors["modulus"], "ServerEphemeral": vectors["serverEphemeral"],
        "Salt": vectors["salt"], "SRPSession": "session",
    })
    .to_string();
    crate::test_server::serve(move |path, _| {
        Some(match path {
            REAUTH_INFO => (200, info.clone()),
            "/core/v4/users" => (200, r#"{"Code":1000,"User":{"Name":"user"}}"#.to_string()),
            UNLOCK_CHANGES | TOTP => (200, format!(r#"{{"Code":1000,"ServerProof":"{server_proof}"}}"#)),
            _ => (200, r#"{"Code":1000}"#.to_string()),
        })
    })
}

fn typed() -> Confirmation {
    Confirmation { password: Zeroizing::new("123".to_string()), code: None }
}

async fn every_change(service: &Service) -> Vec<Result<()>> {
    let confirmation = typed();
    vec![
        service.set_recovery_email("a@example.com", &confirmation).await,
        service.set_recovery_phone("+100", &confirmation).await,
        service.set_email_reset(true, &confirmation).await,
        service.set_phone_reset(true, &confirmation).await,
        service.set_log_mode(2, &confirmation).await,
        service.set_sentinel(true, &confirmation).await,
        service.disable_totp(&confirmation).await,
        service.start_totp(&confirmation, "user").await.map(drop),
    ]
}

#[test]
fn a_server_that_cannot_prove_the_password_changes_nothing() {
    for proof in ["d3Jvbmc=", ""] {
        let server = proton(4, proof);
        let service = crate::service::tests::signed_in_at(&server.base);
        let results = crate::service::tests::finishes(async move { every_change(&service).await });
        for result in results {
            assert!(matches!(&result, Err(Error::Other(text)) if text.contains("Server proof mismatch")), "{result:?}");
        }
        let seen = server.seen.lock().clone();
        for change in CHANGES.iter().chain([&TOTP_SECRET]) {
            assert!(!seen.iter().any(|path| path == change), "{change} was sent without a proof");
        }
        assert!(seen.iter().any(|path| path == UNLOCK_CHANGES), "no proof was even asked for");
    }
}

#[test]
fn only_the_versions_of_the_proof_proton_uses_are_taken() {
    for version in [3, 4] {
        let server = proton(version, "d3Jvbmc=");
        let service = crate::service::tests::signed_in_at(&server.base);
        let result = crate::service::tests::finishes(async move { service.disable_totp(&typed()).await });
        assert!(matches!(&result, Err(Error::Other(text)) if text.contains("Server proof mismatch")), "{version}");
    }
    for version in [0, 1, 2, 5] {
        let server = proton(version, "d3Jvbmc=");
        let service = crate::service::tests::signed_in_at(&server.base);
        let result = crate::service::tests::finishes(async move { service.disable_totp(&typed()).await });
        assert!(matches!(&result, Err(Error::Other(text)) if text.contains("Unsupported")), "{version}");
        assert!(!server.seen.lock().iter().any(|path| path == TOTP), "a proof went out for version {version}");
    }
}

#[test]
fn confirming_the_second_factor_gives_its_codes_and_locks_the_settings_again() {
    let server = crate::test_server::serve(|path, _| {
        Some(match path {
            TOTP => (200, r#"{"Code":1000,"TwoFactorRecoveryCodes":["one","two"]}"#),
            _ => (200, r#"{"Code":1000}"#),
        })
    });
    let service = crate::service::tests::signed_in_at(&server.base);
    let codes = crate::service::tests::finishes(async move { service.confirm_totp("123456").await }).unwrap();
    assert_eq!(codes, ["one", "two"]);
    assert!(server.seen.lock().iter().any(|path| path == LOCK_AGAIN));
}
