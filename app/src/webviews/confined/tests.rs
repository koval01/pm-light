use super::*;

#[test]
fn the_trial_goes_by_how_the_program_ends() {
    assert!(allowed("/usr/bin/true", &[]));
    assert!(!allowed("/usr/bin/false", &[]), "a refusal");
    assert!(!allowed("/nowhere/bwrap", TRIAL), "no bubblewrap at all");
}

#[test]
fn a_sandbox_is_missing_only_where_neither_flatpak_nor_the_system_gives_one() {
    assert!(missing(false, || false));
    assert!(!missing(false, || true));
    assert!(!missing(true, || panic!("tried inside Flatpak, where it cannot work")));
}

#[test]
fn the_trial_asks_for_what_the_sandbox_needs() {
    for needed in ["--unshare-pid", "--unshare-net", "--ro-bind", "--proc", "--dev"] {
        assert!(TRIAL.contains(&needed), "{needed} is not tried");
    }
    assert!(BUBBLEWRAP.starts_with('/'), "found by its name alone");
}

#[test]
fn a_process_is_not_apart_from_itself_nor_from_one_it_shares_with() {
    assert!(!apart("self", "self"));
    let mut child = Command::new("/usr/bin/sleep").arg("30").spawn().expect("a process");
    let shared = apart(&child.id().to_string(), "self");
    child.kill().expect("ended");
    child.wait().expect("gone");
    assert!(!shared);
}

#[test]
fn a_process_that_cannot_be_looked_at_is_not_apart() {
    assert!(!apart("0", "self"));
}

#[test]
fn no_page_process_is_no_proof() {
    assert!(!pages_are_apart());
}
