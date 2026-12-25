//! What happens to a finished file: archives are unpacked (zip, tar, gz and xz by Ultimate Download Manager
//! itself; 7z and RAR with 7-Zip when it's installed), safely (no file lands outside the folder,
//! size and count limits stop archive bombs), and, when chosen, Microsoft Defender scans it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use udm_extract::{Format, Limits, Policy, Subfolder, volume_key};

use crate::manager::Manager;

/// Finished downloads still being scanned, unpacked or converted: the app doesn't close under
/// them (`finish`).
static WORKING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Work after a download is going on now.
pub fn working() -> bool {
    WORKING.load(std::sync::atomic::Ordering::SeqCst) > 0
}

/// Counts one piece of work for `working` while it lives.
struct Working;

impl Working {
    fn start() -> Working {
        WORKING.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Working
    }
}

impl Drop for Working {
    fn drop(&mut self) {
        WORKING.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

pub fn after_download(m: Arc<Manager>, path: PathBuf, password: Option<String>) {
    // A .torrent file (a browser's download of one): open it as a torrent, to pick its files.
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("torrent")) {
        m.show_torrent(&path);
        return;
    }
    let work = Working::start();
    tauri::async_runtime::spawn_blocking(move || {
        let _work = work;
        let s = m.settings();
        if s.sound {
            ding(&s.sound_file);
        }
        if !(s.scan_downloads && scan(&m, &path)) {
            open_by_itself(&s, &path);
        }
        if s.extract_archives {
            // The download's own password first, then the saved list.
            let mut passwords: Vec<String> = password.into_iter().collect();
            passwords.extend(s.archive_passwords.iter().filter(|p| !p.is_empty()).cloned());
            extract(&m, &path, s.delete_archives_after_extract, &passwords);
        }
    });
}

/// Open a finished file of a kind the person chose (Settings → When finished). Only kinds that
/// hold no program (`settings::OPENABLE`), whatever the settings file says.
pub fn open_by_itself(s: &crate::settings::Settings, path: &Path) {
    let kind = crate::store::category_of(&path.to_string_lossy());
    if crate::settings::OPENABLE.contains(&kind) && s.open_kinds.iter().any(|k| k == kind) {
        let _ = tauri_plugin_opener::open_path(path, None::<&str>);
    }
}

/// The volume to start from for `path` (itself, or a split archive's first volume beside it).
fn first_volume(path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    let Some(v) = volume_key(&name) else {
        return Some(path.to_owned());
    };
    if v.is_first() {
        return Some(path.to_owned());
    }
    let dir = path.parent()?;
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| {
        p.file_name()
            .and_then(|n| volume_key(&n.to_string_lossy()))
            .is_some_and(|o| o.base == v.base && o.kind == v.kind && o.is_first())
    })
}

/// Another volume of `path`'s set is still in the list, not finished: unpack when it is.
fn set_unfinished(m: &Manager, path: &Path) -> bool {
    let Some(v) = path.file_name().and_then(|n| volume_key(&n.to_string_lossy())) else {
        return false;
    };
    let Some(dir) = path.parent() else { return false };
    m.all_items().iter().any(|i| {
        i.state != crate::store::State::Done
            && Path::new(&i.dir) == dir
            && volume_key(&i.display_name()).is_some_and(|o| o.base.eq_ignore_ascii_case(&v.base) && o.kind == v.kind)
    })
}

/// Every volume of `first`'s set beside it.
fn volumes_of(first: &Path) -> Vec<PathBuf> {
    let Some(v) = first.file_name().and_then(|n| volume_key(&n.to_string_lossy())) else {
        return vec![first.to_owned()];
    };
    let Some(dir) = first.parent() else { return vec![first.to_owned()] };
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![first.to_owned()] };
    rd.flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.file_name()
                    .and_then(|n| volume_key(&n.to_string_lossy()))
                    .is_some_and(|o| o.base == v.base && o.kind == v.kind)
        })
        .collect()
}

/// Sets being unpacked now: two volumes finishing together start one unpack, not two.
fn unpacking() -> &'static std::sync::Mutex<std::collections::HashSet<PathBuf>> {
    static S: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<PathBuf>>> = std::sync::OnceLock::new();
    S.get_or_init(Default::default)
}

