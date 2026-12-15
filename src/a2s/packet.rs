//! Pure (no I/O) encoding and decoding of Source A2S packets.
//! Reference: https://developer.valvesoftware.com/wiki/Server_queries

use super::{Info, Player, Rule};

pub const SIMPLE_HEADER: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
pub const SPLIT_HEADER: [u8; 4] = [0xFE, 0xFF, 0xFF, 0xFF];

const A2S_INFO: u8 = b'T';
const A2S_PLAYER: u8 = b'U';
const A2S_RULES: u8 = b'V';
const S2C_CHALLENGE: u8 = b'A';
const S2A_INFO: u8 = b'I';
const S2A_PLAYER: u8 = b'D';
const S2A_RULES: u8 = b'E';

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PacketError {
    #[error("packet too short")]
    Truncated,
    #[error("unexpected response type 0x{0:02X}")]
    UnexpectedType(u8),
    #[error("invalid packet header")]
    BadHeader,
    #[error("compressed (bzip2) responses are not supported")]
    Compressed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Info,
    Players,
    Rules,
}

/// Build a request. `challenge` is `None` for the first attempt.
pub fn request(kind: Kind, challenge: Option<[u8; 4]>) -> Vec<u8> {
    let mut out = SIMPLE_HEADER.to_vec();
    match kind {
        Kind::Info => {
            out.push(A2S_INFO);
            out.extend_from_slice(b"Source Engine Query\0");
            if let Some(c) = challenge {
                out.extend_from_slice(&c);
            }
        }
        Kind::Players | Kind::Rules => {
            out.push(if kind == Kind::Players {
                A2S_PLAYER
            } else {
                A2S_RULES
            });
            out.extend_from_slice(&challenge.unwrap_or([0xFF; 4]));
        }
    }
    out
}

/// A complete (already reassembled) response payload, without the 4-byte FF header.
#[derive(Debug, PartialEq)]
pub enum Response {
    Challenge([u8; 4]),
    Info(Info),
    Players(Vec<Player>),
    Rules(Vec<Rule>),
}

pub fn parse_response(payload: &[u8]) -> Result<Response, PacketError> {
    let mut r = Reader::new(payload);
    match r.u8()? {
        S2C_CHALLENGE => {
            let b = r.bytes(4)?;
            Ok(Response::Challenge([b[0], b[1], b[2], b[3]]))
        }
        S2A_INFO => parse_info(&mut r).map(Response::Info),
        S2A_PLAYER => parse_players(&mut r).map(Response::Players),
        S2A_RULES => parse_rules(&mut r).map(Response::Rules),
        other => Err(PacketError::UnexpectedType(other)),
    }
}

fn parse_info(r: &mut Reader) -> Result<Info, PacketError> {
    let protocol = r.u8()?;
    let name = r.string()?;
    let map = r.string()?;
    let folder = r.string()?;
    let game = r.string()?;
    let app_id = r.u16()?;
    let players = r.u8()?;
    let max_players = r.u8()?;
    let bots = r.u8()?;
    let server_type = r.u8()? as char;
    let environment = r.u8()? as char;
    let password = r.u8()? != 0;
    let vac = r.u8()? != 0;
    let version = r.string()?;

    let mut info = Info {
        protocol,
        name,
        map,
        folder,
        game,
        app_id,
        players,
        max_players,
        bots,
        server_type,
        environment,
        password,
        vac,
        version,
        port: None,
        steam_id: None,
        keywords: None,
        game_id: None,
    };

    // Extra Data Flag is optional; tolerate truncated tails.
    let Ok(edf) = r.u8() else { return Ok(info) };
    if edf & 0x80 != 0 {
        info.port = Some(r.u16()?);
    }
    if edf & 0x10 != 0 {
        info.steam_id = Some(r.u64()?);
    }
    if edf & 0x40 != 0 {
        let _tv_port = r.u16()?;
        let _tv_name = r.string()?;
    }
    if edf & 0x20 != 0 {
        info.keywords = Some(r.string()?);
    }
    if edf & 0x01 != 0 {
        info.game_id = Some(r.u64()?);
    }
    Ok(info)
}

fn parse_players(r: &mut Reader) -> Result<Vec<Player>, PacketError> {
    let count = r.u8()?;
    let mut players = Vec::with_capacity(count as usize);
    for _ in 0..count {
        // Some servers announce more players than they send: stop quietly.
        let Ok(_index) = r.u8() else { break };
        let (Ok(name), Ok(score), Ok(duration)) = (r.string(), r.i32(), r.f32()) else {
            break;
        };
        players.push(Player {
            name,
            score,
            duration_secs: duration,
        });
    }
    Ok(players)
}

