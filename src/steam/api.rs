//! Steam Web API: IGameServersService/GetServerList.

use std::collections::HashSet;
use std::net::SocketAddr;
use std::time::Duration;

use serde::Deserialize;

use crate::model::{QueryStatus, ServerEntry};

const ENDPOINT: &str = "https://api.steampowered.com/IGameServersService/GetServerList/v1/";
const BASE_FILTER: &str = r"\appid\730\dedicated\1";
const LIMIT: usize = 20_000;
/// Steam master server regions: 0-7 plus 255 ("rest of the world").
const REGIONS: [u8; 9] = [0, 1, 2, 3, 4, 5, 6, 7, 255];

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("invalid Steam API key (Steam rejected the request)")]
    InvalidKey,
    #[error("Steam API returned HTTP {0}")]
    Status(u16),
    #[error("cannot reach the Steam API: {0}")]
    Network(String),
    #[error("unexpected Steam API response: {0}")]
    Decode(String),
}

#[derive(Debug, Deserialize)]
struct Envelope {
    response: Inner,
}

#[derive(Debug, Default, Deserialize)]
struct Inner {
    #[serde(default)]
    servers: Vec<ApiServer>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ApiServer {
    addr: String,
    gameport: u16,
    name: String,
    map: String,
    players: u32,
    max_players: u32,
    bots: u32,
    secure: bool,
    version: String,
    gametype: String,
}

#[derive(Clone)]
pub struct SteamApi {
    http: reqwest::Client,
}

impl SteamApi {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent(concat!("cs2-browser/", env!("CARGO_PKG_VERSION")))
            .build()
            .expect("HTTP client");
        Self { http }
    }

    /// Cheap request that only checks whether the key is accepted.
    pub async fn validate_key(&self, key: &str) -> Result<(), ApiError> {
        self.raw_list(key, BASE_FILTER, 1).await.map(|_| ())
    }

    /// All joinable CS2 community servers.
    pub async fn server_list(&self, key: &str) -> Result<Vec<ServerEntry>, ApiError> {
        let mut raw = self.raw_list(key, BASE_FILTER, LIMIT).await?;
        if raw.len() >= LIMIT {
            // Probably truncated: ask per region and merge.
            let mut all = Vec::new();
            for region in REGIONS {
                let filter = format!(r"{BASE_FILTER}\region\{region}");
                all.extend(self.raw_list(key, &filter, LIMIT).await?);
            }
            raw = all;
        }
        let mut seen = HashSet::new();
        Ok(raw
            .into_iter()
            .filter(|s| !is_valve_official(s))
            .filter_map(to_entry)
            .filter(|e| seen.insert(e.addr))
            .collect())
    }

    async fn raw_list(
        &self,
        key: &str,
        filter: &str,
        limit: usize,
    ) -> Result<Vec<ApiServer>, ApiError> {
        let resp = self
            .http
            .get(ENDPOINT)
            .query(&[
                ("key", key),
                ("filter", filter),
                ("limit", &limit.to_string()),
            ])
            .send()
            .await
            .map_err(|e| ApiError::Network(e.without_url().to_string()))?;
        match resp.status().as_u16() {
            200 => {}
            401 | 403 => return Err(ApiError::InvalidKey),
            code => return Err(ApiError::Status(code)),
        }
        let env: Envelope = resp
            .json()
            .await
            .map_err(|e| ApiError::Decode(e.without_url().to_string()))?;
        Ok(env.response.servers)
    }
}

/// Valve's own matchmaking servers are reached through Steam Datagram Relay
/// and cannot be joined by IP, so they are hidden.
fn is_valve_official(s: &ApiServer) -> bool {
    s.gametype.split(',').any(|t| t.trim() == "valve_ds")
        || s.name.starts_with("Valve Counter-Strike")
}

fn to_entry(s: ApiServer) -> Option<ServerEntry> {
    let addr: SocketAddr = s.addr.parse().ok()?;
    let gameport = if s.gameport == 0 {
        addr.port()
    } else {
        s.gameport
    };
    Some(ServerEntry {
        addr,
        gameport,
        name: s.name,
        map: s.map,
        players: s.players,
        max_players: s.max_players,
        bots: s.bots,
        vac: s.secure,
        password: None,
        version: s.version,
        tags: s.gametype,
        ping_ms: None,
        status: QueryStatus::Pending,
        last_seen: None,
        country: crate::geoip::country(addr.ip()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_api_response_and_filters_valve() {
        let json = r#"{"response":{"servers":[
            {"addr":"1.2.3.4:27016","gameport":27015,"steamid":"9","name":"Community","appid":730,
             "players":5,"max_players":10,"bots":1,"map":"de_mirage","secure":true,"dedicated":true,
             "os":"l","version":"1.0","gametype":"competitive,secure","region":3},
            {"addr":"5.6.7.8:27015","gameport":27015,"name":"Valve Counter-Strike 2 EU Server",
             "gametype":"valve_ds,empty"},
            {"addr":"not-an-addr","gameport":1}
        ]}}"#;
        let env: Envelope = serde_json::from_str(json).unwrap();
        let entries: Vec<_> = env
            .response
            .servers
            .into_iter()
            .filter(|s| !is_valve_official(s))
            .filter_map(to_entry)
            .collect();
        assert_eq!(entries.len(), 1);
        let e = &entries[0];
        assert_eq!(e.addr.port(), 27016);
        assert_eq!(e.gameport, 27015);
        assert_eq!(e.humans(), 4);
        assert!(e.vac);
    }

    #[test]
    fn empty_response() {
        let env: Envelope = serde_json::from_str(r#"{"response":{}}"#).unwrap();
        assert!(env.response.servers.is_empty());
    }
}
