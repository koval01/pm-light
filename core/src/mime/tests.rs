use super::*;

#[test]
fn reads_a_plain_message() {
    let r = parse_mime(b"Content-Type: text/plain; charset=utf-8\r\n\r\nHello");
    assert_eq!(r.text.as_deref(), Some("Hello"));
}

#[test]
fn keeps_8_bit_text_intact() {
    let raw = "Content-Type: text/plain; charset=utf-8\n\nCafé 😀".as_bytes();
    assert_eq!(parse_mime(raw).text.as_deref(), Some("Café 😀"));
}

#[test]
fn decodes_a_legacy_charset() {
    let mut raw = b"Content-Type: text/plain; charset=windows-1252\n\n".to_vec();
    raw.extend([0x43, 0x61, 0x66, 0xe9]);
    assert_eq!(parse_mime(&raw).text.as_deref(), Some("Café"));
}

#[test]
fn an_unknown_charset_falls_back_to_utf8() {
    let raw = b"Content-Type: text/plain; charset=nonsense\n\nabc";
    assert_eq!(parse_mime(raw).text.as_deref(), Some("abc"));
}

#[test]
fn decodes_quoted_printable() {
    let raw = b"Content-Type: text/plain; charset=utf-8\nContent-Transfer-Encoding: quoted-printable\n\n=C3=A9=\nx=3Dy";
    assert_eq!(parse_mime(raw).text.as_deref(), Some("éx=y"));
}

/// An equals sign that encodes nothing stays; one at the very end is a line that went on, and goes.
#[test]
fn keeps_a_stray_equals_sign() {
    assert_eq!(decode_body(b"a=zb=", Some("quoted-printable")), b"a=zb");
    assert_eq!(decode_body(b"1=2, 3=3", Some("Quoted-Printable ")), b"1=2, 3=3");
    for text in ["=4z", "=z4", "a=4z=41", "=4\u{e9}", "=\u{e9}4", "=4=41"] {
        let expected = text.replace("=41", "A");
        assert_eq!(decode_body(text.as_bytes(), Some("quoted-printable")), expected.as_bytes(), "{text}");
    }
}

/// Some senders name this encoding and then leave letters as they are.
#[test]
fn letters_left_as_they_are_in_quoted_printable_stay() {
    let raw = "Content-Type: text/plain; charset=utf-8\nContent-Transfer-Encoding: quoted-printable\n\nCafé =3D caf=C3=A9 \u{1F600}";
    assert_eq!(parse_mime(raw.as_bytes()).text.as_deref(), Some("Café = café \u{1F600}"));
}

#[test]
fn a_body_that_cannot_be_decoded_is_empty_and_an_unknown_encoding_changes_nothing() {
    assert_eq!(decode_body(b"AQID!!!!BAU=x", Some("base64")), b"");
    assert_eq!(decode_body(b"a=41", Some("x-uuencode")), b"a=41");
    assert_eq!(decode_body(b"a=41\xff", None), b"a=41\xff");
}

/// One part with headers no one can read used to be read past; it must not take the mail with it.
#[test]
fn a_part_with_broken_headers_leaves_the_rest_readable() {
    for broken in [" odd: folded\n\nx", "\rX: y\n\nx"] {
        let raw = format!(
            "Content-Type: multipart/mixed; boundary=b\n\n--b\n{broken}\n--b\nContent-Type: text/html\n\n<p>good</p>\n--b--"
        );
        let read = parse_mime(raw.as_bytes());
        assert_eq!(read.html.as_deref(), Some("<p>good</p>"), "{broken:?}");
        assert!(read.text.is_some_and(|text| text.contains('x')), "{broken:?}");
    }
}

/// An inner boundary that starts as the outer one does is not the outer one.
#[test]
fn a_boundary_is_matched_whole() {
    let raw = b"Content-Type: multipart/mixed; boundary=b\n\n--b\nContent-Type: multipart/mixed; boundary=b2\n\n--b2\nContent-Type: a/one\n\n1\n--b2\nContent-Type: a/two\n\n2\n--b2--\n--b--";
    let kinds: Vec<String> = parse_mime(raw).attachments.into_iter().map(|file| file.mime).collect();
    assert_eq!(kinds, ["a/one", "a/two"]);
}

