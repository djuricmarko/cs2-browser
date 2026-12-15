//! Async A2S (Source server query) client.

pub mod packet;
mod transport;

use std::net::SocketAddr;

pub use transport::QueryOptions;

use packet::{Kind, Response};

#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub protocol: u8,
    pub name: String,
    pub map: String,
    pub folder: String,
    pub game: String,
    pub app_id: u16,
    pub players: u8,
    pub max_players: u8,
    pub bots: u8,
    pub server_type: char,
    pub environment: char,
    pub password: bool,
    pub vac: bool,
    pub version: String,
    /// Game port, from the Extra Data Field.
    pub port: Option<u16>,
    pub steam_id: Option<u64>,
    pub keywords: Option<String>,
    pub game_id: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub name: String,
    pub score: i32,
    pub duration_secs: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub name: String,
    pub value: String,
}

#[derive(Debug, thiserror::Error)]
pub enum QueryError {
    #[error("server did not respond")]
    Timeout,
    #[error("server keeps asking for a new challenge")]
    ChallengeLoop,
    #[error("network error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid response: {0}")]
    Packet(#[from] packet::PacketError),
}

/// A2S_INFO. Returns the info and the ping in milliseconds.
pub async fn info(addr: SocketAddr, opts: QueryOptions) -> Result<(Info, u32), QueryError> {
    match transport::query(addr, Kind::Info, opts).await? {
        (Response::Info(i), rtt) => Ok((i, rtt.as_millis().min(u32::MAX as u128) as u32)),
        (other, _) => Err(unexpected(&other)),
    }
}

pub async fn players(addr: SocketAddr, opts: QueryOptions) -> Result<Vec<Player>, QueryError> {
    match transport::query(addr, Kind::Players, opts).await? {
        (Response::Players(p), _) => Ok(p),
        (other, _) => Err(unexpected(&other)),
    }
}

pub async fn rules(addr: SocketAddr, opts: QueryOptions) -> Result<Vec<Rule>, QueryError> {
    match transport::query(addr, Kind::Rules, opts).await? {
        (Response::Rules(r), _) => Ok(r),
        (other, _) => Err(unexpected(&other)),
    }
}

fn unexpected(r: &Response) -> QueryError {
    let code = match r {
        Response::Challenge(_) => b'A',
        Response::Info(_) => b'I',
        Response::Players(_) => b'D',
        Response::Rules(_) => b'E',
    };
    packet::PacketError::UnexpectedType(code).into()
}
