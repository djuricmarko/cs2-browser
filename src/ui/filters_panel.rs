//! Filter area shown above the bottom buttons when "Change filters" is on, laid out
//! like the classic browser: a tags row, then fields and checkboxes.

use super::theme;
use super::toolbar::right_aligned_label;
use crate::app::{BrowserApp, Tab};
use crate::filters::Filter;
use crate::geoip::Country;
use crate::modes::GameMode;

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
    let countries = country_counts(app.servers.iter().filter_map(|s| s.country));
    let f = &mut app.config.filter;
    let before = f.clone();

    ui.add_space(6.0);
    ui.add_enabled_ui(!only_search, |ui| {
        tags_row(ui, f);
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(2.0);
        fields(ui, f, &countries);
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
fn fields(ui: &mut egui::Ui, f: &mut Filter, countries: &[(Country, usize)]) {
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

                right_aligned_label(ui, "Game mode", LABEL_WIDTH).on_hover_text(
                    "Guessed from the map prefix, the server tags and the server name: \
                     some servers may be missed or listed under several modes.",
                );
                game_mode_combo(ui, f);
                right_aligned_label(ui, "Anti-cheat", LABEL_WIDTH);
                egui::ComboBox::from_id_salt("anticheat")
                    .width(FIELD_WIDTH)
                    .selected_text(if f.vac_only { "Secure" } else { "<All>" })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut f.vac_only, false, "<All>");
                        ui.selectable_value(&mut f.vac_only, true, "Secure");
                    });
                ui.end_row();

                right_aligned_label(ui, "Country", LABEL_WIDTH)
                    .on_hover_text("From an offline GeoIP table: hosting providers may be off.");
                country_combo(ui, f, countries);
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

/// Multi-select combo: stays open while boxes are ticked.
fn game_mode_combo(ui: &mut egui::Ui, f: &mut Filter) {
    egui::ComboBox::from_id_salt("game_mode")
        .width(FIELD_WIDTH)
        .selected_text(modes_text(&f.game_modes))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(f.game_modes.is_empty(), "<All>")
                .clicked()
            {
                f.game_modes.clear();
            }
            for mode in GameMode::ALL {
                let mut on = f.game_modes.contains(&mode);
                if ui.checkbox(&mut on, mode.label()).changed() {
                    toggle_mode(&mut f.game_modes, mode, on);
                }
            }
        });
}

/// Multi-select of the countries present in the list, with server counts.
fn country_combo(ui: &mut egui::Ui, f: &mut Filter, countries: &[(Country, usize)]) {
    egui::ComboBox::from_id_salt("country")
        .width(FIELD_WIDTH)
        .height(320.0)
        .selected_text(countries_text(&f.countries))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(f.countries.is_empty(), "<All>")
                .clicked()
            {
                f.countries.clear();
            }
            // Selected countries stay listed even when no server is in them right now.
            let missing = f
                .countries
                .iter()
                .filter(|c| !countries.iter().any(|(k, _)| k == *c))
                .map(|&c| (c, 0));
            let mut rows: Vec<(Country, usize)> =
                countries.iter().copied().chain(missing).collect();
            rows.sort_by(|a, b| a.0.name().cmp(b.0.name()));
            for (country, count) in rows {
                let mut on = f.countries.contains(&country);
                let label = format!("{} ({count})", country.name());
                if ui.checkbox(&mut on, label).changed() {
                    if on {
                        f.countries.push(country);
                        f.countries.sort();
                    } else {
                        f.countries.retain(|&c| c != country);
                    }
                }
            }
        });
}

fn country_counts(countries: impl Iterator<Item = Country>) -> Vec<(Country, usize)> {
    let mut counts = std::collections::HashMap::new();
    for c in countries {
        *counts.entry(c).or_insert(0) += 1;
    }
    counts.into_iter().collect()
}

fn countries_text(countries: &[Country]) -> String {
    match countries {
        [] => "<All>".into(),
        [a] => a.name().into(),
        [a, b] => format!("{a}, {b}"),
        _ => format!("{} countries", countries.len()),
    }
}

/// Add or remove `mode`, keeping the list in `GameMode::ALL` order.
fn toggle_mode(modes: &mut Vec<GameMode>, mode: GameMode, on: bool) {
    *modes = GameMode::ALL
        .into_iter()
        .filter(|&m| if m == mode { on } else { modes.contains(&m) })
        .collect();
}

fn modes_text(modes: &[GameMode]) -> String {
    match modes {
        [] => "<All>".into(),
        [a] => a.label().into(),
        [a, b] => format!("{}, {}", a.label(), b.label()),
        _ => format!("{} modes", modes.len()),
    }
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
    use super::{GameMode, add_tag, modes_text, toggle_mode};

    #[test]
    fn toggle_mode_keeps_order() {
        let mut m = Vec::new();
        toggle_mode(&mut m, GameMode::Kz, true);
        toggle_mode(&mut m, GameMode::Surf, true);
        assert_eq!(m, vec![GameMode::Surf, GameMode::Kz]);
        assert_eq!(modes_text(&m), "Surf, KZ");
        toggle_mode(&mut m, GameMode::Surf, false);
        assert_eq!(m, vec![GameMode::Kz]);
        assert_eq!(modes_text(&[]), "<All>");
    }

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
