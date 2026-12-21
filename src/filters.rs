use std::cmp::Ordering;
use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::geoip::Country;
use crate::model::{Addr, QueryStatus, ServerEntry};
use crate::modes::{GameMode, Signals};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Filter {
    /// Substring of the name or address, case-insensitive.
    pub text: String,
    /// Substring of the map name.
    pub map: String,
    pub hide_full: bool,
    pub hide_empty: bool,
    pub hide_bots_only: bool,
    /// 0 = no limit.
    pub max_ping: u32,
    pub vac_only: bool,
    pub hide_password: bool,
    pub hide_unresponsive: bool,
    /// Comma-separated tags.
    pub tags: String,
    /// `false`: every tag must be present. `true`: none of the tags may be present.
    pub tags_exclude: bool,
    /// Detected game modes; a server matching any of them is kept. Empty = all.
    pub game_modes: Vec<GameMode>,
    /// Server countries to keep. Empty = all.
    pub countries: Vec<Country>,
}

impl Filter {
    pub fn matches(&self, s: &ServerEntry) -> bool {
        if !self.matches_text(s) {
            return false;
        }
        if !self.map.trim().is_empty() && !contains_ci(&s.map, self.map.trim()) {
            return false;
        }
        if !self.game_modes.is_empty() {
            let signals = Signals::new(&s.name, &s.map, &s.tags);
            if !self.game_modes.iter().any(|&m| signals.is(m)) {
                return false;
            }
        }
        if !self.countries.is_empty() && !s.country.is_some_and(|c| self.countries.contains(&c)) {
            return false;
        }
        if self.hide_full && s.is_full() {
            return false;
        }
        if self.hide_empty && s.humans() == 0 && s.bots == 0 {
            return false;
        }
        if self.hide_bots_only && s.humans() == 0 && s.bots > 0 {
            return false;
        }
        if self.vac_only && !s.vac {
            return false;
        }
        if self.hide_password && s.password == Some(true) {
            return false;
        }
        if self.hide_unresponsive && s.status == QueryStatus::Failed {
            return false;
        }
        if self.max_ping > 0 {
            match (s.status, s.ping_ms) {
                (_, Some(p)) if p > self.max_ping => return false,
                (QueryStatus::Failed, _) => return false,
                _ => {} // still pending: keep until we know
            }
        }
        let has_tag = |tag: &str| {
            s.tags
                .split(',')
                .any(|t| t.trim().eq_ignore_ascii_case(tag))
        };
        let mut wanted = self
            .tags
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty());
        if self.tags_exclude {
            !wanted.any(has_tag)
        } else {
            wanted.all(has_tag)
        }
    }

    pub fn matches_text(&self, s: &ServerEntry) -> bool {
        let q = self.text.trim();
        q.is_empty() || contains_ci(&s.name, q) || s.addr.to_string().contains(q)
    }
}

