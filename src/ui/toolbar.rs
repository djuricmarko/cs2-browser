//! Folder tabs above the list and the bottom button row, laid out like the classic
//! VGUI server browser.

use egui::{Align2, FontId, Response, RichText, Sense, Stroke, Ui, vec2};

use super::theme;
use crate::app::{BrowserApp, Tab};
use crate::filters::Filter;

const TAB_HEIGHT: f32 = 22.0;

/// Folder tabs: Internet | Favorites | History, search and settings on the right.
/// Drawn right on top of the list frame so the selected tab joins it.
pub fn tabs(app: &mut BrowserApp, ui: &mut Ui) {
    let before = app.tab;
    let mut selected_rect = None;
    let row = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        for (tab, label) in [
            (Tab::All, "Internet".to_owned()),
            (
                Tab::Favorites,
                format!("Favorites ({})", app.favorites.len()),
            ),
            (Tab::History, format!("History ({})", app.history.len())),
        ] {
            let selected = app.tab == tab;
            let resp = folder_tab(ui, &label, selected);
            if selected {
                selected_rect = Some(resp.rect);
            }
            if resp.clicked() {
                app.tab = tab;
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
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
    if app.tab != before {
        app.invalidate_view();
    }

    // Base line under the tabs; the selected tab paints over it to look attached.
    let r = row.response.rect;
    let y = r.bottom() - 0.5;
    let p = ui.painter();
    p.line_segment(
        [
            egui::pos2(r.left(), y),
            egui::pos2(ui.max_rect().right(), y),
        ],
        Stroke::new(1.0, theme::BEVEL_LIGHT),
    );
    if let Some(sel) = selected_rect {
        p.line_segment(
            [
                egui::pos2(sel.left() + 1.0, y),
                egui::pos2(sel.right() - 1.0, y),
            ],
            Stroke::new(1.0, theme::BG),
        );
    }
}

fn folder_tab(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let font = FontId::proportional(12.5);
    let color = if selected {
        theme::TEXT
    } else {
        theme::TEXT_DIM
    };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, color);
    let width = (galley.size().x + 26.0).max(74.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, TAB_HEIGHT), Sense::click());

    // Unselected tabs sit a little lower and darker, behind the selected one.
    let r = if selected {
        rect
    } else {
        rect.with_min_y(rect.min.y + 2.0)
    };
    let fill = match (selected, resp.hovered()) {
        (true, _) => theme::BG,
        (false, true) => theme::BG_STRIPE,
        (false, false) => theme::BG_DARK,
    };
    let p = ui.painter();
    p.rect_filled(r, 0.0, fill);
    let light = Stroke::new(1.0, theme::BEVEL_LIGHT);
    let dark = Stroke::new(1.0, theme::BEVEL_DARK);
    p.line_segment([r.left_bottom(), r.left_top()], light);
    p.line_segment([r.left_top(), r.right_top()], light);
    p.line_segment([r.right_top(), r.right_bottom()], dark);
    p.galley(
        egui::pos2(r.left() + 8.0, r.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    resp
}

/// Bottom row: [Change filters]  filter summary …  [Quick refresh] [Refresh all] [Connect]
pub fn buttons(app: &mut BrowserApp, ui: &mut Ui) {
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

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let connect = ui.add_enabled(app.selected.is_some(), egui::Button::new("Connect"));
            if connect.clicked()
                && let Some(addr) = app.selected
            {
                app.connect(addr);
            }
            if app.fetching {
                if ui
                    .button("Stop refresh")
                    .on_hover_text("Stop querying servers")
                    .clicked()
                {
                    app.stop_refresh();
                }
            } else if ui
                .button("Refresh all")
                .on_hover_text("Fetch the list from Steam and query every server")
                .clicked()
            {
                app.refresh();
            }
            if ui
                .add_enabled(!app.view.is_empty(), egui::Button::new("Quick refresh"))
                .on_hover_text("Query the servers in this list again, without fetching a new list")
                .clicked()
            {
                app.quick_refresh();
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

            // Whatever space is left: what the list shows, like "is not empty; has no password;".
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(
                    egui::Label::new(RichText::new(summary(app)).color(theme::TEXT_DIM)).truncate(),
                );
            });
        });
    });
    ui.add_space(4.0);
}

/// "Internet: 2596 servers; is not empty; has no password;"
fn summary(app: &BrowserApp) -> String {
    let scope = match app.tab {
        Tab::All => "Internet",
        Tab::Favorites => "Favorites",
        Tab::History => "History",
    };
    let mut text = format!("{scope}: {} servers;", app.view.len());
    let f = &app.config.filter;
    if !f.text.trim().is_empty() {
        text += &format!(" matches \"{}\";", f.text.trim());
    }
    if app.tab == Tab::All {
        for part in describe(f) {
            text += " ";
            text += &part;
            text += ";";
        }
    }
    text
}

fn describe(f: &Filter) -> Vec<String> {
    let mut out = Vec::new();
    if !f.map.trim().is_empty() {
        out.push(format!("map {}", f.map.trim()));
    }
    if !f.game_modes.is_empty() {
        let names: Vec<&str> = f.game_modes.iter().map(|m| m.label()).collect();
        out.push(format!("mode {}", names.join("/")));
    }
    if !f.countries.is_empty() {
        let codes: Vec<&str> = f.countries.iter().map(|c| c.code()).collect();
        out.push(format!("country {}", codes.join("/")));
    }
    if f.max_ping > 0 {
        out.push(format!("latency < {}", f.max_ping));
    }
    if f.vac_only {
        out.push("secure".into());
    }
    if f.hide_full {
        out.push("is not full".into());
    }
    if f.hide_empty {
        out.push("is not empty".into());
    }
    if f.hide_bots_only {
        out.push("not bots only".into());
    }
    if f.hide_password {
        out.push("has no password".into());
    }
    if f.hide_unresponsive {
        out.push("answers queries".into());
    }
    if !f.tags.trim().is_empty() {
        let verb = if f.tags_exclude {
            "without tags"
        } else {
            "tags"
        };
        out.push(format!("{verb} {}", f.tags.trim()));
    }
    out
}

/// Fixed-width label, right-aligned like the VGUI filter labels ("Map [____]").
pub fn right_aligned_label(ui: &mut Ui, text: &str, width: f32) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, ui.spacing().interact_size.y), Sense::hover());
    ui.painter().text(
        rect.right_center(),
        Align2::RIGHT_CENTER,
        text,
        egui::TextStyle::Body.resolve(ui.style()),
        theme::TEXT,
    );
    response
}
