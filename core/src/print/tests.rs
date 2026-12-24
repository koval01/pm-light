use super::*;
use crate::{
    crypto::SignatureStatus,
    details::MessageDetails,
    model::{Address, MailProtection, MessageMeta},
};

fn plain() -> PrintOptions {
    PrintOptions { headers: false, ..PrintOptions::default() }
}

#[must_use]
pub fn labels() -> PrintLabels {
    PrintLabels {
        from: "From".into(),
        to: "To".into(),
        cc: "Cc".into(),
        date: "Date".into(),
        date_format: "%d.%m.%Y".into(),
        attachments: "Files".into(),
        encryption: "Encryption".into(),
        size: "Size".into(),
        message_id: "Id".into(),
        first_mail: "First mail".into(),
        earlier_mail: "{count} earlier".into(),
        test_title: "Test".into(),
        test_text: "Measure".into(),
        #[cfg(feature = "proofs")]
        seal_title: "Seal".into(),
        #[cfg(feature = "proofs")]
        seal_text: "Scan me".into(),
        #[cfg(feature = "proofs")]
        seal_key: "Key".into(),
        #[cfg(feature = "proofs")]
        seal_fingerprint: "Fingerprint".into(),
        #[cfg(feature = "proofs")]
        seal_more: "More".into(),
    }
}

#[test]
fn a_mark_lands_where_din_5008_wants_it_on_paper() {
    for sheet in [87.0, 105.0, 148.5, 192.0, 210.0] {
        let on_paper = mark_top(sheet, 0.0).mul_add(MM_ON_PAPER, TOP_MARGIN_MM);
        assert!((on_paper - sheet).abs() < 0.001, "{sheet}");
    }
}

#[test]
fn the_shift_moves_marks_and_cannot_throw_them_off_the_sheet() {
    assert!((mark_top(105.0, 2.0) - mark_top(107.0, 0.0)).abs() < 0.001);
    assert_eq!(mark_top(105.0, 500.0), mark_top(105.0, MAX_SHIFT_MM));
}

#[test]
fn marks_follow_the_chosen_form() {
    assert!(marks(&plain()).is_empty());
    let form_b = marks(&PrintOptions { fold_marks: FoldMarks::B, ..plain() });
    assert_eq!(form_b.matches("class=\"mark\"").count(), 2);
    let with_hole = marks(&PrintOptions { fold_marks: FoldMarks::A, hole_mark: true, ..plain() });
    assert_eq!(with_hole.matches("class=\"mark\"").count(), 3);
}

#[test]
fn colours_follow_the_options() {
    assert!(!fit(&plain()).contains("grayscale"));
    let gray = PrintOptions { grayscale: true, ..plain() };
    assert!(fit(&gray).contains("img{filter:grayscale(1)"));
    assert!(!style(&gray).contains("filter"), "a filter over the page blurs its text");
    assert!(style(&plain()).contains("print-color-adjust:exact"));
    assert!(style(&PrintOptions { save_ink: true, ..plain() }).contains("print-color-adjust:economy"));
    assert!(fit(&PrintOptions { save_ink: true, ..plain() }).contains("background:none"));
}

