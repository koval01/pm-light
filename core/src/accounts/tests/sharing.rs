//! The app password given to every account while the person goes on: switches, adds an account, or locks the app.

use super::*;

fn is_sealed(computer: &Computer, slot: &str) -> bool {
    !computer.stored(slot).unwrap().contains("refresh of")
}

/// The password is set on one account, and another takes the screen before the rest hear of it. That one has no
/// password yet, and once took it from all of them: their sessions went down in the clear.
#[test]
fn a_switch_as_the_password_is_set_takes_it_from_no_account() {
    let computer = Computer::default();
    let accounts = two(&computer);
    let second = open_slot(&accounts);
    let changed = accounts.open();
    let lock = runtime().block_on(changed.set_app_password("1234")).unwrap();
    accounts.switch_to(FIRST).unwrap();
    accounts.share_lock(&changed, &lock);
    assert!(is_sealed(&computer, &second), "the account the password was set on lost it");
    assert!(is_sealed(&computer, FIRST), "the account on screen was left open");
    assert!(accounts.lock());
}

#[test]
fn a_switch_as_the_password_is_taken_away_leaves_it_on_no_account() {
    let computer = Computer::default();
    let accounts = two(&computer);
    let second = open_slot(&accounts);
    set_password(&accounts);
    let changed = accounts.open();
    let none = runtime().block_on(changed.remove_app_password("1234")).unwrap();
    accounts.switch_to(FIRST).unwrap();
    accounts.share_lock(&changed, &none);
    assert!(!is_sealed(&computer, &second) && !is_sealed(&computer, FIRST));
}

/// The app locks between the two: the others are sealed all the same, and none of them keeps the key.
#[test]
fn a_lock_as_the_password_is_set_locks_every_account() {
    let computer = Computer::default();
    let accounts = two(&computer);
    let second = open_slot(&accounts);
    let changed = accounts.open();
    let lock = runtime().block_on(changed.set_app_password("1234")).unwrap();
    assert!(accounts.lock());
    accounts.share_lock(&changed, &lock);
    assert!(is_sealed(&computer, &second) && is_sealed(&computer, FIRST));
    for (slot, service) in accounts.all() {
        assert!(service.lock_key().is_none() && !service.is_signed_in(), "{slot} is open in a locked app");
    }
}

/// An account being added has nothing kept yet, and is sealed from its first moment.
#[test]
fn an_account_being_added_takes_the_password_set_meanwhile() {
    let computer = Computer::default();
    let accounts = computer.start();
    sign_in_as(&accounts.open(), "a@proton.me");
    let before = accounts.open();
    let fresh = accounts.add().unwrap();
    assert!(fresh.lock_key().is_none());
    // Set elsewhere, so that the new account hears of it by what is handed on alone.
    let elsewhere = Computer::default().start();
    sign_in_as(&elsewhere.open(), "c@proton.me");
    let lock = runtime().block_on(elsewhere.open().set_app_password("1234")).unwrap();
    accounts.share_lock(&before, &lock);
    sign_in_as(&fresh, "b@proton.me");
    assert!(is_sealed(&computer, &open_slot(&accounts)));
}

/// The password is taken away and a new one set, and the first of the two is handed on only once an account was added.
/// Opening the app again in between forgets which change brought the lock.
#[test]
fn an_account_added_since_takes_no_former_change() {
    for opened_again in [false, true] {
        let accounts = Computer::default().start();
        sign_in_as(&accounts.open(), "a@proton.me");
        set_password(&accounts);
        let open = accounts.open();
        let none = runtime().block_on(open.remove_app_password("1234")).unwrap();
        runtime().block_on(open.set_app_password("5678")).unwrap();
        assert!(!opened_again || all_open_with(&accounts, "5678"));
        let fresh = accounts.add().unwrap();
        accounts.share_lock(&open, &none);
        assert!(fresh.lock_key().is_some(), "opened again: {opened_again}");
        assert_eq!(fresh.lock_key(), open.lock_key());
    }
}

/// An account that heard of the new password first does not take the former one back from another.
#[test]
fn a_newer_password_is_kept_beside_an_account_with_the_former() {
    let computer = Computer::default();
    let accounts = two(&computer);
    let former = accounts.open();
    runtime().block_on(former.set_app_password("1234")).unwrap();
    accounts.switch_to(FIRST).unwrap();
    let newer = accounts.open();
    runtime().block_on(newer.set_app_password("5678")).unwrap();
    let key = newer.lock_key();
    assert!(newer.rest_beside(&former), "what is kept of it no longer opens");
    assert_eq!(newer.lock_key(), key);
}

/// What is taken up for the others comes late, after the app locked: no tokens and no key may stay with it.
#[test]
fn accounts_taken_up_as_the_app_locks_are_locked_too() {
    let computer = Computer::default();
    let accounts = two(&computer);
    set_password(&accounts);
    let (open, beside) = (accounts.open(), accounts.resting().remove(0).1);
    assert!(beside.lock_now());
    assert!(beside.rest_beside(&open) && beside.is_resting());
    // The lock went over `beside` before it was taken up, and had nothing to take from it.
    assert!(open.lock_now());
    accounts.lock_as(&open);
    assert!(beside.lock_key().is_none() && !beside.is_signed_in(), "an account is open in a locked app");
}

/// Whether every account opens with this password after the app was locked.
fn all_open_with(accounts: &Accounts, password: &str) -> bool {
    accounts.lock();
    // Proton cannot be reached here, so the right password leads to another error than a wrong one.
    let opens = |service: &Service| {
        !matches!(runtime().block_on(service.unlock_app(password)), Err(crate::error::Error::WrongPassword))
    };
    accounts.all().iter().all(|(_, service)| opens(service))
}

/// Two changes one right after the other are handed on by two tasks, and the former may come last.
#[test]
fn the_password_set_last_stays_whichever_is_handed_on_first() {
    for former_first in [true, false] {
        let computer = Computer::default();
        let accounts = two(&computer);
        let changed = accounts.open();
        let former = runtime().block_on(changed.set_app_password("1234")).unwrap();
        let newer = runtime().block_on(changed.set_app_password("5678")).unwrap();
        for lock in if former_first { [&former, &newer] } else { [&newer, &former] } {
            accounts.share_lock(&changed, lock);
        }
        assert!(all_open_with(&accounts, "5678"), "the former one first: {former_first}");
    }
}

#[test]
fn a_password_set_on_the_next_account_is_not_written_over_by_the_one_before() {
    let computer = Computer::default();
    let accounts = two(&computer);
    let before = accounts.open();
    let former = runtime().block_on(before.set_app_password("1234")).unwrap();
    accounts.switch_to(FIRST).unwrap();
    let next = accounts.open();
    let newer = runtime().block_on(next.set_app_password("5678")).unwrap();
    accounts.share_lock(&before, &former);
    accounts.share_lock(&next, &newer);
    assert!(all_open_with(&accounts, "5678"));
}
