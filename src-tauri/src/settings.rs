//! Ultimate Download Manager's settings: `<data>/settings.json`, written whole and atomically (temp file + rename).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Where new downloads go.
    pub download_dir: PathBuf,
    /// Downloads running at the same time; the rest wait in the queue.
    pub max_parallel: u32,
    /// Connections per download.
    pub connections: u32,
    /// Add connections (up to 32) while each one still makes a download faster: for sites
    /// that cap every connection's speed.
    pub boost_connections: bool,
    /// A cap on all downloads together, KiB/s (0: none).
    pub global_limit_kib: u64,
    /// A notification when a download finishes or fails.
    pub notify: bool,
    /// Closing the window keeps Ultimate Download Manager running in the notification area.
    pub close_to_tray: bool,
    /// Keep sharing a torrent once it has finished (off: it stops when done).
    pub seed_when_done: bool,
    /// Unpack downloaded archives (zip, 7z, rar, tar…) next to them.
    pub extract_archives: bool,
    /// Then send the archive to the Recycle Bin.
    pub delete_archives_after_extract: bool,
    /// Have Microsoft Defender scan each finished download.
    pub scan_downloads: bool,
    /// Save into a folder per type (Video, Music, Documents…) inside the download folder.
    pub sort_by_type: bool,
    /// Offer the links copied anywhere (off: Ultimate Download Manager doesn't read the clipboard).
    pub watch_clipboard: bool,
    /// The network adapter every connection goes through (a VPN's); empty: any.
    pub adapter: String,
    /// Download hours: start only inside them.
    pub schedule_enabled: bool,
    pub schedule_start: String,
    pub schedule_stop: String,
    /// Monday first.
    pub schedule_days: Vec<bool>,
    /// When the queue is done inside the hours: `nothing`, `sleep` or `shutdown`.
    pub when_done: String,
    /// A slower speed during these hours.
    pub slow_enabled: bool,
    pub slow_from: String,
    pub slow_to: String,
    pub slow_limit_kib: u64,
    /// The phone remote: a page on the home network, for paired devices only.
    pub remote_on: bool,
    pub remote_port: u16,
    /// Where updates come from: a public GitHub repository holding only releases ("name/ultimate-download-manager-releases").
    pub update_repo: String,
    /// Look for an update at each start.
    pub check_updates: bool,

    // ---- Torrents
    /// The port peers reach this computer on (0: one picked at each start).
    pub torrent_port: u16,
    /// Find peers without trackers (DHT).
    pub torrent_dht: bool,
    /// Ask the router to open the port (UPnP).
    pub torrent_upnp: bool,
    /// All torrents together, KiB/s (0: no limit).
    pub torrent_down_kib: u64,
    pub torrent_up_kib: u64,
    /// Stop sharing a finished torrent once it has sent this many times its size (0: no limit).
    pub seed_ratio: f64,
    /// ... or after sharing this many minutes (0: no limit).
    pub seed_minutes: u64,
    /// An IP blocklist (P2P or eMule .dat, gzipped or not): peers in it are refused.
    pub torrent_blocklist: String,
    /// Torrent RSS feeds checked every `rss_minutes`.
    pub feeds: Vec<Feed>,
    pub rss_minutes: u64,

    // ---- Network
    /// Empty: direct; `system`: Windows' settings; `http://host:port` or `socks5://host:port`
    /// (a login as `user:pass@`); or `pac:<address of the script>`.
    pub proxy: String,
    /// A command run when a file host says to wait (its limit for this address): a VPN's
    /// command line to switch server, for example. Empty: none.
    pub reconnect_command: String,

    // ---- Archives and rules
    /// Passwords tried, in order, on a password-protected archive.
    pub archive_passwords: Vec<String>,
    /// What happens to new links by host and name, in order (the first that matches applies).
    pub rules: Vec<Rule>,

    // ---- The app
    /// `pine` (the default), `dock`, `dark` (Obsidian), `light` or `system`.
    pub theme: String,
    /// The accent colour (`amber`, `mint`, `sky`…, or the person's own as `#rrggbb`); empty:
    /// the theme's own.
    pub accent: String,
    /// The floating window: a small bubble on top of other windows with the speed and what is
    /// downloading; links dropped on it are added.
    pub float_window: bool,
    /// The speed on the tray icon's tooltip and in its menu (off: only how many download).
    pub tray_speed: bool,
    /// Keep the computer awake while something downloads (it may sleep again once nothing does).
    pub keep_awake: bool,
    /// Dock became the default once: a file that never saw it is still on the old default `dark`.
    #[serde(default)]
    pub theme_dock_seen: bool,
    /// Pine and the shelf layout became the default: a settings file from before them, still on
    /// an old default, is moved to them once. Missing in older files, so false there.
    #[serde(default)]
    pub theme_pine_seen: bool,
    /// Start with Windows, in the notification area.
    pub autostart: bool,
    /// A sound when a download finishes.
    pub sound: bool,
    /// The person's own sound for it, a .wav file (empty: Windows').
    pub sound_file: String,
    /// Kinds of finished files opened by themselves (`OPENABLE`; programs never are).
    pub open_kinds: Vec<String>,
    /// The size of the main window's text and buttons, percent.
    pub ui_scale: u32,
    /// Trackers added to every new torrent that isn't private, one per line.
    pub extra_trackers: String,
    /// Ask where to save each download the browser hands over ("Download file info").
    pub ask_where: bool,
    /// File types (extensions) never asked about.
    pub ask_skip_types: Vec<String>,
    /// The folder last chosen for each category.
    pub last_dirs: std::collections::HashMap<String, String>,
    /// Folders the person keeps at hand in the download windows (Favourites).
    pub fav_dirs: Vec<String>,
    /// The folders downloads were last saved in, newest first (at most `RECENT_DIRS`).
    pub recent_dirs: Vec<String>,
    /// The main window: `split` (a list, and the chosen download in full beside it) or `table`.
    pub layout: String,
    /// Magnet links and .torrent files open in Ultimate Download Manager.
    pub handle_torrents: bool,
    /// "Download links with Ultimate Download Manager" on text files' right-click menu.
    pub txt_menu: bool,
    /// A shortcut that works in any program: download the link just copied (empty: none).
    pub hotkey: String,
    /// Show the Download complete window when a download finishes.
    pub complete_window: bool,
    /// … for files at least this big, MB (small ones only notify).
    pub complete_min_mb: u64,
    /// What the app does once a download finishes and nothing else is left to do: `tray`
    /// (the main window goes to the notification area) or `exit` (the app closes).
    pub app_after_done: String,
    /// What a download's own window does when its download finishes: `show` (the Download
    /// complete view, with Open and Open folder) or `close` (it closes by itself).
    pub window_after_done: String,
    /// The person has answered "open magnet links with Ultimate Download Manager?".
    pub asked_torrents: bool,
    /// The person's rules per site: a speed limit, connections, a User-Agent, a folder
    /// (Settings → Sites). Kept under its first name, when it held speed limits only.
    pub site_limits: Vec<SiteLimit>,
    /// Queues besides Main, which runs `max_parallel` at once in the download hours.
    pub queues: Vec<Queue>,
    /// Main is stopped (its downloads wait).
    pub main_paused: bool,
    /// Convert finished downloads from matching sites (FFmpeg presets).
    pub auto_convert: Vec<AutoConvert>,
    /// Take finished downloads off the list after this many days (0: never). Files stay.
    pub forget_after_days: u64,
}

