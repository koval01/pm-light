//! The accounts signed in on this computer: one on screen, the others resting beside it (`service/resting.rs`).
//!
//! Each has a slot, a short name that says nothing of it. The slot leads to where its session and its mail are kept.

use crate::{error::Result, service::Service};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, sync::Arc};

/// The slot of the only account there was before there could be several: what it kept is found where it was.
pub const FIRST: &str = "first";
const SLOT_BYTES: usize = 8;

/// The slots as they are kept between starts. Nothing in it is private.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Known {
    pub open: String,
    #[serde(default)]
    pub beside: Vec<String>,
}

impl Default for Known {
    fn default() -> Self {
        Self { open: FIRST.to_string(), beside: Vec::new() }
    }
}

impl Known {
    /// A slot becomes the name of a folder and of an entry in the secret store, so one that was not made here is
    /// passed over, wherever it was read from.
    fn checked(self) -> Self {
        let mut seen = HashSet::new();
        let mut slots = std::iter::once(self.open).chain(self.beside);
        let mut slots = slots.by_ref().filter(|slot| is_slot(slot) && seen.insert(slot.clone()));
        slots.next().map_or_default(|open| Self { open, beside: slots.collect() })
    }
}

/// What a slot's own entry or folder is called, beside the one there was before there could be several.
#[must_use]
pub fn name_for(slot: &str, first: &str) -> String {
    if slot == FIRST { first.to_string() } else { format!("{first}-{slot}") }
}

fn is_slot(slot: &str) -> bool {
    let made_here = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    slot == FIRST || (slot.len() == SLOT_BYTES * 2 && slot.bytes().all(made_here))
}

/// Where the slots are kept between starts.
pub trait Keeper: Send + Sync {
    /// `None` when nothing is kept yet. An error when it could not be read: what is there is then left alone.
    fn load(&self) -> Result<Option<Known>>;
    fn save(&self, known: &Known);
}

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
}

#[derive(Clone)]
struct Seat {
    slot: String,
    service: Arc<Service>,
}

struct Seats {
    open: Seat,
    beside: Vec<Seat>,
    /// The account that was open before one was asked to be added: that one is not kept until it is signed in.
    adding_from: Option<String>,
}

impl Seats {
    /// Puts the account of `slot` on screen, and gives the one that was there.
    fn open_beside(&mut self, slot: &str) -> Option<Seat> {
        let at = self.beside.iter().position(|seat| seat.slot == slot)?;
        let chosen = self.beside.swap_remove(at);
        Some(std::mem::replace(&mut self.open, chosen))
    }

    /// When the account on screen is the one of `slot`, which ended, the next one takes its place.
    fn open_next_after(&mut self, slot: &str) -> Option<Arc<Service>> {
        if self.open.slot != slot || self.adding_from.is_some() {
            return None;
        }
        let next = self.beside.first()?.slot.clone();
        self.open_beside(&next)?;
        Some(self.open.service.clone())
    }

    /// What is kept: without an account that is only being added.
    fn known(&self) -> Known {
        let beside = self.beside.iter().map(|seat| seat.slot.clone());
        match &self.adding_from {
            Some(before) => Known { open: before.clone(), beside: beside.filter(|slot| slot != before).collect() },
            None => Known { open: self.open.slot.clone(), beside: beside.collect() },
        }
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
        let seats =
            Seats { open: seat(known.open), beside: known.beside.into_iter().map(seat).collect(), adding_from: None };
        Self { keeper, make, unread, seats: Mutex::new(seats) }
    }

    /// The account on screen.
    pub fn open(&self) -> Arc<Service> {
        self.seats.lock().open.service.clone()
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

    /// In the order of Proton's own list: by name, then by address.
    pub fn list(&self) -> Vec<Listed> {
        let open = self.seats.lock().open.clone();
        let mut listed: Vec<Listed> = std::iter::once((open, true))
            .chain(self.beside().into_iter().map(|seat| (seat, false)))
            .map(|(seat, open)| {
                let who = seat.service.who().unwrap_or_default();
                Listed { slot: seat.slot, name: who.name, email: who.email, open, unread: seat.service.unread() }
            })
            .collect();
        listed.sort_by_cached_key(|one| (one.name.to_lowercase(), one.email.to_lowercase()));
        listed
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
    /// accounts could not be read, or when one is being added already.
    pub fn add(&self) -> Option<Arc<Service>> {
        if self.unread || self.is_adding() {
            return None;
        }
        let slot = crate::hex(&rand::random::<[u8; SLOT_BYTES]>());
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
        self.seats.lock().beside.retain(|seat| seat.slot != slot);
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
            if !seat.service.is_resting() && !seat.service.rest_beside(&open) {
                log::warn!("a resting account could not be taken up");
            }
        }
    }

    /// The app password was set, changed or taken away for the account on screen, and holds for all.
    pub fn share_lock(&self) {
        let open = self.open();
        for seat in self.beside() {
            if !seat.service.follow_lock_of(&open) {
                log::warn!("a resting account kept its former lock");
            }
        }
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