#[test]
fn what_a_disposition_says_decides_over_a_content_id() {
    let inline = |disposition: &str| {
        let raw = format!("Content-Type: image/png\nContent-ID: <a@b>\n{disposition}\n\nx");
        parse_mime(raw.as_bytes()).attachments.first().map(|file| (file.inline, file.content_id.clone().unwrap()))
    };
    let id = "a@b".to_string();
    assert_eq!(inline("X: y"), Some((true, id.clone())));
    assert_eq!(inline("Content-Disposition: inline"), Some((true, id.clone())));
    assert_eq!(inline("Content-Disposition: attachment; filename=\"a;b.png\""), Some((false, id.clone())));
    assert_eq!(inline("Content-Disposition: something"), Some((false, id)));
}

#[test]
fn decodes_base64_with_line_breaks() {
    let raw = b"Content-Type: text/plain\nContent-Transfer-Encoding: base64\n\naGVs\r\nbG8=";
    assert_eq!(parse_mime(raw).text.as_deref(), Some("hello"));
}

const MIXED: &[u8] = b"Content-Type: multipart/mixed; boundary=\"b1\"\r\n\r\n--b1\r\nContent-Type: multipart/alternative; boundary=b2\r\n\r\n--b2\r\nContent-Type: text/plain\r\n\r\nplain\r\n--b2\r\nContent-Type: text/html\r\n\r\n<p>html</p>\r\n--b2--\r\n--b1\r\nContent-Type: application/pdf; name=\"a.pdf\"\r\nContent-Disposition: attachment; filename=\"a.pdf\"\r\nContent-Transfer-Encoding: base64\r\n\r\nAQID\r\n--b1\r\nContent-Type: image/png\r\nContent-ID: <img1>\r\nContent-Transfer-Encoding: base64\r\n\r\nBAU=\r\n--b1--\r\n";

#[test]
fn walks_nested_multiparts() {
    let r = parse_mime(MIXED);
    assert_eq!(r.text.as_deref(), Some("plain"));
    assert_eq!(r.html.as_deref(), Some("<p>html</p>"));
    assert_eq!(r.attachments.len(), 2);
}

#[test]
fn reads_attachment_bytes_and_names() {
    let r = parse_mime(MIXED);
    assert_eq!(r.attachments[0].name, "a.pdf");
    assert_eq!(r.attachments[0].data, [1, 2, 3]);
    assert!(!r.attachments[0].inline);
}

#[test]
fn a_content_id_makes_an_inline_image() {
    let r = parse_mime(MIXED);
    assert_eq!(r.attachments[1].content_id.as_deref(), Some("img1"));
    assert!(r.attachments[1].inline);
    assert_eq!(r.attachments[1].mime, "image/png");
}

#[test]
fn survives_a_missing_closing_boundary() {
    let raw = b"Content-Type: multipart/mixed; boundary=x\n\n--x\nContent-Type: text/plain\n\nbody";
    assert_eq!(parse_mime(raw).text.as_deref(), Some("body"));
}

#[test]
fn a_boundary_with_regex_characters_is_literal() {
    let raw = b"Content-Type: multipart/mixed; boundary=\"a+b(c\"\n\n--a+b(c\nContent-Type: text/plain\n\nx\n--a+b(c--";
    assert_eq!(parse_mime(raw).text.as_deref(), Some("x"));
}

#[test]
fn decodes_encoded_words() {
    assert_eq!(decode_encoded_words("=?UTF-8?B?Y2Fmw6k=?=.pdf"), "café.pdf");
    assert_eq!(decode_encoded_words("=?utf-8?q?a_b=3D?="), "a b=");
    assert_eq!(decode_encoded_words("a =?nonsense?q?b?= c =?utf-8?q?"), "a =?nonsense?q?b?= c =?utf-8?q?");
}

#[test]
fn reads_an_rfc_5987_file_name() {
    let name = |disposition: &str| {
        let raw = format!("Content-Type: a/b; name=old\nContent-Disposition: attachment; {disposition}\n\nx");
        parse_mime(raw.as_bytes()).attachments.remove(0).name
    };
    assert_eq!(name("filename*=UTF-8''caf%C3%A9.txt"), "café.txt");
    assert_eq!(name("filename*0*=UTF-8''caf%C3; filename*1*=%A9; filename*2=.txt"), "café.txt");
    assert_eq!(name("filename=\"a;b.txt\""), "a;b.txt");
    assert_eq!(name("size=3"), "old");
}

