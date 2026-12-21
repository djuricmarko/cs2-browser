use std::net::SocketAddr;
use std::time::Instant;

use crate::a2s::Info;
use crate::geoip::{self, Country};

/// Query address of a server (ip:query_port). Used as the unique key everywhere.
pub type Addr = SocketAddr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryStatus {
    /// Not queried yet (or a query is in flight).
    Pending,
    Ok,
    /// Did not answer the last A2S_INFO query.
    Failed,
}

#[derive(Clone, Debug)]
pub struct ServerEntry {
    pub addr: Addr,
    /// Port players connect to (may differ from the query port).
    pub gameport: u16,
    pub name: String,
    pub map: String,
    /// Total players, bots included.
    pub players: u32,
    pub max_players: u32,
    pub bots: u32,
    pub vac: bool,
    /// Known only after an A2S_INFO answer.
    pub password: Option<bool>,
    pub version: String,
    pub tags: String,
    pub ping_ms: Option<u32>,
    pub status: QueryStatus,
    pub last_seen: Option<Instant>,
    /// From the offline GeoIP table; looked up once when the entry is created.
    pub country: Option<Country>,
}

impl ServerEntry {
    /// Placeholder for a favorite/history server that is not (yet) in the fetched list.
    pub fn placeholder(addr: Addr, gameport: u16, name: &str, map: &str) -> Self {
        Self {
            addr,
            gameport,
            name: name.to_owned(),
            map: map.to_owned(),
            players: 0,
            max_players: 0,
            bots: 0,
            vac: false,
            password: None,
            version: String::new(),
            tags: String::new(),
            ping_ms: None,
            status: QueryStatus::Pending,
            last_seen: None,
            country: geoip::country(addr.ip()),
        }
    }

    pub fn humans(&self) -> u32 {
        self.players.saturating_sub(self.bots)
    }

    pub fn is_full(&self) -> bool {
        self.max_players > 0 && self.players >= self.max_players
    }

    /// Address used for `connect` / steam://connect.
    pub fn connect_addr(&self) -> SocketAddr {
        SocketAddr::new(self.addr.ip(), self.gameport)
    }

    pub fn apply_info(&mut self, info: &Info, ping_ms: u32) {
        self.name = info.name.clone();
        self.map = info.map.clone();
        self.players = info.players as u32;
        self.max_players = info.max_players as u32;
        self.bots = info.bots as u32;
        self.vac = info.vac;
        self.password = Some(info.password);
        self.version = info.version.clone();
        if let Some(port) = info.port {
            self.gameport = port;
        }
        if let Some(k) = &info.keywords {
            self.tags = k.clone();
        }
        self.ping_ms = Some(ping_ms);
        self.status = QueryStatus::Ok;
        self.last_seen = Some(Instant::now());
    }
}
