//! The hardening on Unix, and which variables Windows' web engine must not hear. That Windows takes its own is checked
//! by CI on the running program (`.github/workflows/build.yml`).

use super::*;
use std::ffi::OsStr;

#[test]
fn variables_that_change_the_web_engine_are_told_apart() {
    for name in [
        "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER",
        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
        "WEBVIEW2_USER_DATA_FOLDER",
        "WEBVIEW2_RELEASE_CHANNEL_PREFERENCE",
        "WebView2_Browser_Executable_Folder",
        "webview2_one_not_known_yet",
    ] {
        assert!(changes_the_engine(OsStr::new(name)), "{name}");
    }
    for name in ["PATH", "", "WEBVIEW2", "MY_WEBVIEW2_FOLDER", "WEBVIEW20_FOLDER", "WEBVIEWÉ_FOLDER"] {
        assert!(!changes_the_engine(OsStr::new(name)), "{name}");
    }
}

#[test]
fn the_program_starts_again_without_the_variables_that_change_the_web_engine() {
    let named = ["WEBVIEW2_USER_DATA_FOLDER".into(), "WebView2_Additional_Browser_Arguments".into()];
    let again = without_them(std::path::Path::new("pm-light"), &named, false);
    assert_eq!(again.get_program(), "pm-light");
    let taken: Vec<_> = again.get_envs().collect();
    assert_eq!(taken.len(), named.len(), "{taken:?}");
    for name in &named {
        assert!(taken.contains(&(name.as_os_str(), None)), "{name:?} is still there");
    }
}

/// A start at sign-in stays in the tray, whichever copy of the program goes on with it.
#[test]
fn the_program_started_again_is_told_whether_to_stay_hidden() {
    let given = |hidden| {
        let again = without_them(std::path::Path::new("pm-light"), &[], hidden);
        again.get_args().filter(|word| *word == HIDDEN).count()
    };
    assert_eq!((given(true), given(false)), (1, 0));
}

#[cfg(unix)]
#[test]
fn a_crash_leaves_no_core_file() {
    assert_eq!(harden_process(), [] as [&str; 0]);
    let limit = rustix::process::getrlimit(rustix::process::Resource::Core);
    assert_eq!((limit.current, limit.maximum), (Some(0), Some(0)));
}

#[cfg(target_os = "linux")]
#[test]
fn the_desktops_portal_can_still_name_the_process() {
    assert_eq!(harden_process(), [] as [&str; 0]);
    assert_eq!(rustix::process::dumpable_behavior(), Ok(rustix::process::DumpableBehavior::Dumpable));
}