#[test]
fn folded_headers_are_joined() {
    let raw = b"Content-Type: text/plain;\r\n charset=utf-8\r\n\r\nx";
    assert_eq!(parse_mime(raw).text.as_deref(), Some("x"));
}

#[test]
fn nesting_past_the_limit_stops_instead_of_overflowing_the_stack() {
    let mut raw = String::from("Content-Type: text/plain\n\nburied");
    for i in 0..5000 {
        raw = format!("Content-Type: multipart/mixed; boundary=b{i}\n\n--b{i}\n{raw}\n--b{i}--\n");
    }
    assert_eq!(parse_mime(raw.as_bytes()).text, None);
}

/// The last level allowed is read, and the one after it is not.
#[test]
fn nesting_is_read_up_to_the_limit() {
    let nested = |levels: usize| {
        let mut raw = String::from("Content-Type: text/plain\n\nburied");
        for i in 0..levels {
            raw = format!("Content-Type: multipart/mixed; boundary=b{i}\n\n--b{i}\n{raw}\n--b{i}--\n");
        }
        parse_mime(raw.as_bytes()).text
    };
    assert_eq!(nested(MAX_DEPTH).as_deref(), Some("buried"));
    assert_eq!(nested(MAX_DEPTH + 1), None);
}

/// Any one of the three makes a file of a text, which otherwise would be shown as the mail itself.
#[test]
fn a_text_sent_as_a_file_is_a_file() {
    for header in
        ["Content-Disposition: attachment", "Content-Disposition: inline; filename=a.txt", "Content-ID: <a@b>"]
    {
        for kind in ["text/plain", "text/html"] {
            let read = parse_mime(format!("Content-Type: {kind}\n{header}\n\nx").as_bytes());
            assert_eq!((read.text, read.html, read.attachments.len()), (None, None, 1), "{kind}, {header}");
        }
    }
}

#[test]
fn a_flood_of_parts_is_cut_off() {
    let part = "--b\nContent-Type: application/x\nContent-Disposition: attachment; filename=a\n\nx\n";
    let raw = format!("Content-Type: multipart/mixed; boundary=b\n\n{}--b--", part.repeat(10_000));
    assert_eq!(parse_mime(raw.as_bytes()).attachments.len(), MAX_PARTS);
}

#[test]
fn junk_cannot_panic_the_parser() {
    for raw in [&b"\xff\xfe\x00"[..], b"Content-Type: multipart/mixed; boundary=", b":::\n\n", b""] {
        let _ = parse_mime(raw);
    }
    assert_eq!(decode_body(b"=\xff=\xd0", Some("quoted-printable")), b"=\xff=\xd0");
}

/// A mail signed as a whole, RFC 3156: `content` and a signature part of `signature_type` holding `signature`.
fn signed_mail(content: &str, signature_type: &str, signature: &str) -> Vec<u8> {
    format!(
        "Content-Type: multipart/signed; micalg=pgp-sha256; protocol=\"application/pgp-signature\"; boundary=b\n\n\
         --b\n{content}\n--b\nContent-Type: {signature_type}; name=\"signature.asc\"\n\
         Content-Disposition: attachment; filename=\"signature.asc\"\n\n{signature}\n--b--\n"
    )
    .into_bytes()
}

const SIGNED_CONTENT: &str = "Content-Type: text/plain\n\nHello\nthere";
const ARMOR: &str = "-----BEGIN PGP SIGNATURE-----\n\nabc\n-----END PGP SIGNATURE-----";

#[test]
fn a_mail_signed_as_a_whole_keeps_its_signature_out_of_its_files() {
    let parsed = parse_mime(&signed_mail(SIGNED_CONTENT, "application/pgp-signature", ARMOR));
    assert_eq!(parsed.text.as_deref(), Some("Hello\nthere"));
    assert!(parsed.attachments.is_empty(), "{:?}", parsed.attachments);
    let signed = parsed.signed.unwrap();
    assert_eq!(signed.data, b"Content-Type: text/plain\r\n\r\nHello\r\nthere");
    assert_eq!(signed.signature, ARMOR.as_bytes());
}

