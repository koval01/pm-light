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
