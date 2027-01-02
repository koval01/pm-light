//! The accounts signed in on this computer: one on screen, the others resting beside it (`service/resting.rs`).
//!
//! Each has a slot, a short name that says nothing of it. The slot leads to where its session and its mail are kept.

mod order;
mod slots;

use crate::service::{LockState, Service};
pub use order::{Move, Order};
use parking_lot::Mutex;
pub use slots::{FIRST, Keeper, Known, name_for};
use std::{collections::HashSet, sync::Arc};

/// As many as are signed in at once: each asks Proton for its mail and takes memory. `accounts.full` names the number.
pub const MOST: usize = 12;

/// Makes the service of a slot, with its store, its folder of mail and the way to Proton.
pub type Maker = Box<dyn Fn(&str) -> Arc<Service> + Send + Sync>;

/// An account as the list shows it. The name and address are empty while they are not known.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listed {
    pub slot: String,
    pub name: String,
    pub email: String,
    pub open: bool,
    pub unread: Option<u64>,
    pub pinned: bool,
}

#[derive(Clone)]
struct Seat {
    slot: String,
    service: Arc<Service>,
}

struct Seats {
    open: Seat,
    /// In the order they were last on screen, the latest at the end.
    beside: Vec<Seat>,
    pinned: Vec<String>,
    /// The account that was open before one was asked to be added: that one is not kept until it is signed in.
    adding_from: Option<String>,
}

impl Seats {
    /// Puts the account of `slot` on screen, and gives the one that was there.
    fn open_beside(&mut self, slot: &str) -> Option<Seat> {
        let at = self.beside.iter().position(|seat| seat.slot == slot)?;
        let chosen = self.beside.remove(at);
        Some(std::mem::replace(&mut self.open, chosen))
    }

    /// When the account on screen is the one of `slot`, which ended, the next one takes its place.
    fn open_next_after(&mut self, slot: &str) -> Option<Arc<Service>> {
        if self.open.slot != slot || self.adding_from.is_some() {
            return None;
        }
        let next = self.beside.last()?.slot.clone();
        self.open_beside(&next)?;
        Some(self.open.service.clone())
    }

    /// The one that was open may end while another is added: then the way back leads to the next one.
    fn leave_out(&mut self, slot: &str) {
        self.beside.retain(|seat| seat.slot != slot);
        self.pinned.retain(|pinned| pinned != slot);
        if self.adding_from.as_deref() == Some(slot) {
            self.adding_from = self.beside.last().map(|seat| seat.slot.clone());
        }
    }

    /// What is kept: without an account that is only being added.
    fn known(&self) -> Known {
        let open = self.adding_from.as_ref().unwrap_or(&self.open.slot).clone();
        let beside = self.beside.iter().map(|seat| seat.slot.clone()).filter(|slot| *slot != open).collect();
        Known { open, beside, pinned: self.pinned.clone() }
    }
}

pub struct Accounts {
    keeper: Arc<dyn Keeper>,
    make: Maker,
    /// What was kept could not be read, so it is never written over: other accounts may be in it.
    unread: bool,
    /// Never held over a call into a service, which may call back here as its session ends.
    seats: Mutex<Seats>,
}

impl Accounts {
    #[must_use]
    pub fn new(keeper: Arc<dyn Keeper>, make: Maker) -> Self {
        let kept = keeper.load();
        let unread = kept.is_err();
        let known = kept.ok().flatten().unwrap_or_default().checked();
        let seat = |slot: String| Seat { service: make(&slot), slot };
        let (open, beside) = (seat(known.open), known.beside.into_iter().map(seat).collect());
        let seats = Seats { open, beside, pinned: known.pinned, adding_from: None };
        Self { keeper, make, unread, seats: Mutex::new(seats) }
    }

    /// The account on screen.
    pub fn open(&self) -> Arc<Service> {
        self.seats.lock().open.service.clone()
    }

    /// Whether `slot` is the account on screen.
    pub fn is_open(&self, slot: &str) -> bool {
        self.seats.lock().open.slot == slot
    }

    /// Every account with its slot, the one on screen first.
    pub fn all(&self) -> Vec<(String, Arc<Service>)> {
        let open = self.seats.lock().open.clone();
        std::iter::once(open).chain(self.beside()).map(|seat| (seat.slot, seat.service)).collect()
    }

    fn beside(&self) -> Vec<Seat> {
        self.seats.lock().beside.clone()
    }

    /// The accounts resting, for asking after their mail.
    pub fn resting(&self) -> Vec<(String, Arc<Service>)> {
        self.beside().into_iter().map(|seat| (seat.slot, seat.service)).collect()
    }

    /// Unread in the inboxes of the accounts resting, by their last counts.
    pub fn unread_beside(&self) -> u64 {
        self.beside().iter().filter_map(|seat| seat.service.unread()).fold(0, u64::saturating_add)
    }

