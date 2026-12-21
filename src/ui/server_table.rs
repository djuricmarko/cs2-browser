use egui::{Align2, Color32, FontId, Response, RichText, Sense, Stroke, Ui, vec2};
use egui_extras::{Column, TableBuilder};

use super::{icons, theme};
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

/// Dense rows like the VGUI list.
const ROW_HEIGHT: f32 = 17.0;
const HEADER_HEIGHT: f32 = 18.0;
const TEXT_SIZE: f32 = 12.0;
const SMALL_SIZE: f32 = 11.0;
/// Left padding inside text cells (columns have no gap between them).
const PAD: f32 = 4.0;
const ICON_COL: f32 = 18.0;
const FLAG_COL: f32 = 22.0;
const FULL_COLOR: Color32 = Color32::from_rgb(0xD0, 0x80, 0x60);
const SHIELD_FILL: Color32 = Color32::from_rgb(0x5E, 0x74, 0x4A);

pub fn show(app: &mut BrowserApp, ui: &mut Ui) {
    let mut actions = Vec::new();
    let mut sort_click = None;
    let mut visible = Vec::new();
    let sort = app.config.sort;
    theme::scrollbars(ui.visuals_mut());

    // Scroll sideways instead of clipping columns when the window is narrow
    // (e.g. minimum size with the details panel open).
    egui::ScrollArea::horizontal()
        .id_salt("servers_hscroll")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            // Columns touch, like the VGUI list; cells add their own padding.
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            // Hide the column lines in the body; they still show while hovering a resize handle.
            ui.visuals_mut().widgets.noninteractive.bg_stroke = Stroke::NONE;

            TableBuilder::new(ui)
                .striped(false)
                .resizable(true)
                .sense(Sense::click())
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::exact(ICON_COL)) // favorite
                .column(Column::exact(ICON_COL)) // password
                .column(Column::exact(ICON_COL)) // VAC
                .column(Column::exact(FLAG_COL)) // country
                .column(
                    Column::remainder()
                        .at_least(200.0)
                        .clip(true)
                        .resizable(false),
                ) // name: always fills the leftover width
                .column(Column::initial(84.0).at_least(60.0)) // players
                .column(Column::initial(130.0).at_least(70.0).clip(true)) // map
                .column(Column::initial(62.0).at_least(50.0)) // latency
                .column(Column::initial(150.0).at_least(40.0).clip(true)) // tags
                .header(HEADER_HEIGHT, |mut h| {
                    h.col(|ui| {
                        header_icon(ui, "Favorite", |p, c| {
                            p.text(
                                c,
                                Align2::CENTER_CENTER,
                                "★",
                                FontId::proportional(11.0),
                                theme::TEXT,
                            );
                        });
                    });
                    h.col(|ui| {
                        header_icon(ui, "Password protected", |p, c| {
                            icons::lock(p, c, theme::TEXT)
                        });
                    });
                    h.col(|ui| {
                        header_icon(ui, "VAC secured", |p, c| {
                            icons::shield(p, c, SHIELD_FILL, theme::TEXT)
                        });
                    });
                    h.col(|ui| {
                        let state = (sort.column == SortColumn::Country).then_some(sort.ascending);
                        if sortable_header_icon(ui, "Country", state, |p, c| {
                            icons::globe(p, c, theme::TEXT)
                        })
                        .clicked()
                        {
                            sort_click = Some(SortColumn::Country);
                        }
                    });
                    for (title, col) in [
                        ("Servers", SortColumn::Name),
                        ("Players", SortColumn::Players),
                        ("Map", SortColumn::Map),
                        ("Latency", SortColumn::Ping),
                    ] {
                        h.col(|ui| {
                            let state = (sort.column == col).then_some(sort.ascending);
                            if header_cell(ui, title, Some(state)).clicked() {
                                sort_click = Some(col);
                            }
                        });
                    }
                    h.col(|ui| {
                        header_cell(ui, "Tags", None);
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
                                ui.centered_and_justified(|ui| {
                                    ui.label(
                                        RichText::new(star).size(TEXT_SIZE).color(theme::ACCENT),
                                    );
                                });
                            }
                        });
                        row.col(|ui| {
                            if s.password == Some(true) {
                                let c = ui.max_rect().center();
                                icons::lock(ui.painter(), c, theme::TEXT_DIM);
                            }
                        });
                        row.col(|ui| {
                            if s.vac {
                                let c = ui.max_rect().center();
                                icons::shield(ui.painter(), c, SHIELD_FILL, theme::TEXT_DIM);
                            }
                        });
                        row.col(|ui| {
                            if let (Some(country), Some(flags)) = (s.country, &app.flags) {
                                let rect = ui.max_rect();
                                flags.paint(ui.painter(), rect.center(), country);
                                let hover =
                                    egui::Rect::from_center_size(rect.center(), super::flags::SIZE);
                                ui.interact(hover, ui.id().with(addr), Sense::hover())
                                    .on_hover_text(format!("{} ({country})", country.name()));
                            }
                        });
                        row.col(|ui| {
                            ui.add_space(PAD);
                            let mut name = RichText::new(&s.name).size(TEXT_SIZE);
                            if s.status == QueryStatus::Failed {
                                name = name.weak();
                            }
                            ui.add(egui::Label::new(name).truncate().selectable(false));
                        });
                        row.col(|ui| {
                            ui.add_space(PAD);
                            let mut text = format!("{} / {}", s.humans(), s.max_players);
                            if s.bots > 0 {
                                text += &format!(" (+{})", s.bots);
                            }
                            let mut rt = RichText::new(text).size(TEXT_SIZE);
                            if s.is_full() {
                                rt = rt.color(FULL_COLOR);
                            }
                            ui.label(rt);
                        });
                        row.col(|ui| {
                            ui.add_space(PAD);
                            ui.add(
                                egui::Label::new(RichText::new(&s.map).size(TEXT_SIZE))
                                    .truncate()
                                    .selectable(false),
                            );
                        });
                        row.col(|ui| {
                            ui.add_space(PAD);
                            match (s.status, s.ping_ms) {
                                (_, Some(p)) => {
                                    ui.label(
                                        RichText::new(p.to_string())
                                            .size(TEXT_SIZE)
                                            .color(super::ping_color(p)),
                                    );
                                }
                                (QueryStatus::Failed, None) => {
                                    ui.label(RichText::new("—").size(TEXT_SIZE).weak())
                                        .on_hover_text("Server does not answer queries");
                                }
                                _ => {
                                    ui.label(RichText::new("…").size(TEXT_SIZE).weak());
                                }
                            }
                        });
                        row.col(|ui| {
                            ui.add_space(PAD);
                            ui.add(
                                egui::Label::new(RichText::new(&s.tags).size(SMALL_SIZE).weak())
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
    if app.view.is_empty() {
        // Keep the header visible and explain the empty list below it.
        empty_state(app, ui);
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

/// Flat column header with a bevel edge, left-aligned title and an optional sort arrow.
/// `sort`: `None` = not sortable, `Some(None)` = sortable, `Some(Some(asc))` = sorted by this.
fn header_cell(ui: &mut Ui, title: &str, sort: Option<Option<bool>>) -> Response {
    let sense = if sort.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(ui.available_size(), sense);
    header_background(ui, rect, sort.is_some() && resp.hovered());
    let p = ui.painter();
    p.text(
        rect.left_center() + vec2(PAD, 0.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(SMALL_SIZE),
        theme::TEXT,
    );
    if let Some(Some(ascending)) = sort {
        icons::sort_arrow(
            p,
            rect.right_center() - vec2(8.0, 0.0),
            ascending,
            theme::TEXT,
        );
    }
    resp
}

fn header_icon(ui: &mut Ui, hint: &str, paint: impl FnOnce(&egui::Painter, egui::Pos2)) {
    let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    header_background(ui, rect, false);
    paint(ui.painter(), rect.center());
    resp.on_hover_text(hint);
}

/// Icon header that sorts its column on click; shows the sort arrow when active.
fn sortable_header_icon(
    ui: &mut Ui,
    hint: &str,
    sorted: Option<bool>,
    paint: impl FnOnce(&egui::Painter, egui::Pos2),
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click());
    header_background(ui, rect, resp.hovered());
    let center = match sorted {
        // Little room in an icon column: nudge the icon left of the arrow.
        Some(ascending) => {
            icons::sort_arrow(
                ui.painter(),
                rect.right_center() - vec2(4.0, 0.0),
                ascending,
                theme::TEXT,
            );
            rect.center() - vec2(3.0, 0.0)
        }
        None => rect.center(),
    };
    paint(ui.painter(), center);
    resp.on_hover_text(format!("{hint} (click to sort)"))
}

fn header_background(ui: &Ui, rect: egui::Rect, hovered: bool) {
    let p = ui.painter();
    let fill = if hovered {
        theme::HEADER_HOVER
    } else {
        theme::BG
    };
    p.rect_filled(rect, 0.0, fill);
    let light = Stroke::new(1.0, theme::BEVEL_LIGHT);
    let dark = Stroke::new(1.0, theme::BEVEL_DARK);
    p.line_segment([rect.left_top(), rect.right_top()], light);
    p.line_segment([rect.left_top(), rect.left_bottom()], light);
    p.line_segment([rect.right_top(), rect.right_bottom()], dark);
    p.line_segment([rect.left_bottom(), rect.right_bottom()], dark);
}

fn empty_state(app: &mut BrowserApp, ui: &mut Ui) {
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
