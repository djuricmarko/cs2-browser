//! Offline IPv4 → country lookup.
//!
//! The table in `assets/geoip/country-v4.bin` is built by `tools/geoip-gen` from the
//! DB-IP "IP to Country Lite" database (CC BY 4.0, <https://db-ip.com>) and compiled into
//! the binary, so lookups need no network and no files next to the executable.

mod names;

use std::fmt;
use std::net::IpAddr;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

static DB_BYTES: &[u8] = include_bytes!("../../assets/geoip/country-v4.bin");

const MAGIC: &[u8; 4] = b"CS2G";
const VERSION: u16 = 1;
const HEADER: usize = 16;
const UNKNOWN: u16 = 0xFFFF;

/// ISO 3166-1 alpha-2 country code, e.g. `DE`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Country([u8; 2]);

impl Country {
    pub fn from_code(code: &str) -> Option<Self> {
        match code.as_bytes() {
            [a, b] if a.is_ascii_alphabetic() && b.is_ascii_alphabetic() => {
                Some(Self([a.to_ascii_uppercase(), b.to_ascii_uppercase()]))
            }
            _ => None,
        }
    }

    pub fn code(&self) -> &str {
        // Only ever built from ASCII letters.
        std::str::from_utf8(&self.0).unwrap_or("??")
    }

    /// English short name, or "Unknown country" for codes missing from the table.
    pub fn name(&self) -> &'static str {
        names::name(self.code()).unwrap_or("Unknown country")
    }
}

impl fmt::Debug for Country {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Country({})", self.code())
    }
}

impl fmt::Display for Country {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl TryFrom<String> for Country {
    type Error = String;
    fn try_from(s: String) -> Result<Self, String> {
        Self::from_code(&s).ok_or_else(|| format!("invalid country code {s:?}"))
    }
}

impl From<Country> for String {
    fn from(c: Country) -> String {
        c.code().to_owned()
    }
}

/// Parsed view over the embedded table; borrows the bytes, nothing is copied.
struct Db<'a> {
    date: u32,
    countries: &'a [u8],
    starts: &'a [u8],
    indices: &'a [u8],
    len: usize,
}

