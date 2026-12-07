//! "Export diagnostics" (Settings → App): one .zip to attach to a bug report, made on this
//! computer and sent nowhere. It holds the app's logs, its crash reports, its settings and a
//! short summary of the app and Windows, with private things taken out: the user folder's path
//! (it has the Windows account name), passwords and logins, feed and update addresses.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use crate::manager::Manager;

/// Files bigger than this are left out (a log is at most 2 MB).
const MAX_FILE: u64 = 4 << 20;

pub fn export(m: &Manager, data: &Path, out: &Path) -> Result<usize, String> {
    let home = dirs::home_dir().map(|h| h.to_string_lossy().into_owned()).unwrap_or_default();
    let clean = |text: &str| -> String {
        let mut t = text.to_owned();
        if home.len() > 3 {
            // Both spellings of the path: C:\Users\name and C:/Users/name.
            for h in [home.clone(), home.replace('\\', "/"), home.replace('\\', "\\\\")] {
                t = replace_ci(&t, &h, "%USERPROFILE%");
            }
        }
        t
    };

    let file = std::fs::File::create(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut put = |name: &str, text: &str| -> Result<(), String> {
        zip.start_file(name, opts).map_err(|e| e.to_string())?;
        zip.write_all(text.as_bytes()).map_err(|e| e.to_string())
    };
    let mut n = 0;

    put("summary.txt", &clean(&summary(m)))?;
    n += 1;
    put("settings.json", &clean(&settings(m)))?;
    n += 1;
    for (folder, prefix) in [(data.join("logs"), "logs"), (crate::crash::folder(data), "crashes")] {
        for path in files(&folder) {
            let text = String::from_utf8_lossy(&std::fs::read(&path).map_err(|e| e.to_string())?).into_owned();
            let name = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
            put(&format!("{prefix}/{name}"), &clean(&text))?;
            n += 1;
        }
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(n)
}

/// The text files of a folder (not its subfolders), small enough to include.
fn files(dir: &Path) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<PathBuf> = read
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && std::fs::metadata(p).is_ok_and(|m| m.len() <= MAX_FILE))
        .filter(|p| p.file_name().is_some_and(|n| !n.to_string_lossy().starts_with('.')))
        .collect();
    out.sort();
    out
}

/// The app, Windows, the tools and how many downloads there are, in a few lines.
fn summary(m: &Manager) -> String {
    let tools = crate::video::status();
    let rows = m.list().unwrap_or_default();
    let count = |s: crate::store::State| rows.iter().filter(|r| r.item.state == s).count();
    use crate::store::State::*;
    let (running, queued) = m.activity();
    format!(
        "Ultimate Download Manager {}\nWindows: {}\nArchitecture: {}\nyt-dlp: {}\nFFmpeg: {}\nDownloads: {} in all, {} downloading ({} running now), {} queued ({} waiting), {} paused, {} failed, {} finished\nMade: {}\n",
        env!("CARGO_PKG_VERSION"),
        windows_version(),
        std::env::consts::ARCH,
        tools.ytdlp.as_deref().unwrap_or("not installed"),
        tools.ffmpeg.as_deref().unwrap_or("not installed"),
        rows.len(),
        count(Downloading),
        running,
        count(Queued),
        queued,
        count(Paused),
        count(Failed),
        count(Done),
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S %z"),
    )
}

/// The settings, with what is private taken out.
fn settings(m: &Manager) -> String {
    let mut s = serde_json::to_value(m.settings()).unwrap_or_default();
    let set = |v: &mut serde_json::Value, key: &str, to: serde_json::Value| {
        if let Some(o) = v.as_object_mut()
            && o.contains_key(key)
        {
            o.insert(key.to_owned(), to);
        }
    };
    let said = |v: &serde_json::Value, key: &str| v.get(key).and_then(|x| x.as_str()).is_some_and(|x| !x.trim().is_empty());
    // A proxy's login (user:pass@).
    if let Some(p) = s.get("proxy").and_then(|x| x.as_str()).map(str::to_owned) {
        let shown = match p.split_once("://").and_then(|(scheme, rest)| rest.split_once('@').map(|(_, host)| format!("{scheme}://***@{host}"))) {
            Some(hidden) => hidden,
            None => p,
        };
        set(&mut s, "proxy", shown.into());
    }
    let n = s.get("archive_passwords").and_then(|x| x.as_array()).map_or(0, Vec::len);
    set(&mut s, "archive_passwords", format!("({n} saved)").into());
    for key in ["reconnect_command", "update_repo"] {
        if said(&s, key) {
            set(&mut s, key, "(set)".into());
        }
    }
    // A feed's address can carry a private key: its site only.
    if let Some(feeds) = s.get_mut("feeds").and_then(|x| x.as_array_mut()) {
        for f in feeds {
            let host = f.get("url").and_then(|u| u.as_str()).and_then(|u| url::Url::parse(u).ok()).and_then(|u| u.host_str().map(str::to_owned));
            set(f, "url", host.unwrap_or_default().into());
        }
    }
    serde_json::to_string_pretty(&s).unwrap_or_default()
}

fn windows_version() -> String {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if let Ok(o) = std::process::Command::new("cmd").args(["/c", "ver"]).creation_flags(0x0800_0000).output() {
            let v = String::from_utf8_lossy(&o.stdout).trim().to_owned();
            if !v.is_empty() {
                return v;
            }
        }
    }
    std::env::consts::OS.to_owned()
}

/// `text` with every `from` (any case) replaced.
fn replace_ci(text: &str, from: &str, to: &str) -> String {
    if from.is_empty() {
        return text.to_owned();
    }
    let lower = text.to_lowercase();
    let needle = from.to_lowercase();
    // Lower-casing can change lengths outside ASCII: then a plain, case-sensitive replace.
    if lower.len() != text.len() {
        return text.replace(from, to);
    }
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(at) = lower[i..].find(&needle) {
        out.push_str(&text[i..i + at]);
        out.push_str(to);
        i += at + needle.len();
    }
    out.push_str(&text[i..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_replaced_whatever_their_case() {
        assert_eq!(replace_ci(r"C:\Users\Name\Downloads\a.zip", r"c:\users\name", "%USERPROFILE%"), r"%USERPROFILE%\Downloads\a.zip");
        assert_eq!(replace_ci("nothing here", "x:/y", "-"), "nothing here");
    }
}
