//! The app as a package from the Microsoft Store. There Windows keeps what the app writes to the registry to the app
//! itself, so a login item written there would never start it: the package names a startup task
//! (`packaging/windows/AppxManifest.xml`), which the app may only switch on and off.

use std::sync::LazyLock;
use windows::ApplicationModel::{
    Activation::ActivationKind, AppInfo, AppInstance, Package, StartupTask, StartupTaskState,
};
use windows_core::HSTRING;

/// The task's name in the manifest.
const TASK: &str = "PMLight";

/// Whether this copy runs from a package. Outside one Windows answers with an error.
pub fn is_ours() -> bool {
    static PACKAGED: LazyLock<bool> = LazyLock::new(|| Package::Current().is_ok());
    *PACKAGED
}

/// The name Windows shows this package's notifications under.
pub fn app_id() -> Option<String> {
    Some(AppInfo::Current().ok()?.AppUserModelId().ok()?.to_string())
}

/// A startup task takes no words of its own for the program: Windows tells how it was started when asked.
pub fn started_with_system() -> bool {
    AppInstance::GetActivatedEventArgs()
        .and_then(|how| how.Kind())
        .is_ok_and(|kind| kind == ActivationKind::StartupTask)
}

/// Windows answers these calls later, and the window's thread may not wait for it: its own calls come through there.
fn off_the_windows_thread<T: Send>(ask: impl FnOnce() -> windows_core::Result<T> + Send) -> Option<T> {
    std::thread::scope(|scope| scope.spawn(ask).join().ok())?.ok()
}

fn task() -> windows_core::Result<StartupTask> {
    StartupTask::GetAsync(&HSTRING::from(TASK))?.join()
}

fn is_on(state: StartupTaskState) -> bool {
    state == StartupTaskState::Enabled || state == StartupTaskState::EnabledByPolicy
}

pub fn enabled() -> bool {
    off_the_windows_thread(|| task()?.State()).is_some_and(is_on)
}

/// False when Windows kept the task as it was: once a person switches it off in Task Manager, only they can switch it
/// on again, and a policy binds both.
pub fn set(on: bool) -> bool {
    let state = off_the_windows_thread(|| {
        let task = task()?;
        if on {
            return task.RequestEnableAsync()?.join();
        }
        task.Disable()?;
        task.State()
    });
    state.is_some_and(|state| is_on(state) == on)
}

#[cfg(test)]
mod tests;