/// Every rule of `fit` shares the shadow root with the mail: none may be one for any table, cell, heading or line.
#[test]
fn the_heading_rules_do_not_reach_the_mail() {
    for options in [plain(), PrintOptions { grayscale: true, save_ink: true, ..plain() }] {
        let css = fit(&options);
        for rule in css.split('}').filter(|rule| !rule.trim().is_empty()) {
            let selectors = rule.split('{').next().unwrap_or_default();
            for selector in selectors.split(',') {
                let reaches_only_its_own = selector.starts_with('.') || selector == "*";
                assert!(reaches_only_its_own, "a rule for every `{selector}` reaches the mail too");
            }
        }
    }
    let m = sample();
    let item = PrintItem { message: &m, body: "<p>x</p>".into(), earlier: None, codes: Codes::default() };
    let head = heading(&item, &PrintOptions { headers: true, ..plain() }, &labels());
    assert!(head.starts_with(r#"<div class="print-head">"#) && head.ends_with("<hr></div>"));
}

#[test]
fn a_table_that_asks_for_a_share_of_the_page_keeps_it() {
    let css = fit(&plain());
    let autosized = css.split('}').find(|rule| rule.contains("width:auto!important")).unwrap_or_default();
    assert!(autosized.starts_with(".print-body table:not("), "every table was laid out by its content: {autosized}");
    assert!(autosized.contains(r#":not([width$="%"])"#) && autosized.contains(r#":not([style*="%"])"#));
    assert!(css.contains(".print-body td,.print-body th{overflow-wrap:anywhere}"), "a long word must not widen a cell");
}

#[test]
fn a_new_sheet_for_each_message_is_a_choice() {
    assert!(style(&plain()).contains("break-before:page"));
    assert!(style(&PrintOptions { new_sheet_each: false, ..plain() }).contains("break-before:auto"));
}

#[test]
fn an_address_without_a_name_is_just_the_address() {
    assert_eq!(address(&Address { name: None, email: "a@b.c".into() }), "a@b.c");
    let two = [Address { name: None, email: "a@b.c".into() }, Address { name: None, email: "d@e.f".into() }];
    assert_eq!(addresses(&two), "a@b.c, d@e.f");
}

#[test]
fn nothing_from_a_sender_stays_as_markup() {
    assert_eq!(row("<x>", "<img src=x>"), "<tr><th>&lt;x&gt;</th><td>&lt;img src=x&gt;</td></tr>");
}

#[test]
fn a_date_format_that_is_nonsense_cannot_panic() {
    assert!(!date_text(1_000_000, "%d.%m.%Y").is_empty());
    let _ = date_text(1_000_000, "%Q%");
    let _ = date_text(u64::MAX, "%d");
}

#[test]
fn the_test_sheet_carries_a_scale_and_the_chosen_marks() {
    let sheet = test_sheet(&PrintOptions { fold_marks: FoldMarks::B, ..plain() }, &labels());
    assert_eq!(sheet.parts.len(), 1);
    assert!(sheet.parts[0].marks.contains(">20<") && sheet.parts[0].marks.contains(">270<"));
    assert!(sheet.parts[0].html.contains("Measure"));
}

#[test]
fn history_names_a_first_mail_and_counts_the_rest() {
    let m = sample();
    let item = |earlier| PrintItem { message: &m, body: String::new(), earlier, codes: Codes::default() };
    assert!(history_row(&item(None), &labels()).is_empty());
    assert!(history_row(&item(Some(0)), &labels()).contains("First mail"));
    assert!(history_row(&item(Some(7)), &labels()).contains("7 earlier"));
}

#[test]
fn only_the_chosen_blocks_are_printed() {
    let m = sample();
    let item = PrintItem { message: &m, body: "<p>x</p>".into(), earlier: None, codes: Codes::default() };
    let bare = heading(&item, &plain(), &labels());
    assert!(bare.contains("<h1>Subject</h1>") && !bare.contains("<table>"));
    let full = heading(&item, &PrintOptions { headers: true, technical: true, ..plain() }, &labels());
    assert!(full.contains("From") && full.contains("Encryption") && full.contains("&lt;id@x&gt;"));
}

#[test]
fn marks_go_on_every_message_only_when_each_starts_a_sheet() {
    let m = sample();
    let items = [
        PrintItem { message: &m, body: String::new(), earlier: None, codes: Codes::default() },
        PrintItem { message: &m, body: String::new(), earlier: None, codes: Codes::default() },
    ];
    let joined = PrintOptions { fold_marks: FoldMarks::B, new_sheet_each: false, ..plain() };
    let parts = document(&items, &joined, &labels()).parts;
    assert!(!parts[0].marks.is_empty() && parts[1].marks.is_empty());
    let apart = PrintOptions { fold_marks: FoldMarks::B, ..plain() };
    assert!(document(&items, &apart, &labels()).parts.iter().all(|part| !part.marks.is_empty()));
}

#[test]
fn the_codes_go_beside_the_heading_and_after_the_mail() {
    let m = sample();
    let item = |codes| PrintItem { message: &m, body: "<p>mail</p>".into(), earlier: None, codes };
    let html = |codes| document(&[item(codes)], &plain(), &labels()).parts.remove(0).html;
    let bare = html(Codes::default());
    assert!(!bare.contains("<svg") && !bare.contains("seal-sheet"), "no code is printed unasked");
    let coded = html(Codes { beside_heading: "<i>near</i>".into(), last_sheets: "<i>last</i>".into() });
    let places: Vec<_> =
        ["<i>near</i>", "<h1>Subject</h1>", "<p>mail</p>", "<i>last</i>"].map(|part| coded.find(part)).to_vec();
    assert!(places.iter().all(Option::is_some) && places.is_sorted(), "{places:?}");
}

#[must_use]
pub fn sample() -> Message {
    let from = Address { name: Some("<b>Ann</b>".into()), email: "a@b.c".into() };
    Message {
        meta: MessageMeta {
            id: "1".into(),
            folder: "inbox".into(),
            from,
            to: Vec::new(),
            subject: "Subject".into(),
            snippet: String::new(),
            date: 0,
            unread: false,
            starred: false,
            labels: Vec::new(),
            attachment_count: 0,
            conversation_id: "c".into(),
            messages: 0,
            expires: 0,
            sender_picture: false,
        },
        address_id: String::new(),
        size: 10,
        signature: SignatureStatus::Unsigned,
        raw_headers: String::new(),
        unsubscribe: None,
        receipt_requested: false,
        cc: Vec::new(),
        bcc: Vec::new(),
        reply_to: Vec::new(),
        body: String::new(),
        safe_body: String::new(),
        protection: MailProtection::default(),
        details: MessageDetails { encryption: "end-to-end".into(), auth: Vec::new(), message_id: "<id@x>".into() },
        html: false,
        attachments: Vec::new(),
        from_proton: Some(false),
        official: Some(false),
        protected_subject: None,
    }
}

#[test]
fn a_code_on_screen_has_its_quiet_zone_and_dark_modules() {
    let (pixels, side) = qr_pixels("otpauth://totp/a?secret=B", 4).unwrap();
    assert_eq!(pixels.len(), (side * side * 4) as usize);
    assert_eq!(&pixels[..4], &[255, 255, 255, 255]);
    assert!(pixels.as_chunks::<4>().0.iter().any(|pixel| pixel[0] == 0));
    assert!(pixels.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 255));
}
