//! Filter area shown above the bottom buttons when "Change filters" is on, laid out
//! like the classic browser: a tags row, then fields and checkboxes.

use super::theme;
use super::toolbar::right_aligned_label;
use crate::app::{BrowserApp, Tab};
use crate::filters::Filter;

/// Latency choices offered in the combo box (0 = no limit).
const LATENCIES: [u32; 7] = [0, 50, 100, 150, 250, 350, 600];
/// Tags offered by "Add common tags…".
const COMMON_TAGS: [&str; 12] = [
    "secure",
    "competitive",
    "casual",
    "deathmatch",
    "retake",
    "1v1",
    "awp",
    "surf",
    "bhop",
    "kz",
    "128tick",
    "ffa",
];
const LABEL_WIDTH: f32 = 64.0;
const FIELD_WIDTH: f32 = 150.0;

pub fn show(app: &mut BrowserApp, ui: &mut egui::Ui) {
    let only_search = app.tab != Tab::All;
    let f = &mut app.config.filter;
    let before = f.clone();

    ui.add_space(6.0);
    ui.add_enabled_ui(!only_search, |ui| {
        tags_row(ui, f);
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(2.0);
        fields(ui, f);
    });
    if only_search {
        ui.label(
            egui::RichText::new("Only the search applies in this tab.")
                .color(theme::TEXT_DIM)
                .small(),
        );
    }
    ui.add_space(4.0);

    if *f != before {
        app.config_changed();
    }
}

/// `Tags [include ▾] [_______________________] [Add common tags…]`
fn tags_row(ui: &mut egui::Ui, f: &mut Filter) {
    ui.horizontal(|ui| {
        ui.label("Tags");
        egui::ComboBox::from_id_salt("tags_mode")
            .width(80.0)
            .selected_text(if f.tags_exclude { "exclude" } else { "include" })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut f.tags_exclude, false, "include");
                ui.selectable_value(&mut f.tags_exclude, true, "exclude");
            });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.menu_button("Add common tags…", |ui| {
                for tag in COMMON_TAGS {
                    if ui.button(tag).clicked() {
                        add_tag(&mut f.tags, tag);
                        ui.close();
                    }
                }
            });
            ui.add(
                egui::TextEdit::singleline(&mut f.tags)
                    .hint_text("competitive, 128tick")
                    .desired_width(ui.available_width()),
            );
        });
    });
}

/// Map / Latency / Anti-cheat on the left, checkboxes on the right.
fn fields(ui: &mut egui::Ui, f: &mut Filter) {
    ui.horizontal_top(|ui| {
        egui::Grid::new("filter_fields")
            .striped(false)
            .num_columns(4)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                right_aligned_label(ui, "Map", LABEL_WIDTH);
                // Sized explicitly: inside a grid the cell width from the last frame would win.
                ui.add_sized(
                    [FIELD_WIDTH, ui.spacing().interact_size.y],
                    egui::TextEdit::singleline(&mut f.map).hint_text("de_dust2"),
                );
                right_aligned_label(ui, "Latency", LABEL_WIDTH);
                egui::ComboBox::from_id_salt("latency")
                    .width(FIELD_WIDTH)
                    .selected_text(latency_text(f.max_ping))
                    .show_ui(ui, |ui| {
                        for ms in LATENCIES {
                            ui.selectable_value(&mut f.max_ping, ms, latency_text(ms));
                        }
                    });
                ui.end_row();

                ui.label("");
                ui.label("");
                right_aligned_label(ui, "Anti-cheat", LABEL_WIDTH);
                egui::ComboBox::from_id_salt("anticheat")
                    .width(FIELD_WIDTH)
                    .selected_text(if f.vac_only { "Secure" } else { "<All>" })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut f.vac_only, false, "<All>");
                        ui.selectable_value(&mut f.vac_only, true, "Secure");
                    });
                ui.end_row();
            });

        ui.add_space(24.0);
        ui.vertical(|ui| {
            ui.checkbox(&mut f.hide_full, "Server not full");
            ui.checkbox(&mut f.hide_empty, "Has users playing");
            ui.checkbox(&mut f.hide_password, "Is not password protected");
        });
        ui.add_space(16.0);
        ui.vertical(|ui| {
            ui.checkbox(&mut f.hide_bots_only, "Not bots only");
            ui.checkbox(&mut f.hide_unresponsive, "Answers queries");
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            if ui.button("Reset").clicked() {
                // The search box is not part of this panel: keep it.
                *f = Filter {
                    text: f.text.clone(),
                    ..Default::default()
                };
            }
        });
    });
}

fn latency_text(ms: u32) -> String {
    if ms == 0 {
        "<All>".into()
    } else {
        format!("< {ms} ms")
    }
}

/// Append `tag` to a comma-separated list unless it is already there.
fn add_tag(tags: &mut String, tag: &str) {
    let present = tags.split(',').any(|t| t.trim().eq_ignore_ascii_case(tag));
    if present {
        return;
    }
    let trimmed = tags.trim_end().trim_end_matches(',').trim_end().len();
    tags.truncate(trimmed);
    if !tags.is_empty() {
        tags.push_str(", ");
    }
    tags.push_str(tag);
}

#[cfg(test)]
mod tests {
    use super::add_tag;

    #[test]
    fn add_tag_appends_once() {
        let mut t = String::new();
        add_tag(&mut t, "secure");
        assert_eq!(t, "secure");
        add_tag(&mut t, "kz");
        assert_eq!(t, "secure, kz");
        add_tag(&mut t, "KZ");
        assert_eq!(t, "secure, kz");
        let mut t = "awp, ".to_owned();
        add_tag(&mut t, "surf");
        assert_eq!(t, "awp, surf");
    }
}
