use super::{Range, check as check_pdf, hex, is_pdf, is_signed, numbers, range};
use crate::proofs::signed::{Failure, InPdf, Report, Unsupported, Verdict, Vouched, check, is_signature};

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/src/proofs/signed/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn report(name: &str) -> Report {
    check(&fixture(name), None).unwrap()
}

fn verdicts(report: &Report) -> Vec<Verdict> {
    report.signers.iter().map(|signer| signer.verdict).collect()
}

fn places(report: &Report) -> Vec<Option<InPdf>> {
    report.signers.iter().map(|signer| signer.in_pdf).collect()
}

/// `pdf-signed.pdf` with its byte range written as `written`, the same length as the one it replaces.
fn with_range(written: &str) -> Vec<u8> {
    let mut pdf = fixture("pdf-signed.pdf");
    let at = pdf.windows(10).position(|window| window == b"/ByteRange").unwrap() + 11;
    let end = at + pdf[at..].iter().position(|byte| *byte == b']').unwrap() + 1;
    assert_eq!(written.len(), end - at, "the range keeps its length");
    pdf.splice(at..end, written.bytes());
    pdf
}

#[test]
fn a_pdf_signed_by_another_program_is_intact() {
    let report = report("pdf-signed.pdf");
    assert_eq!(verdicts(&report), [Verdict::Intact]);
    assert_eq!(places(&report), [Some(InPdf { number: 1, of: 1, added_after: false })]);
    let holder = report.signers[0].holder.as_ref().unwrap();
    assert_eq!(holder.name.as_deref(), Some("Ann Example"));
    assert_eq!(holder.vouched, Vouched::ByIncludedIssuer);
    assert!(report.signers[0].signed_at.is_some());
    assert_eq!(report.attached, None);
    assert_eq!(report.content_length, fixture("pdf-signed.pdf").len());
}

#[test]
fn a_letter_changed_inside_what_was_signed_is_a_change() {
    assert_eq!(verdicts(&report("pdf-changed.pdf")), [Verdict::Changed]);
}

#[test]
fn what_was_added_after_a_signature_is_said() {
    let report = report("pdf-added-after.pdf");
    assert_eq!(verdicts(&report), [Verdict::Intact]);
    assert_eq!(places(&report), [Some(InPdf { number: 1, of: 1, added_after: true })]);
    // Only whitespace after the end is nothing added.
    let mut padded = fixture("pdf-signed.pdf");
    padded.extend(b"\r\n \t");
    let report = check(&padded, None).unwrap();
    assert_eq!(places(&report), [Some(InPdf { number: 1, of: 1, added_after: false })]);
}

#[test]
fn each_signature_of_a_pdf_gets_its_own_answer_in_order() {
    let report = report("pdf-two-signers.pdf");
    assert_eq!(verdicts(&report), [Verdict::Intact, Verdict::Intact]);
    assert_eq!(
        places(&report),
        [Some(InPdf { number: 1, of: 2, added_after: true }), Some(InPdf { number: 2, of: 2, added_after: false })]
    );
    let names: Vec<_> =
        report.signers.iter().map(|signer| signer.holder.as_ref().unwrap().name.clone().unwrap()).collect();
    assert_eq!(names, ["Ann Example", "Bob Example"]);
}

#[test]
fn a_signature_of_a_digest_rather_than_the_file_is_not_checked() {
    let report = report("pdf-sha1-digest.pdf");
    assert_eq!(verdicts(&report), [Verdict::Unsupported(Unsupported::NotOfFile)]);
    // The certificate is still read for the page.
    assert!(report.signers[0].holder.is_some());
}

#[test]
fn a_pdf_with_no_signature_is_named_as_such() {
    assert_eq!(check(&fixture("pdf-unsigned.pdf"), None), Err(Failure::NotSigned));
    assert!(is_pdf(&fixture("pdf-unsigned.pdf")));
    assert!(!is_signed(&fixture("pdf-unsigned.pdf")));
    assert!(!is_signature(&fixture("pdf-unsigned.pdf")));
    assert!(is_signed(&fixture("pdf-signed.pdf")));
    assert!(is_signature(&fixture("pdf-signed.pdf")));
}

#[test]
fn a_pdf_is_known_by_its_header_near_the_start() {
    assert!(is_pdf(b"%PDF-1.7\n"));
    let mut late = vec![b' '; 1019];
    late.extend(b"%PDF-1.7");
    assert!(is_pdf(&late));
    let mut too_late = vec![b' '; 1020];
    too_late.extend(b"%PDF-1.7");
    assert!(!is_pdf(&too_late));
    assert!(!is_pdf(b"%PDF"));
    assert!(!is_pdf(b""));
    // A file that only mentions a byte range is no signed PDF.
    assert!(!is_signed(b"text /ByteRange [0 1 2 3]"));
}

#[test]
fn a_range_must_start_at_the_start_and_end_inside_the_file() {
    let length = fixture("pdf-signed.pdf").len();
    assert_eq!(range([0, 10, 20, 5], 25), Some(Range { hole_start: 10, hole_end: 20, end: 25 }));
    assert_eq!(range([0, 10, 20, 6], 25), None);
    assert_eq!(range([1, 10, 20, 5], 25), None);
    assert_eq!(range([0, 10, usize::MAX, 5], usize::MAX), None);
    // Leaving out the header is leaving out what is signed.
    let late_start = with_range(&format!("[1 0000000711 0000017097 {:010}]", length - 17097));
    assert_eq!(verdicts(&check(&late_start, None).unwrap()), [Verdict::Unsupported(Unsupported::Unreadable)]);
}

