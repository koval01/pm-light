use super::{slots::is_slot, *};
use crate::{
    error::{Error, Result},
    service::{
        SessionStore,
        tests::{Memory, sign_in_as},
    },
    vault::{self, Envelope, VaultKey},
};
use std::collections::HashMap;

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap()
}

#[derive(Default)]
struct Kept(Mutex<Option<Known>>);

impl Keeper for Kept {
    fn load(&self) -> Result<Option<Known>> {
        Ok(self.0.lock().clone())
    }
    fn save(&self, known: &Known) {
        *self.0.lock() = Some(known.clone());
    }
}

/// A secret store that refuses to answer.
struct Refusing;

impl Keeper for Refusing {
    fn load(&self) -> Result<Option<Known>> {
        Err(Error::other("refused"))
    }
    fn save(&self, _: &Known) {
        panic!("a list that could not be read was written over");
    }
}

/// As the settings do it.
fn set_password(accounts: &Accounts) {
    let open = accounts.open();
    let lock = runtime().block_on(open.set_app_password("1234")).unwrap();
    accounts.share_lock(&open, &lock);
}

type Stores = Arc<Mutex<HashMap<String, Arc<Memory>>>>;

/// The computer: what outlives a start of the app.
#[derive(Default)]
struct Computer {
    list: Arc<Kept>,
    stores: Stores,
}

impl Computer {
    fn start(&self) -> Accounts {
        Accounts::new(self.list.clone(), maker(&self.stores))
    }

    fn known(&self) -> Option<Known> {
        self.list.0.lock().clone()
    }

    fn stored(&self, slot: &str) -> Option<String> {
        self.stores.lock().get(slot).and_then(|store| store.load())
    }
}

fn maker(stores: &Stores) -> Maker {
    let stores = stores.clone();
    Box::new(move |slot| {
        let store = stores.lock().entry(slot.to_string()).or_default().clone();
        Service::new("http://127.0.0.1:9", store, Box::new(|_| {})).unwrap()
    })
}

fn open_slot(accounts: &Accounts) -> String {
    accounts.list(Order::Name).into_iter().find(|one| one.open).unwrap().slot
}

fn slot_of(accounts: &Accounts, email: &str) -> String {
    accounts.list(Order::Name).into_iter().find(|one| one.email == email).unwrap().slot
}

/// `a@` signed in first and `b@` added to it, so `b@` is on screen.
fn two(computer: &Computer) -> Accounts {
    let accounts = computer.start();
    sign_in_as(&accounts.open(), "a@proton.me");
    let added = accounts.add().unwrap();
    sign_in_as(&added, "b@proton.me");
    runtime().block_on(accounts.signed_in());
    accounts
}

#[test]
fn a_computer_with_one_account_finds_it_where_it_was() {
    let computer = Computer::default();
    let accounts = computer.start();
    assert_eq!(open_slot(&accounts), FIRST);
    assert!(accounts.resting().is_empty() && !accounts.is_adding());
}

#[test]
fn an_added_account_takes_the_screen_and_the_other_rests() {
    let computer = Computer::default();
    let accounts = two(&computer);
    let listed = accounts.list(Order::Name);
    let shown: Vec<_> = listed.iter().map(|one| (one.email.as_str(), one.open)).collect();
    assert_eq!(shown, [("a@proton.me", false), ("b@proton.me", true)]);
    assert!(accounts.resting()[0].1.is_resting());
    let known = computer.known().unwrap();
    assert_eq!(known.beside, [FIRST]);
    assert!(is_slot(&known.open) && known.open != FIRST);
}

#[test]
fn switching_is_remembered_by_the_next_start() {
    let computer = Computer::default();
    let accounts = two(&computer);
    let left = accounts.open();
    let now = accounts.switch_to(FIRST).unwrap();
    assert!(Arc::ptr_eq(&now, &accounts.open()) && left.is_resting());
    let again = computer.start();
    assert_eq!(open_slot(&again), FIRST);
    assert_eq!(again.resting().len(), 1);
}

