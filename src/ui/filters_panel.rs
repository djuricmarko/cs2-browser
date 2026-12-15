//! Filter area shown above the bottom buttons when "Change filters" is on,
//! like the classic browser's filter panel.

use super::theme;
use crate::app::{BrowserApp, Tab};
use crate::filters::Filter;

pub fn show(app: &mut BrowserApp, ui: &mut egui::Ui) {
    ui.add_space(6.0);
    if app.tab != Tab::All {
        ui.label(
            egui::RichText::new("Only the search applies in this tab.")
                .color(theme::TEXT_DIM)
                .small(),
        );
    }

    let f = &mut app.config.filter;
    let before = f.clone();

    ui.horizontal_top(|ui| {
        // Left column: text fields.
        egui::Grid::new("filter_fields")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                ui.label("Map");
                ui.add(
                    egui::TextEdit::singleline(&mut f.map)
                        .hint_text("de_dust2")
                        .desired_width(160.0),
                );
                ui.end_row();
                ui.label("Tags");
                ui.add(
                    egui::TextEdit::singleline(&mut f.tags)
                        .hint_text("competitive, 128tick")
                        .desired_width(160.0),
                );
                ui.end_row();
                ui.label("Ping");
                ui.add(
                    egui::DragValue::new(&mut f.max_ping)
                        .range(0..=999)
                        .speed(5)
                        .custom_formatter(|v, _| {
                            if v == 0.0 {
                                "< all >".into()
                            } else {
                                format!("< {v} ms")
                            }
                        }),
                );
                ui.end_row();
            });

        ui.add_space(24.0);
        // Middle and right columns: checkboxes.
        ui.vertical(|ui| {
            ui.checkbox(&mut f.hide_empty, "Has users playing");
            ui.checkbox(&mut f.hide_full, "Server not full");
            ui.checkbox(&mut f.hide_bots_only, "Not bots only");
        });
        ui.add_space(16.0);
        ui.vertical(|ui| {
            ui.checkbox(&mut f.hide_password, "Not password protected");
            ui.checkbox(&mut f.vac_only, "Anti-cheat (VAC)");
            ui.checkbox(&mut f.hide_unresponsive, "Answers queries");
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            if ui.button("Reset").clicked() {
                *f = Filter {
                    text: f.text.clone(),
                    ..Default::default()
                };
            }
        });
    });
    ui.add_space(6.0);

    if *f != before {
        app.config_changed();
    }
}
