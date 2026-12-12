use super::super::protect;
use super::*;

const PICTURE: &str = "data:image/png;base64,AAAA";

#[test]
fn a_picture_comes_wherever_the_mail_names_it() {
    let mail = r#"<img src="cid:a"><p style="background:url(cid:a)">x</p><img src="cid:b">"#;
    let mut placed = Placed::default();
    let html = placed.stand_in(mail, "cid:a", PICTURE.to_string()).unwrap();
    assert!(!html.contains("cid:a") && !html.contains("AAAA"), "{html}");
    let shown = placed.fill(&protect(&html).html);
    assert_eq!(shown.matches(PICTURE).count(), 2, "{shown}");
    assert!(shown.contains("cid:b"), "another picture's name was touched: {shown}");
}

#[test]
fn one_picture_named_many_times_does_not_fill_the_memory() {
    let picture = format!("data:image/png;base64,{}", "A".repeat(1024 * 1024));
    let mut placed = Placed::default();
    let many = r#"<img src="cid:a">"#.repeat(100);
    assert_eq!(placed.stand_in(&many, "cid:a", picture.clone()), None);
    // Refused as a whole, it takes nothing from what another may use.
    let few = r#"<img src="cid:a">"#.repeat(60);
    let html = placed.stand_in(&few, "cid:a", picture.clone()).unwrap();
    assert_eq!(placed.stand_in(&html.replace("placed,0", "placed,0;cid:b"), "cid:b", picture), None, "each alone fits");
}

#[test]
fn places_that_came_while_the_mail_was_cleaned_count_too() {
    let picture = format!("data:image/png;base64,{}", "A".repeat(1024 * 1024));
    let mut placed = Placed::default();
    let html = placed.stand_in("<img src=cid:a>", "cid:a", picture.clone()).unwrap();
    let filled = placed.fill(&html.repeat(200));
    assert!(filled.len() <= MOST_PLACED + 200 * 64, "{}", filled.len());
    assert_eq!(filled.matches(&picture).count(), 63);
}

#[test]
fn an_address_the_mail_made_up_shows_nothing_new() {
    let placed = Placed::default();
    for page in ["data:image/placed,0;", "data:image/placed,", "data:image/placed,-1;x", "data:image/placed,\u{2160};"]
    {
        assert_eq!(placed.fill(page), page);
    }
}

#[test]
fn a_name_that_is_nothing_stands_for_nothing() {
    let mut placed = Placed::default();
    assert_eq!(placed.stand_in("abc", "", PICTURE.to_string()), None);
    assert_eq!(placed.stand_in("abc", "cid:a", PICTURE.to_string()), None);
}

/// The limit on a mail's size is for its text. A photograph counted there, and the mail came as bare text.
#[test]
fn a_mail_with_a_large_photograph_keeps_its_look() {
    let photo = format!("data:image/jpeg;base64,{}", "A".repeat(6_000_000));
    let mut placed = Placed::default();
    let html = placed.stand_in(r#"<b>Hi</b><img src="cid:a">"#, "cid:a", photo.clone()).unwrap();
    let cleaned = protect(&html);
    assert!(cleaned.protection.removed.is_empty(), "{:?}", cleaned.protection.removed);
    let shown = placed.fill(&cleaned.html);
    assert!(shown.contains("<b>Hi</b>") && shown.contains(&photo));
}