#[test]
fn a_slot_that_is_not_there_changes_nothing() {
    let computer = Computer::default();
    let accounts = two(&computer);
    let (slot, known) = (open_slot(&accounts), computer.known());
    for wrong in ["", "0123456789abcdef", slot.as_str()] {
        assert!(accounts.switch_to(wrong).is_none());
    }
    assert_eq!((open_slot(&accounts), computer.known()), (slot, known));
    assert!(!accounts.open().is_resting());
}

#[test]
fn an_account_being_added_is_not_kept_until_it_is_signed_in() {
    let computer = Computer::default();
    let accounts = computer.start();
    sign_in_as(&accounts.open(), "a@proton.me");
    let added = accounts.add().unwrap();
    assert!(accounts.is_adding() && accounts.add().is_none());
    assert_eq!(open_slot(&computer.start()), FIRST);
    let back = accounts.stop_adding().unwrap();
    assert!(Arc::ptr_eq(&back, &accounts.open()) && !accounts.is_adding());
    assert_eq!(accounts.list(Order::Name).len(), 1);
    // The answer to the sign-in comes only now.
    sign_in_as(&added, "b@proton.me");
    assert!(computer.stores.lock().iter().all(|(slot, store)| slot == FIRST || store.load().is_none()));
    assert!(accounts.stop_adding().is_none());
}

#[test]
fn no_more_accounts_are_added_than_there_may_be() {
    let computer = Computer::default();
    let accounts = two(&computer);
    for at in 3..=MOST {
        assert!(!accounts.is_full());
        sign_in_as(&accounts.add().unwrap(), &format!("{at}@proton.me"));
        runtime().block_on(accounts.signed_in());
    }
    let open = open_slot(&accounts);
    assert!(accounts.is_full() && accounts.add().is_none() && !accounts.is_adding());
    assert_eq!((accounts.list(Order::Name).len(), open_slot(&accounts)), (MOST, open));
    // One goes, and there is room again.
    accounts.ended(FIRST);
    assert!(!accounts.is_full() && accounts.add().is_some());
}

#[test]
fn signed_in_twice_an_account_is_listed_once() {
    let computer = Computer::default();
    let accounts = two(&computer);
    let older = slot_of(&accounts, "a@proton.me");
    let again = accounts.add().unwrap();
    sign_in_as(&again, "a@proton.me");
    runtime().block_on(accounts.signed_in());
    let listed: Vec<_> = accounts.list(Order::Name).into_iter().map(|one| one.email).collect();
    assert_eq!(listed, ["a@proton.me", "b@proton.me"]);
    assert_ne!(open_slot(&accounts), older);
    assert!(computer.stored(&older).is_none());
    assert!(!computer.known().unwrap().beside.contains(&older));
}

#[test]
fn every_account_is_given_with_its_slot_the_open_one_first() {
    let computer = Computer::default();
    let accounts = two(&computer);
    let slots: Vec<_> = accounts.all().into_iter().map(|(slot, _)| slot).collect();
    assert_eq!(slots, [open_slot(&accounts), FIRST.to_string()]);
    assert!(Arc::ptr_eq(&accounts.all()[0].1, &accounts.open()));
    assert_eq!(slots.iter().map(|slot| accounts.is_open(slot)).collect::<Vec<_>>(), [true, false]);
}

#[test]
fn the_account_to_go_back_to_may_end_while_another_is_added() {
    let computer = Computer::default();
    let accounts = two(&computer);
    let before = open_slot(&accounts);
    accounts.add().unwrap();
    assert!(accounts.ended(&before).is_none());
    assert_eq!(computer.known().unwrap(), Known::default(), "the one left is kept, and the one being added is not");
    let back = accounts.stop_adding().unwrap();
    assert_eq!(back.who().unwrap().email, "a@proton.me");
    assert_eq!(accounts.list(Order::Name).len(), 1);
}

#[test]
fn with_no_account_left_the_one_being_added_is_the_only_one() {
    let computer = Computer::default();
    let accounts = computer.start();
    sign_in_as(&accounts.open(), "a@proton.me");
    accounts.add().unwrap();
    accounts.ended(FIRST);
    assert!(!accounts.is_adding() && accounts.stop_adding().is_none());
    assert_eq!(accounts.list(Order::Name).len(), 1);
}

