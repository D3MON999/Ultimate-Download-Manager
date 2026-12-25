//! What happens, one time, when everything has finished (the bar at the bottom of the main
//! window): the app closes, or the computer sleeps, hibernates or shuts down. Chosen for the
//! downloads there are now, never saved, with 30 seconds to call it off.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Manager as _};

use crate::manager::Manager;

/// The time to call it off.
const NOTICE: Duration = Duration::from_secs(30);
/// Nothing to do for this long: finished, not just between two downloads.
const QUIET: Duration = Duration::from_secs(4);

#[derive(Default)]
struct Plan {
    /// `exit`, `sleep`, `hibernate`, `shutdown`; empty: nothing.
    what: String,
    /// Something has downloaded since it was chosen.
    worked: bool,
    quiet_since: Option<Instant>,
    /// The countdown has been shown.
    warned: bool,
}

static PLAN: Mutex<Plan> = Mutex::new(Plan { what: String::new(), worked: false, quiet_since: None, warned: false });

#[derive(Serialize)]
pub struct View {
    what: String,
    /// Seconds left to call it off, once everything has finished.
    left: Option<u64>,
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Nothing,
    /// The countdown begins.
    Warn,
    Act(String),
}

impl Plan {
    fn step(&mut self, busy: bool, now: Instant) -> Step {
        if self.what.is_empty() {
            return Step::Nothing;
        }
        if busy {
            self.worked = true;
            self.quiet_since = None;
            self.warned = false;
            return Step::Nothing;
        }
        if !self.worked {
            return Step::Nothing;
        }
        let since = *self.quiet_since.get_or_insert(now);
        if now.duration_since(since) >= QUIET + NOTICE {
            return Step::Act(std::mem::take(self).what);
        }
        if self.warned || now.duration_since(since) < QUIET {
            return Step::Nothing;
        }
        self.warned = true;
        Step::Warn
    }

    fn left(&self, now: Instant) -> Option<u64> {
        let quiet = now.duration_since(self.quiet_since?);
        (quiet >= QUIET).then(|| (QUIET + NOTICE).saturating_sub(quiet).as_secs())
    }
}

pub fn view() -> View {
    let p = PLAN.lock().unwrap();
    View { what: p.what.clone(), left: p.left(Instant::now()) }
}

pub fn choose(what: &str) -> Result<View, String> {
    if !matches!(what, "" | "exit" | "sleep" | "hibernate" | "shutdown") {
        return Err("Unknown choice".into());
    }
    *PLAN.lock().unwrap() = Plan { what: what.to_owned(), ..Default::default() };
    Ok(view())
}

/// A download has finished: one too short for `run` to see counts too.
pub fn finished_one() {
    PLAN.lock().unwrap().worked = true;
}

/// Something is chosen: the settings' own actions at the end stand back.
pub fn chosen() -> bool {
    !PLAN.lock().unwrap().what.is_empty()
}

pub async fn run(app: AppHandle, m: Arc<Manager>) {
    let mut every = tokio::time::interval(Duration::from_secs(1));
    loop {
        every.tick().await;
        if !chosen() {
            continue;
        }
        let busy = m.busy() || crate::postprocess::working();
        let step = PLAN.lock().unwrap().step(busy, Instant::now());
        match step {
            Step::Nothing => {}
            Step::Warn => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.unminimize();
                    let _ = w.set_focus();
                }
            }
            Step::Act(what) => act(&app, &what),
        }
    }
}

/// Close the app, or sleep, hibernate or shut down the computer.
pub fn act(app: &AppHandle, what: &str) {
    tracing::info!(target: "udm", what, "everything finished: acting, as chosen");
    let (program, args): (&str, &[&str]) = match what {
        "exit" => return app.exit(0),
        // Not rundll32's SetSuspendState: it can't take the arguments, and hibernates instead.
        "sleep" => (
            "powershell.exe",
            &["-NoProfile", "-NonInteractive", "-Command", "Add-Type -AssemblyName System.Windows.Forms; [void][System.Windows.Forms.Application]::SetSuspendState('Suspend', $false, $false)"],
        ),
        "hibernate" => ("shutdown.exe", &["/h"]),
        "shutdown" => ("shutdown.exe", &["/s", "/t", "5", "/c", "Ultimate Download Manager: downloads finished"]),
        _ => return,
    };
    let mut cmd = std::process::Command::new(program);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let _ = cmd.spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acts_once_after_a_notice_and_never_without_work() {
        let t = Instant::now();
        let at = |s: u64| t + Duration::from_secs(s);
        let mut p = Plan { what: "sleep".into(), ..Default::default() };
        // Chosen with nothing downloading: it waits for a download.
        assert_eq!(p.step(false, at(100)), Step::Nothing);
        assert_eq!(p.step(true, at(101)), Step::Nothing);
        // A gap between two downloads isn't the end.
        assert_eq!(p.step(false, at(102)), Step::Nothing);
        assert_eq!(p.step(true, at(104)), Step::Nothing);
        assert_eq!(p.step(false, at(105)), Step::Nothing);
        assert_eq!(p.left(at(105)), None);
        // Then the notice, and a download added meanwhile calls it off.
        assert_eq!(p.step(false, at(110)), Step::Warn);
        assert_eq!(p.left(at(110)), Some(29));
        assert_eq!(p.step(true, at(120)), Step::Nothing);
        assert_eq!(p.left(at(120)), None);
        assert_eq!(p.step(false, at(130)), Step::Nothing);
        assert_eq!(p.step(false, at(165)), Step::Act("sleep".into()));
        // Once.
        assert_eq!(p.step(false, at(300)), Step::Nothing);
    }
}
