use egui::{Color32, RichText, Sense};
use egui_extras::{Column, TableBuilder};

use crate::app::{BrowserApp, Tab};
use crate::filters::SortColumn;
use crate::model::{Addr, QueryStatus};

enum Action {
    Select(Addr),
    Connect(Addr),
    ToggleFavorite(Addr),
    Watch(Addr, bool),
    CopyAddr(String),
}

const ROW_HEIGHT: f32 = 22.0;
/// Emoji glyphs are drawn at ~80% size, so icon columns use a larger size to stay legible.
const ICON_SIZE: f32 = 15.0;

pub fn show(app: &mut BrowserApp, ui: &mut egui::Ui) {
    if app.view.is_empty() {
        empty_state(app, ui);
        return;
    }

    let mut actions = Vec::new();
    let mut sort_click = None;
    let mut visible = Vec::new();

    // Scroll sideways instead of clipping columns when the window is narrow
    // (e.g. minimum size with the details panel open).
    egui::ScrollArea::horizontal()
        .id_salt("servers_hscroll")
        .auto_shrink(false)
        .show(ui, |ui| {
            TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .sense(Sense::click())
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::exact(22.0)) // ★
                .column(Column::exact(22.0)) // 🔒
                .column(Column::exact(34.0)) // VAC
                .column(
                    Column::remainder()
                        .at_least(200.0)
                        .clip(true)
                        .resizable(false),
                ) // name: always fills the leftover width
                .column(Column::initial(90.0).at_least(70.0)) // players
                .column(Column::initial(130.0).at_least(80.0).clip(true)) // map
                .column(Column::initial(60.0).at_least(50.0)) // ping
                .column(Column::initial(170.0).at_least(60.0).clip(true)) // tags
                .header(22.0, |mut h| {
                    h.col(|ui| {
                        ui.label("★");
                    });
                    h.col(|ui| {
                        ui.label(RichText::new("🔒").size(ICON_SIZE));
                    });
                    h.col(|ui| {
                        ui.label("VAC");
                    });
                    for (title, col) in [
                        ("Servers", SortColumn::Name),
                        ("Players", SortColumn::Players),
                        ("Map", SortColumn::Map),
                        ("Ping", SortColumn::Ping),
                    ] {
                        h.col(|ui| {
                            let sort = app.config.sort;
                            let arrow = match (sort.column == col, sort.ascending) {
                                (true, true) => " ⏶",
                                (true, false) => " ⏷",
                                _ => "",
                            };
                            // Raised, full-width column header like the classic VGUI list.
                            let header = egui::Button::new(format!("{title}{arrow}"))
                                .min_size(egui::vec2(ui.available_width(), 20.0));
                            if ui.add(header).clicked() {
                                sort_click = Some(col);
                            }
                        });
                    }
                    h.col(|ui| {
                        ui.label("Tags");
                    });
                })
                .body(|body| {
                    body.rows(ROW_HEIGHT, app.view.len(), |mut row| {
                        let s = &app.servers[app.view[row.index()]];
                        let addr = s.addr;
                        visible.push(addr);
                        let fav = app.favorite(addr);
                        let watching = fav.is_some_and(|f| f.notify_on_slot);
                        row.set_selected(app.selected == Some(addr));

                        row.col(|ui| {
                            if fav.is_some() {
                                let star = if watching { "🔔" } else { "★" };
                                ui.label(
                                    RichText::new(star)
                                        .size(ICON_SIZE)
                                        .color(super::theme::ACCENT),
                                );
                            }
                        });
                        row.col(|ui| {
                            if s.password == Some(true) {
                                ui.label(RichText::new("🔒").size(ICON_SIZE));
                            }
                        });
                        row.col(|ui| {
                            if s.vac {
                                ui.label(RichText::new("VAC").small().weak());
                            }
                        });
                        row.col(|ui| {
                            let mut name = RichText::new(&s.name);
                            if s.status == QueryStatus::Failed {
                                name = name.weak();
                            }
                            ui.add(egui::Label::new(name).truncate().selectable(false));
                        });
                        row.col(|ui| {
                            let mut text = format!("{}/{}", s.humans(), s.max_players);
                            if s.bots > 0 {
                                text += &format!(" (+{})", s.bots);
                            }
                            let mut rt = RichText::new(text);
                            if s.is_full() {
                                rt = rt.color(Color32::from_rgb(0xD0, 0x80, 0x60));
                            }
                            ui.label(rt);
                        });
                        row.col(|ui| {
                            ui.add(egui::Label::new(&s.map).truncate().selectable(false));
                        });
                        row.col(|ui| match (s.status, s.ping_ms) {
                            (_, Some(p)) => {
                                ui.label(RichText::new(p.to_string()).color(super::ping_color(p)));
                            }
                            (QueryStatus::Failed, None) => {
                                ui.label(RichText::new("—").weak())
                                    .on_hover_text("Server does not answer queries");
                            }
                            _ => {
                                ui.label(RichText::new("…").weak());
                            }
                        });
                        row.col(|ui| {
                            ui.add(
                                egui::Label::new(RichText::new(&s.tags).small().weak())
                                    .truncate()
                                    .selectable(false),
                            );
                        });

                        let resp = row.response();
                        if resp.double_clicked() {
                            actions.push(Action::Connect(addr));
                        } else if resp.clicked() {
                            actions.push(Action::Select(addr));
                        }
                        let connect_text = s.connect_addr().to_string();
                        resp.context_menu(|ui| {
                            if ui.button("Connect").clicked() {
                                actions.push(Action::Connect(addr));
                                ui.close();
                            }
                            let fav_label = if fav.is_some() {
                                "Remove from favorites"
                            } else {
                                "Add to favorites"
                            };
                            if ui.button(fav_label).clicked() {
                                actions.push(Action::ToggleFavorite(addr));
                                ui.close();
                            }
                            let watch_label = if watching {
                                "Stop watching for a slot"
                            } else {
                                "Notify when a slot opens"
                            };
                            if ui.button(watch_label).clicked() {
                                actions.push(Action::Watch(addr, !watching));
                                ui.close();
                            }
                            if ui.button("Copy IP").clicked() {
                                actions.push(Action::CopyAddr(connect_text.clone()));
                                ui.close();
                            }
                        });
                    });
                });
        });

    app.visible_rows = visible;
    if let Some(col) = sort_click {
        app.config.sort.click(col);
        app.config_changed();
    }
    for a in actions {
        match a {
            Action::Select(addr) => app.select(addr),
            Action::Connect(addr) => {
                app.select(addr);
                app.connect(addr);
            }
            Action::ToggleFavorite(addr) => app.toggle_favorite(addr),
            Action::Watch(addr, on) => app.set_watch(addr, on),
            Action::CopyAddr(text) => {
                ui.ctx().copy_text(text.clone());
                app.set_status(format!("Copied: {text}"));
            }
        }
    }
}

fn empty_state(app: &mut BrowserApp, ui: &mut egui::Ui) {
    app.visible_rows.clear();
    ui.centered_and_justified(|ui| {
        let text = match app.tab {
            Tab::Favorites if app.favorites.is_empty() => {
                "No favorites yet. Right-click a server → \"Add to favorites\"."
            }
            Tab::History if app.history.is_empty() => "You have not connected to any server yet.",
            _ if app.fetching && app.servers.is_empty() => "Fetching server list…",
            _ if app.servers.is_empty() => "No servers. Click \"Refresh all\".",
            _ => "No servers match the filters.",
        };
        ui.label(RichText::new(text).weak());
    });
}