#[test]
fn when_the_open_account_ends_the_next_one_takes_the_screen() {
    let computer = Computer::default();
    let accounts = two(&computer);
    let ended = open_slot(&accounts);
    let next = accounts.ended(&ended).unwrap();
    assert_eq!(next.who().unwrap().email, "a@proton.me");
    assert_eq!(computer.known().unwrap(), Known::default());
    assert!(accounts.ended(FIRST).is_none());
    assert_eq!(open_slot(&accounts), FIRST);
}

#[test]
fn a_resting_account_that_ends_leaves_the_screen_alone() {
    let computer = Computer::default();
    let accounts = two(&computer);
    let open = open_slot(&accounts);
    assert!(accounts.ended(FIRST).is_none());
    assert_eq!(open_slot(&accounts), open);
    assert_eq!(accounts.list(Order::Name).len(), 1);
}

#[test]
fn one_password_seals_and_locks_every_account() {
    let computer = Computer::default();
    let accounts = two(&computer);
    let slot = open_slot(&accounts);
    assert!(!accounts.lock(), "locked with no password to open it again");
    set_password(&accounts);
    for slot in [FIRST, slot.as_str()] {
        assert!(!computer.stored(slot).unwrap().contains("refresh of"), "{slot} is not sealed");
    }
    assert!(accounts.lock());
    assert!(accounts.resting().iter().all(|(_, service)| !service.is_resting() && service.who().is_none()));
    assert!(!accounts.open().is_signed_in());
}

/// After a version that kept the session's key in the clear: that key opens nothing any more, and the password all.
#[test]
fn renewed_keys_leave_nothing_the_former_one_opens() {
    let computer = Computer::default();
    let accounts = two(&computer);
    let slots = [FIRST.to_string(), open_slot(&accounts)];
    set_password(&accounts);
    let former = accounts.open().lock_key().unwrap();
    let opens = |key: &VaultKey, slot: &str| {
        let kept: Envelope = serde_json::from_str(&computer.stored(slot).unwrap()).unwrap();
        vault::open(key, &kept).is_ok()
    };
    assert!(slots.iter().all(|slot| opens(&former, slot)));
    runtime().block_on(accounts.renew_keys("1234")).unwrap();
    let present = accounts.open().lock_key().unwrap();
    for slot in &slots {
        assert!(!opens(&former, slot), "{slot} still opens with the former key");
        assert!(opens(&present, slot), "{slot} does not open with the new one");
    }
    assert!(accounts.lock());
    assert!(matches!(runtime().block_on(accounts.open().unlock_app("1234")), Err(Error::Network(_))));
}

#[test]
fn an_account_added_under_a_password_is_sealed_from_the_start() {
    let computer = Computer::default();
    let accounts = computer.start();
    sign_in_as(&accounts.open(), "a@proton.me");
    runtime().block_on(accounts.open().set_app_password("1234")).unwrap();
    sign_in_as(&accounts.add().unwrap(), "b@proton.me");
    let slot = open_slot(&accounts);
    assert!(!computer.stored(&slot).unwrap().contains("refresh of"));
}

#[test]
fn locking_while_an_account_is_added_asks_for_the_password_of_the_one_before() {
    let computer = Computer::default();
    let accounts = computer.start();
    sign_in_as(&accounts.open(), "a@proton.me");
    runtime().block_on(accounts.open().set_app_password("1234")).unwrap();
    accounts.add().unwrap();
    assert!(accounts.lock());
    assert!(!accounts.is_adding());
    assert_eq!(open_slot(&accounts), FIRST);
    assert!(accounts.open().app_lock_enabled());
}

#[test]
fn the_others_take_up_what_is_kept_once_one_is_open() {
    let computer = Computer::default();
    drop(two(&computer));
    let accounts = computer.start();
    sign_in_as(&accounts.open(), "b@proton.me");
    assert_eq!(accounts.list(Order::Name).iter().filter(|one| one.email.is_empty()).count(), 1);
    accounts.take_up_others();
    assert_eq!(slot_of(&accounts, "a@proton.me"), FIRST);
    assert!(accounts.resting()[0].1.is_resting());
}

