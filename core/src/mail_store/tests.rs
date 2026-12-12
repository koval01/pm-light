use super::*;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("proton-store-{name}-{}", std::process::id()));
    erase(&dir);
    dir
}

#[test]
fn what_goes_in_comes_out_and_is_not_readable_on_disk() {
    let dir = folder("round");
    let store = MailStore::open(&dir, &new_key()).unwrap();
    store.put("mail", "id-1", &"a secret subject");
    assert_eq!(store.get::<String>("mail", "id-1").unwrap(), "a secret subject");
    let file = fs::read_dir(&dir).unwrap().next().unwrap().unwrap();
    let name = file.file_name().into_string().unwrap();
    assert!(!name.contains("id-1"));
    let bytes = fs::read(file.path()).unwrap();
    assert!(!bytes.windows(6).any(|part| part == b"secret"));
    erase(&dir);
}

#[test]
fn another_key_opens_nothing_and_a_damaged_file_goes() {
    let dir = folder("keys");
    let key = new_key();
    let store = MailStore::open(&dir, &key).unwrap();
    store.put("mail", "a", &1);
    let path = fs::read_dir(&dir).unwrap().next().unwrap().unwrap().path();
    let mut bytes = fs::read(&path).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    fs::write(&path, bytes).unwrap();
    assert!(store.get::<u32>("mail", "a").is_none());
    assert!(!path.exists());
    store.put("mail", "a", &1);
    let stranger = MailStore::open(&dir, &new_key()).unwrap();
    assert!(stranger.get::<u32>("mail", "a").is_none());
    erase(&dir);
}

#[test]
fn a_file_cannot_pose_as_another() {
    let dir = folder("swap");
    let store = MailStore::open(&dir, &new_key()).unwrap();
    store.put("mail", "a", &1);
    store.put("mail", "b", &2);
    fs::copy(store.path(&store.name("mail", "a")), store.path(&store.name("mail", "b"))).unwrap();
    assert!(store.get::<u32>("mail", "b").is_none());
    erase(&dir);
}

#[test]
fn the_same_mail_never_lies_on_disk_the_same_way() {
    let dir = folder("nonce");
    let store = MailStore::open(&dir, &new_key()).unwrap();
    let read = || {
        let file = fs::read_dir(&dir).unwrap().next().unwrap().unwrap();
        fs::read(file.path()).unwrap()
    };
    store.put("mail", "id-1", &"the same");
    let first = read();
    store.put("mail", "id-1", &"the same");
    assert_ne!(first, read(), "each write has a nonce of its own");
    erase(&dir);
}

/// A store key as the Keychain keeps it, and a mail the store wrote with it before an update of what makes keys and
/// nonces (rand 0.8): the file's name, then its bytes, the nonce and the sealed text. The name is HMAC-SHA-256 of the
/// kind, a zero and the id; it and the seal over it were made by Python's `hmac` and by libsodium, not by this code.
const KEPT_KEY: &str = "5b0e3c9a71d24f86e1a03b57c9d82e146fa0b3c58d71e29f04a6b8c3d5e7f912";
const KEPT_NAME: &str = "d13c2c96c93860ddf86ccf78a5c70a61b915c871ec646f17256cd2636d9be816";
const KEPT_MAIL: &str = "c8a7c21663a16bd39015697611ef7bbd986cf16fcb1eb2fe27819f083cf279c983d1d10fe9807fd19cd20988149d2beaf52a5f777393bec3867056a495afd7623c";

fn bytes_of(hex: &str) -> Vec<u8> {
    hex.as_bytes().chunks(2).map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()).collect()
}

#[test]
fn a_mail_kept_before_an_update_still_opens() {
    let dir = folder("kept");
    let mut key = Zeroizing::new([0; KEY_BYTES]);
    key.copy_from_slice(&bytes_of(KEPT_KEY));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(format!("{KEPT_NAME}.{EXTENSION}")), bytes_of(KEPT_MAIL)).unwrap();
    let store = MailStore::open(&dir, &key).unwrap();
    assert_eq!(store.get::<String>("mail", "id-1").as_deref(), Some("a mail kept from before"));
    erase(&dir);
}

