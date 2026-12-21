use egui::{Color32, RichText};
use egui_extras::{Column, TableBuilder};

use crate::app::BrowserApp;
use crate::model::QueryStatus;

pub fn show(app: &mut BrowserApp, ui: &mut egui::Ui) {
    let Some(addr) = app.selected else { return };
    let Some(s) = app.server(addr).cloned() else {
        app.selected = None;
        return;
    };
    let fav = app.favorite(addr).cloned();

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        // Close button first so a long name can never push it out of the panel.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("🗙").on_hover_text("Close").clicked() {
                app.selected = None;
                app.details = None;
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                // Truncated names show the full text on hover.
                ui.add(
                    egui::Label::new(RichText::new(&s.name).heading().color(super::theme::ACCENT))
                        .truncate(),
                );
            });
        });
    });
    if app.selected.is_none() {
        return;
    }

    egui::Grid::new("info")
        .num_columns(2)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            ui.label("Address");
            ui.label(RichText::new(s.connect_addr().to_string()).monospace());
            ui.end_row();
            ui.label("Country");
            match s.country {
                Some(c) => {
                    ui.horizontal(|ui| {
                        if let Some(flags) = &app.flags {
                            let (rect, _) =
                                ui.allocate_exact_size(super::flags::SIZE, egui::Sense::hover());
                            flags.paint(ui.painter(), rect.center(), c);
                        }
                        ui.label(format!("{} ({c})", c.name()));
                    });
                }
                None => {
                    ui.label(RichText::new("Unknown").weak());
                }
            }
            ui.end_row();
            ui.label("Map");
            ui.label(&s.map);
            ui.end_row();
            ui.label("Players");
            ui.label(format!(
                "{}/{} (bots: {})",
                s.humans(),
                s.max_players,
                s.bots
            ));
            ui.end_row();
            ui.label("Ping");
            match (s.status, s.ping_ms) {
                (_, Some(p)) => {
                    ui.label(RichText::new(format!("{p} ms")).color(super::ping_color(p)))
                }
                (QueryStatus::Failed, _) => ui.label(
                    RichText::new("not responding").color(Color32::from_rgb(0xD0, 0x80, 0x60)),
                ),
                _ => ui.label("…"),
            };
            ui.end_row();
            ui.label("Password");
            ui.label(match s.password {
                Some(true) => "yes",
                Some(false) => "no",
                None => "?",
            });
            ui.end_row();
            ui.label("VAC");
            ui.label(if s.vac { "yes" } else { "no" });
            ui.end_row();
            if !s.version.is_empty() {
                ui.label("Version");
                ui.label(&s.version);
                ui.end_row();
            }
            if !s.tags.is_empty() {
                ui.label("Tags");
                ui.add(egui::Label::new(RichText::new(&s.tags).small()).wrap());
                ui.end_row();
            }
        });

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let connect =
            egui::Button::new(RichText::new("Connect").size(14.0)).min_size([140.0, 32.0].into());
        if ui.add(connect).clicked() {
            app.connect(addr);
        }
        let star = if fav.is_some() {
            "★ Unfavorite"
        } else {
            "☆ Favorite"
        };
        if ui
            .add(egui::Button::new(star).min_size([0.0, 32.0].into()))
            .clicked()
        {
            app.toggle_favorite(addr);
        }
    });

    ui.add_space(4.0);
    let mut watching = fav.as_ref().is_some_and(|f| f.notify_on_slot);
    if ui
        .checkbox(&mut watching, "Notify me when a slot opens")
        .on_hover_text("Adds the server to favorites and checks it every few seconds")
        .changed()
    {
        app.set_watch(addr, watching);
    }
    if let Some(f) = app.favorite(addr).filter(|f| f.notify_on_slot).cloned() {
        ui.horizontal(|ui| {
            ui.label("Minimum free slots:");
            let mut n = f.min_free_slots;
            if ui.add(egui::DragValue::new(&mut n).range(1..=10)).changed() {
                app.set_min_free_slots(addr, n);
            }
        });
    }

    ui.separator();
    let Some(details) = app.details.as_ref().filter(|d| d.addr == addr) else {
        return;
    };

    match &details.players {
        None => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Loading players…");
            });
        }
        Some(Err(e)) => {
            ui.label(RichText::new(format!("Players unavailable: {e}")).weak());
        }
        Some(Ok(players)) => {
            ui.strong(format!("Players ({})", players.len()));
            if players.is_empty() {
                ui.label(RichText::new("No players.").weak());
            } else {
                let mut sorted = players.clone();
                sorted.sort_by_key(|p| std::cmp::Reverse(p.score));
                let height = (sorted.len() as f32 * 20.0 + 24.0).min(ui.available_height() * 0.6);
                ui.push_id("players", |ui| {
                    super::theme::scrollbars(ui.visuals_mut());
                    TableBuilder::new(ui)
                        .striped(true)
                        .max_scroll_height(height)
                        .column(Column::remainder().clip(true))
                        .column(Column::exact(50.0))
                        .column(Column::exact(70.0))
                        .header(20.0, |mut h| {
                            h.col(|ui| {
                                ui.strong("Name");
                            });
                            h.col(|ui| {
                                ui.strong("Score");
                            });
                            h.col(|ui| {
                                ui.strong("Time");
                            });
                        })
                        .body(|body| {
                            body.rows(20.0, sorted.len(), |mut row| {
                                let p = &sorted[row.index()];
                                row.col(|ui| {
                                    let name = if p.name.is_empty() {
                                        "(connecting)"
                                    } else {
                                        &p.name
                                    };
                                    ui.add(egui::Label::new(name).truncate());
                                });
                                row.col(|ui| {
                                    ui.label(p.score.to_string());
                                });
                                row.col(|ui| {
                                    ui.label(format_duration(p.duration_secs));
                                });
                            });
                        });
                });
            }
        }
    }

    ui.add_space(6.0);
    let rules_title = match &details.rules {
        Some(Ok(r)) => format!("Rules ({})", r.len()),
        _ => "Rules".to_owned(),
    };
    egui::CollapsingHeader::new(rules_title)
        .id_salt("rules")
        .show(ui, |ui| {
            super::theme::scrollbars(ui.visuals_mut());
            match &details.rules {
                None => {
                    ui.spinner();
                }
                Some(Ok(rules)) if !rules.is_empty() => {
                    egui::ScrollArea::vertical()
                        .id_salt("rules_scroll")
                        .max_height(240.0)
                        .show(ui, |ui| {
                            egui::Grid::new("rules_grid")
                                .striped(true)
                                .num_columns(2)
                                .show(ui, |ui| {
                                    for r in rules {
                                        ui.label(RichText::new(&r.name).monospace().small());
                                        ui.label(RichText::new(&r.value).monospace().small());
                                        ui.end_row();
                                    }
                                });
                        });
                }
                _ => {
                    ui.label(RichText::new("This server does not share its rules.").weak());
                }
            }
        });
}

fn format_duration(secs: f32) -> String {
    let s = secs.max(0.0) as u64;
    let (h, m, s) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}
