//! UDP transport: challenge handshake, split-packet reassembly, timeouts and RTT.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use tokio::net::UdpSocket;
use tokio::time::timeout;

use super::QueryError;
use super::packet::{self, Kind, Response, SIMPLE_HEADER, SPLIT_HEADER};

/// How many times a server may answer with a (new) challenge before we give up.
const MAX_CHALLENGES: usize = 3;
const MAX_DATAGRAM: usize = 65_535;

#[derive(Clone, Copy, Debug)]
pub struct QueryOptions {
    pub timeout: Duration,
    pub retries: u32,
}

impl Default for QueryOptions {
    fn default() -> Self {
        Self {
            timeout: Duration::from_millis(1500),
            retries: 1,
        }
    }
}

/// Send one A2S request and return the final (non-challenge) response
/// together with the round-trip time of the request that produced it.
pub async fn query(
    addr: SocketAddr,
    kind: Kind,
    opts: QueryOptions,
) -> Result<(Response, Duration), QueryError> {
    let mut last_err = QueryError::Timeout;
    for _ in 0..=opts.retries {
        match query_once(addr, kind, opts.timeout).await {
            Ok(r) => return Ok(r),
            // Retrying only helps against packet loss.
            Err(e @ QueryError::Timeout) => last_err = e,
            Err(e) => return Err(e),
        }
    }
    Err(last_err)
}

async fn query_once(
    addr: SocketAddr,
    kind: Kind,
    wait: Duration,
) -> Result<(Response, Duration), QueryError> {
    let bind: SocketAddr = if addr.is_ipv4() {
        "0.0.0.0:0".parse().unwrap()
    } else {
        "[::]:0".parse().unwrap()
    };
    let socket = UdpSocket::bind(bind).await?;
    socket.connect(addr).await?;

    let mut challenge = None;
    for _ in 0..MAX_CHALLENGES {
        let req = packet::request(kind, challenge);
        let started = Instant::now();
        socket.send(&req).await?;
        let payload = timeout(wait, recv_full(&socket))
            .await
            .map_err(|_| QueryError::Timeout)??;
        let rtt = started.elapsed();
        match packet::parse_response(&payload)? {
            Response::Challenge(c) => challenge = Some(c),
            resp => return Ok((resp, rtt)),
        }
    }
    Err(QueryError::ChallengeLoop)
}

/// Receive one logical response, reassembling split packets. Returns the payload
/// after the 4-byte FF header.
async fn recv_full(socket: &UdpSocket) -> Result<Vec<u8>, QueryError> {
    let mut buf = vec![0u8; MAX_DATAGRAM];
    let mut parts: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
    let mut split_id: Option<u32> = None;
    loop {
        let n = socket.recv(&mut buf).await?;
        let pkt = &buf[..n];
        if pkt.len() < 4 {
            continue;
        }
        if pkt[..4] == SIMPLE_HEADER {
            return Ok(pkt[4..].to_vec());
        }
        if pkt[..4] != SPLIT_HEADER {
            continue; // garbage, keep waiting
        }
        let (header, payload) = packet::parse_split(pkt)?;
        match split_id {
            None => split_id = Some(header.id),
            Some(id) if id != header.id => continue, // stale fragment of another answer
            Some(_) => {}
        }
        parts.insert(header.number, payload.to_vec());
        if parts.len() == header.total as usize {
            let joined: Vec<u8> = parts.into_values().flatten().collect();
            if joined.len() < 4 || joined[..4] != SIMPLE_HEADER {
                return Err(packet::PacketError::BadHeader.into());
            }
            return Ok(joined[4..].to_vec());
        }
    }
}
