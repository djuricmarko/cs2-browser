//! Font fallbacks so server names with symbols, CJK, Thai etc. do not render as boxes.
//!
//! egui's built-in proportional fonts (Ubuntu-Light, NotoEmoji, emoji-icon-font) only
//! cover Latin, Greek, Cyrillic and some emoji. We append, in order:
//! 1. Hack (already bundled by egui) for box drawing, blocks, arrows and shapes.
//! 2. Fonts found on the system for dingbats, CJK, Thai, Arabic, Hebrew...
//!
//! System fonts can be tens of megabytes, so they are loaded on a background thread
//! and installed when ready; until then the built-in fonts are used.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use egui::{FontData, FontDefinitions, FontFamily};

/// Install the bundled fallback now and system fallbacks once they are loaded.
pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(with_fallbacks(Vec::new()));

    let ctx = ctx.clone();
    let spawned = std::thread::Builder::new()
        .name("font-loader".into())
        .spawn(move || {
            let fonts = load_system_fonts();
            if !fonts.is_empty() {
                ctx.set_fonts(with_fallbacks(fonts));
                ctx.request_repaint();
            }
        });
    if let Err(e) = spawned {
        eprintln!("font loader thread failed to start: {e}");
    }
}

fn with_fallbacks(system: Vec<(String, FontData)>) -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    let mut fallbacks = vec!["Hack".to_owned()];
    for (name, data) in system {
        defs.font_data.insert(name.clone(), Arc::new(data));
        fallbacks.push(name);
    }
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        let list = defs.families.entry(family).or_default();
        for name in &fallbacks {
            if !list.contains(name) {
                list.push(name.clone());
            }
        }
    }
    defs
}

fn load_system_fonts() -> Vec<(String, FontData)> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (path, index) in candidates() {
        if !seen.insert((path.clone(), index)) {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let mut data = FontData::from_owned(bytes);
        data.index = index;
        out.push((format!("system:{}#{index}", path.display()), data));
    }
    out
}

/// Fallback font files, most general first. Missing files are skipped.
#[cfg(target_os = "windows")]
fn candidates() -> Vec<(PathBuf, u32)> {
    let dir = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("Fonts");
    [
        ("segoeui.ttf", 0),  // Latin ext., Arabic, Hebrew
        ("seguisym.ttf", 0), // dingbats, math, misc symbols
        ("msyh.ttc", 0),     // Chinese + kana
        ("YuGothR.ttc", 0),  // Japanese
        ("malgun.ttf", 0),   // Korean
        ("LeelawUI.ttf", 0), // Thai
        ("tahoma.ttf", 0),
    ]
    .into_iter()
    .map(|(f, i)| (dir.join(f), i))
    .collect()
}

#[cfg(target_os = "macos")]
fn candidates() -> Vec<(PathBuf, u32)> {
    [
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        "/System/Library/Fonts/Apple Symbols.ttf",
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "/System/Library/Fonts/AppleSDGothicNeo.ttc",
        "/System/Library/Fonts/Supplemental/Thonburi.ttc",
    ]
    .into_iter()
    .map(|p| (PathBuf::from(p), 0))
    .collect()
}

/// Ask fontconfig for the best font per script, since paths differ between distros.
#[cfg(all(unix, not(target_os = "macos")))]
fn candidates() -> Vec<(PathBuf, u32)> {
    const PATTERNS: &[&str] = &[
        "DejaVu Sans",
        "Noto Sans Symbols",
        "Noto Sans Symbols 2",
        "sans-serif:lang=zh-cn",
        "sans-serif:lang=ja",
        "sans-serif:lang=ko",
        "sans-serif:lang=th",
        "sans-serif:lang=ar",
        "sans-serif:lang=he",
        "Noto Sans Math",
    ];
    PATTERNS
        .iter()
        .filter_map(|pattern| {
            let out = std::process::Command::new("fc-match")
                .args(["--format=%{file}\n%{index}", pattern])
                .output()
                .ok()?;
            let text = String::from_utf8(out.stdout).ok()?;
            let (file, index) = text.split_once('\n')?;
            Some((PathBuf::from(file), index.trim().parse().unwrap_or(0)))
        })
        .filter(|(path, _)| {
            // Bitmap / Type 1 fonts cannot be parsed by egui.
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "ttf" | "otf" | "ttc" | "otc"
            )
        })
        .collect()
}

#[cfg(not(any(unix, target_os = "windows")))]
fn candidates() -> Vec<(PathBuf, u32)> {
    Vec::new()
}
