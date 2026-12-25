use super::super::tests::{a_kept_message, a_message, finishes, mailbox_at, signed_in};
use super::*;
use crate::test_server::{Server, serve};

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

fn a_mail(id: &str, html: bool, text: &str) -> Arc<Message> {
    let mut message = (*a_kept_message(id)).clone();
    message.html = html;
    // As `opening.rs` leaves them: only HTML is cleaned, and plain text stands in `body` alone.
    message.body = text.into();
    message.safe_body = if html { text.into() } else { String::new() };
    Arc::new(message)
}

/// Proton for the conversations `c0`, of the question `m0` and its answer `m1`, and `c1`, of `m2`.
fn conversations() -> Server {
    serve(|path, _| {
        Some((
            200,
            match path.split('?').next().unwrap_or(path) {
                // The newest first, as a printout must not have it.
                "/mail/v4/conversations/c0" => {
                    r#"{"Code":1000,"Messages":[{"ID":"m1","LabelIDs":["0"],"Time":2},{"ID":"m0","LabelIDs":["7"],"Time":1}]}"#
                }
                "/mail/v4/conversations/c1" => r#"{"Code":1000,"Messages":[{"ID":"m2","LabelIDs":["0"],"Time":3}]}"#,
                "/mail/v4/messages" => r#"{"Code":1000,"Total":7}"#,
                _ => r#"{"Code":1000}"#,
            },
        ))
    })
}

/// The inbox with both conversations, `c0` selected, and its mails read already.
fn an_inbox(server: &Server) -> Arc<Service> {
    let (service, _) = mailbox_at(&server.base);
    let rows = ["c0", "c1"].map(|id| {
        let mut row = a_kept_message(id).meta.clone();
        (row.messages, row.conversation_id) = (2, id.into());
        row
    });
    let mut view = service.view.lock();
    let mark = view.open("inbox");
    assert!(view.loaded(mark, rows.to_vec()));
    view.select(Some("c0".into()));
    drop(view);
    service.keep_message(a_mail("m0", true, "<p>the question</p>"));
    service.keep_message(a_mail("m1", false, "the <answer> & more\n\n  set in"));
    service.keep_message(a_mail("m2", true, "<p>another</p>"));
    service
}

fn printed(service: &Arc<Service>, scope: PrintScope, options: PrintOptions) -> Vec<String> {
    let service = service.clone();
    let document =
        finishes(async move { service.print_document(scope, &options, &PrintLabels::default()).await.unwrap() });
    document.parts.into_iter().map(|part| part.html).collect()
}

/// Both of a conversation, whichever its row would open: the row led to the answer while the question was on screen.
#[test]
fn the_mail_that_is_named_is_printed_and_not_the_one_its_row_opens() {
    let server = conversations();
    let service = an_inbox(&server);
    let question = printed(&service, PrintScope::Message("m0".into()), PrintOptions::default());
    assert_eq!(question, [r#"<div class="print-body"><p>the question</p></div>"#]);
    let answer = printed(&service, PrintScope::Message("m1".into()), PrintOptions::default());
    assert_eq!(answer.len(), 1);
    assert!(answer[0].contains("the &lt;answer&gt;"), "{answer:?}");
}

/// It came out as a heading over an empty sheet.
#[test]
fn a_mail_of_plain_text_is_printed_with_its_text_as_text() {
    let server = conversations();
    let sheets = printed(&an_inbox(&server), PrintScope::Message("m1".into()), PrintOptions::default());
    let expected = "<div class=\"print-body\"><div style=\"white-space:pre-wrap;overflow-wrap:anywhere\">the &lt;answer&gt; &amp; more\n\n  set in</div></div>";
    assert_eq!(sheets, [expected]);
}

#[test]
fn a_thread_is_printed_from_its_first_mail_to_its_last() {
    let server = conversations();
    let sheets = printed(&an_inbox(&server), PrintScope::Thread("c0".into()), PrintOptions::default());
    assert_eq!(sheets.len(), 2);
    assert!(sheets[0].contains("the question") && sheets[1].contains("answer"), "{sheets:?}");
}

/// A conversation's row has the conversation's id, which Proton knows no message by.
#[test]
fn chosen_conversations_are_printed_by_the_mail_each_opens() {
    let server = conversations();
    let service = an_inbox(&server);
    service.view.lock().check_all();
    let sheets = printed(&service, PrintScope::Selected, PrintOptions::default());
    assert_eq!(sheets.len(), 2);
    assert!(sheets[0].contains("answer") && sheets[1].contains("another"), "{sheets:?}");
    let whole = printed(&service, PrintScope::SelectedThreads, PrintOptions::default());
    assert_eq!(whole.len(), 3, "{whole:?}");
    assert!(!server.seen.lock().iter().any(|path| path.starts_with("/mail/v4/messages/c")));
}

/// Whether a sender is new is asked for the time before this mail, in seconds, and only when it is wanted.
#[test]
fn earlier_mail_is_counted_up_to_this_one() {
    let server = conversations();
    let service = an_inbox(&server);
    let mut mail = (*a_mail("late", false, "text")).clone();
    (mail.meta.date, mail.meta.from.email) = (9_000, "a+b@example.com".into());
    service.keep_message(Arc::new(mail));
    let asked = || server.seen.lock().iter().find(|path| path.starts_with("/mail/v4/messages?")).cloned();
    printed(&service, PrintScope::Message("late".into()), PrintOptions { history: false, ..PrintOptions::default() });
    assert_eq!(asked(), None);
    let labels = PrintLabels { earlier_mail: "{count} before".into(), ..PrintLabels::default() };
    let options = PrintOptions { history: true, ..PrintOptions::default() };
    let document =
        finishes(async move { service.print_document(PrintScope::Message("late".into()), &options, &labels).await });
    assert!(document.unwrap().parts[0].head.contains("7 before"));
    let expected = "/mail/v4/messages?LabelID=5&From=a%2Bb%40example.com&End=8&Page=0&PageSize=1";
    assert_eq!(asked().as_deref(), Some(expected));
}

#[test]
fn a_hundred_mails_are_printed_and_not_one_more() {
    for (count, refused) in [(MOST_MESSAGES, false), (MOST_MESSAGES + 1, true)] {
        let server = conversations();
        let service = an_inbox(&server);
        let rows: Vec<_> = (0..count).map(|at| a_kept_message(&format!("n{at}")).meta.clone()).collect();
        let mut view = service.view.lock();
        let mark = view.open("inbox");
        assert!(view.loaded(mark, rows));
        view.check_all();
        drop(view);
        let working = service.clone();
        let made = finishes(async move {
            let ids = working.print_ids(PrintScope::Selected).await.unwrap();
            assert_eq!(ids.len(), count);
            too_many(ids.len()).is_err()
        });
        assert_eq!(made, refused, "{count}");
    }
}

#[test]
fn pictures_from_the_network_are_printed_only_when_asked_for() {
    let server = conversations();
    let service = an_inbox(&server);
    let mut mail = (*a_mail("pictures", true, "<p>text</p>")).clone();
    let url = "https://example.com/a.png".to_string();
    mail.protection.images.push(crate::model::ProtectedImage { url, ..Default::default() });
    service.keep_message(Arc::new(mail));
    let fetched = || server.seen.lock().iter().any(|path| path.contains("/images"));
    for (images, expected) in [(false, false), (true, true)] {
        printed(&service, PrintScope::Message("pictures".into()), PrintOptions { images, ..PrintOptions::default() });
        assert_eq!(fetched(), expected);
    }
}
