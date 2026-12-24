use super::*;

#[test]
fn every_action_can_be_chosen() {
    let all = [
        Action::OpenMail,
        Action::Step,
        Action::Scroll,
        Action::Folder,
        Action::Category,
        Action::Search,
        Action::Settings,
        Action::Letter,
        Action::Preview,
        Action::Palette,
        Action::Contacts,
        Action::Look,
        Action::Zoom,
        Action::Resize,
        Action::Maximise,
        Action::Reload,
        Action::ShowImages,
        Action::MailAct,
        Action::Minimise,
        Action::Hide,
        Action::Switch,
        Action::OtherEngine,
        Action::Language,
        Action::Builder,
        Action::Print,
        Action::FullScreen,
        Action::Account,
        Action::Rush,
    ];
    for action in all {
        assert!(
            WEIGHTS.iter().any(|(weighed, weight)| *weighed == action && *weight > 0),
            "{action:?} is never chosen"
        );
    }
    assert_eq!(WEIGHTS.len(), all.len());
}

#[test]
fn a_pick_always_lands_in_its_list() {
    for pick in [0, 1, 9, 10, 11, u64::MAX] {
        assert!(FOLDERS.contains(&one_of(&FOLDERS, pick)));
    }
    assert_eq!(one_of(&[], 7), "");
}

#[test]
fn every_action_has_a_name_of_its_own() {
    let names: std::collections::BTreeSet<_> = WEIGHTS.iter().map(|(action, _)| action.name()).collect();
    assert_eq!(names.len(), WEIGHTS.len());
    assert!(WEIGHTS.iter().all(|(action, _)| format!("{action:?}") == action.name()));
}

/// A switch that no page knows would be turned for an hour and change nothing.
#[test]
fn every_switch_the_run_turns_is_on_its_page() {
    for (page, switch, places) in SWITCHES {
        assert!(settings::tabs::all().any(|tab| tab.id == page), "{page}");
        assert!(places > 1, "{switch}");
        let source = include_str!("../../settings/app_pages.rs");
        assert!(source.contains(&format!("\"{switch}\" =>")), "{switch}");
    }
}

#[test]
fn nothing_the_run_does_waits_on_a_person_or_writes_to_the_account() {
    // What the server would change is asked for on purpose, and refused in a check.
    assert!(MAIL_ACTS.iter().all(|act| ["star", "unread", "archive"].contains(act)));
    assert!(!LETTERS.contains(&"send"));
    // Keyboard shortcuts are Proton's own setting, and Gravatar is a server outside the ones the run allows.
    assert!(SWITCHES.iter().all(|(_, switch, _)| !["shortcuts", "gravatar"].contains(switch)));
}
