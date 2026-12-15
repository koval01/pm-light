//! The workflows that name one another: the commit `dependabot-components.yml` makes on Dependabot's branch starts no
//! workflow by itself, so it starts again every one a pull request starts, by file name. A workflow added, renamed or
//! limited to some paths fails here until that list follows it.

#![allow(clippy::expect_used, reason = "a test that cannot read its files must fail")]

use std::{fs, path::PathBuf};

const DEPENDABOT: &str = "dependabot-components.yml";

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows")
}

fn read(name: &str) -> String {
    fs::read_to_string(folder().join(name)).expect(name)
}

/// The lines under a workflow's `on:`, up to the next key at the top.
fn triggers(text: &str) -> Vec<&str> {
    text.lines()
        .skip_while(|line| *line != "on:")
        .skip(1)
        .take_while(|line| line.is_empty() || line.starts_with(' '))
        .collect()
}

/// Started by every pull request, whatever it changes.
fn on_every_pull_request(text: &str) -> bool {
    let on = triggers(text);
    on.contains(&"  pull_request:") && !on.iter().any(|line| line.trim_start().starts_with("paths"))
}

/// The workflows the Dependabot commit starts again, as its loop names them.
fn started_again() -> Vec<String> {
    let text = read(DEPENDABOT);
    let list = text
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("for workflow in "))
        .and_then(|rest| rest.strip_suffix("; do"))
        .expect("the loop over the workflows");
    let mut names: Vec<String> = list.split_whitespace().map(str::to_owned).collect();
    names.sort();
    names
}

#[test]
fn the_dependabot_commit_starts_again_every_check_of_a_pull_request() {
    let mut wanted = Vec::new();
    for entry in fs::read_dir(folder()).expect("the workflows") {
        let path = entry.expect("a workflow").path();
        let name = path.file_name().expect("a file name").to_string_lossy().into_owned();
        if path.extension().is_some_and(|end| end == "yml") && on_every_pull_request(&read(&name)) {
            wanted.push(name);
        }
    }
    wanted.sort();
    assert_eq!(started_again(), wanted, "{DEPENDABOT} has to start what every pull request starts, and only that");
}

#[test]
fn what_the_dependabot_commit_starts_can_be_started_by_hand() {
    for name in started_again() {
        assert!(triggers(&read(&name)).contains(&"  workflow_dispatch:"), "{name} cannot be started by hand");
    }
}

#[test]
fn only_dependabot_and_only_a_changed_lock_start_it() {
    let text = read(DEPENDABOT);
    assert_eq!(
        triggers(&text).iter().filter(|line| !line.trim().is_empty()).count(),
        2,
        "{DEPENDABOT} has one trigger"
    );
    assert!(triggers(&text).contains(&"    paths: [Cargo.lock]"), "{DEPENDABOT} runs only for a changed Cargo.lock");
    assert!(
        text.contains("if: github.event.pull_request.user.login == 'dependabot[bot]'"),
        "{DEPENDABOT} runs for Dependabot's pull requests alone"
    );
    assert!(text.contains("ref: main\n"), "{DEPENDABOT} takes the script from main");
    assert!(text.contains("[dependabot skip]"), "{DEPENDABOT}'s commit has to let Dependabot rebase over it");
}

#[test]
fn the_job_that_may_write_never_holds_the_pull_requests_files() {
    let text = read(DEPENDABOT);
    let (reading, writing) = text.split_once("\n  commit:\n").expect("the job that commits, last");
    let reading = reading.split_once("\n  write:\n").expect("the job that reads").1;
    assert!(!writing.contains("actions/checkout"), "the job that may write checks out the pull request");
    assert!(writing.contains("contents: write"), "the job that commits has the right to");
    assert!(!reading.contains(": write"), "the job that reads the pull request may write");
}
