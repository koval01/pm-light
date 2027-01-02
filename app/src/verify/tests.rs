use super::*;
use slint::PlatformError;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};

struct Headless;

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
    }
}

fn parsed(url: &str) -> Url {
    Url::parse(url).unwrap_or_else(|_| panic!("{url}"))
}

const NONCE: &str = "0123456789abcdef0123456789abcdef";

fn outcome(url: &str) -> Option<Outcome> {
    outcome_of(&parsed(url), NONCE)
}

#[test]
fn a_captcha_needs_no_token_of_its_own() {
    let solved = outcome("pm-light-verify://solved?nonce=0123456789abcdef0123456789abcdef&token=abc&type=captcha");
    assert_eq!(solved, Some(Outcome::Solved(None)));
}

#[test]
fn other_methods_hand_back_their_token() {
    let solved = outcome("pm-light-verify://solved?nonce=0123456789abcdef0123456789abcdef&token=a+b&type=email");
    assert_eq!(solved, Some(Outcome::Solved(Some(("a b".to_string(), "email".to_string())))));
}

#[test]
fn the_page_can_ask_to_leave() {
    assert_eq!(outcome("pm-light-verify://closed?nonce=0123456789abcdef0123456789abcdef"), Some(Outcome::Closed));
}

#[test]
fn ordinary_addresses_are_no_outcome() {
    assert_eq!(outcome("https://verify.proton.me/?token=abc&type=captcha"), None);
}

#[test]
fn opens_only_proton_s_page() {
    assert!(page_url("https://verify.proton.me/?methods=captcha&token=t", "ru", false).is_some());
    assert!(page_url("http://verify.proton.me/", "ru", false).is_none());
    assert!(page_url("https://verify.proton.me.evil.example/", "ru", false).is_none());
    assert!(page_url("not an address", "ru", false).is_none());
}

#[test]
fn keeps_the_challenge_and_adds_language_and_theme() {
    let url = page_url("https://verify.proton.me/?methods=captcha&token=t", "de", true);
    assert_eq!(url.as_ref().and_then(Url::query), Some("methods=captcha&token=t&locale=de&theme=1"));
}

#[test]
fn only_proton_s_own_pages_may_stay_on_screen() {
    let proton = |url: &str| is_proton(&parsed(url));
    assert!(proton("https://verify.proton.me/") && proton("https://proton.me/legal"));
    assert!(!proton("https://proton.me.evil.example/") && !proton("https://evilproton.me/"));
    assert!(!proton("http://verify.proton.me/") && !proton("about:blank"));
}

#[test]
fn loads_the_web_and_nothing_else() {
    let allowed = |url: &str| may_load(&parsed(url));
    assert!(allowed("https://newassets.hcaptcha.com/captcha") && allowed("about:blank"));
    assert!(!allowed("file:///etc/passwd") && !allowed("mailto:a@b.c"));
}

/// A frame of another host can navigate to the same scheme, but does not know the page's secret.
#[test]
fn a_report_without_the_pages_secret_is_not_taken() {
    for url in [
        "pm-light-verify://solved?token=abc&type=email",
        "pm-light-verify://solved?nonce=&token=abc&type=email",
        "pm-light-verify://solved?nonce=0123456789abcdef0123456789abcdee&token=abc&type=email",
        "pm-light-verify://closed",
        "pm-light-verify://closed?nonce=guess",
    ] {
        assert_eq!(outcome(url), None, "{url}");
    }
    // A page with no secret takes nothing, even a report with none.
    assert_eq!(outcome_of(&parsed("pm-light-verify://closed?nonce="), ""), None);
}

#[test]
fn each_page_has_its_own_secret_and_only_its_script_knows_it() {
    let (first, second) = (new_nonce(), new_nonce());
    assert_ne!(first, second);
    assert_eq!(first.len(), 32);
    assert!(first.bytes().all(|byte| byte.is_ascii_hexdigit()));
    let script = relay(&first);
    assert!(script.contains(&format!("const NONCE = \"{first}\";")));
    assert!(!script.contains("{nonce}"));
    assert_eq!(script.matches("nonce: NONCE").count(), 2, "both reports carry it");
    // The secret exists only inside the block a frame skips.
    let (outside, inside) = script.split_once("if (window.top === window) {").unwrap();
    assert!(!outside.contains(&first));
    assert!(inside.contains(&first));
}

/// The door through Tor is let go of with what the page was asked for: it stayed open behind an empty screen.
#[test]
fn a_page_that_cannot_be_made_again_is_given_up() {
    slint::platform::set_platform(Box::new(Headless)).expect("the first platform on this thread");
    let app = App::new().expect("the window");
    let page = parsed("https://verify.proton.me/");
    ASKED.set(Some(Asked { page, nonce: NONCE.to_string(), door: None, report: Rc::new(|_| ()) }));
    remade(&app, None);
    assert!(ASKED.with_borrow(Option::is_none));
    let auth = app.global::<Auth>();
    assert!(auth.get_verify_failed());
    assert_eq!(auth.get_verify_note(), crate::settings::say(&app, "verify.engineStopped"));
}

/// WebView2 gives no password to a SOCKS5 proxy, and the door lets no one in without one.
#[test]
fn webview2_goes_by_the_door_as_an_http_proxy() {
    let arguments = webrtc::arguments("127.0.0.1:4321".parse().unwrap());
    assert!(arguments.split(' ').any(|argument| argument == "--proxy-server=http://127.0.0.1:4321"), "{arguments}");
    for switch in ["--force-webrtc-ip-handling-policy", "--webrtc-ip-handling-policy"] {
        let whole = format!("{switch}=disable_non_proxied_udp");
        assert_eq!(arguments.split(' ').filter(|argument| *argument == whole).count(), 1, "{switch}: {arguments}");
    }
    assert_eq!(arguments.split(' ').count(), 4, "{arguments}");
}
