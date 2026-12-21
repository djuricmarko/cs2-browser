use egui::RichText;

use crate::app::BrowserApp;

pub fn show(app: &mut BrowserApp, ctx: &egui::Context) {
    let data_dir = app.data_dir().display().to_string();
    let Some(draft) = app.settings_draft.as_mut() else {
        return;
    };
    let mut open = true;
    let mut save = false;
    let mut cancel = false;

    egui::Window::new("Settings")
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(ctx, |ui| {
            egui::Grid::new("settings")
                .num_columns(2)
                .spacing([16.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Steam API key");
                    ui.vertical(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut draft.api_key)
                                .password(true)
                                .desired_width(280.0),
                        );
                        ui.hyperlink_to("Get a key", "https://steamcommunity.com/dev/apikey");
                    });
                    ui.end_row();

                    ui.label("Auto refresh");
                    ui.checkbox(&mut draft.auto_refresh, "visible servers and favorites");
                    ui.end_row();

                    ui.label("Refresh interval");
                    ui.add(
                        egui::DragValue::new(&mut draft.refresh_secs)
                            .range(10..=3600)
                            .suffix(" s"),
                    );
                    ui.end_row();

                    ui.label("Slot watch interval");
                    ui.add(
                        egui::DragValue::new(&mut draft.watch_secs)
                            .range(5..=600)
                            .suffix(" s"),
                    );
                    ui.end_row();

                    ui.label("Desktop notifications");
                    ui.checkbox(&mut draft.desktop_notifications, "");
                    ui.end_row();

                    ui.label("Parallel queries");
                    ui.add(egui::DragValue::new(&mut draft.concurrency).range(1..=1000));
                    ui.end_row();

                    ui.label("Query timeout");
                    ui.add(
                        egui::DragValue::new(&mut draft.timeout_ms)
                            .range(200..=10_000)
                            .speed(50)
                            .suffix(" ms"),
                    );
                    ui.end_row();
                });

            ui.add_space(8.0);
            ui.label(
                RichText::new(format!(
                    "Data folder: {data_dir}\nThe API key is stored as plain text in config.toml."
                ))
                .small()
                .weak(),
            );
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let date = crate::geoip::data_date()
                    .map(|d| format!(" ({}-{:02})", d / 100, d % 100))
                    .unwrap_or_default();
                ui.label(RichText::new("IP geolocation by ").small().weak());
                ui.hyperlink_to(RichText::new("DB-IP").small(), "https://db-ip.com");
                ui.label(RichText::new(format!(", CC BY 4.0{date}")).small().weak());
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() {
                    save = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });

    if save {
        let cfg = app.settings_draft.take().unwrap();
        // Filters and sort may have changed while the window was open: keep the live ones.
        let cfg = crate::storage::Config {
            filter: app.config.filter.clone(),
            sort: app.config.sort,
            ..cfg
        };
        app.apply_settings(cfg);
    } else if cancel || !open {
        app.settings_draft = None;
    }
}
