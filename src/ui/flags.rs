//! Country flags from the embedded atlas built by `tools/flags-gen` (flag-icons, MIT).

use std::collections::HashMap;

use egui::{Color32, Painter, Rect, Stroke, StrokeKind, TextureHandle, pos2, vec2};

use crate::geoip::Country;

static ATLAS_PNG: &[u8] = include_bytes!("../../assets/flags/atlas.png");
static CODES: &str = include_str!("../../assets/flags/codes.txt");

// Must match tools/flags-gen.
const CELL_W: f32 = 32.0;
const CELL_H: f32 = 24.0;
const PITCH_W: f32 = CELL_W + 2.0;
const PITCH_H: f32 = CELL_H + 2.0;
const COLUMNS: usize = 16;

/// On-screen flag size in points.
pub const SIZE: egui::Vec2 = vec2(16.0, 12.0);
const UNKNOWN_FILL: Color32 = Color32::from_gray(0x60);
const BORDER: Color32 = Color32::from_black_alpha(90);

pub struct Flags {
    texture: TextureHandle,
    /// Code → slot in the atlas.
    slots: HashMap<Country, usize>,
}

impl Flags {
    /// `None` if the embedded atlas cannot be decoded (flags are then not drawn).
    pub fn load(ctx: &egui::Context) -> Option<Self> {
        let img = image::load_from_memory_with_format(ATLAS_PNG, image::ImageFormat::Png)
            .inspect_err(|e| eprintln!("flags: cannot decode atlas: {e}"))
            .ok()?
            .to_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
        let texture = ctx.load_texture("flags", color, egui::TextureOptions::LINEAR);
        Some(Self {
            texture,
            slots: slots(CODES),
        })
    }

    /// Paint the flag of `country` centered on `center`. Countries without a flag get a grey box.
    pub fn paint(&self, painter: &Painter, center: egui::Pos2, country: Country) {
        let rect = Rect::from_center_size(center, SIZE);
        match self.slots.get(&country) {
            Some(&slot) => {
                painter.image(self.texture.id(), rect, self.uv(slot), Color32::WHITE);
            }
            None => {
                painter.rect_filled(rect, 0.0, UNKNOWN_FILL);
            }
        }
        painter.rect_stroke(rect, 0.0, Stroke::new(1.0, BORDER), StrokeKind::Inside);
    }

    /// Texture coordinates (0..1) of a slot.
    fn uv(&self, slot: usize) -> Rect {
        let [w, h] = self.texture.size().map(|v| v as f32);
        let (col, row) = ((slot % COLUMNS) as f32, (slot / COLUMNS) as f32);
        let (x, y) = (col * PITCH_W + 1.0, row * PITCH_H + 1.0);
        Rect::from_min_max(pos2(x / w, y / h), pos2((x + CELL_W) / w, (y + CELL_H) / h))
    }
}

fn slots(codes: &str) -> HashMap<Country, usize> {
    codes
        .lines()
        .enumerate()
        .filter_map(|(i, code)| Some((Country::from_code(code.trim())?, i)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_matches_code_list() {
        let n = CODES.lines().count();
        let img = image::load_from_memory_with_format(ATLAS_PNG, image::ImageFormat::Png).unwrap();
        assert_eq!(img.width() as f32, COLUMNS as f32 * PITCH_W);
        assert_eq!(img.height() as f32, n.div_ceil(COLUMNS) as f32 * PITCH_H);
        let slots = slots(CODES);
        assert_eq!(slots.len(), n);
        assert_eq!(slots[&Country::from_code("AD").unwrap()], 0);
    }

    #[test]
    fn common_server_countries_have_flags() {
        let slots = slots(CODES);
        for code in [
            "DE", "US", "FR", "NL", "RU", "BR", "AU", "SE", "PL", "RS", "XK",
        ] {
            assert!(
                slots.contains_key(&Country::from_code(code).unwrap()),
                "{code}"
            );
        }
    }
}