#[test]
fn a_forgotten_password_gives_up_every_account() {
    let computer = Computer::default();
    let accounts = two(&computer);
    let slot = open_slot(&accounts);
    set_password(&accounts);
    accounts.lock();
    accounts.forget_all();
    assert!(computer.stored(FIRST).is_none() && computer.stored(&slot).is_none());
}

#[test]
fn a_list_that_cannot_be_read_is_never_written_over() {
    let stores = Stores::default();
    let accounts = Accounts::new(Arc::new(Refusing), maker(&stores));
    sign_in_as(&accounts.open(), "a@proton.me");
    runtime().block_on(accounts.signed_in());
    assert!(accounts.add().is_none());
    assert_eq!(open_slot(&accounts), FIRST);
}

#[test]
fn only_slots_made_here_are_taken_from_the_list() {
    let made = "0123456789abcdef".to_string();
    let read = |open: &str, beside: &[&str]| {
        Known { open: open.into(), beside: beside.iter().map(ToString::to_string).collect(), pinned: vec![] }.checked()
    };
    let hostile = ["../../etc", "", "0123456789ABCDEF", "0123456789abcde", "0123456789abcdefa", "0123456789abcde/"];
    assert_eq!(read(FIRST, &hostile), Known::default());
    assert_eq!(read("../x", &[]), Known::default());
    assert_eq!(read("../x", &[&made]), Known { open: made.clone(), beside: vec![], pinned: vec![] });
    assert_eq!(read(&made, &[&made, FIRST, FIRST]), Known { open: made, beside: vec![FIRST.into()], pinned: vec![] });
}

#[test]
fn the_first_account_keeps_its_names_and_the_others_get_their_own() {
    assert_eq!(name_for(FIRST, "session"), "session");
    assert_eq!(name_for("0123456789abcdef", "session"), "session-0123456789abcdef");
}

/// A pin is a slot read from the same place, so it is looked at as closely.
#[test]
fn a_pin_of_no_account_or_a_second_one_is_passed_over() {
    let made = "0123456789abcdef".to_string();
    let pinned = [FIRST, "../x", &made, FIRST, "fedcba9876543210"].map(String::from).to_vec();
    let known = Known { open: made.clone(), beside: vec![FIRST.into()], pinned }.checked();
    assert_eq!(known.pinned, [FIRST.to_string(), made]);
    let older: Known = serde_json::from_str(r#"{"open": "first", "beside": []}"#).unwrap();
    assert!(older.pinned.is_empty());
}

/// The accounts share one password: with a count of its own, each gave a guesser its free tries again.
#[test]
fn wrong_passwords_are_counted_for_all_accounts_together() {
    let shared = Arc::new(Memory::default());
    let account = |email: &str| {
        let store = Arc::new(OneCount { own: Memory::default(), count: shared.clone() });
        let service = Service::new("http://127.0.0.1:9", store, Box::new(|_| {})).unwrap();
        sign_in_as(&service, email);
        service
    };
    let (one, other) = (account("a@proton.me"), account("b@proton.me"));
    let runtime = runtime();
    let lock = runtime.block_on(one.set_app_password("1234")).unwrap();
    assert!(other.follow_lock(&lock));
    assert_eq!(other.unlock_wait(), 0);
    assert!(one.lock_now() && other.lock_now());
    for _ in 0..5 {
        assert!(matches!(runtime.block_on(one.unlock_app("0000")), Err(Error::WrongPassword)));
    }
    assert!(matches!(runtime.block_on(other.unlock_app("1234")), Err(Error::TooManyAttempts { .. })));
    // Opened by the person, neither remembers.
    one.forget_locked_session();
    other.rest_beside(&one);
    assert_eq!((one.unlock_wait(), other.unlock_wait()), (0, 0));
}

struct OneCount {
    own: Memory,
    count: Arc<Memory>,
}

impl SessionStore for OneCount {
    fn load(&self) -> Option<String> {
        self.own.load()
    }
    fn save(&self, value: &str) {
        self.own.save(value);
    }
    fn clear(&self) {
        self.own.clear();
    }
    fn load_attempts(&self) -> Option<String> {
        self.count.load_attempts()
    }
    fn save_attempts(&self, value: &str) {
        self.count.save_attempts(value);
    }
    fn clear_attempts(&self) {
        self.count.clear_attempts();
    }
}

mod sharing;