fn parse_rules(r: &mut Reader) -> Result<Vec<Rule>, PacketError> {
    let count = r.u16()?;
    let mut rules = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let (Ok(name), Ok(value)) = (r.string(), r.string()) else {
            break;
        };
        rules.push(Rule { name, value });
    }
    Ok(rules)
}

/// Header of one fragment of a split (multi-packet) response, Source format.
#[derive(Debug, PartialEq, Eq)]
pub struct SplitHeader {
    pub id: u32,
    pub total: u8,
    pub number: u8,
}

/// Parse a split packet (including its FE FF FF FF header). Returns the header and its payload.
pub fn parse_split(packet: &[u8]) -> Result<(SplitHeader, &[u8]), PacketError> {
    let mut r = Reader::new(packet);
    if r.bytes(4)? != SPLIT_HEADER {
        return Err(PacketError::BadHeader);
    }
    let id = r.u32()?;
    if id & 0x8000_0000 != 0 {
        return Err(PacketError::Compressed);
    }
    let total = r.u8()?;
    let number = r.u8()?;
    let _size = r.u16()?;
    if total == 0 || number >= total {
        return Err(PacketError::BadHeader);
    }
    Ok((SplitHeader { id, total, number }, r.rest()))
}

/// Little-endian cursor over a byte slice.
struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn bytes(&mut self, n: usize) -> Result<&'a [u8], PacketError> {
        let end = self.pos.checked_add(n).ok_or(PacketError::Truncated)?;
        let s = self.buf.get(self.pos..end).ok_or(PacketError::Truncated)?;
        self.pos = end;
        Ok(s)
    }

    fn rest(&mut self) -> &'a [u8] {
        let s = &self.buf[self.pos..];
        self.pos = self.buf.len();
        s
    }

    fn u8(&mut self) -> Result<u8, PacketError> {
        Ok(self.bytes(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, PacketError> {
        Ok(u16::from_le_bytes(self.bytes(2)?.try_into().unwrap()))
    }

    fn u32(&mut self) -> Result<u32, PacketError> {
        Ok(u32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }

    fn i32(&mut self) -> Result<i32, PacketError> {
        Ok(i32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }

    fn u64(&mut self) -> Result<u64, PacketError> {
        Ok(u64::from_le_bytes(self.bytes(8)?.try_into().unwrap()))
    }

    fn f32(&mut self) -> Result<f32, PacketError> {
        Ok(f32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }

    /// Null-terminated string; invalid UTF-8 is replaced, not rejected.
    fn string(&mut self) -> Result<String, PacketError> {
        let rest = &self.buf[self.pos..];
        let len = rest
            .iter()
            .position(|&b| b == 0)
            .ok_or(PacketError::Truncated)?;
        let s = String::from_utf8_lossy(&rest[..len]).into_owned();
        self.pos += len + 1;
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cstr(out: &mut Vec<u8>, s: &str) {
        out.extend_from_slice(s.as_bytes());
        out.push(0);
    }

    /// A CS2-like A2S_INFO answer, built by hand.
    fn sample_info() -> Vec<u8> {
        let mut p = vec![S2A_INFO, 17];
        cstr(&mut p, "Test Server | 128tick");
        cstr(&mut p, "de_dust2");
        cstr(&mut p, "csgo");
        cstr(&mut p, "Counter-Strike 2");
        p.extend_from_slice(&730u16.to_le_bytes());
        p.extend_from_slice(&[12, 20, 2, b'd', b'l', 0, 1]);
        cstr(&mut p, "1.40.5.3");
        p.push(0x80 | 0x10 | 0x20 | 0x01);
        p.extend_from_slice(&27015u16.to_le_bytes());
        p.extend_from_slice(&90_000_000_000_000_001u64.to_le_bytes());
        cstr(&mut p, "competitive,secure");
        p.extend_from_slice(&730u64.to_le_bytes());
        p
    }

    #[test]
    fn requests() {
        let info = request(Kind::Info, None);
        assert_eq!(&info[..5], &[0xFF, 0xFF, 0xFF, 0xFF, b'T']);
        assert!(info.ends_with(b"Source Engine Query\0"));
        let info_c = request(Kind::Info, Some([1, 2, 3, 4]));
        assert!(info_c.ends_with(&[1, 2, 3, 4]));
        assert_eq!(
            request(Kind::Players, None),
            vec![0xFF, 0xFF, 0xFF, 0xFF, b'U', 0xFF, 0xFF, 0xFF, 0xFF]
        );
        assert_eq!(
            request(Kind::Rules, Some([9, 8, 7, 6])),
            vec![0xFF, 0xFF, 0xFF, 0xFF, b'V', 9, 8, 7, 6]
        );
    }

    #[test]
    fn challenge() {
        assert_eq!(
            parse_response(&[b'A', 1, 2, 3, 4]),
            Ok(Response::Challenge([1, 2, 3, 4]))
        );
        assert_eq!(parse_response(&[b'A', 1]), Err(PacketError::Truncated));
    }

    #[test]
    fn info_full() {
        let Response::Info(i) = parse_response(&sample_info()).unwrap() else {
            panic!("not info")
        };
        assert_eq!(i.name, "Test Server | 128tick");
        assert_eq!(i.map, "de_dust2");
        assert_eq!(i.app_id, 730);
        assert_eq!((i.players, i.max_players, i.bots), (12, 20, 2));
        assert!(!i.password);
        assert!(i.vac);
        assert_eq!(i.port, Some(27015));
        assert_eq!(i.steam_id, Some(90_000_000_000_000_001));
        assert_eq!(i.keywords.as_deref(), Some("competitive,secure"));
        assert_eq!(i.game_id, Some(730));
    }

    #[test]
    fn info_without_edf_and_bad_utf8() {
        let mut p = vec![S2A_INFO, 17, 0xC3, 0x28, 0]; // invalid UTF-8 name
        for s in ["m", "f", "g"] {
            cstr(&mut p, s);
        }
        p.extend_from_slice(&730u16.to_le_bytes());
        p.extend_from_slice(&[0, 10, 0, b'd', b'w', 1, 0]);
        cstr(&mut p, "1.0");
        let Response::Info(i) = parse_response(&p).unwrap() else {
            panic!()
        };
        assert!(i.name.contains('\u{FFFD}'));
        assert!(i.password);
        assert_eq!(i.port, None);
    }

    #[test]
    fn info_truncated() {
        let full = sample_info();
        assert_eq!(parse_response(&full[..10]), Err(PacketError::Truncated));
    }

    #[test]
    fn players() {
        let mut p = vec![S2A_PLAYER, 2];
        p.push(0);
        cstr(&mut p, "alice");
        p.extend_from_slice(&15i32.to_le_bytes());
        p.extend_from_slice(&120.5f32.to_le_bytes());
        p.push(1);
        cstr(&mut p, "bob");
        p.extend_from_slice(&(-2i32).to_le_bytes());
        p.extend_from_slice(&3.0f32.to_le_bytes());
        let Response::Players(list) = parse_response(&p).unwrap() else {
            panic!()
        };
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "alice");
        assert_eq!(list[1].score, -2);
        assert!((list[0].duration_secs - 120.5).abs() < f32::EPSILON);

        // Announces 3 but sends 2: keep what we have.
        p[1] = 3;
        let Response::Players(list) = parse_response(&p).unwrap() else {
            panic!()
        };
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn rules() {
        let mut p = vec![S2A_RULES];
        p.extend_from_slice(&2u16.to_le_bytes());
        for s in ["mp_maxrounds", "24", "sv_cheats", "0"] {
            cstr(&mut p, s);
        }
        let Response::Rules(r) = parse_response(&p).unwrap() else {
            panic!()
        };
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].name, "mp_maxrounds");
        assert_eq!(r[1].value, "0");

        let mut empty = vec![S2A_RULES];
        empty.extend_from_slice(&0u16.to_le_bytes());
        assert_eq!(parse_response(&empty), Ok(Response::Rules(vec![])));
    }

    #[test]
    fn unexpected_type() {
        assert_eq!(parse_response(b"Z"), Err(PacketError::UnexpectedType(b'Z')));
        assert_eq!(parse_response(&[]), Err(PacketError::Truncated));
    }

    #[test]
    fn split() {
        let mut pkt = SPLIT_HEADER.to_vec();
        pkt.extend_from_slice(&0x1234u32.to_le_bytes());
        pkt.extend_from_slice(&[3, 1]);
        pkt.extend_from_slice(&1248u16.to_le_bytes());
        pkt.extend_from_slice(b"abc");
        let (h, payload) = parse_split(&pkt).unwrap();
        assert_eq!(
            h,
            SplitHeader {
                id: 0x1234,
                total: 3,
                number: 1
            }
        );
        assert_eq!(payload, b"abc");

        let mut compressed = pkt.clone();
        compressed[7] |= 0x80;
        assert_eq!(parse_split(&compressed), Err(PacketError::Compressed));

        let mut bad = pkt.clone();
        bad[9] = 3; // number == total
        assert_eq!(parse_split(&bad), Err(PacketError::BadHeader));
    }
}
