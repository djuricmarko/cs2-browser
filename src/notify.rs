//! Desktop notifications. Failures (e.g. no notification daemon on Linux) are
//! logged and ignored: the in-app toast is always shown as well.

pub fn slot_free(name: &str, players: u32, max_players: u32) {
    let body = format!("{name} ({players}/{max_players})");
    let result = notify_rust::Notification::new()
        .summary("Slot available")
        .body(&body)
        .appname("CS2 Browser")
        .show();
    if let Err(e) = result {
        eprintln!("desktop notification not shown: {e}");
    }
}
