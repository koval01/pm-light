use super::super::tests::{runtime, signed_in};
use super::*;

fn signed_fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/src/proofs/signed/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn signed_files_are_checked_each_on_its_own() {
    let (service, _) = signed_in();
    let letter = signed_fixture("letter.txt");
    let files = vec![
        (signed_fixture("rsa-sha256.p7s"), Some(letter)),
        (b"not a signature".to_vec(), None),
        (signed_fixture("ec256-attached.p7m"), None),
        (signed_fixture("rsa-sha256.p7s"), Some(signed_fixture("letter-changed.txt"))),
    ];
    let answers = runtime().block_on(service.check_signed(files)).unwrap();
    let verdicts: Vec<_> = answers
        .iter()
        .map(|answer| {
            answer
                .as_ref()
                .map(|report| report.signers.first().map(|signer| signer.verdict))
                .map_err(|failure| *failure)
        })
        .collect();
    assert_eq!(
        verdicts,
        [
            Ok(Some(signed::Verdict::Intact)),
            Err(signed::Failure::Unreadable),
            Ok(Some(signed::Verdict::Intact)),
            Ok(Some(signed::Verdict::Changed)),
        ]
    );
    assert!(runtime().block_on(service.check_signed(Vec::new())).unwrap().is_empty());
}

/// Of a mail of plain text the screen showed nothing to hold the sheet against, and a seal carried no text.
#[test]
fn a_sheets_check_shows_the_text_of_either_kind_of_mail() {
    use super::super::tests::{a_message, finishes, signed_in};
    for (html, body, safe_body) in [(false, "the text", ""), (true, "raw", "<p>the text</p>")] {
        let (service, _) = signed_in();
        let mut mail = a_message();
        (mail.html, mail.body, mail.safe_body) = (html, body.into(), safe_body.into());
        let code = codes::check_code(&mail);
        service.keep_message(std::sync::Arc::new(mail));
        let check = finishes(async move { service.check_print(&code).await.unwrap() });
        assert!(matches!(&check, PrintCheck::Matches { text, .. } if text.trim() == "the text"), "{check:?}");
    }
}
