use super::*;

/// The tests are a lone program: nothing here may take it for a package, or the login item would never be written.
#[test]
fn a_program_outside_a_package_is_none() {
    assert!(!is_ours());
    assert!(!started_with_system());
    assert!(!enabled());
    assert!(!set(true), "there is no task to switch on");
}

#[test]
fn only_an_enabled_task_is_on() {
    assert!(is_on(StartupTaskState::Enabled));
    assert!(is_on(StartupTaskState::EnabledByPolicy));
    for state in [StartupTaskState::Disabled, StartupTaskState::DisabledByUser, StartupTaskState::DisabledByPolicy] {
        assert!(!is_on(state));
    }
}

/// The manifest's name for the task is the one asked for, or the setting would do nothing.
#[test]
fn the_manifest_names_the_task() {
    let manifest = include_str!("../../../../packaging/windows/AppxManifest.xml");
    assert!(manifest.contains(&format!("TaskId=\"{TASK}\"")));
}

/// Run by `scripts/check-msix.ps1` inside the package it installs, where alone these answers exist.
#[test]
#[ignore = "only inside an installed package"]
fn in_a_package_the_task_is_the_persons_to_switch() {
    assert!(is_ours());
    assert!(app_id().is_some_and(|id| id.ends_with("!App")), "the name notifications come under");
    assert!(!enabled(), "off until asked for");
    assert!(set(true) && enabled());
    assert!(set(false) && !enabled());
}
