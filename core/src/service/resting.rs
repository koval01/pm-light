//! An account beside the one on screen. It rests: its mail and keys leave this process, and only its tokens stay, with
//! which Proton is asked for its counts. Each account has a `Service` of its own, so that an answer meant for one can
//! never land in another.

use super::{AtomicBool, LockState, Mutex, Ordering, Result, Service, mailbox::counting::new_since, saved::Who};
use crate::model::NewMail;
use std::sync::atomic::AtomicU64;

/// What an account is while its keys are not open.
#[derive(Default)]
pub(super) struct Rest {
    /// Held over reading, changing and writing what is kept: new tokens must never be written over by older ones.
    pub(super) saving: Mutex<()>,
    /// The tokens are here and the keys are not: new tokens are put into what is kept already.
    tokens_alone: AtomicBool,
    /// Counts each time everything open was let go of, for an opening that was still under way.
    let_go: AtomicU64,
    who: Mutex<Option<Who>>,
    /// The newest change of the app password this account has taken, counted over all accounts. Outlives the lock.
    lock_change: AtomicU64,
    /// The person went back from signing in here, so an answer still on its way keeps nothing.
    given_up: AtomicBool,
}

impl Rest {
    pub(super) fn nothing_open(&self) {
        self.tokens_alone.store(false, Ordering::SeqCst);
        self.let_go.fetch_add(1, Ordering::SeqCst);
        *self.who.lock() = None;
    }

    /// Gives what `still` asks for.
    pub(super) fn with_tokens_alone(&self) -> u64 {
        self.tokens_alone.store(true, Ordering::SeqCst);
        self.since()
    }

    /// How often everything was let go of so far, for `still`.
    pub(super) fn since(&self) -> u64 {
        self.let_go.load(Ordering::SeqCst)
    }

    /// Whose account it is, while its addresses are not open.
    pub(super) fn known_as(&self, who: Option<Who>) {
        *self.who.lock() = who;
    }

    pub(super) fn tokens_alone(&self) -> bool {
        self.tokens_alone.load(Ordering::SeqCst)
    }

    pub(super) fn given_up(&self) -> bool {
        self.given_up.load(Ordering::SeqCst)
    }

    /// Whether `change` of the app password is none that a newer one has overtaken, and if so takes note of it.
    pub(super) fn newest_lock(&self, change: u64) -> bool {
        self.lock_change.fetch_max(change, Ordering::SeqCst) <= change
    }

    /// Whether nothing was let go of since.
    pub(super) fn still(&self, since: u64) -> bool {
        self.let_go.load(Ordering::SeqCst) == since
    }
}

impl Service {
    /// The name and address the account is listed under.
    pub fn who(&self) -> Option<Who> {
        let open = self.addresses().into_iter().next().map(|own| Who { name: own.display_name, email: own.email });
        open.or_else(|| self.rest.who.lock().clone())
    }

    /// Unread in the inbox, by the last count.
    pub fn unread(&self) -> Option<u64> {
        self.last_counts.lock().as_ref().map(|counted| counted.counts.get("inbox").map_or(0, |inbox| inbox.unread))
    }

    /// Another account takes the screen. Mail and keys go from this process, the tokens and the counts stay, and
    /// nothing more is drawn for this account.
    pub fn rest(&self) {
        log::info!("an account rests");
        *self.view_listener.lock() = None;
        *self.stage_listener.lock() = None;
        self.let_go();
    }

    /// The sign-in here is given up. A session Proton opened already is ended there too, so that none is left listed.
    pub(crate) fn give_up(&self) {
        log::info!("signing in was given up");
        self.rest.given_up.store(true, Ordering::SeqCst);
        self.cancel_login();
        let (Some(me), Ok(runtime)) = (self.me.upgrade(), tokio::runtime::Handle::try_current()) else { return };
        if self.client.session().is_some() {
            runtime.spawn(async move { me.sign_out().await });
        }
    }

