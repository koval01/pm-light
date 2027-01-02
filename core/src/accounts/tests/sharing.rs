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
    let changed = accounts.open();
    let lock = runtime().block_on(changed.set_app_password("1234")).unwrap();
    // As if the password had come after the new account took the one before it, which was none.
    let fresh = accounts.add().unwrap();
    fresh.follow_lock(&LockState::default());
    accounts.share_lock(&changed, &lock);
    sign_in_as(&fresh, "b@proton.me");
    assert!(is_sealed(&computer, &open_slot(&accounts)));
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