/// A queue of the person's: its downloads start by themselves, this many at once, inside its
/// hours when it has any ("HH:MM", both or neither).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Queue {
    pub id: String,
    pub name: String,
    pub parallel: u32,
    pub paused: bool,
    pub from: String,
    pub to: String,
}

/// The built-in queue's id.
pub const MAIN_QUEUE: &str = "main";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SiteLimit {
    /// Part of the host (`example.com` covers its www. and cdn. too).
    pub host: String,
    /// Each download from it at most this fast, KiB/s (0: no limit of its own).
    pub kib: u64,
    /// Connections per download (0: the usual number).
    pub connections: u32,
    /// The User-Agent sent to it (empty: the browser's, or the app's own).
    pub user_agent: String,
    /// Where its downloads go (empty: the usual folder; a relative name is inside the download
    /// folder).
    pub folder: String,
}

impl SiteLimit {
    pub fn matches(&self, host: &str) -> bool {
        let h = self.host.trim().to_ascii_lowercase();
        !h.is_empty() && host.to_ascii_lowercase().contains(&h)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoConvert {
    pub enabled: bool,
    /// Part of the site (`youtube.com`); empty: any.
    pub host: String,
    /// `video`, `music` or empty (both).
    pub category: String,
    /// A `postprocess::PRESETS` key (`mp3`, `mp4`…).
    pub preset: String,
    /// Then send the original to the Recycle Bin.
    pub delete_original: bool,
}

/// A torrent RSS feed: new items whose title matches `filter` are added.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Feed {
    pub url: String,
    pub name: String,
    /// Words that must all be in the title (case-insensitive, `*` wildcards); empty: every item.
    pub filter: String,
    /// Words none of which may be in the title.
    pub exclude: String,
    /// Where its downloads go (empty: the download folder).
    pub folder: String,
    pub enabled: bool,
}

/// A Packagizer rule: links whose host and file name match go to a folder, or aren't added.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub enabled: bool,
    /// Part of the host (`1fichier.com`); empty: any.
    pub host: String,
    /// The file name, `*` and `?` wildcards (`*.nfo`); empty: any.
    pub name: String,
    /// `folder` (save in `folder`), `skip` (don't add), or `paused` (add, don't start).
    pub action: String,
    pub folder: String,
}

