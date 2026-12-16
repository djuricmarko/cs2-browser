//! Background tokio runtime. The UI sends `Command`s and receives `UiEvent`s;
//! nothing here ever blocks the UI thread.

use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::task::JoinHandle;
use tokio::time::sleep_until;
use tokio_util::sync::CancellationToken;

use crate::a2s::{self, Info, Player, QueryOptions, Rule};
use crate::model::{Addr, ServerEntry};
use crate::scheduler::query_batch;
use crate::steam::api::SteamApi;
use crate::storage::Config;
use crate::watcher::{SlotWatcher, Watch};

#[derive(Clone, Debug)]
pub struct Settings {
    pub api_key: String,
    pub auto_refresh: bool,
    pub refresh_secs: u64,
    pub watch_secs: u64,
    pub concurrency: usize,
    pub timeout_ms: u64,
    pub desktop_notifications: bool,
}

impl From<&Config> for Settings {
    fn from(c: &Config) -> Self {
        Self {
            api_key: c.api_key.clone(),
            auto_refresh: c.auto_refresh,
            refresh_secs: c.refresh_secs,
            watch_secs: c.watch_secs,
            concurrency: c.concurrency,
            timeout_ms: c.timeout_ms,
            desktop_notifications: c.desktop_notifications,
        }
    }
}

impl Settings {
    fn query_options(&self) -> QueryOptions {
        QueryOptions {
            timeout: Duration::from_millis(self.timeout_ms),
            retries: 1,
        }
    }
}

pub enum Command {
    ValidateKey(String),
    UpdateSettings(Settings),
    /// Fetch the server list from Steam, then query every server.
    FetchList,
    /// Query these servers once (e.g. favorites that are not in the list).
    QueryInfo(Vec<Addr>),
    /// Re-query servers already in the list, with progress ("Quick refresh").
    /// Replaces a running refresh and can be stopped like one.
    Requery(Vec<Addr>),
    /// Cancel the running refresh (full or quick).
    StopRefresh,
    /// Info + players + rules of one server.
    QueryDetails(Addr),
    /// Rows currently on screen; queried first and kept fresh by auto-refresh.
    SetVisible(Vec<Addr>),
    UpdateWatchlist {
        favorites: Vec<Addr>,
        watches: Vec<Watch>,
    },
    Shutdown,
}

pub enum UiEvent {
    KeyValidated(Result<(), String>),
    ListFetching,
    ListLoaded(Vec<ServerEntry>),
    ListFailed(String),
    Info {
        addr: Addr,
        info: Info,
        ping: u32,
    },
    QueryFailed(Addr),
    Progress {
        done: usize,
        total: usize,
    },
    BatchDone,
    Details {
        addr: Addr,
        players: Result<Vec<Player>, String>,
        rules: Result<Vec<Rule>, String>,
    },
    SlotFree {
        addr: Addr,
        name: String,
        players: u32,
        max_players: u32,
    },
}

/// Sends events to the UI and wakes it up.
#[derive(Clone)]
pub struct EventSink {
    tx: mpsc::Sender<UiEvent>,
    ctx: egui::Context,
}

impl EventSink {
    pub fn send(&self, ev: UiEvent) {
        if self.tx.send(ev).is_ok() {
            self.ctx.request_repaint();
        }
    }
}

pub struct WorkerHandle {
    tx: UnboundedSender<Command>,
    rx: mpsc::Receiver<UiEvent>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl WorkerHandle {
    pub fn spawn(ctx: egui::Context, settings: Settings) -> Self {
        let (cmd_tx, cmd_rx) = unbounded_channel();
        let (ev_tx, ev_rx) = mpsc::channel();
        let events = EventSink { tx: ev_tx, ctx };
        let thread = std::thread::Builder::new()
            .name("worker".into())
            .spawn(move || {
                let rt = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(4)
                    .enable_all()
                    .build()
                    .expect("tokio runtime");
                rt.block_on(Worker::new(events, settings).run(cmd_rx));
                // Do not wait for in-flight UDP queries on exit.
                rt.shutdown_timeout(Duration::from_millis(200));
            })
            .expect("worker thread");
        Self {
            tx: cmd_tx,
            rx: ev_rx,
            thread: Some(thread),
        }
    }

    pub fn send(&self, cmd: Command) {
        let _ = self.tx.send(cmd);
    }

    pub fn events(&self) -> mpsc::TryIter<'_, UiEvent> {
        self.rx.try_iter()
    }
}

