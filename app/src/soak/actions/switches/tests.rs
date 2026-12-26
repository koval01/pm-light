use super::*;

/// The function of `app/src/settings.rs` that sends what is turned on `page` on to a file of pages.
fn hears(page: &str) -> &'static str {
    let source = include_str!("../../../settings.rs");
    let (_, arms) = source.split_once("fn hear(").unwrap();
    let (_, after) = arms.split_once(&format!("\"{page}\"")).unwrap();
    let (_, call) = after.split_once("=>").unwrap();
    call.trim_start_matches([' ', '\n', '{']).split('(').next().unwrap()
}

/// Two of them were sent for months to a page that did not know them, and the run turned nothing.
#[test]
fn every_switch_is_heard_on_its_page() {
    let source = include_str!("../../../settings/app_pages.rs");
    for (page, switch) in SWITCHES.map(|(page, switch, _)| (page, switch)).into_iter().chain([MAIL_ON_DISK]) {
        assert!(settings::tabs::all().any(|tab| tab.id == page), "{page}");
        assert_eq!(hears(page), "app_pages::heard", "{switch} on {page}");
        assert!(source.contains(&format!("\"{switch}\" =>")), "{switch}");
    }
    assert_eq!(hears("privacy"), "mail_pages::heard");
}

#[test]
fn every_switch_goes_to_each_of_its_places() {
    let picked: std::collections::BTreeSet<_> = (0..7 * 6).filter_map(chosen).collect();
    for (page, switch, places) in SWITCHES {
        assert!(places > 1, "{switch}");
        let went = picked.iter().filter(|(on, turned, _)| (*on, *turned) == (page, switch));
        assert!(went.map(|(_, _, place)| *place).eq(0..i32::try_from(places).unwrap()), "{switch}");
    }
}

/// Keyboard shortcuts are Proton's own setting, Gravatar is a server outside the ones the run allows, and mail on disk
/// is erased when it is turned off.
#[test]
fn what_would_disturb_the_run_is_not_turned_at_random() {
    assert!(SWITCHES.iter().all(|(_, switch, _)| !["shortcuts", "gravatar", MAIL_ON_DISK.1].contains(switch)));
}
