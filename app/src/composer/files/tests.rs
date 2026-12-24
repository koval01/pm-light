use super::*;
use pm_light_core::{compose, model::Attachment};

fn file(id: &str) -> OutgoingFile {
    OutgoingFile { name: id.into(), mime: String::new(), size: 1, staged_id: id.into() }
}

fn on_server(id: &str) -> Attachment {
    Attachment {
        id: id.into(),
        name: id.into(),
        size: 1,
        mime: String::new(),
        key_packets: String::new(),
        signed: true,
        signature: None,
        inline: false,
        content_id: None,
        previewable: false,
    }
}

fn letter(existing: &[&str], files: &[&str]) -> ComposeState {
    ComposeState {
        existing: existing.iter().map(|id| on_server(id)).collect(),
        files: files.iter().map(|id| file(id)).collect(),
        ..compose::compose_prepared(&[], "", "")
    }
}

fn names(state: &ComposeState) -> (Vec<&str>, Vec<&str>) {
    (
        state.existing.iter().map(|file| file.id.as_str()).collect(),
        state.files.iter().map(|file| file.staged_id.as_str()).collect(),
    )
}

#[test]
fn the_file_pressed_is_the_one_taken_out() {
    let mut state = letter(&["a", "b"], &["c", "d"]);
    take_out(&mut state, 2);
    assert_eq!(names(&state), (vec!["a", "b"], vec!["d"]));
    take_out(&mut state, 0);
    assert_eq!(names(&state), (vec!["b"], vec!["d"]));
    take_out(&mut state, 2);
    take_out(&mut state, usize::MAX);
    assert_eq!(names(&state), (vec!["b"], vec!["d"]));
}

#[test]
fn a_file_taken_out_while_it_was_being_saved_stays_out() {
    let sent = [file("1"), file("2"), file("3")];
    // While the three were on their way, the second was taken out and a fourth put in.
    let mut state = letter(&["old"], &["1", "3", "4"]);
    let saved = SavedDraft { id: "draft".into(), attachments: vec![on_server("A"), on_server("B"), on_server("C")] };
    settle_saved(&mut state, &sent, saved);
    assert_eq!(names(&state), (vec!["old", "A", "C"], vec!["4"]));
    assert_eq!(state.draft_id.as_deref(), Some("draft"));
}
