use super::*;

fn about(name: &str) -> String {
    format!("[Application]\nname={name}\nruntime=runtime/org.gnome.Platform/x86_64/51\n\n[Instance]\ninstance-id=7\n")
}

#[test]
fn the_name_is_the_applications() {
    assert_eq!(name_in(&about("io.github.koval01.pm-light")).as_deref(), Some("io.github.koval01.pm-light"));
    assert_eq!(name_in(&about("org.example_one.App2")).as_deref(), Some("org.example_one.App2"));
}

#[test]
fn a_name_in_another_section_is_not_the_apps() {
    assert_eq!(name_in("[Instance]\nname=org.example.App\n"), None);
    assert_eq!(name_in("[Application]\nruntime=x\n[Instance]\nname=org.example.App\n"), None);
    assert_eq!(name_in("name=org.example.App\n"), None);
    assert_eq!(name_in(""), None);
}

#[test]
fn a_name_that_could_lead_elsewhere_is_refused() {
    for name in
        ["", ".", "..", "../x.y", "a/b.c", "/etc.d", "a..b", ".a.b", "a.b.", "app", "a b.c", "a\u{e9}.b", "a.b\\c"]
    {
        assert_eq!(name_in(&about(name)), None, "{name:?} was taken");
    }
    let long = |length: usize| format!("a.{}", "b".repeat(length - 2));
    assert!(name_in(&about(&long(255))).is_some());
    assert_eq!(name_in(&about(&long(256))), None);
}

#[test]
fn the_shared_folder_is_where_flatpak_makes_it() {
    assert_eq!(
        shared_under(Path::new("/run/user/1000"), "org.example.App"),
        Path::new("/run/user/1000/app/org.example.App")
    );
}
