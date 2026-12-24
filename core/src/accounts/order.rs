//! The list of the accounts: those pinned first, in the person's order, and the others in the order they chose.

use super::{Accounts, Listed, Seat};
use crate::service::Service;
use std::{cmp::Reverse, sync::Arc};

/// How the accounts that are not pinned are listed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    /// The one on screen, then those that were on it last.
    #[default]
    Recent,
    /// As in Proton's own list: by name, then by address.
    Name,
    /// The most unread mail first.
    Unread,
}

/// A step of a pinned account among the pinned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Up,
    Down,
}

/// So many are asked after their mail in every round: the pinned first, then those used last.
const NEAR: usize = 5;
/// Each of the others is asked in one round of so many, a round a minute.
const ROUNDS: u64 = 10;

impl Accounts {
    pub fn list(&self, order: Order) -> Vec<Listed> {
        let (open, beside, pinned) = {
            let seats = self.seats.lock();
            (seats.open.clone(), seats.beside.clone(), seats.pinned.clone())
        };
        let mut listed: Vec<Listed> = std::iter::once((open, true))
            .chain(beside.into_iter().rev().map(|seat| (seat, false)))
            .map(|(seat, open)| {
                let who = seat.service.who().unwrap_or_default();
                let (unread, pinned) = (seat.service.unread(), pinned.contains(&seat.slot));
                Listed { slot: seat.slot, name: who.name, email: who.email, open, unread, pinned }
            })
            .collect();
        match order {
            Order::Recent => {}
            Order::Name => listed.sort_by_cached_key(|one| (one.name.to_lowercase(), one.email.to_lowercase())),
            Order::Unread => listed.sort_by_key(|one| Reverse(one.unread.unwrap_or(0))),
        }
        // The sort keeps the order of equals, so the others stay as they were just put.
        listed.sort_by_key(|one| pinned.iter().position(|slot| *slot == one.slot).unwrap_or(pinned.len()));
        listed
    }

    /// Puts an account after the other pinned ones, or takes it from among them.
    pub fn pin(&self, slot: &str, pin: bool) {
        {
            let mut seats = self.seats.lock();
            let known = seats.open.slot == slot || seats.beside.iter().any(|seat| seat.slot == slot);
            seats.pinned.retain(|pinned| pinned != slot);
            if pin && known {
                seats.pinned.push(slot.to_string());
            }
        }
        self.keep();
    }

    /// Past either end nothing moves.
    pub fn move_pinned(&self, slot: &str, step: Move) {
        {
            let mut seats = self.seats.lock();
            let Some(at) = seats.pinned.iter().position(|pinned| pinned == slot) else { return };
            let to = match step {
                Move::Up => at.checked_sub(1),
                Move::Down => Some(at + 1).filter(|to| *to < seats.pinned.len()),
            };
            let Some(to) = to else { return };
            seats.pinned.swap(at, to);
        }
        self.keep();
    }

    /// The resting accounts to ask after in a round: the near ones in each, and of the others a part, so that many
    /// accounts do not mean as many questions at once. The first round, 0, asks after all.
    pub fn to_check(&self, round: u64) -> Vec<(String, Arc<Service>)> {
        let (beside, pinned) = {
            let seats = self.seats.lock();
            (seats.beside.clone(), seats.pinned.clone())
        };
        let mut seats: Vec<Seat> = beside.into_iter().rev().collect();
        // As in `list`: the sort keeps those that are not pinned as they were.
        seats.sort_by_key(|seat| pinned.iter().position(|slot| *slot == seat.slot).unwrap_or(pinned.len()));
        seats
            .into_iter()
            .zip((0..ROUNDS).cycle())
            .enumerate()
            .filter(|(at, (_, turn))| round == 0 || *at < NEAR || *turn == round % ROUNDS)
            .map(|(_, (seat, _))| (seat.slot, seat.service))
            .collect()
    }
}

#[cfg(test)]
mod tests;
