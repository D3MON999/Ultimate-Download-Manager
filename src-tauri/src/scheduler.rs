//! Time and network: the download hours (downloads start only inside them, and wait for the
//! next window outside), what to do when the queue is done (sleep, shut down), a slower speed
//! during chosen hours, and the network adapter every connection is held to (a VPN's: when it
//! drops, downloads stop rather than going around it).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use chrono::{Datelike, Local, Timelike};
use serde::Serialize;

use crate::manager::Manager;
use crate::settings::Settings;

/// Minutes since midnight for "HH:MM" (None for anything else).
fn minutes(hhmm: &str) -> Option<u32> {
    let (h, m) = hhmm.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// `now` is in [from, to), the span wrapping past midnight when `to` is earlier.
fn within(now: u32, from: u32, to: u32) -> bool {
    if from == to {
        true
    } else if from < to {
        now >= from && now < to
    } else {
        now >= from || now < to
    }
}

/// Whether downloads may run now, by the download hours.
pub fn in_window(s: &Settings) -> bool {
    if !s.schedule_enabled {
        return true;
    }
    let now = Local::now();
    let day = now.weekday().num_days_from_monday() as usize;
    if !s.schedule_days.get(day).copied().unwrap_or(true) {
        return false;
    }
    match (minutes(&s.schedule_start), minutes(&s.schedule_stop)) {
        (Some(a), Some(b)) => within(now.hour() * 60 + now.minute(), a, b),
        _ => true,
    }
}

/// Whether queue `q` may start downloads now: not stopped, and inside its hours if it has any.
pub fn queue_open(q: &crate::settings::Queue) -> bool {
    if q.paused {
        return false;
    }
    let now = Local::now();
    match (minutes(&q.from), minutes(&q.to)) {
        (Some(a), Some(b)) => within(now.hour() * 60 + now.minute(), a, b),
        _ => true,
    }
}

/// The speed limit that applies now (bytes/s), with the slow hours.
pub fn limit_now(s: &Settings) -> Option<u64> {
    let base = (s.global_limit_kib > 0).then(|| s.global_limit_kib * 1024);
    if !s.slow_enabled || s.slow_limit_kib == 0 {
        return base;
    }
    let now = Local::now();
    match (minutes(&s.slow_from), minutes(&s.slow_to)) {
        (Some(a), Some(b)) if within(now.hour() * 60 + now.minute(), a, b) => {
            Some(base.map_or(s.slow_limit_kib * 1024, |b| b.min(s.slow_limit_kib * 1024)))
        }
        _ => base,
    }
}

/// The route connections take: the chosen adapter, or any.
pub fn route(s: &Settings) -> udm_engine::Route {
    udm_engine::net::route_for(&s.adapter, &udm_engine::net::adapters())
}

/// Share the adapter and the proxy with everything that connects outside a download of its own:
/// the video and gallery tools, and [`net`].
pub fn share_network(s: &Settings) {
    udm_tools::proc::set_route(route(s));
    udm_tools::proc::set_proxy(s.engine_proxy());
}

/// The options for a request that isn't a queued download (a link's check, a file host's page, a
/// feed, a debrid service): through the same adapter and proxy as the downloads.
pub fn net() -> udm_engine::Options {
    udm_engine::Options {
        route: udm_tools::proc::route(),
        proxy: udm_tools::proc::proxy(),
        ..Default::default()
    }
}

/// A client for such requests to `url`'s server.
pub fn client(url: &str, agent: &str) -> Result<reqwest::Client, String> {
    let url = url::Url::parse(url).map_err(|e| e.to_string())?;
    let opts = udm_engine::Options { user_agent: agent.to_owned(), ..net() };
    udm_engine::http_client(&opts, &url).map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct AdapterView {
    pub name: String,
    pub description: Option<String>,
    pub up: bool,
    pub addresses: Vec<String>,
}

pub fn adapters() -> Vec<AdapterView> {
    let described = descriptions();
    udm_engine::net::adapters()
        .into_iter()
        .map(|a| AdapterView {
            up: !(a.v4.is_empty() && a.v6.is_empty()),
            addresses: a.v4.iter().map(|v| v.to_string()).chain(a.v6.iter().map(|v| v.to_string())).collect(),
            description: described.get(&a.name).cloned(),
            name: a.name,
        })
        .collect()
}

/// Windows' descriptions of its adapters (`Local Area Connection 2` is "OpenVPN Data Channel
/// Offload for ExpressVPN"): the names alone don't tell a VPN apart.
fn descriptions() -> std::collections::HashMap<String, String> {
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        "Get-NetAdapter -IncludeHidden | Select-Object Name,InterfaceDescription | ConvertTo-Json -Compress",
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Row {
        name: Option<String>,
        interface_description: Option<String>,
    }
    let Ok(out) = cmd.output() else {
        return Default::default();
    };
    let rows: Vec<Row> = serde_json::from_slice::<Vec<Row>>(&out.stdout)
        .or_else(|_| serde_json::from_slice::<Row>(&out.stdout).map(|r| vec![r]))
        .unwrap_or_default();
    rows.into_iter()
        .filter_map(|r| Some((r.name?, r.interface_description?)))
        .collect()
}

/// Keep the hours, the speed and the route in force, every 20 seconds.
pub async fn run(m: Arc<Manager>) {
    let mut every = tokio::time::interval(Duration::from_secs(20));
    let worked = AtomicBool::new(false);
    let mut acted = false;
    loop {
        every.tick().await;
        let s = m.settings();
        m.set_limit(limit_now(&s));
        share_network(&s);
        m.follow_network();
        let open = in_window(&s);
        let was_held = m.held();
        m.set_held(!open);
        if open && was_held {
            m.pump();
        }
        if !open && !was_held {
            m.hold_running();
        }
        // The queue done inside the window: what was asked for, once per window.
        let (running, queued) = m.activity();
        if running + queued > 0 {
            worked.store(true, Ordering::Relaxed);
            acted = false;
        }
        if open && s.schedule_enabled && running + queued == 0 && worked.load(Ordering::Relaxed) && !acted {
            acted = true;
            worked.store(false, Ordering::Relaxed);
            when_done(&m, &s.when_done);
        }
    }
}

fn when_done(m: &Arc<Manager>, what: &str) {
    // The person chose something for this time: that, with its notice.
    if crate::once::chosen() {
        return;
    }
    let mut cmd = match what {
        "sleep" | "hibernate" => {
            m.notify_pub("Downloads finished", if what == "sleep" { "The computer goes to sleep now." } else { "The computer hibernates now." });
            return crate::once::act(&m.app, what);
        }
        "shutdown" => {
            m.notify_pub(
                "Downloads finished",
                "The computer shuts down in 60 seconds. To stop it, run: shutdown /a",
            );
            let mut c = std::process::Command::new("shutdown.exe");
            c.args(["/s", "/t", "60", "/c", "Ultimate Download Manager: downloads finished"]);
            c
        }
        _ => return,
    };
    let _ = cmd.spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the chosen adapter off, nothing may connect (the kill switch), checks included; and
    /// the proxy reaches the tools. One test: the shared network is the whole process's.
    #[tokio::test]
    async fn every_request_follows_the_network_settings() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", server.local_addr().unwrap());
        share_network(&Settings { adapter: "No such VPN".into(), ..Default::default() });
        assert!(matches!(net().route, udm_engine::Route::Down { .. }));
        assert!(client("https://example.com/", "t").is_err());
        assert!(udm_engine::probe(url::Url::parse("https://example.com/a").unwrap(), Default::default(), &net()).await.is_err());

        share_network(&Settings { proxy: url.trim_end_matches('/').to_owned(), ..Default::default() });
        assert!(net().route.is_any());
        let asked = std::thread::spawn(move || {
            use std::io::{Read, Write};
            let (mut c, _) = server.accept().unwrap();
            let mut b = [0u8; 1024];
            let n = c.read(&mut b).unwrap();
            c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").unwrap();
            String::from_utf8_lossy(&b[..n]).into_owned()
        });
        client("http://site.invalid/x", "t").unwrap().get("http://site.invalid/x").send().await.unwrap();
        assert!(asked.join().unwrap().starts_with("GET http://site.invalid/x"));
        share_network(&Settings::default());
    }

    #[test]
    fn times_and_spans() {
        assert_eq!(minutes("02:30"), Some(150));
        assert_eq!(minutes("24:00"), None);
        assert!(within(60, 0, 120));
        assert!(!within(130, 0, 120));
        // 23:00 to 07:00 wraps past midnight.
        assert!(within(23 * 60 + 30, 23 * 60, 7 * 60));
        assert!(within(60, 23 * 60, 7 * 60));
        assert!(!within(12 * 60, 23 * 60, 7 * 60));
    }
}
