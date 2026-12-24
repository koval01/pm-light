use super::{secrets::Store, *};
use crate::guard::IDENTIFIER;
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};
use zeroize::Zeroizing;

const SLOT: &str = "0123456789abcdef";

/// A secret store in memory, which stops answering after so many calls.
struct Shelf {
    kept: RefCell<BTreeMap<(String, String), Vec<u8>>>,
    calls_left: Cell<usize>,
    spoils: bool,
}

impl Shelf {
    fn holding(service: &str, entries: &[(&str, &str)]) -> Self {
        let kept = entries
            .iter()
            .map(|(name, secret)| ((service.to_string(), (*name).to_string()), secret.as_bytes().to_vec()));
        Self { kept: RefCell::new(kept.collect()), calls_left: Cell::new(usize::MAX), spoils: false }
    }

    fn call(&self) -> Result<(), &'static str> {
        let left = self.calls_left.get().checked_sub(1).ok_or("refused")?;
        self.calls_left.set(left);
        Ok(())
    }

    fn put(&self, service: &str, name: &str, secret: &str) {
        self.kept.borrow_mut().insert((service.to_string(), name.to_string()), secret.as_bytes().to_vec());
    }

    fn under(&self, service: &str) -> Vec<(String, String)> {
        let kept = self.kept.borrow();
        let own = kept.iter().filter(|((of, _), _)| of == service);
        own.map(|((_, name), secret)| (name.clone(), String::from_utf8_lossy(secret).to_string())).collect()
    }
}

/// What is left under the former name, but for the journal's key, which stays on macOS alone.
fn left_of(shelf: &Shelf) -> Vec<String> {
    let mut names: Vec<String> = shelf.under(FORMER).into_iter().map(|(name, _)| name).collect();
    let before = names.len();
    names.retain(|name| name != "journal-key-native");
    assert_eq!(names.len() < before, cfg!(target_os = "macos"), "the journal's key");
    names
}

impl Store for Shelf {
    fn read(&self, service: &str, name: &str) -> Result<Option<Zeroizing<Vec<u8>>>, &'static str> {
        self.call()?;
        Ok(self.kept.borrow().get(&(service.to_string(), name.to_string())).cloned().map(Zeroizing::new))
    }

    fn write(&self, service: &str, name: &str, secret: &[u8]) -> Result<(), &'static str> {
        self.call()?;
        let secret = if self.spoils { b"spoilt" } else { secret };
        self.kept.borrow_mut().insert((service.to_string(), name.to_string()), secret.to_vec());
        Ok(())
    }

    fn delete(&self, service: &str, name: &str) -> Result<(), &'static str> {
        self.call()?;
        self.kept.borrow_mut().remove(&(service.to_string(), name.to_string()));
        Ok(())
    }
}

/// The folders of a made-up person, gone when the test ends.
struct Home(PathBuf);