impl Drop for WorkerHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Shutdown);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct Worker {
    api: SteamApi,
    events: EventSink,
    settings: Settings,
    visible: Vec<Addr>,
    favorites: Vec<Addr>,
    watches: Vec<Watch>,
    watcher: Arc<Mutex<SlotWatcher>>,
    /// The running full refresh (list + all servers), cancelled by a new one.
    full: Option<(CancellationToken, JoinHandle<()>)>,
    auto_task: Option<JoinHandle<()>>,
    watch_task: Option<JoinHandle<()>>,
}

fn running(h: &Option<JoinHandle<()>>) -> bool {
    h.as_ref().is_some_and(|h| !h.is_finished())
}

impl Worker {
    fn new(events: EventSink, settings: Settings) -> Self {
        Self {
            api: SteamApi::new(),
            events,
            settings,
            visible: Vec::new(),
            favorites: Vec::new(),
            watches: Vec::new(),
            watcher: Arc::default(),
            full: None,
            auto_task: None,
            watch_task: None,
        }
    }

    async fn run(mut self, mut rx: UnboundedReceiver<Command>) {
        let now = tokio::time::Instant::now();
        let mut next_refresh = now + Duration::from_secs(self.settings.refresh_secs);
        let mut next_watch = now + Duration::from_secs(self.settings.watch_secs);
        loop {
            tokio::select! {
                cmd = rx.recv() => match cmd {
                    None | Some(Command::Shutdown) => break,
                    Some(cmd) => self.handle(cmd),
                },
                _ = sleep_until(next_refresh) => {
                    self.auto_refresh();
                    next_refresh = tokio::time::Instant::now() + Duration::from_secs(self.settings.refresh_secs);
                }
                _ = sleep_until(next_watch) => {
                    self.check_watches();
                    next_watch = tokio::time::Instant::now() + Duration::from_secs(self.settings.watch_secs);
                }
            }
        }
        if let Some((token, _)) = self.full.take() {
            token.cancel();
        }
    }

    fn handle(&mut self, cmd: Command) {
        match cmd {
            Command::ValidateKey(key) => {
                let api = self.api.clone();
                let events = self.events.clone();
                tokio::spawn(async move {
                    let r = api.validate_key(&key).await.map_err(|e| e.to_string());
                    events.send(UiEvent::KeyValidated(r));
                });
            }
            Command::UpdateSettings(s) => self.settings = s,
            Command::FetchList => self.full_refresh(),
            Command::QueryInfo(addrs) => {
                tokio::spawn(query_batch(
                    addrs,
                    self.settings.query_options(),
                    self.settings.concurrency,
                    CancellationToken::new(),
                    self.events.clone(),
                    false,
                ));
            }
            Command::Requery(addrs) => self.requery(addrs),
            Command::StopRefresh => {
                if let Some((token, _)) = self.full.take() {
                    token.cancel();
                }
                // A cancelled batch sends nothing more: tell the UI it is over.
                self.events.send(UiEvent::BatchDone);
            }
            Command::QueryDetails(addr) => self.details(addr),
            Command::SetVisible(v) => self.visible = v,
            Command::UpdateWatchlist { favorites, watches } => {
                self.watcher.lock().unwrap().retain(&watches);
                self.favorites = favorites;
                self.watches = watches;
            }
            Command::Shutdown => unreachable!("handled in run()"),
        }
    }