fn contains_ci(haystack: &str, needle: &str) -> bool {
    haystack.to_lowercase().contains(&needle.to_lowercase())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortColumn {
    Name,
    Map,
    #[default]
    Players,
    Ping,
    Country,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SortState {
    pub column: SortColumn,
    pub ascending: bool,
}

impl Default for SortState {
    fn default() -> Self {
        Self {
            column: SortColumn::Players,
            ascending: false,
        }
    }
}

impl SortState {
    /// Clicking the active column flips the direction, another column selects it.
    pub fn click(&mut self, column: SortColumn) {
        if self.column == column {
            self.ascending = !self.ascending;
        } else {
            self.column = column;
            self.ascending = matches!(
                column,
                SortColumn::Name | SortColumn::Map | SortColumn::Ping | SortColumn::Country
            );
        }
    }
}

/// Which rows to show.
pub enum Scope<'a> {
    /// Every server, with all filters.
    All,
    /// Only these servers, text search only (favorites, history).
    Only(&'a HashSet<Addr>),
}

pub fn apply(
    servers: &[ServerEntry],
    filter: &Filter,
    sort: SortState,
    scope: Scope,
) -> Vec<usize> {
    let mut idx: Vec<usize> = servers
        .iter()
        .enumerate()
        .filter(|(_, s)| match &scope {
            Scope::All => filter.matches(s),
            Scope::Only(set) => set.contains(&s.addr) && filter.matches_text(s),
        })
        .map(|(i, _)| i)
        .collect();

    idx.sort_by(|&a, &b| {
        let (a, b) = (&servers[a], &servers[b]);
        let ord = match sort.column {
            SortColumn::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortColumn::Map => a.map.cmp(&b.map),
            SortColumn::Players => a.humans().cmp(&b.humans()).then(a.players.cmp(&b.players)),
            SortColumn::Ping => {
                // Unknown ping always goes last, whatever the direction.
                return match (a.ping_ms, b.ping_ms) {
                    (Some(x), Some(y)) => directed(x.cmp(&y), sort.ascending),
                    (Some(_), None) => Ordering::Less,
                    (None, Some(_)) => Ordering::Greater,
                    (None, None) => Ordering::Equal,
                };
            }
            SortColumn::Country => {
                // Unknown country always goes last, like unknown ping.
                return match (a.country, b.country) {
                    (Some(x), Some(y)) => directed(x.name().cmp(y.name()), sort.ascending),
                    (Some(_), None) => Ordering::Less,
                    (None, Some(_)) => Ordering::Greater,
                    (None, None) => Ordering::Equal,
                };
            }
        };
        directed(ord, sort.ascending)
    });
    idx
}

fn directed(o: Ordering, ascending: bool) -> Ordering {
    if ascending { o } else { o.reverse() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn srv(port: u16, name: &str, players: u32, bots: u32, ping: Option<u32>) -> ServerEntry {
        let mut s = ServerEntry::placeholder(
            format!("1.1.1.1:{port}").parse().unwrap(),
            port,
            name,
            "de_dust2",
        );
        s.players = players;
        s.bots = bots;
        s.max_players = 10;
        s.ping_ms = ping;
        s.status = if ping.is_some() {
            QueryStatus::Ok
        } else {
            QueryStatus::Pending
        };
        s
    }

    #[test]
    fn filter_rules() {
        let full = srv(1, "Full", 10, 0, Some(20));
        let empty = srv(2, "Empty", 0, 0, Some(20));
        let bots = srv(3, "Bots", 4, 4, Some(200));
        let mut f = Filter::default();
        assert!(f.matches(&full) && f.matches(&empty) && f.matches(&bots));

        f.hide_full = true;
        assert!(!f.matches(&full));
        f = Filter {
            hide_empty: true,
            ..Default::default()
        };
        assert!(!f.matches(&empty) && f.matches(&bots));
        f = Filter {
            hide_bots_only: true,
            ..Default::default()
        };
        assert!(!f.matches(&bots));
        f = Filter {
            max_ping: 100,
            ..Default::default()
        };
        assert!(!f.matches(&bots) && f.matches(&full));
        assert!(f.matches(&srv(4, "Pending", 1, 0, None)));
        f = Filter {
            text: "fUl".into(),
            ..Default::default()
        };
        assert!(f.matches(&full) && !f.matches(&empty));
        f = Filter {
            text: "1.1.1.1:2".into(),
            ..Default::default()
        };
        assert!(f.matches(&empty));
    }

    #[test]
    fn tag_filter() {
        let mut s = srv(1, "x", 1, 0, Some(1));
        s.tags = "competitive, secure,128tick".into();
        let f = Filter {
            tags: "secure, 128TICK".into(),
            ..Default::default()
        };
        assert!(f.matches(&s));
        let f = Filter {
            tags: "deathmatch".into(),
            ..Default::default()
        };
        assert!(!f.matches(&s));
    }

    #[test]
    fn tag_exclude_filter() {
        let mut s = srv(1, "x", 1, 0, Some(1));
        s.tags = "competitive, secure".into();
        let mut f = Filter {
            tags: "deathmatch, SECURE".into(),
            tags_exclude: true,
            ..Default::default()
        };
        assert!(!f.matches(&s));
        f.tags = "deathmatch, surf".into();
        assert!(f.matches(&s));
        f.tags = String::new();
        assert!(f.matches(&s));
    }

    #[test]
    fn game_mode_filter() {
        let surf = ServerEntry::placeholder("1.1.1.1:1".parse().unwrap(), 1, "x", "surf_mesa");
        let kz = ServerEntry::placeholder("1.1.1.1:2".parse().unwrap(), 2, "KZ | Global", "de_x");
        let dm = ServerEntry::placeholder("1.1.1.1:3".parse().unwrap(), 3, "DM only", "de_dust2");
        let mut f = Filter::default();
        assert!(f.matches(&surf) && f.matches(&kz) && f.matches(&dm));
        f.game_modes = vec![GameMode::Surf, GameMode::Kz];
        assert!(f.matches(&surf) && f.matches(&kz) && !f.matches(&dm));
    }

    #[test]
    fn sorting() {
        let servers = vec![
            srv(1, "b", 5, 0, Some(50)),
            srv(2, "a", 2, 0, None),
            srv(3, "c", 8, 0, Some(10)),
        ];
        let f = Filter::default();
        let mut sort = SortState::default(); // players desc
        assert_eq!(apply(&servers, &f, sort, Scope::All), vec![2, 0, 1]);
        sort.click(SortColumn::Ping); // ping asc, unknown last
        assert_eq!(apply(&servers, &f, sort, Scope::All), vec![2, 0, 1]);
        sort.click(SortColumn::Ping); // ping desc, unknown still last
        assert_eq!(apply(&servers, &f, sort, Scope::All), vec![0, 2, 1]);
        sort.click(SortColumn::Name);
        assert_eq!(apply(&servers, &f, sort, Scope::All), vec![1, 0, 2]);
    }

    fn with_country(mut s: ServerEntry, code: Option<&str>) -> ServerEntry {
        s.country = code.and_then(Country::from_code);
        s
    }

    #[test]
    fn country_filter_and_sort() {
        let servers = vec![
            with_country(srv(1, "se", 1, 0, Some(5)), Some("SE")),
            with_country(srv(2, "none", 1, 0, Some(5)), None),
            with_country(srv(3, "de", 1, 0, Some(5)), Some("DE")),
        ];
        let mut f = Filter::default();
        let mut sort = SortState::default();
        sort.click(SortColumn::Country); // by name asc: Germany, Sweden, unknown last
        assert_eq!(apply(&servers, &f, sort, Scope::All), vec![2, 0, 1]);
        sort.click(SortColumn::Country); // desc, unknown still last
        assert_eq!(apply(&servers, &f, sort, Scope::All), vec![0, 2, 1]);

        f.countries = vec![Country::from_code("SE").unwrap()];
        assert_eq!(apply(&servers, &f, sort, Scope::All), vec![0]);
    }

    #[test]
    fn countries_filter_from_old_config() {
        let f: Filter = toml::from_str("map = \"de_\"").unwrap();
        assert!(f.countries.is_empty());
        let f: Filter = toml::from_str("countries = [\"DE\", \"se\"]").unwrap();
        assert_eq!(
            f.countries,
            vec![
                Country::from_code("DE").unwrap(),
                Country::from_code("SE").unwrap()
            ]
        );
    }

    #[test]
    fn scope_only_ignores_other_filters() {
        let servers = vec![
            srv(1, "full", 10, 0, Some(5)),
            srv(2, "other", 1, 0, Some(5)),
        ];
        let only: HashSet<Addr> = [servers[0].addr].into();
        let f = Filter {
            hide_full: true,
            ..Default::default()
        };
        assert_eq!(
            apply(&servers, &f, SortState::default(), Scope::Only(&only)),
            vec![0]
        );
    }
}
