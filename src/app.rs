use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use chrono::Utc;

use crate::a2s::{Player, Rule};
use crate::connect;
use crate::filters::{self, Scope};
use crate::model::{Addr, QueryStatus, ServerEntry};
use crate::storage::{self, Config, Favorite, HistoryEntry, Storage};
use crate::ui;
use crate::watcher::Watch;
use crate::worker::{Command, Settings, UiEvent, WorkerHandle};

const DETAILS_REFRESH: Duration = Duration::from_secs(10);
const VISIBLE_DEBOUNCE: Duration = Duration::from_millis(300);
const VIEW_REBUILD_MIN: Duration = Duration::from_millis(250);
const CONFIG_SAVE_DELAY: Duration = Duration::from_secs(1);
const TOAST_TTL: Duration = Duration::from_secs(30);
const STATUS_TTL: Duration = Duration::from_secs(6);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    All,
    Favorites,
    History,
}

pub struct Details {
    pub addr: Addr,
    pub players: Option<Result<Vec<Player>, String>>,
    pub rules: Option<Result<Vec<Rule>, String>>,
    pub requested: Instant,
}

pub struct Toast {
    pub text: String,
    pub addr: Addr,
    pub created: Instant,
}

#[derive(Default)]
pub struct Onboarding {
    pub key: String,
    pub checking: bool,
    pub error: Option<String>,
}

pub struct PasswordPrompt {
    pub addr: Addr,
    pub password: String,
}

pub struct BrowserApp {
    worker: WorkerHandle,
    storage: Storage,
    pub config: Config,
    config_changed: Option<Instant>,
    pub favorites: Vec<Favorite>,
    pub history: Vec<HistoryEntry>,
    pub servers: Vec<ServerEntry>,
    index: HashMap<Addr, usize>,
    pub view: Vec<usize>,
    /// Filter/sort/tab changed: rebuild now.
    view_dirty: bool,
    /// Server data changed: rebuild soon (throttled while thousands of answers arrive).
    data_dirty: bool,
    last_rebuild: Instant,
    pub tab: Tab,
    pub selected: Option<Addr>,
    pub details: Option<Details>,
    pub fetching: bool,
    pub progress: Option<(usize, usize)>,
    pub last_refresh: Option<Instant>,
    pub list_error: Option<String>,
    pub onboarding: Option<Onboarding>,
    /// `Some` while the settings window is open.
    pub settings_draft: Option<Config>,
    pub toasts: Vec<Toast>,
    pub status: Option<(String, Instant)>,
    pub password_prompt: Option<PasswordPrompt>,
    /// Rows drawn by the table this frame.
    pub visible_rows: Vec<Addr>,
    sent_visible: Vec<Addr>,
    visible_changed: Option<Instant>,
    /// Text to put on the clipboard on the next frame.
    pending_copy: Option<String>,
    /// Filter area under the list ("Change filters").
    pub show_filters: bool,
    /// Flag atlas; `None` if it failed to load.
    pub flags: Option<ui::flags::Flags>,
}