fn extract(m: &Arc<Manager>, path: &Path, delete_after: bool, passwords: &[String]) {
    if set_unfinished(m, path) {
        return;
    }
    let Some(archive) = first_volume(path) else {
        return;
    };
    if !unpacking().lock().unwrap().insert(archive.clone()) {
        return;
    }
    extract_set(m, &archive, delete_after, passwords);
    unpacking().lock().unwrap().remove(&archive);
}

fn extract_set(m: &Arc<Manager>, archive: &Path, delete_after: bool, passwords: &[String]) {
    let archive = archive.to_owned();
    if !matches!(Format::detect(&archive), Ok(Some(_))) {
        return;
    }
    let Some(dest) = archive.parent().map(Path::to_owned) else {
        return;
    };
    let size = std::fs::metadata(&archive).map(|x| x.len()).unwrap_or(0);
    let host = format!("file:///{}", archive.display());
    let name = archive.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // No password first; then each one, while the archive says it's the wrong one.
    let tries: Vec<Option<&String>> = std::iter::once(None).chain(passwords.iter().map(Some)).collect();
    let mut result = Err(udm_extract::Error::NeedsPassword);
    for pw in tries {
        let mut mark = |f: &Path| crate::manager::mark_of_the_web(f, &host, None);
        let mut policy = Policy {
            dest: dest.clone(),
            subfolder: Subfolder::Smart,
            password: pw.cloned(),
            limits: Limits::for_archive(size),
            tool: udm_extract::find_7zip(),
            on_file: &mut mark,
            cancel: None,
        };
        result = udm_extract::extract(&archive, &mut policy);
        if !matches!(result, Err(udm_extract::Error::NeedsPassword | udm_extract::Error::WrongPassword)) {
            break;
        }
    }
    match result {
        Ok(report) => {
            m.notify_pub(
                "Archive unpacked",
                &format!("{name}: {} files into {}", report.files, report.folder.display()),
            );
            if delete_after {
                for v in volumes_of(&archive) {
                    let _ = trash::delete(&v);
                }
            }
        }
        // A later volume isn't there yet: unpacked when it arrives.
        Err(udm_extract::Error::MissingVolume(_)) => {}
        Err(udm_extract::Error::NeedsPassword | udm_extract::Error::WrongPassword) => m.notify_pub(
            "Archive not unpacked",
            &format!("{name} needs a password: add it in the download's details, or to Settings → Archives"),
        ),
        Err(udm_extract::Error::NoTool) => m.notify_pub(
            "Archive not unpacked",
            &format!("{name}: 7z and RAR archives need 7-Zip (7-zip.org) installed"),
        ),
        Err(e) => m.notify_pub("Archive not unpacked", &format!("{name}: {e}")),
    }
}

/// Microsoft Defender's command-line scanner on one file: exit code 2 means it found a threat
/// (true).
fn scan(m: &Arc<Manager>, path: &Path) -> bool {
    let program = std::env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"))
        .join(r"Windows Defender\MpCmdRun.exe");
    if !program.is_file() {
        return false;
    }
    let mut cmd = std::process::Command::new(program);
    cmd.args(["-Scan", "-ScanType", "3", "-File"]).arg(path).arg("-DisableRemediation");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    if let Ok(out) = cmd.output()
        && out.status.code() == Some(2)
    {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        m.notify_pub("Threat found", &format!("Microsoft Defender flagged {name}. Don't open it."));
        return true;
    }
    false
}

/// A short sound (Settings → sound when a download finishes): the person's own .wav while it is
/// there, else Windows'.
fn ding(own: &str) {
    let own = PathBuf::from(own.trim());
    let wav = if own.is_file() {
        own
    } else {
        std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
            .join(r"Media\Windows Notify System Generic.wav")
    };
    if !wav.is_file() {
        return;
    }
    let mut cmd = std::process::Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(format!("(New-Object Media.SoundPlayer '{}').PlaySync()", wav.display().to_string().replace('\'', "''")));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let _ = cmd.spawn();
}

/// What a finished file can be converted to, with FFmpeg.
pub const PRESETS: [(&str, &str); 10] = [
    ("mp3", "Audio: MP3 (320 kbps)"),
    ("m4a", "Audio: M4A (AAC 256 kbps)"),
    ("flac", "Audio: FLAC (lossless)"),
    ("mp4-copy", "Video: MP4, same quality (quick, nothing encoded again)"),
    ("mp4", "Video: MP4 (H.264 + AAC, plays everywhere)"),
    ("mp4-720", "Video: MP4 720p (smaller, for phones)"),
    ("gif", "Animated GIF (first 15 s, 480 px wide)"),
    ("fit-10", "Make smaller: under 10 MB (Discord)"),
    ("fit-16", "Make smaller: under 16 MB (WhatsApp)"),
    ("fit-25", "Make smaller: under 25 MB (email)"),
];

