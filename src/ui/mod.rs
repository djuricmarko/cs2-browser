pub mod details_panel;
pub mod filters_panel;
pub mod flags;
pub mod fonts;
pub mod icons;
pub mod onboarding;
pub mod server_table;
pub mod settings;
pub mod theme;
pub mod toolbar;

use egui::{Align2, Color32, RichText};

use crate::app::BrowserApp;

pub fn show(app: &mut BrowserApp, ui: &mut egui::Ui) {
    let status = egui::Panel::bottom("status")
        .show_separator_line(false)
        .show(ui, |ui| status_bar(app, ui));
    let buttons = egui::Panel::bottom("buttons")
        .show_separator_line(false)
        .show(ui, |ui| toolbar::buttons(app, ui));
    // Keep toasts above the bottom bars so they never cover Refresh / Connect.
    let mut toast_offset = status.response.rect.height() + buttons.response.rect.height() + 8.0;
    if app.show_filters {
        let filters = egui::Panel::bottom("filters")
            .show_separator_line(false)
            .show(ui, |ui| filters_panel::show(app, ui));
        toast_offset += filters.response.rect.height();
    }
    if app.selected.is_some() {
        egui::Panel::right("details")
            .resizable(true)
            .default_size(340.0)
            .min_size(260.0)
            .show(ui, |ui| details_panel::show(app, ui));
    }
    egui::CentralPanel::default().show(ui, |ui| {
        // Tabs sit right on top of the list frame, like folder tabs.
        ui.spacing_mut().item_spacing.y = 0.0;
        toolbar::tabs(app, ui);
        theme::sunken().show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            server_table::show(app, ui);
        });
    });

    let ctx = ui.ctx().clone();
    settings::show(app, &ctx);
    password_prompt(app, &ctx);
    toasts(app, &ctx, toast_offset);
}

fn status_bar(app: &BrowserApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        let total = app.servers.len();
        let text = if app.fetching {
            match app.progress {
                Some((done, total)) => format!("Refreshing servers… {done} of {total}"),
                None => "Refreshing server list…".to_owned(),
            }
        } else {
            let mut text = format!("{total} servers total");
            if let Some(t) = app.last_refresh {
                text += &format!(" · list refreshed {} s ago", t.elapsed().as_secs());
            }
            text
        };
        ui.label(RichText::new(text).small().color(theme::TEXT_DIM));
        if let Some(e) = &app.list_error {
            ui.separator();
            ui.label(
                RichText::new(e)
                    .small()
                    .color(Color32::from_rgb(0xE0, 0x70, 0x60)),
            );
        }
        if let Some((msg, _)) = &app.status {
            ui.separator();
            ui.label(RichText::new(msg).small());
        }
    });
}

fn password_prompt(app: &mut BrowserApp, ctx: &egui::Context) {
    let Some(prompt) = app.password_prompt.as_mut() else {
        return;
    };
    let mut open = true;
    let mut submit = false;
    egui::Window::new("Server password")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .open(&mut open)
        .show(ctx, |ui| {
            ui.label("This server is password protected.");
            let r = ui.add(egui::TextEdit::singleline(&mut prompt.password).password(true));
            r.request_focus();
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                submit = true;
            }
            if ui.button("Connect").clicked() {
                submit = true;
            }
        });
    if submit {
        let p = app.password_prompt.take().unwrap();
        app.connect_with(p.addr, Some(p.password));
    } else if !open {
        app.password_prompt = None;
    }
}

fn toasts(app: &mut BrowserApp, ctx: &egui::Context, toast_offset: f32) {
    if app.toasts.is_empty() {
        return;
    }
    let mut connect = None;
    let mut dismiss = None;
    egui::Area::new(egui::Id::new("toasts"))
        .anchor(Align2::RIGHT_BOTTOM, [-12.0, -toast_offset])
        .show(ctx, |ui| {
            for (i, t) in app.toasts.iter().enumerate() {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_max_width(320.0);
                    ui.label(RichText::new(&t.text).color(theme::ACCENT));
                    ui.horizontal(|ui| {
                        if ui.button("Connect").clicked() {
                            connect = Some((i, t.addr));
                        }
                        if ui.button("Close").clicked() {
                            dismiss = Some(i);
                        }
                    });
                });
                ui.add_space(6.0);
            }
        });
    if let Some((i, addr)) = connect {
        app.toasts.remove(i);
        app.connect(addr);
    } else if let Some(i) = dismiss {
        app.toasts.remove(i);
    }
}

/// Ping color, muted to fit the olive palette: good / ok / bad.
pub fn ping_color(ping: u32) -> Color32 {
    match ping {
        0..60 => theme::TEXT,
        60..120 => theme::ACCENT,
        _ => Color32::from_rgb(0xD0, 0x80, 0x60),
    }
}
