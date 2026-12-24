use super::*;
use crate::{
    accounts::{Keeper, Known},
    error::Result,
    service::tests::{Memory, sign_in_as},
};
use parking_lot::Mutex;
use std::collections::BTreeSet;

struct Kept(Mutex<Known>);

impl Keeper for Kept {
    fn load(&self) -> Result<Option<Known>> {
        Ok(Some(self.0.lock().clone()))
    }
    fn save(&self, known: &Known) {
        *self.0.lock() = known.clone();
    }
}

fn slot(number: usize) -> String {
    format!("{number:016x}")
}

fn slots(numbers: &[usize]) -> Vec<String> {
    numbers.iter().map(|number| slot(*number)).collect()
}

fn start(kept: &Arc<Kept>) -> Accounts {
    let make = |_: &str| Service::new("http://127.0.0.1:9", Arc::new(Memory::default()), Box::new(|_| {})).unwrap();
    Accounts::new(kept.clone(), Box::new(make))
}

/// Account 0 on screen, and the others after it as if each had been on screen, the last number latest.
fn several(count: usize) -> (Arc<Kept>, Accounts) {
    let known = Known { open: slot(0), beside: (1..count).map(slot).collect(), pinned: Vec::new() };
    let kept = Arc::new(Kept(Mutex::new(known)));
    let accounts = start(&kept);
    (kept, accounts)
}

fn listed(accounts: &Accounts, order: Order) -> Vec<String> {
    accounts.list(order).into_iter().map(|one| one.slot).collect()
}

fn checked(accounts: &Accounts, round: u64) -> BTreeSet<String> {
    accounts.to_check(round).into_iter().map(|(slot, _)| slot).collect()
}

#[test]
fn the_account_on_screen_comes_first_and_then_the_latest() {
    let (kept, accounts) = several(4);
    assert_eq!(listed(&accounts, Order::Recent), slots(&[0, 3, 2, 1]));
    accounts.switch_to(&slot(1)).unwrap();
    assert_eq!(listed(&accounts, Order::Recent), slots(&[1, 0, 3, 2]));
    accounts.switch_to(&slot(3)).unwrap();
    assert_eq!(listed(&accounts, Order::Recent), slots(&[3, 1, 0, 2]));
    assert_eq!(listed(&start(&kept), Order::Recent), slots(&[3, 1, 0, 2]));
}

#[test]
fn by_name_the_list_reads_as_a_register() {
    let (_, accounts) = several(3);
    for ((_, service), email) in accounts.all().iter().zip(["m@proton.me", "Z@proton.me", "a@proton.me"]) {
        sign_in_as(service, email);
    }
    let emails: Vec<_> = accounts.list(Order::Name).into_iter().map(|one| one.email).collect();
    assert_eq!(emails, ["a@proton.me", "m@proton.me", "Z@proton.me"]);
}

#[test]
fn pinned_accounts_stand_first_in_their_own_order_and_stay_after_a_start() {
    let (kept, accounts) = several(5);
    accounts.pin(&slot(1), true);
    accounts.pin(&slot(3), true);
    for order in [Order::Recent, Order::Name, Order::Unread] {
        assert_eq!(listed(&accounts, order)[..2], slots(&[1, 3]));
    }
    let again = start(&kept);
    assert_eq!(listed(&again, Order::Recent), slots(&[1, 3, 0, 4, 2]));
    let pinned: Vec<bool> = again.list(Order::Recent).into_iter().map(|one| one.pinned).collect();
    assert_eq!(pinned, [true, true, false, false, false]);
    again.pin(&slot(1), false);
    assert_eq!(kept.0.lock().pinned, slots(&[3]));
}

#[test]
fn a_pinned_account_moves_among_the_pinned_and_stops_at_the_ends() {
    let (kept, accounts) = several(4);
    for number in [1, 2, 3] {
        accounts.pin(&slot(number), true);
    }
    accounts.move_pinned(&slot(3), Move::Up);
    assert_eq!(kept.0.lock().pinned, slots(&[1, 3, 2]));
    accounts.move_pinned(&slot(1), Move::Down);
    assert_eq!(kept.0.lock().pinned, slots(&[3, 1, 2]));
    accounts.move_pinned(&slot(3), Move::Up);
    accounts.move_pinned(&slot(2), Move::Down);
    accounts.move_pinned(&slot(0), Move::Up);
    assert_eq!(kept.0.lock().pinned, slots(&[3, 1, 2]));
}

#[test]
fn only_an_account_that_is_here_is_pinned_and_only_once() {
    let (kept, accounts) = several(2);
    accounts.pin(&slot(9), true);
    accounts.pin(&slot(1), true);
    accounts.pin(&slot(1), true);
    accounts.pin(&slot(0), true);
    assert_eq!(kept.0.lock().pinned, slots(&[1, 0]));
}

#[test]
fn an_account_that_ended_is_pinned_no_more() {
    let (kept, accounts) = several(3);
    accounts.pin(&slot(1), true);
    accounts.pin(&slot(2), true);
    accounts.ended(&slot(1));
    assert_eq!(kept.0.lock().pinned, slots(&[2]));
}

#[test]
fn after_the_account_on_screen_ended_the_one_before_it_opens() {
    let (_, accounts) = several(4);
    accounts.ended(&slot(0));
    assert_eq!(listed(&accounts, Order::Recent), slots(&[3, 2, 1]));
}

#[test]
fn a_few_accounts_are_all_asked_after_in_every_round() {
    let (_, accounts) = several(6);
    for round in 0..7 {
        assert_eq!(checked(&accounts, round), slots(&[1, 2, 3, 4, 5]).into_iter().collect());
    }
}

#[test]
fn of_many_accounts_the_near_ones_are_asked_after_always_and_each_other_in_one_round_of_ten() {
    let (_, accounts) = several(31);
    accounts.pin(&slot(1), true);
    accounts.pin(&slot(2), true);
    assert_eq!(checked(&accounts, 0).len(), 30);
    let near: BTreeSet<String> = slots(&[1, 2, 30, 29, 28]).into_iter().collect();
    let mut others: Vec<String> = Vec::new();
    for round in 1..=10 {
        let asked = checked(&accounts, round);
        assert!(near.is_subset(&asked));
        assert!(asked.len() <= near.len() + 3, "{}", asked.len());
        others.extend(asked.difference(&near).cloned());
    }
    others.sort();
    assert_eq!(others, (3..28).map(slot).collect::<Vec<_>>());
}

#[test]
fn of_many_pinned_accounts_the_first_five_are_asked_after_in_every_round() {
    let (_, accounts) = several(12);
    for number in 1..=7 {
        accounts.pin(&slot(number), true);
    }
    let near: BTreeSet<String> = slots(&[1, 2, 3, 4, 5]).into_iter().collect();
    for round in 1..=10 {
        let asked = checked(&accounts, round);
        assert!(near.is_subset(&asked));
        assert_eq!(asked.contains(&slot(6)), round == 5, "the sixth has a round of its own");
    }
}