/// Convert `input` with preset `preset`, beside it (a new file; the original stays). The new
/// path, or why it failed.
pub fn convert(input: &Path, preset: &str) -> Result<PathBuf, String> {
    let ffmpeg = crate::video::ffmpeg().ok_or("FFmpeg isn't installed yet: Settings → Video tools → Install")?;
    if let Some(mb) = preset.strip_prefix("fit-") {
        return shrink(&ffmpeg, input, mb.parse().map_err(|_| "Unknown conversion")?);
    }
    let (ext, args): (&str, Vec<&str>) = match preset {
        "mp4-copy" => ("mp4", vec!["-map", "0:v:0", "-map", "0:a?", "-c", "copy", "-movflags", "+faststart"]),
        "mp3" => ("mp3", vec!["-vn", "-c:a", "libmp3lame", "-b:a", "320k"]),
        "m4a" => ("m4a", vec!["-vn", "-c:a", "aac", "-b:a", "256k"]),
        "flac" => ("flac", vec!["-vn", "-c:a", "flac"]),
        // OpenH264, the H.264 encoder in the FFmpeg the app installs (that one has no libx264);
        // without rate control it keeps one quality, whatever the picture's size.
        "mp4" => ("mp4", vec!["-c:v", "libopenh264", "-rc_mode", "off", "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart"]),
        "mp4-720" => ("mp4", vec!["-vf", "scale=-2:'min(720,ih)'", "-c:v", "libopenh264", "-rc_mode", "off", "-c:a", "aac", "-b:a", "128k", "-movflags", "+faststart"]),
        "gif" => ("gif", vec!["-t", "15", "-vf", "fps=12,scale=480:-1:flags=lanczos", "-loop", "0"]),
        _ => return Err("Unknown conversion".into()),
    };
    let stem = input.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "converted".into());
    let dir = input.parent().ok_or("No folder")?;
    let suffix = if preset == "mp4-720" { " (720p)" } else { "" };
    let out = udm_engine::naming::unique_path(dir, &format!("{stem}{suffix}.{ext}"));
    encode(&ffmpeg, input, &args, &out)?;
    Ok(out)
}

/// Run FFmpeg from `input` to `out`; a failed one leaves nothing behind.
fn encode(ffmpeg: &Path, input: &Path, args: &[&str], out: &Path) -> Result<(), String> {
    let mut cmd = std::process::Command::new(ffmpeg);
    cmd.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-i"]).arg(input).args(args).arg(out);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let o = cmd.output().map_err(|e| format!("FFmpeg didn't start: {e}"))?;
    if !o.status.success() {
        let _ = std::fs::remove_file(out);
        let msg = String::from_utf8_lossy(&o.stderr);
        let line = msg.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("FFmpeg failed");
        return Err(format!("Conversion failed: {line}"));
    }
    Ok(())
}

/// A copy of a video or song under `mb` megabytes, beside it.
fn shrink(ffmpeg: &Path, input: &Path, mb: u64) -> Result<PathBuf, String> {
    let limit = mb * 1_000_000;
    if std::fs::metadata(input).map_err(|e| e.to_string())?.len() <= limit {
        return Err(format!("It's already under {mb} MB"));
    }
    // FFmpeg describes a file it's given no output for (and calls that an error).
    let mut cmd = std::process::Command::new(ffmpeg);
    cmd.args(["-hide_banner", "-nostdin", "-i"]).arg(input);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let about = cmd.output().map_err(|e| format!("FFmpeg didn't start: {e}"))?;
    let secs = duration_in(&String::from_utf8_lossy(&about.stderr)).ok_or("Its length can't be read, so it can't be fitted to a size")?;
    let video = crate::store::category_of(&input.to_string_lossy()) == "video";
    let stem = input.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "smaller".into());
    let out = udm_engine::naming::unique_path(
        input.parent().ok_or("No folder")?,
        &format!("{stem} (under {mb} MB).{}", if video { "mp4" } else { "m4a" }),
    );
    // An encoder lands near its target, not on it: a second try aims lower.
    for aim in [0.93, 0.75] {
        let (v, a) = rates((limit as f64 * aim) as u64, secs, video).ok_or(format!("It's too long to fit in {mb} MB"))?;
        let (vk, ak) = (format!("{v}k"), format!("{a}k"));
        let scale = format!("scale=-2:'min({},ih)'", height_for(v));
        let args: Vec<&str> = if video {
            vec!["-map", "0:v:0", "-map", "0:a:0?", "-vf", &scale, "-c:v", "libopenh264", "-rc_mode", "bitrate", "-b:v", &vk, "-c:a", "aac", "-ac", "2", "-b:a", &ak, "-movflags", "+faststart"]
        } else {
            vec!["-vn", "-c:a", "aac", "-b:a", &ak]
        };
        encode(ffmpeg, input, &args, &out)?;
        if std::fs::metadata(&out).is_ok_and(|m| m.len() <= limit) {
            return Ok(out);
        }
        let _ = std::fs::remove_file(&out);
    }
    Err(format!("It didn't fit in {mb} MB"))
}

