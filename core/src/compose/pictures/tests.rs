use super::*;

fn untouched(html: &str) {
    let (text, pictures) = take_out(html);
    assert_eq!(text, html);
    assert!(pictures.is_empty(), "{html}");
}

#[test]
fn different_pictures_are_different_files() {
    let (text, pictures) = take_out(
        r#"<img src="DATA:image/PNG;base64,AQ =="><img src="data:image/svg+xml;base64,Ag=="><img src="data:image/gif;base64,AQ==">"#,
    );
    let found: Vec<_> = pictures.iter().map(|one| (one.name.as_str(), one.mime.as_str(), &one.data[..])).collect();
    let wanted: [(&str, &str, &[u8]); 3] = [
        ("picture-1.png", "image/png", &[1]),
        ("picture-2.svg", "image/svg+xml", &[2]),
        ("picture-3.gif", "image/gif", &[1]),
    ];
    assert_eq!(found, wanted);
    for one in &pictures {
        assert_eq!(text.matches(&format!(r#"src="cid:{}""#, one.content_id)).count(), 1, "{text}");
    }
    assert!(!text.to_lowercase().contains("data:"), "{text}");
}

#[test]
fn what_is_not_a_picture_written_out_stays() {
    untouched(r#"<img src="https://a.io/1.png"><img src="cid:a@b"><img alt="data:image/png;base64,AQ==">"#);
    untouched(
        r#"<img src="data:text/html;base64,AQ=="><img src="data:image/png,AQ=="><img src="data:image/png;base64,">"#,
    );
    untouched(
        "<img src=\"data:image/png;base64,\u{43d}\u{435} \u{442}\u{43e}\"><img src=\"data:image/x/y;base64,AQ==\"><img src=\"\u{434}\u{430}\u{442}\u{430},AQ==\">",
    );
    untouched("data:image/png;base64,AQ== in words");
    untouched(r#"<a href="data:image/png;base64,AQ==">x</a>"#);
}

#[test]
fn a_thousand_pictures_keep_their_order() {
    let html = (0..1000_u32)
        .map(|n| format!(r#"<img src="data:image/png;base64,{}">"#, STANDARD.encode(n.to_le_bytes())))
        .collect::<Vec<_>>()
        .concat();
    let (text, pictures) = take_out(&html);
    assert_eq!(pictures.len(), 1000);
    let at: Vec<usize> = pictures.iter().map(|one| text.find(&one.content_id).unwrap()).collect();
    assert!(at.is_sorted());
}