    pub(super) fn let_go(&self) {
        let _nothing_saved_meanwhile = self.rest.saving.lock();
        let (who, counts) = (self.who(), self.last_counts.lock().clone());
        self.client.forget_answers();
        self.wipe_memory();
        if self.client.session().is_some() {
            self.rest.with_tokens_alone();
            *self.rest.who.lock() = who;
            *self.last_counts.lock() = counts;
        }
    }

    pub fn is_resting(&self) -> bool {
        self.rest.tokens_alone() && self.key_secret.lock().is_none()
    }

    /// Asks Proton for the counts of an account not on screen, which needs no keys. Gives what came since the last
    /// time, or `None` when the account does not rest, or no longer did when the answer came.
    pub async fn check_beside(&self) -> Result<Option<NewMail>> {
        let since = self.rest.let_go.load(Ordering::SeqCst);
        if !self.is_resting() {
            return Ok(None);
        }
        let before = self.last_counts.lock().clone();
        // Whether Proton counts conversations or messages is a setting of the account, not read yet after a start.
        if before.is_none() {
            let settings = self.raw_mail_settings().await?;
            self.keep_habits(&settings);
        }
        let after = self.asked_counts().await?;
        // Held so that nothing is let go of between the look and the writing.
        let _nothing_let_go_meanwhile = self.rest.saving.lock();
        if !self.is_resting() || !self.rest.still(since) {
            return Ok(None);
        }
        let new_mail = new_since(before.as_ref(), &after.counts);
        *self.last_counts.lock() = Some(after);
        Ok(Some(new_mail))
    }

    /// Takes up the tokens kept for an account that is not on screen, sealed as `open`'s are. False when there are
    /// none, or when they are sealed with another password: opening the account then asks for what it needs.
    pub fn rest_beside(&self, open: &Self) -> bool {
        // A lock that comes meanwhile waits, and then finds the key here to take away.
        let _one_at_a_time = self.rest.saving.lock();
        self.share_lock_of(open);
        // The app is open: whatever wrong passwords were counted here before are forgiven.
        *self.attempts.lock() = None;
        let Some(saved) = self.read_saved() else {
            log::warn!("a resting account could not be taken up");
            *self.lock.lock() = LockState::default();
            return false;
        };
        self.rest.with_tokens_alone();
        *self.rest.who.lock() = saved.who;
        self.client.take_up(saved.session);
        true
    }

    /// The app password was set, changed or taken away on another account, which left `lock`, and holds for this one
    /// from now on too. False when what is kept could not be read, or the password was changed again since: it stays
    /// as it is. Two changes one right after the other may come here in any order, and the newer one counts.
    pub fn follow_lock(&self, lock: &LockState) -> bool {
        let _one_at_a_time = self.rest.saving.lock();
        if !self.rest.newest_lock(lock.change) {
            return false;
        }
        let Some(mut saved) = self.read_saved() else {
            // Nothing is kept of an account still being added: it is sealed from its first moment. A store that did not
            // answer looks the same, and an account with its tokens alone has something there, under the former lock.
            if !self.rest.tokens_alone() && self.store.load().is_none() {
                *self.lock.lock() = lock.clone();
                return true;
            }
            log::warn!("an account kept its former lock");
            return false;
        };
        // Newer tokens may be here already, on their way to be kept.
        if let Some(session) = self.client.session() {
            saved.session = session;
        }
        *self.lock.lock() = lock.clone();
        self.write_saved(saved);
        true
    }

    /// The lock of `open`, unless this account has taken a newer one already. With it goes which change `open` took
    /// last, which its lock no longer tells once the app was opened again: a former one handed on late is refused here
    /// as it is there.
    pub(crate) fn share_lock_of(&self, open: &Self) {
        let shared = open.lock.lock().clone();
        if self.rest.newest_lock(open.rest.lock_change.load(Ordering::SeqCst)) {
            *self.lock.lock() = shared;
        }
    }
}

#[cfg(test)]
mod tests;
