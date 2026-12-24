//! A download's picture for its cover in the main window: the finished file's own (the thumbnail
//! Explorer shows for a video, a photo, a PDF), else the picture its video page gave.

use std::path::PathBuf;

use base64::Engine as _;

use crate::store::{Item, State};

/// The largest picture taken from a page.
const MAX_BYTES: usize = 4 << 20;

/// A `data:` URL, or None: the window draws a cover for the file's type.
pub async fn of(item: Item) -> Option<String> {
    if item.state == State::Done
        && let Some(path) = item.file.as_ref().map(PathBuf::from).filter(|p| p.is_file())
        && let Ok(Some(png)) = tauri::async_runtime::spawn_blocking(move || shell::thumbnail(&path)).await
    {
        return Some(data_url("image/png", &png));
    }
    if item.kind != "video" {
        return None;
    }
    let opts: crate::video::VideoOpts = serde_json::from_str(item.options.as_deref()?).ok()?;
    fetch(&opts.thumbnail?).await
}

fn data_url(mime: &str, bytes: &[u8]) -> String {
    format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// Through the same adapter and proxy as the downloads.
async fn fetch(url: &str) -> Option<String> {
    if !url.starts_with("https://") {
        return None;
    }
    let mut r = crate::scheduler::client(url, crate::manager::BROWSER_AGENT)
        .ok()?
        .get(url)
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    let mime = picture_type(r.headers().get("content-type")?.to_str().ok()?)?;
    let mut bytes = Vec::new();
    while let Some(chunk) = r.chunk().await.ok()? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > MAX_BYTES {
            return None;
        }
    }
    Some(data_url(mime, &bytes))
}

fn picture_type(header: &str) -> Option<&'static str> {
    let kind = header.split(';').next().unwrap_or_default().trim();
    ["image/jpeg", "image/png", "image/webp", "image/avif", "image/gif"].into_iter().find(|m| m.eq_ignore_ascii_case(kind))
}

#[cfg(windows)]
mod shell {
    use std::path::Path;

    use windows::Win32::Foundation::SIZE;
    use windows::Win32::Graphics::Gdi::{BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW, HBITMAP, ReleaseDC};
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_THUMBNAILONLY};
    use windows::core::HSTRING;

    /// Fits a cover at 200% scaling.
    const SIDE: i32 = 480;

    /// The file's thumbnail as PNG; None when Windows has none for its type (only an icon).
    pub fn thumbnail(path: &Path) -> Option<Vec<u8>> {
        // SAFETY: COM is started and ended on this thread, and every object made in between is
        // released before it ends (`image` holds the only one, in its own scope).
        unsafe {
            let started = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let out = image(path);
            if started {
                CoUninitialize();
            }
            out
        }
    }

    unsafe fn image(path: &Path) -> Option<Vec<u8>> {
        unsafe {
            let item: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
            let bitmap = item.GetImage(SIZE { cx: SIDE, cy: SIDE }, SIIGBF_THUMBNAILONLY).ok()?;
            let out = png(bitmap);
            let _ = DeleteObject(bitmap.into());
            out
        }
    }

    unsafe fn png(bitmap: HBITMAP) -> Option<Vec<u8>> {
        let mut b = BITMAP::default();
        // SAFETY: `b` and `pixels` are as large as the sizes given with them.
        let (w, h, pixels) = unsafe {
            if GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some((&raw mut b).cast())) == 0 {
                return None;
            }
            let (w, h) = (b.bmWidth, b.bmHeight.abs());
            if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) {
                return None;
            }
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    // Negative: the top row first.
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut pixels = vec![0u8; w as usize * h as usize * 4];
            let dc = GetDC(None);
            let rows = GetDIBits(dc, bitmap, 0, h as u32, Some(pixels.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
            ReleaseDC(None, dc);
            if rows == 0 {
                return None;
            }
            (w as u32, h as u32, pixels)
        };
        let rgb: Vec<u8> = pixels.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.write_header().ok()?.write_image_data(&rgb).ok()?;
        Some(out)
    }
}

#[cfg(not(windows))]
mod shell {
    pub fn thumbnail(_: &std::path::Path) -> Option<Vec<u8>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pictures_a_page_can_show_safely() {
        assert_eq!(picture_type("image/JPEG; charset=x"), Some("image/jpeg"));
        assert_eq!(picture_type("image/svg+xml"), None);
        assert_eq!(picture_type("text/html"), None);
    }

    #[cfg(windows)]
    #[test]
    fn a_picture_has_a_thumbnail_and_a_text_file_has_none() {
        let icon = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("icons").join("icon.png");
        let png = shell::thumbnail(&icon).expect("a thumbnail");
        assert!(png.starts_with(b"\x89PNG"));
        let none = std::env::temp_dir().join(format!("udm-cover-{}.udmnothing", std::process::id()));
        std::fs::write(&none, b"x").unwrap();
        assert!(shell::thumbnail(&none).is_none());
        let _ = std::fs::remove_file(&none);
    }
}
