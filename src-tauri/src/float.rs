//! The floating window: a small bubble that stays on top of other windows and shows how fast
//! downloads come in. Dragged anywhere; a click opens the list of what is downloading (pause,
//! resume); links and .torrent files dropped on it are added. On or off in Settings → App and in
//! the tray menu.

use tauri::{AppHandle, Manager as _, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "float";
/// The bubble's size (logical pixels); the page grows the window when its list opens.
const W: f64 = 236.0;
const H: f64 = 52.0;

/// Show or close the floating window to match the setting. On its own thread: Windows freezes the
/// app when a command opens a window itself.
pub fn apply(app: &AppHandle, on: bool) {
    let app = app.clone();
    std::thread::spawn(move || match (on, app.get_webview_window(LABEL)) {
        (true, None) => {
            if let Err(e) = build(&app) {
                tracing::warn!(target: "udm", "floating window: {e}");
            }
        }
        (false, Some(w)) => {
            let _ = w.close();
        }
        _ => {}
    });
}

fn build(app: &AppHandle) -> Result<(), String> {
    // Near the bottom right of the main screen, above the taskbar; the page moves it to where the
    // person last left it.
    let (x, y) = app
        .primary_monitor()
        .ok()
        .flatten()
        .map(|m| {
            let scale = m.scale_factor();
            let size = m.size().to_logical::<f64>(scale);
            (size.width - W - 24.0, size.height - H - 96.0)
        })
        .unwrap_or((40.0, 40.0));
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .initialization_script("window.__UDM_FLOAT__ = true;")
        .title("Ultimate Download Manager")
        .inner_size(W, H)
        .position(x, y)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}
