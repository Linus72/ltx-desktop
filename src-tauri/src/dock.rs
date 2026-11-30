use tauri::AppHandle;

const ICON_SVG: &str = include_str!("../../assets/icon/app-icon.svg");
const ORIGINAL_ACCENT: &str = "#C8FF2E";
const INK: &str = "#0B0D0F";

pub fn parse_hex(s: &str) -> Option<String> {
    let t = s.trim().trim_start_matches('#');
    (t.len() == 6 && t.chars().all(|c| c.is_ascii_hexdigit())).then(|| format!("#{}", t.to_uppercase()))
}

fn glyph_for(accent: &str) -> &'static str {
    let h = accent.trim_start_matches('#');
    let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0) as f64 / 255.0;
    let lin = |v: f64| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let l = 0.2126 * lin(c(0)) + 0.7152 * lin(c(2)) + 0.0722 * lin(c(4));
    if l > 0.35 {
        INK
    } else {
        "#FFFFFF"
    }
}

pub fn icon_png(accent: &str, size: u32) -> Option<Vec<u8>> {
    let svg = ICON_SVG.replace(ORIGINAL_ACCENT, accent).replace(INK, glyph_for(accent));
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size)?;
    let scale = size as f32 / tree.size().width();
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    pixmap.encode_png().ok()
}

pub fn apply(app: &AppHandle, accent: Option<&str>) {
    let png = accent
        .and_then(parse_hex)
        .filter(|a| !a.eq_ignore_ascii_case(ORIGINAL_ACCENT))
        .and_then(|a| icon_png(&a, 512));
    #[cfg(target_os = "macos")]
    {
        let _ = app.run_on_main_thread(move || set_dock_icon(png.as_deref()));
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, png);
    }
}

#[cfg(target_os = "macos")]
fn set_dock_icon(png: Option<&[u8]>) {
    use objc2::{AllocAnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;
    let Some(mtm) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(mtm);
    match png {
        Some(bytes) => {
            let data = NSData::with_bytes(bytes);
            if let Some(img) = NSImage::initWithData(NSImage::alloc(), &data) {
                unsafe { app.setApplicationIconImage(Some(&img)) };
            }
        }
        None => unsafe { app.setApplicationIconImage(None) },
    }
}
