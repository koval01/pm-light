use super::super::tests::{a_message, signed_in};
use super::*;

#[cfg(not(feature = "proofs"))]
#[test]
fn a_build_without_the_proofs_prints_no_codes() {
    let (service, _) = signed_in();
    let codes = service.codes_of(&a_message(), &PrintOptions::default(), &PrintLabels::default()).unwrap();
    assert_eq!(codes, Codes::default());
}

#[cfg(feature = "proofs")]
#[test]
fn codes_are_printed_only_when_asked() {
    let (service, _) = signed_in();
    let codes = |check_code| {
        let options = PrintOptions { check_code, ..PrintOptions::default() };
        service.codes_of(&a_message(), &options, &PrintLabels::default()).unwrap()
    };
    assert_eq!(codes(false), Codes::default());
    assert!(codes(true).beside_heading.contains("<svg"));
    assert!(codes(true).last_sheets.is_empty(), "a seal was not asked for");
}

/// Printing without the seal that was asked for would pass for a sealed sheet.
#[cfg(feature = "proofs")]
#[test]
fn a_seal_that_cannot_be_made_stops_the_printing() {
    let (service, _) = signed_in();
    let options = PrintOptions { seal: true, ..PrintOptions::default() };
    assert!(service.codes_of(&a_message(), &options, &PrintLabels::default()).is_err());
}
