//! Look of the classic (2003-era) Steam / CS 1.6 server browser:
//! olive green panels, square corners, light/dark bevel strokes, small text,
//! yellow-ish selection.

use egui::{Color32, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, Visuals};

pub const BG: Color32 = Color32::from_rgb(0x4C, 0x58, 0x44); // window / panels
pub const BG_DARK: Color32 = Color32::from_rgb(0x3E, 0x46, 0x37); // lists, text fields
pub const BG_STRIPE: Color32 = Color32::from_rgb(0x44, 0x4E, 0x3C);
pub const BEVEL_LIGHT: Color32 = Color32::from_rgb(0x88, 0x91, 0x80);
pub const BEVEL_DARK: Color32 = Color32::from_rgb(0x28, 0x2E, 0x22);
pub const TEXT: Color32 = Color32::from_rgb(0xD8, 0xDE, 0xD3);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0xA0, 0xAA, 0x95);
pub const ACCENT: Color32 = Color32::from_rgb(0xC4, 0xB5, 0x50); // selected text, headings
pub const SELECTION: Color32 = Color32::from_rgb(0x95, 0x88, 0x31);
pub const HEADER_HOVER: Color32 = Color32::from_rgb(0x56, 0x63, 0x4C);
/// Scrollbar track, darker than lists and panels so the bar stands out.
const SCROLL_TRACK: Color32 = Color32::from_rgb(0x2E, 0x34, 0x29);
/// Scrollbar handle: at rest, hovered, dragged. Light enough to read against any track.
const SCROLL_HANDLE: Color32 = Color32::from_rgb(0x80, 0x8A, 0x75);
const SCROLL_HANDLE_HOVER: Color32 = Color32::from_rgb(0x9A, 0xA3, 0x8E);
const SCROLL_HANDLE_DRAG: Color32 = Color32::from_rgb(0xB4, 0xBB, 0xA8);

pub fn apply(ctx: &egui::Context) {
    let mut v = Visuals::dark();
    let square = CornerRadius::ZERO;

    v.override_text_color = Some(TEXT);
    v.panel_fill = BG;
    v.window_fill = BG;
    v.window_stroke = Stroke::new(1.0, BEVEL_LIGHT);
    v.window_corner_radius = square;
    v.window_shadow = Shadow::NONE;
    v.popup_shadow = Shadow::NONE;
    v.menu_corner_radius = square;
    v.extreme_bg_color = BG_DARK;
    v.faint_bg_color = BG_STRIPE;
    v.code_bg_color = BG_DARK;
    v.hyperlink_color = ACCENT;
    v.warn_fg_color = ACCENT;
    v.error_fg_color = Color32::from_rgb(0xE0, 0x70, 0x60);
    v.selection.bg_fill = SELECTION;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.striped = true;

    let w = &mut v.widgets;
    // Labels, separators, frames.
    w.noninteractive.bg_fill = BG;
    w.noninteractive.weak_bg_fill = BG;
    w.noninteractive.bg_stroke = Stroke::new(1.0, BEVEL_DARK);
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    // Buttons at rest: raised olive with a light edge.
    w.inactive.bg_fill = BG;
    w.inactive.weak_bg_fill = BG;
    w.inactive.bg_stroke = Stroke::new(1.0, BEVEL_LIGHT);
    w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    w.hovered.bg_fill = Color32::from_rgb(0x56, 0x63, 0x4C);
    w.hovered.weak_bg_fill = Color32::from_rgb(0x56, 0x63, 0x4C);
    w.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0xA8, 0xB0, 0x9E));
    w.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    // Pressed: sunken, dark edge.
    w.active.bg_fill = BG_DARK;
    w.active.weak_bg_fill = BG_DARK;
    w.active.bg_stroke = Stroke::new(1.0, BEVEL_DARK);
    w.active.fg_stroke = Stroke::new(1.0, ACCENT);
    w.open = w.active;
    for wv in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        wv.corner_radius = square;
        wv.expansion = 0.0;
    }

    ctx.set_visuals_of(egui::Theme::Dark, v.clone());
    ctx.set_visuals_of(egui::Theme::Light, v);
    ctx.set_theme(egui::Theme::Dark);

    ctx.all_styles_mut(|style| {
        // Small, dense text like the VGUI browser.
        style.text_styles = [
            (
                TextStyle::Small,
                FontId::new(10.5, FontFamily::Proportional),
            ),
            (TextStyle::Body, FontId::new(12.5, FontFamily::Proportional)),
            (
                TextStyle::Button,
                FontId::new(12.5, FontFamily::Proportional),
            ),
            (
                TextStyle::Heading,
                FontId::new(15.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Monospace,
                FontId::new(12.0, FontFamily::Monospace),
            ),
        ]
        .into();
        style.spacing.button_padding = egui::vec2(10.0, 3.0);
        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.window_margin = Margin::same(8);
        style.spacing.menu_margin = Margin::same(4);
        style.spacing.interact_size.y = 20.0;
        style.spacing.scroll.bar_width = 12.0;
        style.spacing.scroll.handle_min_length = 24.0;
        style.spacing.scroll.floating = false;
        style.spacing.scroll.foreground_color = false;
    });
}

/// High-contrast scrollbars for scroll areas inside `visuals`' Ui: a dark track and a light
/// handle. Scoped rather than global because egui also fills checkboxes with `bg_fill`,
/// and text fields with `extreme_bg_color`.
pub fn scrollbars(v: &mut Visuals) {
    v.extreme_bg_color = SCROLL_TRACK;
    v.widgets.inactive.bg_fill = SCROLL_HANDLE;
    v.widgets.hovered.bg_fill = SCROLL_HANDLE_HOVER;
    v.widgets.active.bg_fill = SCROLL_HANDLE_DRAG;
}

/// Sunken frame (dark fill, dark top-left / light bottom-right look) used for lists.
pub fn sunken() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_DARK)
        .stroke(Stroke::new(1.0, BEVEL_DARK))
        .inner_margin(Margin::same(1))
}