/// The `Duration: 01:02:03.45` FFmpeg prints, in seconds.
fn duration_in(about: &str) -> Option<f64> {
    let t = about.split_once("Duration: ")?.1.split(',').next()?;
    let mut p = t.trim().split(':').map(|x| x.parse::<f64>().ok());
    let secs = p.next()?? * 3600.0 + p.next()?? * 60.0 + p.next()??;
    (secs > 0.0).then_some(secs)
}

/// The picture's and the sound's kbit/s for `bytes` over `secs`; None when too little to look
/// or sound like anything.
fn rates(bytes: u64, secs: f64, video: bool) -> Option<(u64, u64)> {
    let all = (bytes as f64 * 8.0 / secs / 1000.0) as u64;
    if !video {
        return (all >= 32).then(|| (0, all.min(256)));
    }
    let sound = if all > 800 { 128 } else { 64 };
    let picture = all.checked_sub(sound).filter(|v| *v >= 100)?;
    Some((picture, sound))
}

/// The tallest picture that still looks right at `kbit`/s.
fn height_for(kbit: u64) -> u32 {
    match kbit {
        2500.. => 1080,
        1000.. => 720,
        400.. => 480,
        _ => 360,
    }
}

/// Settings → Rules → Convert: a finished video or song from a matching site is converted (a
/// new file beside it), the original sent to the Recycle Bin when asked.
pub fn auto_convert(m: Arc<Manager>, item: &crate::store::Item, path: PathBuf) {
    let host = url::Url::parse(&item.url).ok().and_then(|u| u.host_str().map(str::to_ascii_lowercase)).unwrap_or_default();
    let category = crate::store::category_of(&path.to_string_lossy()).to_owned();
    let Some(rule) = m.settings().auto_convert.into_iter().find(|r| {
        r.enabled
            && (r.host.trim().is_empty() || host.contains(&r.host.trim().to_ascii_lowercase()))
            && (r.category.is_empty() || r.category == category)
            && matches!(category.as_str(), "video" | "music")
            // An MP4 is one already.
            && !(r.preset == "mp4-copy" && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp4")))
    }) else {
        return;
    };
    let work = Working::start();
    tauri::async_runtime::spawn_blocking(move || {
        let _work = work;
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match convert(&path, &rule.preset) {
            Ok(out) => {
                if rule.delete_original {
                    let _ = trash::delete(&path);
                }
                m.notify_pub(
                    "Converted",
                    &format!("{name} → {}", out.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
                );
            }
            Err(e) => m.notify_pub("Not converted", &format!("{name}: {e}")),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_a_size() {
        assert_eq!(duration_in("  Duration: 00:01:40.50, start: 0.0, bitrate: 5 kb/s"), Some(100.5));
        assert_eq!(duration_in("  Duration: N/A, start"), None);
        // 10 MB over 100 s is 800 kbit/s: 736 of picture, 64 of sound.
        assert_eq!(rates(10_000_000, 100.0, true), Some((736, 64)));
        assert_eq!(height_for(736), 480);
        // Two hours in 10 MB: no picture left, and barely any sound.
        assert_eq!(rates(10_000_000, 7200.0, true), None);
        assert_eq!(rates(10_000_000, 7200.0, false), None);
        assert_eq!(rates(10_000_000, 60.0, false), Some((0, 256)));
    }
}