#[test]
fn a_hole_that_is_not_exactly_the_signature_is_unreadable() {
    let length = fixture("pdf-signed.pdf").len();
    let cases = [
        // One byte short at either end, so that the hole is not one hexadecimal string.
        format!("[0 0000000712 0000017097 {:010}]", length - 17097),
        format!("[0 0000000711 0000017096 {:010}]", length - 17096),
        // A hole turned around, and one with nothing in it.
        format!("[0 0000017097 0000000711 {:010}]", length - 711),
        format!("[0 0000000711 0000000711 {:010}]", length - 711),
        // Past the end of the file.
        format!("[0 0000000711 0000017097 {length:010}]"),
    ];
    for written in cases {
        let report = check(&with_range(&written), None).unwrap();
        assert_eq!(verdicts(&report), [Verdict::Unsupported(Unsupported::Unreadable)], "{written}");
        assert_eq!(report.signers[0].holder, None);
    }
}

#[test]
fn a_byte_range_that_cannot_be_read_is_one_unreadable_signature() {
    for written in [
        "[0 0000000711 0000017097]",
        "[0 0000000711 0000017097 x]",
        "(0 0000000711 0000017097 1)",
        "[0 -000000711 0000017097 1]",
        "[0 0000000711 0000017097 0000000239",
    ] {
        let padded = format!("{written:<36}");
        let report = check(&with_range(&padded), None).unwrap();
        assert_eq!(verdicts(&report), [Verdict::Unsupported(Unsupported::Unreadable)], "{written}");
        assert_eq!(report.signers[0].in_pdf, Some(InPdf { number: 1, of: 1, added_after: false }));
    }
}

#[test]
fn numbers_are_read_with_any_spacing_and_no_more_than_twelve_digits() {
    assert_eq!(numbers(b" [0 1 2 3]"), Some([0, 1, 2, 3]));
    assert_eq!(numbers(b"\n[ 0\r\n1\t2  3 ]"), Some([0, 1, 2, 3]));
    assert_eq!(numbers(b"[0 1 2 999999999999]"), Some([0, 1, 2, 999_999_999_999]));
    assert_eq!(numbers(b"[0 1 2 1000000000000]"), None);
    assert_eq!(numbers(b"[0 1 2]"), None);
    assert_eq!(numbers(b"[0 1 2 3 4]"), None);
    assert_eq!(numbers(b"[0 1 2 3"), None);
    assert_eq!(numbers(b""), None);
}

#[test]
fn hexadecimal_is_read_as_the_standard_writes_it() {
    assert_eq!(hex(b"<3001ff>"), Some(vec![0x30, 0x01, 0xff]));
    assert_eq!(hex(b"<30 01\nFf>"), Some(vec![0x30, 0x01, 0xff]));
    // An odd last digit is followed by a zero.
    assert_eq!(hex(b"<301>"), Some(vec![0x30, 0x10]));
    assert_eq!(hex(b"<>"), None);
    assert_eq!(hex(b"< >"), None);
    assert_eq!(hex(b"<30g1>"), None);
    assert_eq!(hex(b"3001"), None);
    assert_eq!(hex(b"<3001"), None);
}

#[test]
fn a_signature_with_bytes_after_it_in_its_hole_is_unreadable() {
    let mut pdf = fixture("pdf-signed.pdf");
    // The last digit of the hole, which is room left over and must be zero.
    let at = 17097 - 2;
    assert_eq!(pdf[at], b'0');
    pdf[at] = b'1';
    assert_eq!(verdicts(&check(&pdf, None).unwrap()), [Verdict::Unsupported(Unsupported::Unreadable)]);
}

#[test]
fn the_same_range_twice_is_one_signature_and_unreadable_ones_each_count() {
    let mut pdf = fixture("pdf-signed.pdf");
    pdf.extend(b"\n% /ByteRange [0 0000000711 0000017097 0000000239]\n");
    let report = check(&pdf, None).unwrap();
    assert_eq!(verdicts(&report), [Verdict::Intact]);
    let mut pdf = fixture("pdf-signed.pdf");
    pdf.extend(b"\n/ByteRange [1 2 3 4]\n/ByteRange [1 2 3 4]\n");
    let report = check(&pdf, None).unwrap();
    assert_eq!(
        verdicts(&report),
        [Verdict::Intact, Verdict::Unsupported(Unsupported::Unreadable), Verdict::Unsupported(Unsupported::Unreadable)]
    );
    assert_eq!(report.signers[2].in_pdf, Some(InPdf { number: 3, of: 3, added_after: false }));
}

#[test]
fn the_count_of_signatures_is_bounded() {
    let with = |count: usize| {
        let mut pdf = b"%PDF-1.7\n".to_vec();
        for index in 0..count {
            pdf.extend(format!("/ByteRange [0 {index} 0 0]\n").bytes());
        }
        check_pdf(&pdf)
    };
    assert_eq!(with(8).map(|report| report.signers.len()), Ok(8));
    assert_eq!(with(9), Err(Failure::TooManySigners));
    assert_eq!(with(0), Err(Failure::NotSigned));
}

#[test]
fn a_pdf_is_its_own_content_whatever_else_is_given() {
    let pdf = fixture("pdf-signed.pdf");
    assert_eq!(verdicts(&check(&pdf, Some(b"something else")).unwrap()), [Verdict::Intact]);
}