/// Before names came from HMAC they were a plain hash of the key and the id, and such files can be found no more.
#[test]
fn files_under_the_old_names_go() {
    let dir = folder("old-names");
    let store = MailStore::open(&dir, &new_key()).unwrap();
    store.put("mail", "id-1", &1);
    let old = dir.join("8813093a74933bb60cc41e0e163aebd740e6f9d88b02261e4cb51fdea572779a.sealed");
    fs::write(&old, b"x").unwrap();
    store.prune();
    assert!(!old.exists());
    assert_eq!(store.get::<u32>("mail", "id-1"), Some(1));
    erase(&dir);
}

/// "ab" with "c" must not be found as "a" with "bc", nor with another key.
#[test]
fn no_two_mails_share_a_name() {
    let dir = folder("names");
    let (one, other) = (MailStore::open(&dir, &new_key()).unwrap(), MailStore::open(&dir, &new_key()).unwrap());
    assert_eq!(one.name("ab", "c"), one.name("ab", "c"));
    assert_ne!(one.name("ab", "c"), one.name("a", "bc"));
    assert_ne!(one.name("ab", "c"), other.name("ab", "c"));
    erase(&dir);
}

#[test]
fn every_store_key_is_new_and_none_is_zero() {
    let keys: std::collections::BTreeSet<[u8; KEY_BYTES]> = (0..100).map(|_| *new_key()).collect();
    assert_eq!(keys.len(), 100);
    assert!(!keys.contains(&[0; KEY_BYTES]));
}

fn aged(store: &MailStore, id: &str, age: Duration) -> PathBuf {
    store.put("mail", id, &"x".repeat(100));
    let path = store.path(&store.name("mail", id));
    let file = fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(SystemTime::now().checked_sub(age).unwrap()).unwrap();
    path
}

#[test]
fn a_forgotten_mail_is_gone_from_disk() {
    let dir = folder("forget");
    let store = MailStore::open(&dir, &new_key()).unwrap();
    store.put("mail", "a", &1);
    store.put("mail", "b", &2);
    store.forget("mail", "a");
    assert!(store.get::<u32>("mail", "a").is_none());
    assert_eq!(store.get::<u32>("mail", "b"), Some(2));
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    erase(&dir);
}

#[test]
fn a_mail_past_its_age_goes_and_a_fresh_one_stays() {
    let dir = folder("age");
    let store = MailStore::open(&dir, &new_key()).unwrap();
    let old = aged(&store, "old", MOST_AGE + Duration::from_hours(1));
    let fresh = aged(&store, "fresh", MOST_AGE.checked_sub(Duration::from_hours(1)).unwrap());
    store.prune();
    assert!(!old.exists() && fresh.exists());
    erase(&dir);
}

#[test]
fn the_oldest_go_first_until_the_rest_fits() {
    let dir = folder("size");
    let store = MailStore::open(&dir, &new_key()).unwrap();
    let paths: Vec<PathBuf> =
        (1..=3).map(|day| aged(&store, &format!("m{day}"), Duration::from_hours(day * 24))).collect();
    let one = fs::metadata(&paths[0]).unwrap().len();
    store.prune_to(3 * one);
    assert!(paths.iter().all(|path| path.exists()), "the whole fits exactly");
    store.prune_to(2 * one + 1);
    assert!(paths[0].exists() && paths[1].exists() && !paths[2].exists());
    store.prune_to(one);
    assert!(paths[0].exists() && !paths[1].exists());
    erase(&dir);
}

#[test]
fn the_store_holds_a_quarter_of_a_gigabyte_for_a_month() {
    assert_eq!(MOST_BYTES, 256 << 20);
    assert_eq!(MOST_AGE, Duration::from_hours(30 * 24));
}
