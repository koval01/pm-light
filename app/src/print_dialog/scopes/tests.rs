use super::*;

fn open_mail(id: &str, conversation: &str) -> MessageMeta {
    serde_json::from_value(serde_json::json!({
        "id": id, "folder": "inbox", "from": {"email": "x"}, "to": [], "subject": "", "snippet": "", "date": 1000,
        "unread": true, "starred": false, "labels": [], "attachmentCount": 0, "conversationId": conversation,
    }))
    .expect("a mail")
}

/// The question of a conversation was on screen, and its answer was printed: the row opens the newest.
#[test]
fn the_mail_on_screen_is_the_one_offered() {
    let (mail, thread) = of_open(&open_mail("question", "both"));
    assert_eq!((mail, thread), (PrintScope::Message("question".into()), PrintScope::Thread("both".into())));
}