impl BrowserApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        ui::theme::apply(&cc.egui_ctx);
        ui::fonts::install(&cc.egui_ctx);
        let storage = Storage::locate();
        let config = storage.load_config();
        let favorites = storage.load_favorites();
        let history = storage.load_history();
        let worker = WorkerHandle::spawn(cc.egui_ctx.clone(), Settings::from(&config));

        let mut app = Self {
            worker,
            storage,
            onboarding: config.api_key.is_empty().then(Onboarding::default),
            config,
            config_changed: None,
            favorites,
            history,
            servers: Vec::new(),
            index: HashMap::new(),
            view: Vec::new(),
            view_dirty: true,
            data_dirty: false,
            last_rebuild: Instant::now(),
            tab: Tab::All,
            selected: None,
            details: None,
            fetching: false,
            progress: None,
            last_refresh: None,
            list_error: None,
            settings_draft: None,
            toasts: Vec::new(),
            status: None,
            password_prompt: None,
            visible_rows: Vec::new(),
            sent_visible: Vec::new(),
            visible_changed: None,
            pending_copy: None,
            show_filters: false,
            flags: ui::flags::Flags::load(&cc.egui_ctx),
        };
        app.add_placeholders();
        app.sync_watchlist();
        let saved: Vec<Addr> = app.servers.iter().map(|s| s.addr).collect();
        if !saved.is_empty() {
            app.worker.send(Command::QueryInfo(saved));
        }
        if app.onboarding.is_none() {
            app.worker.send(Command::FetchList);
        }
        app
    }

    pub fn data_dir(&self) -> &std::path::Path {
        self.storage.dir()
    }

    // ---------- server list ----------

    pub fn server(&self, addr: Addr) -> Option<&ServerEntry> {
        self.index.get(&addr).map(|&i| &self.servers[i])
    }

    /// Favorites and history must show up even when they are not in the Steam list.
    fn add_placeholders(&mut self) {
        let mut wanted: Vec<ServerEntry> = Vec::new();
        for f in &self.favorites {
            wanted.push(ServerEntry::placeholder(f.addr, f.gameport, &f.name, ""));
        }
        for h in &self.history {
            wanted.push(ServerEntry::placeholder(
                h.addr, h.gameport, &h.name, &h.map,
            ));
        }
        for p in wanted {
            if !self.index.contains_key(&p.addr) {
                self.index.insert(p.addr, self.servers.len());
                self.servers.push(p);
            }
        }
        self.view_dirty = true;
    }

    fn rebuild_index(&mut self) {
        self.index = self
            .servers
            .iter()
            .enumerate()
            .map(|(i, s)| (s.addr, i))
            .collect();
    }

    fn load_list(&mut self, list: Vec<ServerEntry>) {
        let mut old: HashMap<Addr, ServerEntry> =
            self.servers.drain(..).map(|s| (s.addr, s)).collect();
        self.servers = list
            .into_iter()
            .map(|mut s| {
                // Keep what we already measured, to avoid flicker until the new answer.
                if let Some(prev) = old.remove(&s.addr) {
                    s.ping_ms = prev.ping_ms;
                    s.password = prev.password;
                    s.status = prev.status;
                }
                s
            })
            .collect();
        self.rebuild_index();
        // Saved servers missing from the list: keep them (with their old data).
        let saved: HashSet<Addr> = self.saved_addrs();
        let mut missing = Vec::new();
        for (addr, s) in old {
            if saved.contains(&addr) {
                missing.push(addr);
                self.index.insert(addr, self.servers.len());
                self.servers.push(s);
            }
        }
        // Favorites are queried by the worker; history is not, so ask for it here.
        let favs: HashSet<Addr> = self.favorites.iter().map(|f| f.addr).collect();
        missing.retain(|a| !favs.contains(a));
        if !missing.is_empty() {
            self.worker.send(Command::QueryInfo(missing));
        }
        self.view_dirty = true;
    }

    fn saved_addrs(&self) -> HashSet<Addr> {
        self.favorites
            .iter()
            .map(|f| f.addr)
            .chain(self.history.iter().map(|h| h.addr))
            .collect()
    }

    fn rebuild_view_if_needed(&mut self) {
        let data_due = self.data_dirty && self.last_rebuild.elapsed() >= VIEW_REBUILD_MIN;
        if !(self.view_dirty || data_due) {
            return;
        }
        let set: HashSet<Addr>;
        let scope = match self.tab {
            Tab::All => Scope::All,
            Tab::Favorites => {
                set = self.favorites.iter().map(|f| f.addr).collect();
                Scope::Only(&set)
            }
            Tab::History => {
                set = self.history.iter().map(|h| h.addr).collect();
                Scope::Only(&set)
            }
        };
        self.view = filters::apply(&self.servers, &self.config.filter, self.config.sort, scope);
        if self.tab == Tab::History && self.config.filter.text.is_empty() {
            // History keeps its own order: most recent first.
            let pos: HashMap<Addr, usize> = self
                .history
                .iter()
                .enumerate()
                .map(|(i, h)| (h.addr, i))
                .collect();
            self.view.sort_by_key(|&i| {
                pos.get(&self.servers[i].addr)
                    .copied()
                    .unwrap_or(usize::MAX)
            });
        }
        self.view_dirty = false;
        self.data_dirty = false;
        self.last_rebuild = Instant::now();
    }

    pub fn invalidate_view(&mut self) {
        self.view_dirty = true;
    }

    // ---------- worker events ----------

    fn process_events(&mut self) {
        let events: Vec<UiEvent> = self.worker.events().collect();
        for ev in events {
            match ev {
                UiEvent::KeyValidated(result) => self.on_key_validated(result),
                UiEvent::ListFetching => {
                    self.fetching = true;
                    self.list_error = None;
                    self.progress = None;
                }
                UiEvent::ListLoaded(list) => {
                    self.load_list(list);
                    self.last_refresh = Some(Instant::now());
                }
                UiEvent::ListFailed(e) => {
                    self.fetching = false;
                    self.list_error = Some(e);
                }
                UiEvent::Info { addr, info, ping } => {
                    if let Some(&i) = self.index.get(&addr) {
                        self.servers[i].apply_info(&info, ping);
                        self.data_dirty = true;
                    }
                }
                UiEvent::QueryFailed(addr) => {
                    if let Some(&i) = self.index.get(&addr) {
                        let s = &mut self.servers[i];
                        s.status = QueryStatus::Failed;
                        s.ping_ms = None;
                        self.data_dirty = true;
                    }
                }
                UiEvent::Progress { done, total } => self.progress = Some((done, total)),
                UiEvent::BatchDone => {
                    self.fetching = false;
                    self.progress = None;
                }
                UiEvent::Details {
                    addr,
                    players,
                    rules,
                } => {
                    if let Some(d) = self.details.as_mut().filter(|d| d.addr == addr) {
                        d.players = Some(players);
                        d.rules = Some(rules);
                    }
                }
                UiEvent::SlotFree {
                    addr,
                    name,
                    players,
                    max_players,
                } => {
                    self.toasts.push(Toast {
                        text: format!("Slot available: {name} ({players}/{max_players})"),
                        addr,
                        created: Instant::now(),
                    });
                }
            }
        }
    }

    // ---------- API key ----------

    pub fn check_key(&mut self, key: String) {
        if let Some(o) = self.onboarding.as_mut() {
            o.checking = true;
            o.error = None;
        }
        self.worker
            .send(Command::ValidateKey(key.trim().to_owned()));
    }

    fn on_key_validated(&mut self, result: Result<(), String>) {
        let Some(o) = self.onboarding.as_mut() else {
            return;
        };
        o.checking = false;
        match result {
            Ok(()) => {
                let key = o.key.trim().to_owned();
                self.onboarding = None;
                let mut cfg = self.config.clone();
                cfg.api_key = key;
                self.apply_settings(cfg);
            }
            Err(e) => o.error = Some(e),
        }
    }

    /// Save new settings, push them to the worker and refetch if the key changed.
    pub fn apply_settings(&mut self, cfg: Config) {
        let cfg = cfg.clamped();
        let key_changed = cfg.api_key != self.config.api_key;
        self.config = cfg;
        self.save_config_now();
        self.worker
            .send(Command::UpdateSettings(Settings::from(&self.config)));
        if key_changed && !self.config.api_key.is_empty() {
            self.refresh();
        }
    }

    pub fn refresh(&mut self) {
        if self.config.api_key.is_empty() {
            self.onboarding = Some(Onboarding::default());
            return;
        }
        self.worker.send(Command::FetchList);
    }

    /// Re-query the servers in the current view without fetching the list again.
    pub fn quick_refresh(&mut self) {
        let addrs: Vec<Addr> = self.view.iter().map(|&i| self.servers[i].addr).collect();
        if addrs.is_empty() {
            return;
        }
        self.fetching = true;
        self.progress = None;
        self.worker.send(Command::Requery(addrs));
    }

    pub fn stop_refresh(&mut self) {
        self.worker.send(Command::StopRefresh);
    }

    // ---------- config persistence ----------

    /// Filters and sort are saved shortly after the last change.
    pub fn config_changed(&mut self) {
        self.config_changed = Some(Instant::now());
        self.view_dirty = true;
    }

    fn save_config_now(&mut self) {
        self.config_changed = None;
        if let Err(e) = self.storage.save_config(&self.config) {
            self.set_status(format!("Settings not saved: {e:#}"));
        }
    }

    // ---------- favorites / history ----------

    pub fn favorite(&self, addr: Addr) -> Option<&Favorite> {
        self.favorites.iter().find(|f| f.addr == addr)
    }

    pub fn toggle_favorite(&mut self, addr: Addr) {
        if self.favorite(addr).is_some() {
            self.favorites.retain(|f| f.addr != addr);
        } else if let Some(s) = self.server(addr) {
            self.favorites.push(Favorite {
                addr,
                gameport: s.gameport,
                name: s.name.clone(),
                added_at: Utc::now(),
                notify_on_slot: false,
                min_free_slots: 1,
            });
        }
        self.favorites_changed();
    }

    /// Watching a server makes it a favorite.
    pub fn set_watch(&mut self, addr: Addr, on: bool) {
        if on && self.favorite(addr).is_none() {
            self.toggle_favorite(addr);
        }
        if let Some(f) = self.favorites.iter_mut().find(|f| f.addr == addr) {
            f.notify_on_slot = on;
        }
        self.favorites_changed();
    }

    pub fn set_min_free_slots(&mut self, addr: Addr, n: u8) {
        if let Some(f) = self.favorites.iter_mut().find(|f| f.addr == addr) {
            f.min_free_slots = n.max(1);
        }
        self.favorites_changed();
    }

    fn favorites_changed(&mut self) {
        if let Err(e) = self.storage.save_favorites(&self.favorites) {
            self.set_status(format!("Favorites not saved: {e:#}"));
        }
        self.sync_watchlist();
        self.view_dirty = true;
    }

    fn sync_watchlist(&self) {
        let favorites = self.favorites.iter().map(|f| f.addr).collect();
        let watches = self
            .favorites
            .iter()
            .filter(|f| f.notify_on_slot)
            .map(|f| Watch {
                addr: f.addr,
                min_free_slots: f.min_free_slots,
            })
            .collect();
        self.worker
            .send(Command::UpdateWatchlist { favorites, watches });
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
        if let Err(e) = self.storage.save_history(&self.history) {
            self.set_status(format!("History not saved: {e:#}"));
        }
        self.view_dirty = true;
    }

    // ---------- connect ----------

    /// Ask for a password first when the server has one.
    pub fn connect(&mut self, addr: Addr) {
        if self.server(addr).and_then(|s| s.password) == Some(true) {
            self.password_prompt = Some(PasswordPrompt {
                addr,
                password: String::new(),
            });
        } else {
            self.connect_with(addr, None);
        }
    }

    pub fn connect_with(&mut self, addr: Addr, password: Option<String>) {
        let Some(s) = self.server(addr).cloned() else {
            return;
        };
        let target = s.connect_addr();
        match connect::open(target, password.as_deref()) {
            Ok(()) => self.set_status(format!("Connecting to {}…", s.name)),
            Err(e) => {
                let cmd = connect::console_command(target, password.as_deref());
                self.pending_copy = Some(cmd.clone());
                self.set_status(format!(
                    "Could not open the Steam link ({e}). Command copied, paste it into the CS2 console: {cmd}"
                ));
            }
        }
        storage::push_history(
            &mut self.history,
            HistoryEntry {
                addr,
                gameport: s.gameport,
                name: s.name.clone(),
                map: s.map.clone(),
                connected_at: Utc::now(),
            },
        );
        if let Err(e) = self.storage.save_history(&self.history) {
            self.set_status(format!("History not saved: {e:#}"));
        }
        self.view_dirty = true;
    }

    pub fn set_status(&mut self, text: String) {
        self.status = Some((text, Instant::now()));
    }

    // ---------- selection / details ----------

    pub fn select(&mut self, addr: Addr) {
        if self.selected == Some(addr) {
            return;
        }
        self.selected = Some(addr);
        self.request_details(addr);
    }

    pub fn request_details(&mut self, addr: Addr) {
        let keep = self.details.as_ref().filter(|d| d.addr == addr);
        let (players, rules) = match keep {
            Some(d) => (d.players.clone(), d.rules.clone()),
            None => (None, None),
        };
        self.details = Some(Details {
            addr,
            players,
            rules,
            requested: Instant::now(),
        });
        self.worker.send(Command::QueryDetails(addr));
    }

    // ---------- per frame housekeeping ----------

    fn housekeeping(&mut self, ctx: &egui::Context) {
        let now = Instant::now();

        if let Some(text) = self.pending_copy.take() {
            ctx.copy_text(text);
        }

        if self.visible_rows != self.sent_visible {
            let changed = *self.visible_changed.get_or_insert(now);
            if now.duration_since(changed) >= VISIBLE_DEBOUNCE {
                self.sent_visible = self.visible_rows.clone();
                self.visible_changed = None;
                self.worker
                    .send(Command::SetVisible(self.sent_visible.clone()));
            }
        } else {
            self.visible_changed = None;
        }

        if let Some(addr) = self
            .details
            .as_ref()
            .filter(|d| d.requested.elapsed() >= DETAILS_REFRESH)
            .map(|d| d.addr)
        {
            self.request_details(addr);
        }

        if self
            .config_changed
            .is_some_and(|t| t.elapsed() >= CONFIG_SAVE_DELAY)
        {
            self.save_config_now();
        }

        self.toasts.retain(|t| t.created.elapsed() < TOAST_TTL);
        if self
            .status
            .as_ref()
            .is_some_and(|(_, t)| t.elapsed() >= STATUS_TTL)
        {
            self.status = None;
        }

        // Timers above (and "last refresh N s ago") need regular frames.
        ctx.request_repaint_after(Duration::from_millis(500));
    }
}

impl eframe::App for BrowserApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.process_events();
        self.rebuild_view_if_needed();
        let ctx = ui.ctx().clone();
        self.housekeeping(&ctx);

        if self.onboarding.is_some() {
            ui::onboarding::show(self, ui);
            return;
        }
        ui::show(self, ui);
    }

    fn on_exit(&mut self) {
        if self.config_changed.is_some() {
            self.save_config_now();
        }
    }
}
