//! Converts the DB-IP "IP to Country Lite" CSV (`start,end,cc`) into the compact table
//! embedded by `src/geoip.rs`.
//!
//! Usage: `zcat dbip-country-lite-YYYY-MM.csv.gz | geoip-gen YYYYMM assets/geoip/country-v4.bin`
//!
//! File layout (all integers big-endian):
//! - header: magic `CS2G`, `u16` format version, `u32` data date (YYYYMM),
//!   `u32` range count, `u16` country count
//! - countries: `[u8; 2]` ISO codes
//! - range starts: sorted `u32` IPv4 addresses
//! - range countries: `u16` index into the country table, `0xFFFF` = unknown
//!
//! A range runs from its start up to the next range's start (or the end of the address space).

use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::net::Ipv4Addr;

const MAGIC: &[u8; 4] = b"CS2G";
const VERSION: u16 = 1;
const UNKNOWN: u16 = 0xFFFF;

fn main() {
    if let Err(e) = run() {
        eprintln!("geoip-gen: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [date, out] = args.as_slice() else {
        return Err("usage: geoip-gen YYYYMM OUT_FILE < dbip-country-lite.csv".into());
    };
    let date: u32 = date
        .parse()
        .ok()
        .filter(|d| (190001..=299912).contains(d))
        .ok_or("date must be YYYYMM")?;

    // (start, end, code) of every IPv4 row.
    let mut rows = Vec::new();
    for (n, line) in std::io::stdin().lock().lines().enumerate() {
        let line = line.map_err(|e| e.to_string())?;
        let mut cols = line.trim().split(',');
        let (Some(start), Some(end), Some(cc)) = (cols.next(), cols.next(), cols.next()) else {
            continue;
        };
        if start.contains(':') {
            continue; // IPv6
        }
        let bad = |what: &str| format!("line {}: bad {what}", n + 1);
        let start: Ipv4Addr = start.parse().map_err(|_| bad("start address"))?;
        let end: Ipv4Addr = end.parse().map_err(|_| bad("end address"))?;
        let cc = cc.trim().trim_matches('"');
        let code = match cc.as_bytes() {
            [a, b] if a.is_ascii_uppercase() && b.is_ascii_uppercase() && cc != "ZZ" => {
                Some([*a, *b])
            }
            [b'Z', b'Z'] => None,
            _ => return Err(bad("country code")),
        };
        rows.push((u32::from(start), u32::from(end), code));
    }
    if rows.is_empty() {
        return Err("no IPv4 rows in the input".into());
    }
    rows.sort_by_key(|r| r.0);

    // Country table, sorted for stable output.
    let countries: BTreeMap<[u8; 2], u16> = rows
        .iter()
        .filter_map(|r| r.2)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .enumerate()
        .map(|(i, c)| (c, i as u16))
        .collect();

    // Ranges as (start, index); gaps become unknown, equal neighbours are merged.
    let mut ranges: Vec<(u32, u16)> = Vec::new();
    let mut push = |start: u32, idx: u16| {
        if ranges.last().is_none_or(|&(_, last)| last != idx) {
            ranges.push((start, idx));
        }
    };
    let mut next: u64 = 0; // first address not covered yet
    for &(start, end, code) in &rows {
        if u64::from(end) < next {
            continue; // fully covered by an earlier row
        }
        let start = u64::from(start).max(next);
        if start > next {
            push(next as u32, UNKNOWN);
        }
        push(start as u32, code.map_or(UNKNOWN, |c| countries[&c]));
        next = u64::from(end) + 1;
    }
    if next <= u64::from(u32::MAX) {
        push(next as u32, UNKNOWN);
    }

    let mut buf = Vec::with_capacity(16 + countries.len() * 2 + ranges.len() * 6);
    buf.extend_from_slice(MAGIC);
    buf.extend_from_slice(&VERSION.to_be_bytes());
    buf.extend_from_slice(&date.to_be_bytes());
    buf.extend_from_slice(&(ranges.len() as u32).to_be_bytes());
    buf.extend_from_slice(&(countries.len() as u16).to_be_bytes());
    for code in countries.keys() {
        buf.extend_from_slice(code);
    }
    for &(start, _) in &ranges {
        buf.extend_from_slice(&start.to_be_bytes());
    }
    for &(_, idx) in &ranges {
        buf.extend_from_slice(&idx.to_be_bytes());
    }

    std::fs::File::create(out)
        .and_then(|mut f| f.write_all(&buf))
        .map_err(|e| format!("{out}: {e}"))?;
    eprintln!(
        "{} rows -> {} ranges, {} countries, {} bytes",
        rows.len(),
        ranges.len(),
        countries.len(),
        buf.len()
    );
    Ok(())
}