    /// Another account takes the screen, and the one there rests. `None` when `slot` is not beside it.
    pub fn switch_to(&self, slot: &str) -> Option<Arc<Service>> {
        let (left, now, added) = {
            let mut seats = self.seats.lock();
            let left = seats.open_beside(slot)?;
            let added = seats.adding_from.take().is_some();
            if !added {
                seats.beside.push(left.clone());
            }
            (left, seats.open.service.clone(), added)
        };
        // An account not signed in yet has nothing to rest with.
        if added {
            left.service.give_up();
        } else {
            left.service.rest();
        }
        self.keep();
        Some(now)
    }

    /// An empty place to sign another account in, on screen at once. The one there rests. `None` when the list of
    /// accounts could not be read, when one is being added already, or when there are as many as there may be.
    pub fn add(&self) -> Option<Arc<Service>> {
        if self.unread || self.is_adding() || self.is_full() {
            return None;
        }
        let slot = slots::new_slot();
        let fresh = Seat { service: (self.make)(&slot), slot };
        let left = {
            let mut seats = self.seats.lock();
            let left = std::mem::replace(&mut seats.open, fresh.clone());
            seats.beside.push(left.clone());
            seats.adding_from = Some(left.slot.clone());
            left
        };
        // The app password holds for every account, this one from its first moment.
        fresh.service.share_lock_of(&left.service);
        left.service.rest();
        Some(fresh.service)
    }

    /// Back from adding an account to the one that was open.
    pub fn stop_adding(&self) -> Option<Arc<Service>> {
        let before = self.seats.lock().adding_from.clone()?;
        self.switch_to(&before)
    }

    /// Whether there are as many accounts as there may be.
    pub fn is_full(&self) -> bool {
        self.seats.lock().beside.len().saturating_add(1) >= MOST
    }

    pub fn is_adding(&self) -> bool {
        self.seats.lock().adding_from.is_some()
    }

    /// The account on screen is signed in, and kept from now on. Signed in twice, its older session ends: the same
    /// mail would be listed twice.
    pub async fn signed_in(&self) {
        let open = self.open();
        self.seats.lock().adding_from = None;
        self.keep();
        let own: HashSet<String> = open.addresses().into_iter().map(|address| address.email).collect();
        for seat in self.beside() {
            if seat.service.who().is_some_and(|who| own.contains(&who.email)) {
                log::info!("the account was signed in already, its older session ends");
                self.leave_out(&seat.slot);
                if let Err(error) = seat.service.sign_out().await {
                    log::warn!("the older session did not end on Proton's side: {}", error.kind());
                }
            }
        }
    }

    /// The session of an account ended. Gives the account that takes the screen, if the one there went and another
    /// is left.
    pub fn ended(&self, slot: &str) -> Option<Arc<Service>> {
        let next = self.seats.lock().open_next_after(slot);
        self.leave_out(slot);
        next
    }

    fn leave_out(&self, slot: &str) {
        self.seats.lock().leave_out(slot);
        self.keep();
    }

    fn keep(&self) {
        if self.unread {
            return;
        }
        let known = self.seats.lock().known();
        self.keeper.save(&known);
    }

    /// The account on screen is open: the others take up what is kept for them.
    pub fn take_up_others(&self) {
        let open = self.open();
        for seat in self.beside() {
            if !seat.service.is_resting() {
                seat.service.rest_beside(&open);
            }
        }
        self.lock_as(&open);
    }

    /// The app password was set, changed or taken away on `changed`, which left `lock`, and holds for all. The account
    /// on screen may be another one by now, and one without a password must not take it from the rest.
    pub fn share_lock(&self, changed: &Arc<Service>, lock: &LockState) {
        for (_, service) in self.all() {
            if !Arc::ptr_eq(&service, changed) {
                service.follow_lock(lock);
            }
        }
        self.lock_as(changed);
    }

    /// The app may have been locked while `source` gave its key to the others: then none of them keeps it.
    fn lock_as(&self, source: &Service) {
        if source.is_locked() {
            for (_, service) in self.all() {
                service.lock_now();
            }
        }
    }

    /// The app password stays, and all it guards on this machine gets new keys, as the former may have been read. For an
    /// app that is open.
    pub async fn renew_keys(&self, password: &str) -> crate::error::Result<()> {
        self.take_up_others();
        let open = self.open();
        open.renew_mail_key();
        for seat in self.beside() {
            seat.service.renew_mail_key();
        }
        let lock = open.set_app_password(password).await?;
        self.share_lock(&open, &lock);
        Ok(())
    }

    /// False, with nothing touched, when there is no app password.
    pub fn lock(&self) -> bool {
        if self.open().lock_key().is_none() {
            return false;
        }
        // The account being added has nothing to unlock: the one before it asks for the password.
        self.stop_adding();
        let locked = self.open().lock_now();
        if locked {
            for seat in self.beside() {
                seat.service.lock_now();
            }
        }
        locked
    }

    /// For a forgotten app password: none of the accounts can be opened without it.
    pub fn forget_all(&self) {
        for seat in self.beside() {
            seat.service.forget_locked_session();
        }
        self.open().forget_locked_session();
    }
}

#[cfg(test)]
mod tests;
