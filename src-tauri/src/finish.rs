//! What the app does once a download finishes (Settings → General → "When a download
//! finishes"): the main window goes to the notification area (the default), or the app closes.
//!
//! Either happens only when nothing is left to do: no download running or waiting in a queue,
//! no torrent downloading or still sharing, no archive being unpacked or file converted, no
//! window of a download still open (its Download complete view, a Download video or Download
//! file info window waiting for an answer). Until then it waits, and a download starting
//! meanwhile calls it off (its own end asks again). With the main window in use (in front, with
//! the focus) it doesn't happen at all: the person is working in it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tauri::{AppHandle, Manager as _};

use crate::manager::Manager;
use crate::store::State;

/// One watch at a time.
static WATCHING: AtomicBool = AtomicBool::new(false);

/// A moment for what follows a finish to begin (unpacking, converting, the next in the queue).
const SETTLE: Duration = Duration::from_secs(2);
const EVERY: Duration = Duration::from_millis(1500);
/// The longest a close waits for the person to close a download's window.
const PATIENCE: Duration = Duration::from_secs(6 * 60 * 60);

/// What stands in the way of the action, if anything.
#[derive(Debug, PartialEq, Eq)]
pub enum Busy {
    /// Downloads run or wait: the next finish asks again.
    Downloads,
    /// The main window is in use: left as it is.
    InUse,
    /// After-work (unpacking, converting), a torrent sharing, a download's window: wait for it.
    Wait,
}

/// The facts the choice is made from (gathered by `look`, decided by `blocker`).
#[derive(Debug, Default, Clone, Copy)]
pub struct Facts {
    pub running: usize,
    pub queued: usize,
    pub torrents_downloading: usize,
    pub post_work: bool,
    pub seeding: bool,
    pub other_windows: usize,
    pub main_focused: bool,
}

pub fn blocker(f: &Facts, exit: bool) -> Option<Busy> {
    if f.running + f.queued + f.torrents_downloading > 0 {
        return Some(Busy::Downloads);
    }
    if f.main_focused {
        return Some(Busy::InUse);
    }
    // Closing ends these; hiding the main window doesn't touch them.
    if exit && (f.post_work || f.seeding || f.other_windows > 0) {
        return Some(Busy::Wait);
    }
    None
}

fn look(app: &AppHandle, m: &Manager) -> Facts {
    let (running, queued) = m.activity();
    let main = app.get_webview_window("main");
    Facts {
        running,
        queued,
        torrents_downloading: m.items_of_kind("torrent").iter().filter(|i| i.state == State::Downloading).count(),
        post_work: crate::postprocess::working(),
        seeding: m.swarm.seeding(),
        // Download windows open on screen (the floating window is no download's).
        other_windows: app
            .webview_windows()
            .iter()
            .filter(|(l, w)| !matches!(l.as_str(), "main" | "float") && w.is_visible().unwrap_or(false))
            .count(),
        main_focused: main.as_ref().is_some_and(|w| w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false)),
    }
}

/// A download has finished: do what the settings say once there's nothing left to do.
pub fn download_finished(app: &AppHandle, m: &Arc<Manager>) {
    crate::once::finished_one();
    if WATCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    let (app, m) = (app.clone(), m.clone());
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SETTLE).await;
        let started = std::time::Instant::now();
        loop {
            // Something else is chosen for this time (`once`): it needs the app open.
            if crate::once::chosen() {
                break;
            }
            let exit = m.settings().app_after_done == "exit";
            match blocker(&look(&app, &m), exit) {
                Some(Busy::Downloads | Busy::InUse) => break,
                Some(Busy::Wait) if started.elapsed() < PATIENCE => {
                    tokio::time::sleep(EVERY).await;
                    continue;
                }
                Some(Busy::Wait) => break,
                None => {
                    if exit {
                        tracing::info!(target: "udm", "downloads finished: closing, as set");
                        WATCHING.store(false, Ordering::SeqCst);
                        app.exit(0);
                        return;
                    }
                    if let Some(w) = app.get_webview_window("main")
                        && w.is_visible().unwrap_or(false)
                    {
                        let _ = w.hide();
                    }
                    break;
                }
            }
        }
        WATCHING.store(false, Ordering::SeqCst);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_what_is_left() {
        let idle = Facts::default();
        assert_eq!(blocker(&idle, true), None);
        assert_eq!(blocker(&idle, false), None);
        // Another download running or queued: not now, its own end asks again.
        assert_eq!(blocker(&Facts { queued: 1, ..idle }, true), Some(Busy::Downloads));
        assert_eq!(blocker(&Facts { running: 1, ..idle }, false), Some(Busy::Downloads));
        assert_eq!(blocker(&Facts { torrents_downloading: 1, ..idle }, true), Some(Busy::Downloads));
        // The person is using the main window: neither hides it nor closes under them.
        assert_eq!(blocker(&Facts { main_focused: true, ..idle }, false), Some(Busy::InUse));
        assert_eq!(blocker(&Facts { main_focused: true, ..idle }, true), Some(Busy::InUse));
        // Closing waits for unpacking, sharing and open download windows; going to the tray doesn't.
        for f in [Facts { post_work: true, ..idle }, Facts { seeding: true, ..idle }, Facts { other_windows: 1, ..idle }] {
            assert_eq!(blocker(&f, true), Some(Busy::Wait));
            assert_eq!(blocker(&f, false), None);
        }
    }
}