#[test]
fn a_signature_sent_in_base64_is_decoded() {
    let content = "Content-Type: application/pgp-signature\nContent-Transfer-Encoding: base64\n\nYWJj";
    let raw = format!(
        "Content-Type: multipart/signed; protocol=\"application/pgp-signature\"; boundary=b\n\n--b\n{SIGNED_CONTENT}\n\
         --b\n{content}\n--b--\n"
    );
    assert_eq!(parse_mime(raw.as_bytes()).signed.unwrap().signature, b"abc");
}

#[test]
fn only_an_openpgp_signature_of_the_whole_mail_is_taken() {
    let other_protocol = signed_mail(SIGNED_CONTENT, "application/pgp-signature", ARMOR);
    let other_protocol = String::from_utf8(other_protocol).unwrap().replace("pgp-signature\"", "pkcs7-signature\"");
    let wrong_part = signed_mail(SIGNED_CONTENT, "text/plain", ARMOR);
    let too_large = signed_mail(SIGNED_CONTENT, "application/pgp-signature", &"a".repeat(MAX_SIGNATURE + 1));
    let three_parts = String::from_utf8(signed_mail(SIGNED_CONTENT, "application/pgp-signature", ARMOR))
        .unwrap()
        .replace("--b--", "--b\nContent-Type: text/plain\n\nmore\n--b--");
    let inside = format!(
        "Content-Type: multipart/mixed; boundary=outer\n\n--outer\n{}\n--outer--\n",
        String::from_utf8(signed_mail(SIGNED_CONTENT, "application/pgp-signature", ARMOR)).unwrap()
    );
    for raw in [other_protocol.into_bytes(), wrong_part, too_large, three_parts.into_bytes(), inside.into_bytes()] {
        let parsed = parse_mime(&raw);
        assert_eq!(parsed.signed, None, "{}", String::from_utf8_lossy(&raw));
        assert!(parsed.attachments.iter().any(|file| file.name == "signature.asc" || file.mime.contains("signature")));
    }
}

#[test]
fn a_signature_as_long_as_allowed_is_taken() {
    // 64 KiB, as docs/SECURITY.md promises; written out, so that the limit cannot move unnoticed.
    let longest = "a".repeat(64 * 1024);
    let signed = parse_mime(&signed_mail(SIGNED_CONTENT, "application/pgp-signature", &longest)).signed.unwrap();
    assert_eq!(signed.signature.len(), 64 * 1024);
}

#[test]
fn the_signed_part_ends_every_line_with_crlf_once() {
    assert_eq!(with_crlf(b"a\nb\r\nc\n\nd\r"), b"a\r\nb\r\nc\r\n\r\nd\r");
    assert_eq!(with_crlf(b""), b"");
}

#[test]
fn reads_the_subject_of_the_encrypted_part() {
    let raw = b"Subject: =?utf-8?Q?R=C3=A9sum=C3=A9_plans?=\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nHello";
    assert_eq!(parse_mime(raw).subject.as_deref(), Some("R\u{e9}sum\u{e9} plans"));
}

#[test]
fn takes_only_the_outermost_subject() {
    let raw =
        b"Content-Type: multipart/mixed; boundary=b\n\n--b\nSubject: inner\nContent-Type: text/plain\n\nx\n--b--\n";
    assert_eq!(parse_mime(raw).subject, None);
}

#[test]
fn a_blank_subject_is_none() {
    assert_eq!(parse_mime(b"Subject:   \nContent-Type: text/plain\n\nx").subject, None);
}

#[test]
fn a_subject_longer_than_a_line_is_refused() {
    let longest = "a".repeat(998);
    let raw = format!("Subject: {longest}\nContent-Type: text/plain\n\nx");
    assert_eq!(parse_mime(raw.as_bytes()).subject.as_deref(), Some(longest.as_str()));
    let raw = format!("Subject: {longest}b\nContent-Type: text/plain\n\nx");
    assert_eq!(parse_mime(raw.as_bytes()).subject, None);
}

#[test]
fn the_subject_of_a_signed_mail_is_read_from_its_top() {
    let raw = b"Subject: hidden\nContent-Type: multipart/signed; protocol=\"application/pgp-signature\"; boundary=s\n\n--s\nContent-Type: text/plain\n\nx\n--s\nContent-Type: application/pgp-signature\n\nsig\n--s--\n";
    let parsed = parse_mime(raw);
    assert_eq!(parsed.subject.as_deref(), Some("hidden"));
    assert!(parsed.signed.is_some());
}
