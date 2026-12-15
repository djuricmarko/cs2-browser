use egui::{Color32, RichText};

use crate::app::BrowserApp;

/// First start: ask for a Steam Web API key and check it before saving.
pub fn show(app: &mut BrowserApp, ui: &mut egui::Ui) {
    let mut check = None;
    egui::CentralPanel::default().show(ui, |ui| {
        let Some(o) = app.onboarding.as_mut() else {
            return;
        };
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.2);
            ui.heading(RichText::new("CS2 Server Browser").size(28.0).strong());
            ui.add_space(12.0);
            ui.label("The server list needs your own Steam Web API key (it is free).");
            ui.hyperlink_to(
                "1. Open steamcommunity.com/dev/apikey",
                "https://steamcommunity.com/dev/apikey",
            );
            ui.label("2. Enter any domain (e.g. localhost) and paste the key here.");
            ui.add_space(12.0);

            let edit = ui.add(
                egui::TextEdit::singleline(&mut o.key)
                    .hint_text("Steam Web API key")
                    .desired_width(320.0)
                    .password(true),
            );
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(8.0);

            let ready = !o.key.trim().is_empty() && !o.checking;
            let clicked = ui
                .add_enabled(ready, egui::Button::new("Check and save"))
                .clicked();
            if (clicked || enter) && ready {
                check = Some(o.key.clone());
            }
            if o.checking {
                ui.add_space(6.0);
                ui.spinner();
            }
            if let Some(e) = &o.error {
                ui.add_space(6.0);
                ui.label(RichText::new(e).color(Color32::from_rgb(230, 90, 80)));
            }
            ui.add_space(16.0);
            ui.label(
                RichText::new("The key stays on this computer, as plain text in config.toml.")
                    .small()
                    .weak(),
            );
        });
    });
    if let Some(key) = check {
        app.check_key(key);
    }
}
