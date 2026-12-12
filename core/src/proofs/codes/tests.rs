use super::*;
use crate::{
    model::Address,
    print::tests::{labels, sample},
};

#[test]
fn a_seal_gets_a_sheet_of_its_own_that_says_how_to_check_it() {
    let sheet = SealSheet {
        seal: Seal { statement: "signed".into(), text_codes: vec!["PMS1.a.0.1.x".into()] },
        signer: "me+x@proton.me".into(),
        fingerprint: "abc123".into(),
    };
    let html = seal_sheet(&sheet, &labels());
    assert!(html.contains(r#"class="seal-sheet""#) && html.contains("Scan me"));
    assert!(html.contains("search=me%2Bx%40proton.me") && html.contains("abc123"));
    assert_eq!(html.matches("<svg").count(), 3, "the signed code, its copy and the text");
}

#[test]
fn a_fingerprint_changes_with_anything_that_matters() {
    let original = fingerprint(&sample());
    assert_eq!(fingerprint(&sample()), original);
    let changed = |edit: fn(&mut Message)| {
        let mut m = sample();
        edit(&mut m);
        fingerprint(&m)
    };
    assert_ne!(changed(|m| m.body.push('x')), original);
    assert_ne!(changed(|m| m.meta.subject.push('x')), original);
    assert_ne!(changed(|m| m.meta.date += 1), original);
    assert_ne!(changed(|m| m.meta.from.email.push('x')), original);
    assert_ne!(changed(|m| m.cc.push(Address { name: None, email: "x@y.z".into() })), original);
}

#[test]
fn text_moved_between_fields_is_a_different_message() {
    let mut a = sample();
    let mut b = sample();
    (a.meta.subject, a.body) = ("ab".into(), "c".into());
    (b.meta.subject, b.body) = ("a".into(), "bc".into());
    assert_ne!(fingerprint(&a), fingerprint(&b));
}

#[test]
fn a_check_code_reads_back() {
    let m = sample();
    let code = check_code(&m);
    assert_eq!(parse_check_code(&format!("  {code}\n")), Some(("1", fingerprint(&m).as_str())));
}

#[test]
fn only_our_codes_are_read_and_their_ids_cannot_reach_another_path() {
    for code in [
        "",
        "x",
        "PML1",
        "PML1..f",
        "PML2.id.f",
        "PML1.id.",
        "PML1.id.f.extra",
        "PML1.../../x.f",
        "PML1.a?b.f",
        "PML1.a b.f",
    ] {
        assert_eq!(parse_check_code(code), None, "{code}");
    }
    assert_eq!(parse_check_code(&format!("PML1.{}.f", "a".repeat(LONGEST_ID + 1))), None);
}

#[test]
fn the_check_code_is_a_drawing_a_page_can_hold() {
    let image = check_code_image(&sample());
    assert!(image.contains("<svg") && !image.contains("<?xml"));
}
