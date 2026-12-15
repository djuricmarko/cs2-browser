//! Top tab strip and bottom button row, laid out like the classic server browser.

use egui::{RichText, Stroke};

use super::theme;
use crate::app::{BrowserApp, Tab};

/// Tabs on top: Internet | Favorites | History, settings on the right.
pub fn tabs(app: &mut BrowserApp, ui: &mut egui::Ui) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let before = app.tab;
        for (tab, label) in [
            (Tab::All, "Internet".to_owned()),
            (
                Tab::Favorites,
                format!("Favorites ({})", app.favorites.len()),
            ),
            (Tab::History, format!("History ({})", app.history.len())),
        ] {
            let selected = app.tab == tab;
            let text = if selected {
                RichText::new(label).color(theme::ACCENT)
            } else {
                RichText::new(label).color(theme::TEXT_DIM)
            };
            let button = egui::Button::new(text)
                .fill(if selected { theme::BG } else { theme::BG_DARK })
                .stroke(Stroke::new(
                    1.0,
                    if selected {
                        theme::BEVEL_LIGHT
                    } else {
                        theme::BEVEL_DARK
                    },
                ))
                .min_size(egui::vec2(96.0, 22.0));
            if ui.add(button).clicked() {
                app.tab = tab;
            }
        }
        if app.tab != before {
            app.invalidate_view();
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Settings").clicked() {
                app.settings_draft = Some(app.config.clone());
            }
            let search = ui.add(
                egui::TextEdit::singleline(&mut app.config.filter.text)
                    .hint_text("Search (name or IP)")
                    .desired_width(200.0),
            );
            if search.changed() {
                app.config_changed();
            }
        });
    });
    ui.add_space(2.0);
}

/// Bottom row: [Change filters]  status …  [Refresh all] [Connect]
pub fn buttons(app: &mut BrowserApp, ui: &mut egui::Ui) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let filters_label = if app.show_filters {
            "Hide filters"
        } else {
            "Change filters"
        };
        if ui.button(filters_label).clicked() {
            app.show_filters = !app.show_filters;
        }
        if app.tab == Tab::History
            && !app.history.is_empty()
            && ui.button("Clear history").clicked()
        {
            app.clear_history();
        }

        let scope = match app.tab {
            Tab::All => "Internet",
            Tab::Favorites => "Favorites",
            Tab::History => "History",
        };
        let filtered = if app.config.filter != Default::default() {
            " (filtered)"
        } else {
            ""
        };
        ui.label(
            RichText::new(format!("{scope}: {} servers{filtered}", app.view.len()))
                .color(theme::TEXT_DIM),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let connect = ui.add_enabled(app.selected.is_some(), egui::Button::new("Connect"));
            if connect.clicked()
                && let Some(addr) = app.selected
            {
                app.connect(addr);
            }
            let refresh_label = if app.fetching {
                "Refreshing…"
            } else {
                "Refresh all"
            };
            if ui
                .button(refresh_label)
                .on_hover_text("Fetch the list from Steam and query every server")
                .clicked()
            {
                app.refresh();
            }
            if let Some((done, total)) = app.progress {
                let frac = if total == 0 {
                    1.0
                } else {
                    done as f32 / total as f32
                };
                ui.add(
                    egui::ProgressBar::new(frac)
                        .desired_width(150.0)
                        .corner_radius(0)
                        .fill(theme::SELECTION)
                        .text(format!("{done}/{total}")),
                );
            } else if app.fetching {
                ui.spinner();
            }
        });
    });
    ui.add_space(2.0);
}
