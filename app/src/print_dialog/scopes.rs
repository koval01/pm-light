//! Which mails the printing panel offers: the one on screen, its conversation, and those chosen in the list.

use crate::{App, settings::say, view};
use pm_light_core::{PrintScope, model::MessageMeta};

/// The mail on screen, which in a conversation is not always the one its row opens, and its conversation.
fn of_open(open: &MessageMeta) -> (PrintScope, PrintScope) {
    (PrintScope::Message(open.id.clone()), PrintScope::Thread(open.conversation_id.clone()))
}

/// What may be printed now, each with its name.
pub fn offered(app: &App) -> Vec<(PrintScope, String)> {
    let mut scopes = Vec::new();
    if let Some(open) = view::open_message() {
        let (mail, thread) = of_open(&open.meta);
        scopes.push((mail, say(app, "print.scopeMessage")));
        scopes.push((thread, say(app, "print.scopeThread")));
    }
    let checked = app.get_checked_count();
    if checked > 1 {
        scopes.push((PrintScope::Selected, say(app, "print.scopeSelected").replace("{count}", &checked.to_string())));
        scopes.push((PrintScope::SelectedThreads, say(app, "print.scopeSelectedThreads")));
    }
    scopes
}

#[cfg(test)]
mod tests;