impl Rule {
    pub fn matches(&self, host: &str, name: &str) -> bool {
        self.enabled
            && (self.host.trim().is_empty()
                || host.to_ascii_lowercase().contains(&self.host.trim().to_ascii_lowercase()))
            && (self.name.trim().is_empty()
                || wildcard(&self.name.trim().to_ascii_lowercase(), &name.to_ascii_lowercase()))
    }
}

/// `*` any run, `?` one character.
pub fn wildcard(pattern: &str, text: &str) -> bool {
    let (p, t): (Vec<char>, Vec<char>) = (pattern.chars().collect(), text.chars().collect());
    let (mut pi, mut ti, mut star, mut mark) = (0usize, 0usize, None::<usize>, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            pi += 1;
            mark = ti;
        } else if let Some(st) = star {
            pi = st + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// The download-what-I-copied shortcut. Ctrl+Shift+D was the first default, but browsers use it
/// (bookmark all tabs), and a shortcut taken for the whole system takes it from them.
/// The accent colours the app offers (src/lib/theme/apply.ts ACCENTS); empty is the theme's own.
pub const ACCENTS: [&str; 11] = ["", "amber", "mint", "sky", "indigo", "violet", "rose", "coral", "lime", "teal", "gold"];

/// The kinds of files that can open by themselves (`store::category_of`).
pub const OPENABLE: [&str; 4] = ["video", "music", "docs", "images"];

/// How many recent folders the download windows offer.
pub const RECENT_DIRS: usize = 8;

pub const HOTKEY: &str = "CommandOrControl+Alt+D";
const OLD_HOTKEY: &str = "CommandOrControl+Shift+D";

impl Default for Settings {
    fn default() -> Self {
        Settings {
            download_dir: dirs::download_dir().unwrap_or_else(|| PathBuf::from(".")),
            max_parallel: 3,
            connections: 8,
            boost_connections: true,
            global_limit_kib: 0,
            notify: true,
            close_to_tray: true,
            seed_when_done: false,
            extract_archives: true,
            delete_archives_after_extract: false,
            scan_downloads: false,
            sort_by_type: false,
            watch_clipboard: false,
            adapter: String::new(),
            schedule_enabled: false,
            schedule_start: "01:00".into(),
            schedule_stop: "07:00".into(),
            schedule_days: vec![true; 7],
            when_done: "nothing".into(),
            slow_enabled: false,
            slow_from: "09:00".into(),
            slow_to: "18:00".into(),
            slow_limit_kib: 1024,
            remote_on: false,
            remote_port: 8463,
            update_repo: String::new(),
            check_updates: true,
            torrent_port: 0,
            torrent_dht: true,
            torrent_upnp: true,
            torrent_down_kib: 0,
            torrent_up_kib: 0,
            seed_ratio: 0.0,
            seed_minutes: 0,
            torrent_blocklist: String::new(),
            feeds: Vec::new(),
            rss_minutes: 30,
            proxy: String::new(),
            reconnect_command: String::new(),
            archive_passwords: Vec::new(),
            rules: Vec::new(),
            theme: "pine".into(),
            accent: String::new(),
            float_window: false,
            tray_speed: true,
            keep_awake: true,
            theme_dock_seen: true,
            theme_pine_seen: true,
            autostart: true,
            sound: false,
            sound_file: String::new(),
            open_kinds: Vec::new(),
            ui_scale: 100,
            extra_trackers: String::new(),
            ask_where: true,
            ask_skip_types: Vec::new(),
            last_dirs: std::collections::HashMap::new(),
            fav_dirs: Vec::new(),
            recent_dirs: Vec::new(),
            layout: "shelf".into(),
            handle_torrents: true,
            txt_menu: true,
            hotkey: HOTKEY.into(),
            complete_window: true,
            complete_min_mb: 50,
            app_after_done: "tray".into(),
            window_after_done: "show".into(),
            asked_torrents: false,
            site_limits: Vec::new(),
            queues: Vec::new(),
            main_paused: false,
            auto_convert: Vec::new(),
            forget_after_days: 0,
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Settings {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str::<Settings>(&t).ok())
            .map(|mut s| {
                if !s.theme_pine_seen {
                    if s.theme == "dock" || (s.theme == "dark" && !s.theme_dock_seen) {
                        s.theme = "pine".into();
                        s.accent.clear();
                    }
                    s.layout = "shelf".into();
                    s.theme_dock_seen = true;
                    s.theme_pine_seen = true;
                }
                s
            })
            .unwrap_or_default()
            .clamped()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(&tmp, path)
    }

    /// Keeps hand-edited values in their ranges.
    pub fn clamped(mut self) -> Settings {
        self.max_parallel = self.max_parallel.clamp(1, 16);
        let mut ids = std::collections::HashSet::new();
        self.queues.retain(|q| !q.id.trim().is_empty() && q.id != MAIN_QUEUE && ids.insert(q.id.clone()));
        for q in &mut self.queues {
            q.parallel = q.parallel.clamp(1, 16);
            if q.name.trim().is_empty() {
                q.name = "Queue".into();
            }
        }
        self.connections = self.connections.clamp(1, udm_engine::download::MAX_CONNECTIONS);
        self.rss_minutes = self.rss_minutes.clamp(5, 24 * 60);
        if self.hotkey == OLD_HOTKEY {
            self.hotkey = HOTKEY.into();
        }
        if !self.seed_ratio.is_finite() || self.seed_ratio < 0.0 {
            self.seed_ratio = 0.0;
        }
        if !matches!(self.layout.as_str(), "shelf" | "table") {
            self.layout = "shelf".into();
        }
        if !matches!(self.theme.as_str(), "dark" | "light" | "system" | "dock" | "pine") {
            self.theme = "pine".into();
        }
        self.ui_scale = self.ui_scale.clamp(80, 130);
        self.open_kinds.retain(|k| OPENABLE.contains(&k.as_str()));
        let own = self.accent.strip_prefix('#').is_some_and(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()));
        if !own && !ACCENTS.contains(&self.accent.as_str()) {
            self.accent.clear();
        }
        if !matches!(self.app_after_done.as_str(), "tray" | "exit") {
            self.app_after_done = "tray".into();
        }
        if !matches!(self.window_after_done.as_str(), "show" | "close") {
            self.window_after_done = "show".into();
        }
        self
    }

    /// The engine's proxy for `proxy`.
    pub fn engine_proxy(&self) -> udm_engine::download::Proxy {
        use udm_engine::download::Proxy;
        let p = self.proxy.trim();
        if p.is_empty() {
            return Proxy::None;
        }
        if p.eq_ignore_ascii_case("system") {
            return Proxy::System;
        }
        if let Some(script) = p.strip_prefix("pac:") {
            return Proxy::Pac { script: std::sync::Arc::from(script.trim()) };
        }
        // A login in the address goes as the engine's login.
        let (url, login) = match url::Url::parse(p) {
            Ok(mut u) if !u.username().is_empty() => {
                let user = percent_encoding::percent_decode_str(u.username()).decode_utf8_lossy().into_owned();
                let pass = percent_encoding::percent_decode_str(u.password().unwrap_or(""))
                    .decode_utf8_lossy()
                    .into_owned();
                let _ = u.set_username("");
                let _ = u.set_password(None);
                (u.to_string().trim_end_matches('/').to_owned(), Some((user, pass)))
            }
            _ => (p.to_owned(), None),
        };
        Proxy::Manual { url, login, http: true, https: true }
    }

    /// A folder a download was just saved in: first among the recent ones.
    pub fn note_dir(&mut self, dir: &str) {
        let dir = dir.trim().trim_end_matches(['\\', '/']).to_owned();
        if dir.is_empty() {
            return;
        }
        self.recent_dirs.retain(|d| !d.eq_ignore_ascii_case(&dir));
        self.recent_dirs.insert(0, dir);
        self.recent_dirs.truncate(RECENT_DIRS);
    }

    /// The first start: torrents open here without asking, unless another program has them
    /// (`taken`). Then they stay its own until the person answers the app's question.
    pub fn settle_torrents(&mut self, taken: bool) {
        if self.handle_torrents && !self.asked_torrents {
            self.handle_torrents = !taken;
            self.asked_torrents = !taken;
        }
    }

    /// The person's rule for this host, if any (Settings → Sites): the first that matches.
    pub fn site(&self, host: &str) -> Option<&SiteLimit> {
        self.site_limits.iter().find(|l| l.matches(host))
    }

    /// A SOCKS proxy for torrents (librqbit takes only `socks5://`).
    pub fn torrent_proxy(&self) -> Option<String> {
        let p = self.proxy.trim();
        (p.starts_with("socks5://") || p.starts_with("socks5h://")).then(|| p.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pine_becomes_the_theme_once() {
        let dir = std::env::temp_dir().join(format!("udm-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("settings.json");
        // On an old default, from before Dock or before Pine: moved to Pine and the shelf.
        for old in [r#"{"theme":"dark"}"#, r#"{"theme":"dock","theme_dock_seen":true,"accent":"sky","layout":"table"}"#] {
            std::fs::write(&p, old).unwrap();
            let s = Settings::load(&p);
            assert_eq!((s.theme.as_str(), s.accent.as_str(), s.layout.as_str()), ("pine", "", "shelf"));
        }
        // Dock and the table chosen after the switch: kept.
        std::fs::write(&p, r#"{"theme":"dock","layout":"table","theme_pine_seen":true}"#).unwrap();
        let s = Settings::load(&p);
        assert_eq!((s.theme.as_str(), s.layout.as_str()), ("dock", "table"));
        // Light stays light.
        std::fs::write(&p, r#"{"theme":"light"}"#).unwrap();
        assert_eq!(Settings::load(&p).theme, "light");
        // Obsidian chosen after the switch: kept.
        std::fs::write(&p, r#"{"theme":"dark","theme_dock_seen":true}"#).unwrap();
        assert_eq!(Settings::load(&p).theme, "dark");
        // A new install.
        assert_eq!(Settings::default().theme, "pine");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn after_done_defaults_survive_old_files_and_bad_values() {
        let dir = std::env::temp_dir().join(format!("udm-settings-done-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("settings.json");
        // A new install, and a file from before these settings: the tray, the complete view.
        assert_eq!(Settings::default().app_after_done, "tray");
        assert_eq!(Settings::default().window_after_done, "show");
        std::fs::write(&p, r#"{"theme":"light"}"#).unwrap();
        let s = Settings::load(&p);
        assert_eq!((s.app_after_done.as_str(), s.window_after_done.as_str()), ("tray", "show"));
        // Chosen: kept across a save and a load.
        let mut s = Settings::default();
        s.app_after_done = "exit".into();
        s.window_after_done = "close".into();
        s.save(&p).unwrap();
        let back = Settings::load(&p);
        assert_eq!((back.app_after_done.as_str(), back.window_after_done.as_str()), ("exit", "close"));
        // Anything else: the defaults.
        std::fs::write(&p, r#"{"app_after_done":"explode","window_after_done":""}"#).unwrap();
        let s = Settings::load(&p);
        assert_eq!((s.app_after_done.as_str(), s.window_after_done.as_str()), ("tray", "show"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn site_rules_and_recent_folders() {
        let mut s = Settings::default();
        s.site_limits = vec![
            SiteLimit { host: "".into(), kib: 100, ..Default::default() },
            SiteLimit { host: "Example.com".into(), connections: 4, user_agent: "UA".into(), ..Default::default() },
        ];
        // A site and its subdomains, any case; an empty rule matches nothing.
        assert_eq!(s.site("cdn.example.com").map(|r| r.connections), Some(4));
        assert!(s.site("other.org").is_none());
        // An old file's speed limits load with the new fields empty.
        let old: Settings = serde_json::from_str(r#"{"site_limits":[{"host":"a.com","kib":512}]}"#).unwrap();
        let r = old.site("a.com").unwrap();
        assert_eq!((r.kib, r.connections, r.user_agent.as_str(), r.folder.as_str()), (512, 0, "", ""));
        // Recent folders: newest first, no repeats (any case, a trailing slash), at most RECENT_DIRS.
        for d in ["D:\\A", "D:\\B", "d:\\a\\", "D:\\C"] {
            s.note_dir(d);
        }
        assert_eq!(s.recent_dirs, ["D:\\C", "d:\\a", "D:\\B"]);
        for i in 0..20 {
            s.note_dir(&format!("E:\\{i}"));
        }
        assert_eq!(s.recent_dirs.len(), RECENT_DIRS);
    }

    #[test]
    fn torrents_are_not_taken_from_another_program() {
        let after = |mut s: Settings, taken| {
            s.settle_torrents(taken);
            (s.handle_torrents, s.asked_torrents)
        };
        // A new install: on when nothing else opens them, else off and asked.
        assert_eq!(after(Settings::default(), false), (true, true));
        assert_eq!(after(Settings::default(), true), (false, false));
        // An answer already given stays, either way.
        for yes in [true, false] {
            let s = Settings { handle_torrents: yes, asked_torrents: true, ..Default::default() };
            assert_eq!(after(s, true), (yes, true));
        }
    }

    #[test]
    fn hand_edited_looks_and_kinds_are_checked() {
        let s = |accent: &str| Settings { accent: accent.into(), ..Default::default() }.clamped().accent;
        assert_eq!((s("#3ECF8e").as_str(), s("mint").as_str()), ("#3ECF8e", "mint"));
        assert_eq!((s("#fff;x").as_str(), s("url(x)").as_str()), ("", ""));
        let s = Settings { ui_scale: 900, open_kinds: vec!["programs".into(), "docs".into()], ..Default::default() }.clamped();
        assert_eq!((s.ui_scale, s.open_kinds), (130, vec!["docs".to_owned()]));
    }

    #[test]
    fn wildcards_and_rules() {
        assert!(wildcard("*.nfo", "readme.nfo"));
        assert!(!wildcard("*.nfo", "readme.nfo.txt"));
        assert!(wildcard("part?.rar", "part1.rar"));
        assert!(wildcard("*", ""));
        let r = Rule { enabled: true, host: "1fichier".into(), name: "*.rar".into(), action: "folder".into(), folder: "X".into() };
        assert!(r.matches("1fichier.com", "Game.part1.RAR"));
        assert!(!r.matches("other.com", "Game.part1.rar"));
    }

    #[test]
    fn proxies() {
        use udm_engine::download::Proxy;
        let mut s = Settings::default();
        assert!(matches!(s.engine_proxy(), Proxy::None));
        s.proxy = "socks5://me:pw@127.0.0.1:1080".into();
        match s.engine_proxy() {
            Proxy::Manual { url, login, .. } => {
                assert_eq!(url, "socks5://127.0.0.1:1080");
                assert_eq!(login, Some(("me".into(), "pw".into())));
            }
            other => panic!("{other:?}"),
        }
        assert!(s.torrent_proxy().is_some());
        s.proxy = "pac:http://wpad/wpad.dat".into();
        assert!(matches!(s.engine_proxy(), Proxy::Pac { .. }));
    }
}
