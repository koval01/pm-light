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