    fn full_refresh(&mut self) {
        if let Some((token, _)) = self.full.take() {
            token.cancel();
        }
        let token = CancellationToken::new();
        let api = self.api.clone();
        let events = self.events.clone();
        let key = self.settings.api_key.clone();
        let opts = self.settings.query_options();
        let concurrency = self.settings.concurrency;
        let priority: Vec<Addr> = self
            .visible
            .iter()
            .chain(&self.favorites)
            .copied()
            .collect();
        let t = token.clone();

        events.send(UiEvent::ListFetching);
        let handle = tokio::spawn(async move {
            let list = tokio::select! {
                _ = t.cancelled() => return,
                r = api.server_list(&key) => r,
            };
            let list = match list {
                Ok(l) => l,
                Err(e) => return events.send(UiEvent::ListFailed(e.to_string())),
            };
            // Rows on screen and favorites first, so the user sees pings quickly.
            let order: Vec<Addr> = priority
                .into_iter()
                .chain(list.iter().map(|s| s.addr))
                .collect();
            events.send(UiEvent::ListLoaded(list));
            query_batch(order, opts, concurrency, t, events, true).await;
        });
        self.full = Some((token, handle));
    }

    fn requery(&mut self, addrs: Vec<Addr>) {
        if let Some((token, _)) = self.full.take() {
            token.cancel();
        }
        let token = CancellationToken::new();
        let handle = tokio::spawn(query_batch(
            addrs,
            self.settings.query_options(),
            self.settings.concurrency,
            token.clone(),
            self.events.clone(),
            true,
        ));
        self.full = Some((token, handle));
    }

    fn auto_refresh(&mut self) {
        if !self.settings.auto_refresh {
            return;
        }
        let full_running = self.full.as_ref().is_some_and(|(_, h)| !h.is_finished());
        if full_running || running(&self.auto_task) {
            return;
        }
        let addrs: Vec<Addr> = self
            .visible
            .iter()
            .chain(&self.favorites)
            .copied()
            .collect();
        if addrs.is_empty() {
            return;
        }
        self.auto_task = Some(tokio::spawn(query_batch(
            addrs,
            self.settings.query_options(),
            self.settings.concurrency,
            CancellationToken::new(),
            self.events.clone(),
            false,
        )));
    }

    fn check_watches(&mut self) {
        if self.watches.is_empty() || running(&self.watch_task) {
            return;
        }
        let watches = self.watches.clone();
        let watcher = self.watcher.clone();
        let events = self.events.clone();
        let opts = self.settings.query_options();
        let desktop = self.settings.desktop_notifications;
        self.watch_task = Some(tokio::spawn(async move {
            let results = futures::future::join_all(
                watches
                    .iter()
                    .map(|w| async move { (*w, a2s::info(w.addr, opts).await) }),
            )
            .await;
            for (w, r) in results {
                let Ok((info, ping)) = r else {
                    events.send(UiEvent::QueryFailed(w.addr));
                    continue;
                };
                let (players, max) = (u32::from(info.players), u32::from(info.max_players));
                let fire = watcher
                    .lock()
                    .unwrap()
                    .observe(w, players, max, Instant::now());
                let name = info.name.clone();
                events.send(UiEvent::Info {
                    addr: w.addr,
                    info,
                    ping,
                });
                if fire {
                    if desktop {
                        let n = name.clone();
                        tokio::task::spawn_blocking(move || {
                            crate::notify::slot_free(&n, players, max)
                        });
                    }
                    events.send(UiEvent::SlotFree {
                        addr: w.addr,
                        name,
                        players,
                        max_players: max,
                    });
                }
            }
        }));
    }

    fn details(&self, addr: Addr) {
        let events = self.events.clone();
        let opts = self.settings.query_options();
        tokio::spawn(async move {
            let (info, players, rules) = tokio::join!(
                a2s::info(addr, opts),
                a2s::players(addr, opts),
                a2s::rules(addr, opts)
            );
            match info {
                Ok((info, ping)) => events.send(UiEvent::Info { addr, info, ping }),
                Err(_) => events.send(UiEvent::QueryFailed(addr)),
            }
            events.send(UiEvent::Details {
                addr,
                players: players.map_err(|e| e.to_string()),
                rules: rules.map_err(|e| e.to_string()),
            });
        });
    }
}
