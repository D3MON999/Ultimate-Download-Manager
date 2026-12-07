//! Keep the computer awake while something downloads (Settings → General): Windows' "this
//! thread needs the system" flag, held by a thread of its own while a download runs and dropped
//! once none does, so the computer sleeps again as it would. The display may still turn off.

use std::sync::Arc;
use std::time::Duration;

use crate::manager::Manager;
use crate::store::State;

/// Watch on a thread of its own (the flag belongs to the thread that sets it).
pub fn start(m: Arc<Manager>) {
    let _ = std::thread::Builder::new().name("udm-awake".into()).spawn(move || {
        let mut held = false;
        loop {
            let want = m.settings().keep_awake && busy(&m);
            if want != held {
                hold(want);
                held = want;
            }
            std::thread::sleep(Duration::from_secs(10));
        }
    });
}

/// Something is downloading: a file or video running, or a torrent fetching.
fn busy(m: &Manager) -> bool {
    m.activity().0 > 0 || m.items_of_kind("torrent").iter().any(|i| i.state == State::Downloading)
}

#[cfg(windows)]
fn hold(on: bool) {
    use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
    // SAFETY: a plain flag call; it only changes this thread's power request.
    unsafe {
        SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS });
    }
    tracing::debug!(target: "udm", "keep awake: {on}");
}

#[cfg(not(windows))]
fn hold(_on: bool) {}
