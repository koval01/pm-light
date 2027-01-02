//! Mails of a great many pictures.

use super::*;
use std::{
    fmt::Write as _,
    time::{Duration, Instant},
};

fn album(count: usize) -> String {
    (0..count).fold(String::new(), |mut html, at| {
        let _ = write!(html, r#"<img src="https://example.com/p/{at:07}">"#);
        html
    })
}

#[test]
fn each_picture_is_listed_once_in_the_order_it_comes() {
    let html = format!("{}{}", album(3), album(2));
    let urls: Vec<String> = protect(&html).protection.images.into_iter().map(|image| image.url).collect();
    assert_eq!(
        urls,
        ["https://example.com/p/0000000", "https://example.com/p/0000001", "https://example.com/p/0000002"]
    );
}

/// Each address was compared with every one before it: 1.8 thousand million times for this mail.
#[test]
#[ignore = "hostile input: run by scripts/attacks.sh in a container"]
fn as_many_pictures_as_a_mail_may_have_take_no_time() {
    let html = album(MAX_TAGS);
    let start = Instant::now();
    assert_eq!(protect(&html).protection.images.len(), MAX_TAGS);
    println!("html: {MAX_TAGS} pictures in {} ms", start.elapsed().as_millis());
    assert!(start.elapsed() < Duration::from_secs(3), "{:?}", start.elapsed());
}
