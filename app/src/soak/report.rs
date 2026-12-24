//! What a long run writes down at its end, for CI to judge.

use super::Soak;
use crate::memory;
use std::fmt::Write as _;

/// What `<file>.soak` holds: numbers, and paths without ids.
pub fn report(soak: &Soak) -> String {
    let mut text = String::new();
    let minutes = soak.started.elapsed().as_secs() / 60;
    let _ = writeln!(text, "minutes={minutes}\nseed={}", soak.seed);
    for (action, count) in &soak.taken {
        let _ = writeln!(text, "action {}={count}", action.name());
    }
    let _ = writeln!(text, "found minimised={}", soak.not_back);
    let _ = writeln!(text, "memory MB={}", joined(&soak.memory, |parts| parts.megabytes.to_string()));
    // The program's own part, and how many processes the figure adds up: a leak in the program grows the first, a
    // webview that is never let go the second.
    let _ = writeln!(text, "own memory MB={}", joined(&soak.memory, |parts| parts.own_megabytes.to_string()));
    let _ = writeln!(text, "processes={}", joined(&soak.memory, |parts| parts.processes.to_string()));
    text += &soak.accounts.report();
    let summary = soak.accounts.requests();
    let _ = writeln!(
        text,
        "requests={}\nrefused={}\nmost in a minute={}\nmost pictures in a minute={}\nturned away at the door to nowhere={}",
        summary.total,
        summary.refused,
        summary.most_in_a_minute,
        summary.most_pictures_in_a_minute,
        crate::nowhere::turned_away()
    );
    for (kind, count) in &summary.by_kind {
        let _ = writeln!(text, "asked {kind}={count}");
    }
    for (kind, count) in &summary.repeats {
        let _ = writeln!(text, "repeated {kind}={count}");
    }
    for (kind, count) in &summary.turned_down {
        let _ = writeln!(text, "answered {kind}={count}");
    }
    text
}

fn joined(memory: &[memory::Parts], figure: impl Fn(&memory::Parts) -> String) -> String {
    memory.iter().map(figure).collect::<Vec<_>>().join(",")
}
