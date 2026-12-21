// No console window for release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod a2s;
mod app;
mod connect;
mod filters;
mod geoip;
mod model;
mod modes;
mod notify;
mod scheduler;
mod steam;
mod storage;
mod ui;
mod watcher;
mod worker;

use std::net::{SocketAddr, ToSocketAddrs};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--probe") => {
            let target = args
                .get(1)
                .ok_or_else(|| anyhow::anyhow!("usage: --probe ip:port"))?;
            cli_runtime()?.block_on(probe(target))
        }
        Some("--list") => cli_runtime()?.block_on(list()),
        Some("--help" | "-h") => {
            println!("cs2-browser                  start the app");
            println!(
                "cs2-browser --list           server count and the first 20 (key from config.toml or CS2B_API_KEY)"
            );
            println!("cs2-browser --probe ip:port  A2S info, players and rules of one server");
            Ok(())
        }
        _ => run_gui(),
    }
}

fn run_gui() -> anyhow::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("CS2 Server Browser")
            .with_inner_size([1280.0, 760.0])
            .with_min_inner_size([900.0, 500.0]),
        ..Default::default()
    };
    eframe::run_native(
        "CS2 Server Browser",
        options,
        Box::new(|cc| Ok(Box::new(app::BrowserApp::new(cc)))),
    )
    .map_err(|e| anyhow::anyhow!("could not start the GUI: {e}"))
}

fn cli_runtime() -> std::io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
}

async fn probe(target: &str) -> anyhow::Result<()> {
    let addr: SocketAddr = target
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| anyhow::anyhow!("address not found"))?;
    let opts = a2s::QueryOptions::default();

    let (info, ping) = a2s::info(addr, opts).await?;
    println!(
        "{} | {} | {}/{} (+{} bots) | {} ms",
        info.name, info.map, info.players, info.max_players, info.bots, ping
    );
    let country = geoip::country(addr.ip());
    println!(
        "country: {}",
        country.map_or("unknown".to_owned(), |c| format!("{} ({c})", c.name()))
    );
    println!(
        "password: {}, VAC: {}, version: {}, game port: {:?}, tags: {}",
        info.password,
        info.vac,
        info.version,
        info.port,
        info.keywords.as_deref().unwrap_or("-")
    );
    match a2s::players(addr, opts).await {
        Ok(players) => {
            println!("players ({}):", players.len());
            for p in players {
                println!("  {:<32} {:>5}  {:>6.0}s", p.name, p.score, p.duration_secs);
            }
        }
        Err(e) => println!("players: {e}"),
    }
    match a2s::rules(addr, opts).await {
        Ok(rules) => println!("rules: {} entries", rules.len()),
        Err(e) => println!("rules: {e}"),
    }
    Ok(())
}

async fn list() -> anyhow::Result<()> {
    let key = std::env::var("CS2B_API_KEY")
        .ok()
        .filter(|k| !k.is_empty())
        .unwrap_or_else(|| storage::Storage::locate().load_config().api_key);
    anyhow::ensure!(
        !key.is_empty(),
        "no API key: set CS2B_API_KEY or enter it in the app"
    );
    let list = steam::api::SteamApi::new().server_list(&key).await?;
    println!("{} servers", list.len());
    for s in list.iter().take(20) {
        println!(
            "{:<22} {:<2} {:<40.40} {:<16} {:>2}/{:<2} {}",
            s.addr,
            s.country.as_ref().map_or("--", |c| c.code()),
            s.name,
            s.map,
            s.humans(),
            s.max_players,
            s.tags
        );
    }
    Ok(())
}