impl<'a> Db<'a> {
    fn parse(bytes: &'a [u8]) -> Option<Self> {
        let be16 = |at: usize| Some(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
        let be32 = |at: usize| Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
        if bytes.get(..4)? != MAGIC || be16(4)? != VERSION {
            return None;
        }
        let date = be32(6)?;
        let len = be32(10)? as usize;
        let n_countries = be16(14)? as usize;
        let countries_end = HEADER + n_countries * 2;
        let starts_end = countries_end + len * 4;
        let indices_end = starts_end + len * 2;
        if bytes.len() != indices_end || len == 0 {
            return None;
        }
        Some(Self {
            date,
            countries: &bytes[HEADER..countries_end],
            starts: &bytes[countries_end..starts_end],
            indices: &bytes[starts_end..indices_end],
            len,
        })
    }

    fn start(&self, i: usize) -> u32 {
        u32::from_be_bytes(self.starts[i * 4..i * 4 + 4].try_into().unwrap())
    }

    fn lookup(&self, ip: u32) -> Option<Country> {
        // Last range whose start is <= ip.
        let (mut lo, mut hi) = (0, self.len);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.start(mid) <= ip {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let i = lo.checked_sub(1)?;
        let idx = u16::from_be_bytes(self.indices[i * 2..i * 2 + 2].try_into().unwrap());
        if idx == UNKNOWN {
            return None;
        }
        let at = usize::from(idx) * 2;
        let code = self.countries.get(at..at + 2)?;
        Some(Country([code[0], code[1]]))
    }
}

fn db() -> Option<&'static Db<'static>> {
    static DB: OnceLock<Option<Db<'static>>> = OnceLock::new();
    DB.get_or_init(|| {
        let db = Db::parse(DB_BYTES);
        if db.is_none() {
            eprintln!("geoip: embedded country table is invalid; countries are disabled");
        }
        db
    })
    .as_ref()
}

/// Country of a public IPv4 address. IPv6 and unknown/reserved ranges give `None`.
pub fn country(ip: IpAddr) -> Option<Country> {
    match ip {
        IpAddr::V4(v4) => db()?.lookup(u32::from(v4)),
        IpAddr::V6(_) => None,
    }
}

/// Release of the embedded data as YYYYMM, for the attribution line.
pub fn data_date() -> Option<u32> {
    db().map(|d| d.date)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn build(countries: &[&str], ranges: &[(Ipv4Addr, u16)]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(MAGIC);
        b.extend_from_slice(&VERSION.to_be_bytes());
        b.extend_from_slice(&202612u32.to_be_bytes());
        b.extend_from_slice(&(ranges.len() as u32).to_be_bytes());
        b.extend_from_slice(&(countries.len() as u16).to_be_bytes());
        for c in countries {
            b.extend_from_slice(c.as_bytes());
        }
        for (ip, _) in ranges {
            b.extend_from_slice(&u32::from(*ip).to_be_bytes());
        }
        for (_, idx) in ranges {
            b.extend_from_slice(&idx.to_be_bytes());
        }
        b
    }

    fn ip(s: &str) -> u32 {
        u32::from(s.parse::<Ipv4Addr>().unwrap())
    }

    #[test]
    fn lookup_edges_and_gaps() {
        let bytes = build(
            &["DE", "US"],
            &[
                (Ipv4Addr::new(0, 0, 0, 0), UNKNOWN),
                (Ipv4Addr::new(1, 0, 0, 0), 0),
                (Ipv4Addr::new(1, 0, 1, 0), UNKNOWN),
                (Ipv4Addr::new(2, 0, 0, 0), 1),
            ],
        );
        let db = Db::parse(&bytes).unwrap();
        let de = Country::from_code("DE");
        let us = Country::from_code("US");
        assert_eq!(db.date, 202612);
        assert_eq!(db.lookup(ip("0.0.0.0")), None);
        assert_eq!(db.lookup(ip("0.255.255.255")), None);
        assert_eq!(db.lookup(ip("1.0.0.0")), de);
        assert_eq!(db.lookup(ip("1.0.0.255")), de);
        assert_eq!(db.lookup(ip("1.0.1.0")), None);
        assert_eq!(db.lookup(ip("2.0.0.0")), us);
        assert_eq!(db.lookup(ip("255.255.255.255")), us);
    }

    #[test]
    fn first_range_above_zero() {
        let bytes = build(&["FR"], &[(Ipv4Addr::new(10, 0, 0, 0), 0)]);
        let db = Db::parse(&bytes).unwrap();
        assert_eq!(db.lookup(ip("9.255.255.255")), None);
        assert_eq!(db.lookup(ip("10.0.0.1")), Country::from_code("FR"));
    }

    #[test]
    fn rejects_bad_tables() {
        assert!(Db::parse(b"").is_none());
        assert!(Db::parse(b"XXXX\0\x01").is_none());
        let mut bytes = build(&["DE"], &[(Ipv4Addr::new(0, 0, 0, 0), 0)]);
        bytes.pop();
        assert!(Db::parse(&bytes).is_none());
    }

    #[test]
    fn embedded_table() {
        assert!(data_date().is_some());
        let lookup = |s: &str| country(s.parse().unwrap()).map(|c| c.code().to_owned());
        assert_eq!(lookup("8.8.8.8").as_deref(), Some("US"));
        assert_eq!(lookup("10.0.0.1"), None, "private ranges have no country");
        assert_eq!(lookup("::1"), None);
    }

    #[test]
    fn every_embedded_country_has_a_name() {
        let db = db().unwrap();
        for code in db.countries.chunks(2) {
            let c = Country([code[0], code[1]]);
            assert!(names::name(c.code()).is_some(), "missing name for {c}");
        }
    }

    #[test]
    fn serde_as_code() {
        let c = Country::from_code("se").unwrap();
        assert_eq!(serde_json::to_string(&c).unwrap(), r#""SE""#);
        let back: Country = serde_json::from_str(r#""SE""#).unwrap();
        assert_eq!(back, c);
        assert!(serde_json::from_str::<Country>(r#""SWE""#).is_err());
    }
}