impl Home {
    fn new() -> Self {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let name = format!("pm-light-moving-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed));
        let home = Self(std::env::temp_dir().join(name));
        home.write("data", FORMER, "mail/letters", "sealed mail");
        home.write("data", FORMER, "tor/guards", "guards");
        home.write("data", FORMER, "native-journal/1.journal", "old records");
        home.write("config", FORMER, "preferences.json", "{\"zoom\":120}");
        home.write("cache", FORMER, "webview/pages/x", "cache");
        // The journal of this start is there before the move.
        home.write("data", IDENTIFIER, "native-journal/2.journal", "new records");
        home
    }

    fn at(&self, place: &str, identifier: &str, file: &str) -> PathBuf {
        self.0.join(place).join(identifier).join(file)
    }

    fn write(&self, place: &str, identifier: &str, file: &str, text: &str) {
        let path = self.at(place, identifier, file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, place: &str, file: &str) -> Option<String> {
        fs::read_to_string(self.at(place, IDENTIFIER, file)).ok()
    }

    fn folders(&self) -> Folders {
        let at = |place: &str| self.0.join(place);
        Folders::within(at("data"), Some(at("config")), Some(at("cache")))
    }

    fn has_moved(&self) {
        assert_eq!(self.read("data", "mail/letters").as_deref(), Some("sealed mail"));
        assert_eq!(self.read("data", "tor/guards").as_deref(), Some("guards"));
        assert_eq!(self.read("config", "preferences.json").as_deref(), Some("{\"zoom\":120}"));
        assert_eq!(self.read("data", "native-journal/2.journal").as_deref(), Some("new records"));
        assert_eq!(self.read("data", "native-journal/1.journal"), None, "the former journal stays behind");
        for place in ["data", "config", "cache"] {
            assert!(!self.0.join(place).join(FORMER).exists(), "{place}");
        }
        assert!(!self.folders().are_left());
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn accounts() -> String {
    format!("{{\"open\":\"first\",\"beside\":[\"{SLOT}\"],\"pinned\":[]}}")
}

/// What an earlier version with two accounts and an app password kept, but for the journal's key.
fn everything() -> Vec<(String, String)> {
    let mut all = vec![
        ("accounts".to_string(), accounts()),
        ("session".to_string(), "first session".to_string()),
        (format!("session-{SLOT}"), "second session".to_string()),
        ("unlock-attempts".to_string(), "3".to_string()),
        ("unlock-key".to_string(), "key".to_string()),
    ];
    all.sort();
    all
}

fn shelf() -> Shelf {
    let shelf = Shelf::holding(FORMER, &[("journal-key-native", "old key")]);
    for (name, secret) in everything() {
        shelf.put(FORMER, &name, &secret);
    }
    shelf
}

#[test]
fn everything_goes_over_and_nothing_stays() {
    let (home, shelf) = (Home::new(), shelf());
    assert!(home.folders().are_left());
    assert_eq!(take_over(&home.folders(), &shelf), Ok(()));
    home.has_moved();
    assert_eq!(shelf.under(IDENTIFIER), everything());
    assert_eq!(left_of(&shelf), Vec::<String>::new());
}

/// The store stops for good after each possible call, as when the program is ended there. What was kept is then always
/// whole under one of the names, and the next start finishes.
#[test]
fn cut_short_anywhere_it_ends_well_at_the_next_start() {
    let mut cut = 0;
    loop {
        let (home, shelf) = (Home::new(), shelf());
        shelf.calls_left.set(cut);
        let first = take_over(&home.folders(), &shelf);
        for (name, secret) in everything() {
            let held = [FORMER, IDENTIFIER].iter().any(|of| shelf.under(of).contains(&(name.clone(), secret.clone())));
            assert!(held, "{name} was lost after {cut} calls");
        }
        let has = |name: &str| shelf.under(IDENTIFIER).iter().any(|(kept, _)| kept == name);
        assert!(has("unlock-attempts") || !has("session"), "a session without its count after {cut} calls");
        let finished = shelf.calls_left.get() > 0;
        shelf.calls_left.set(usize::MAX);
        if home.folders().are_left() {
            assert_eq!(take_over(&home.folders(), &shelf), Ok(()), "{first:?} after {cut} calls");
        }
        home.has_moved();
        assert_eq!(shelf.under(IDENTIFIER), everything(), "after {cut} calls");
        let left = shelf.under(FORMER);
        assert!(left.iter().all(|(name, _)| name == "journal-key-native"), "{left:?} after {cut} calls");
        if finished {
            break;
        }
        cut += 1;
    }
    assert!(cut > 20, "the store was asked only {cut} times");
}

#[test]
fn a_store_that_refuses_to_read_changes_nothing() {
    for calls in 0..6 {
        let (home, shelf) = (Home::new(), shelf());
        let before = shelf.under(FORMER);
        shelf.calls_left.set(calls);
        assert_eq!(take_over(&home.folders(), &shelf), Err(Stopped::Refused), "{calls}");
        assert_eq!(shelf.under(FORMER), before);
        assert_eq!(shelf.under(IDENTIFIER), []);
        assert!(home.at("data", FORMER, "mail/letters").exists());
        assert!(home.at("config", FORMER, "preferences.json").exists());
        assert!(home.at("cache", FORMER, "webview/pages/x").exists());
    }
}

#[test]
fn a_copy_that_differs_is_taken_back_and_the_former_secret_stays() {
    let home = Home::new();
    let shelf = Shelf { spoils: true, ..shelf() };
    let before = shelf.under(FORMER);
    assert_eq!(take_over(&home.folders(), &shelf), Err(Stopped::Refused));
    assert_eq!(shelf.under(FORMER), before);
    assert_eq!(shelf.under(IDENTIFIER), []);
    assert!(home.folders().are_left(), "the next start tries again");
}

/// Someone went back to the earlier version for a while: what this one kept since is newer.
#[test]
fn what_is_under_the_present_name_stays() {
    let (home, shelf) = (Home::new(), shelf());
    home.write("config", IDENTIFIER, "preferences.json", "newer");
    home.write("data", IDENTIFIER, "mail/letters", "newer mail");
    shelf.put(IDENTIFIER, "session", "newer session");
    assert_eq!(take_over(&home.folders(), &shelf), Ok(()));
    assert_eq!(home.read("config", "preferences.json").as_deref(), Some("newer"));
    assert_eq!(home.read("data", "mail/letters").as_deref(), Some("newer mail"));
    assert_eq!(home.read("data", "tor/guards").as_deref(), Some("guards"));
    assert!(shelf.under(IDENTIFIER).contains(&("session".to_string(), "newer session".to_string())));
    assert_eq!(left_of(&shelf), Vec::<String>::new());
    assert!(!home.folders().are_left());
}

/// Between the two folders the program may be ended: what is left is found by the folder of data, so it goes last.
#[test]
fn the_folder_of_data_goes_last() {
    let home = Home::new();
    let settings = home.0.join("config").join(FORMER);
    fs::remove_dir_all(&settings).unwrap();
    // A file where a folder is expected cannot be deleted as one.
    fs::write(&settings, "in the way").unwrap();
    home.folders().delete();
    assert!(home.folders().are_left());
}

/// Signed out, or with a secret store that never kept anything: only the folders go.
#[test]
fn with_no_secrets_the_folders_go_alone() {
    let (home, shelf) = (Home::new(), Shelf::holding(FORMER, &[]));
    assert_eq!(take_over(&home.folders(), &shelf), Ok(()));
    home.has_moved();
    assert_eq!(shelf.under(IDENTIFIER), []);
}

/// macOS and Windows keep settings and data in one folder.
#[test]
fn one_folder_for_all_goes_over_too() {
    let (home, shelf) = (Home::new(), shelf());
    home.write("data", FORMER, "preferences.json", "beside the mail");
    let data = home.0.join("data");
    let folders = Folders::within(data.clone(), Some(data), None);
    assert_eq!(take_over(&folders, &shelf), Ok(()));
    assert_eq!(home.read("data", "preferences.json").as_deref(), Some("beside the mail"));
    assert!(!folders.are_left());
}

#[test]
fn a_list_of_accounts_that_does_not_read_still_leaves_the_first() {
    let (home, shelf) = (Home::new(), shelf());
    shelf.put(FORMER, "accounts", "no list");
    assert_eq!(take_over(&home.folders(), &shelf), Ok(()));
    assert!(shelf.under(IDENTIFIER).contains(&("session".to_string(), "first session".to_string())));
}

#[test]
fn starting_anew_deletes_the_sign_in_and_keeps_the_settings() {
    let (home, shelf) = (Home::new(), shelf());
    start_anew(&home.folders(), &shelf);
    home.has_moved();
    assert_eq!(shelf.under(IDENTIFIER), []);
    assert_eq!(
        left_of(&shelf),
        [format!("session-{SLOT}")],
        "without the list, which it does not read, it knows the first alone"
    );
}

#[test]
fn even_a_store_that_never_answers_can_be_left() {
    let (home, shelf) = (Home::new(), shelf());
    shelf.calls_left.set(0);
    start_anew(&home.folders(), &shelf);
    home.has_moved();
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_moved_stops_it_before_any_secret() {
    use std::{os::unix::fs::PermissionsExt as _, path::Path};
    let rights = |path: &Path, mode| fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    let (home, shelf) = (Home::new(), shelf());
    let former = home.0.join("config").join(FORMER);
    rights(&former, 0o500);
    let answer = take_over(&home.folders(), &shelf);
    rights(&former, 0o700);
    assert_eq!(answer, Err(Stopped::Refused));
    assert_eq!(shelf.under(IDENTIFIER), []);
    assert_eq!(take_over(&home.folders(), &shelf), Ok(()));
    home.has_moved();
}
