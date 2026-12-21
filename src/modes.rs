//! Game mode detection. CS2 servers do not report a game mode, so it is inferred from
//! the map prefix (`surf_`, `kz_`…), the server tags and whole words in the server name.
//! It is a heuristic: some servers will be missed or matched by more than one mode.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum GameMode {
    Competitive,
    Casual,
    Wingman,
    Deathmatch,
    Retakes,
    Executes,
    Surf,
    Bhop,
    Kz,
    Aim,
    Awp,
    Arena,
    HideAndSeek,
    Jailbreak,
    Zombie,
    Minigames,
    Deathrun,
    Gungame,
}

impl GameMode {
    /// Every mode, in the order shown in the filter.
    pub const ALL: [GameMode; 18] = [
        GameMode::Competitive,
        GameMode::Casual,
        GameMode::Wingman,
        GameMode::Deathmatch,
        GameMode::Retakes,
        GameMode::Executes,
        GameMode::Surf,
        GameMode::Bhop,
        GameMode::Kz,
        GameMode::Aim,
        GameMode::Awp,
        GameMode::Arena,
        GameMode::HideAndSeek,
        GameMode::Jailbreak,
        GameMode::Zombie,
        GameMode::Minigames,
        GameMode::Deathrun,
        GameMode::Gungame,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GameMode::Competitive => "Competitive",
            GameMode::Casual => "Casual",
            GameMode::Wingman => "Wingman",
            GameMode::Deathmatch => "Deathmatch",
            GameMode::Retakes => "Retakes",
            GameMode::Executes => "Executes",
            GameMode::Surf => "Surf",
            GameMode::Bhop => "Bhop",
            GameMode::Kz => "KZ",
            GameMode::Aim => "Aim",
            GameMode::Awp => "AWP",
            GameMode::Arena => "1v1 Arena",
            GameMode::HideAndSeek => "Hide and Seek",
            GameMode::Jailbreak => "Jailbreak",
            GameMode::Zombie => "Zombie",
            GameMode::Minigames => "Minigames",
            GameMode::Deathrun => "Deathrun",
            GameMode::Gungame => "Gungame / Arms Race",
        }
    }

    fn rule(self) -> Rule {
        let r = |map_prefixes, tags, words| Rule {
            map_prefixes,
            tags,
            words,
        };
        match self {
            GameMode::Competitive => r(
                &[],
                &["competitive", "5v5"],
                &["competitive", "5v5", "pug", "pugs", "scrim", "matchmaking"],
            ),
            GameMode::Casual => r(&[], &["casual"], &["casual"]),
            GameMode::Wingman => r(&[], &["wingman", "2v2"], &["wingman", "2v2"]),
            GameMode::Deathmatch => r(
                &[],
                &["deathmatch", "dm", "ffa"],
                &["dm", "deathmatch", "ffa", "ffadm", "hsdm"],
            ),
            GameMode::Retakes => r(&[], &["retake", "retakes"], &["retake", "retakes"]),
            GameMode::Executes => r(&[], &["execute", "executes"], &["execute", "executes"]),
            GameMode::Surf => r(
                &["surf_"],
                &["surf", "surftimer"],
                &["surf", "surfing", "surftimer"],
            ),
            GameMode::Bhop => r(
                &["bhop_"],
                &["bhop", "bunnyhop"],
                &["bhop", "bunnyhop", "bunny hop"],
            ),
            GameMode::Kz => r(
                &["kz_", "kzpro_", "bkz_", "skz_", "xc_", "vnl_"],
                &["kz", "kreedz", "climb", "cs2kz"],
                &["kz", "kreedz", "climb", "cs2kz"],
            ),
            GameMode::Aim => r(&["aim_"], &["aim"], &["aim"]),
            GameMode::Awp => r(&["awp_"], &["awp"], &["awp"]),
            GameMode::Arena => r(
                &["am_"],
                &["1v1", "arena", "multi1v1"],
                &["1v1", "arena", "arenas", "multi1v1"],
            ),
            GameMode::HideAndSeek => r(
                &["hns_"],
                &["hns", "hideandseek"],
                &["hns", "hidenseek", "hide and seek", "hide n seek"],
            ),
            GameMode::Jailbreak => r(
                &["jb_", "ba_jail"],
                &["jailbreak", "jb"],
                &["jailbreak", "jail", "jb"],
            ),
            GameMode::Zombie => r(
                &["ze_", "zm_", "zr_"],
                &["zombie", "zombies", "ze", "zombieescape", "zombiemod"],
                &["zombie", "zombies", "ze", "zm", "zombie escape"],
            ),
            GameMode::Minigames => r(
                &["mg_"],
                &["minigame", "minigames"],
                &["minigame", "minigames", "mg"],
            ),
            GameMode::Deathrun => r(&["dr_", "deathrun_"], &["deathrun"], &["deathrun"]),
            GameMode::Gungame => r(
                &["ar_", "gg_"],
                &["gungame", "armsrace"],
                &["gungame", "armsrace", "arms race"],
            ),
        }
    }
}

struct Rule {
    /// Lowercase map name prefixes.
    map_prefixes: &'static [&'static str],
    /// Exact tags, case-insensitive.
    tags: &'static [&'static str],
    /// Whole words (or space-separated phrases) in the lowercase server name.
    words: &'static [&'static str],
}

/// A server's name, map and tags, normalized once so several modes can be checked cheaply.
pub struct Signals<'a> {
    map: String,
    tags: &'a str,
    /// Name as lowercase alphanumeric words, joined and surrounded by single spaces.
    words: String,
}

impl<'a> Signals<'a> {
    pub fn new(name: &str, map: &str, tags: &'a str) -> Self {
        let lower = name.to_lowercase();
        let mut words = String::with_capacity(lower.len() + 2);
        words.push(' ');
        for w in lower
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
        {
            words.push_str(w);
            words.push(' ');
        }
        Self {
            map: map.trim().to_lowercase(),
            tags,
            words,
        }
    }

    pub fn is(&self, mode: GameMode) -> bool {
        let rule = mode.rule();
        rule.map_prefixes.iter().any(|p| self.map.starts_with(p))
            || self
                .tags
                .split(',')
                .map(str::trim)
                .any(|t| rule.tags.iter().any(|r| t.eq_ignore_ascii_case(r)))
            || rule.words.iter().any(|w| self.has_word(w))
    }

    /// `w` appears as whole words: preceded and followed by a separator.
    fn has_word(&self, w: &str) -> bool {
        let h = &self.words;
        h.match_indices(w)
            .any(|(i, _)| h[..i].ends_with(' ') && h[i + w.len()..].starts_with(' '))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is(mode: GameMode, name: &str, map: &str, tags: &str) -> bool {
        Signals::new(name, map, tags).is(mode)
    }

    #[test]
    fn by_map_prefix() {
        assert!(is(GameMode::Surf, "x", "surf_utopia_njv", ""));
        assert!(is(GameMode::Kz, "x", "KZ_Grotto", ""));
        assert!(is(GameMode::Zombie, "x", "ze_mako_reactor", ""));
        assert!(is(GameMode::Jailbreak, "x", "ba_jail_electric", ""));
        assert!(!is(GameMode::Surf, "x", "de_dust2", ""));
    }

    #[test]
    fn by_tag() {
        assert!(is(
            GameMode::Deathmatch,
            "x",
            "de_mirage",
            "secure, Deathmatch"
        ));
        assert!(is(GameMode::Retakes, "x", "de_inferno", "retakes,128tick"));
        assert!(!is(
            GameMode::Deathmatch,
            "x",
            "de_mirage",
            "competitive,secure"
        ));
    }

    #[test]
    fn by_name_whole_words() {
        assert!(is(
            GameMode::Deathmatch,
            "[EU] FFA DM | Headshot only",
            "de_mirage",
            ""
        ));
        assert!(is(GameMode::Deathmatch, "Best-DM#1", "de_mirage", ""));
        assert!(is(GameMode::Arena, "Multi 1v1 Arena", "de_dust2", ""));
        assert!(is(
            GameMode::HideAndSeek,
            "Hide and Seek 24/7",
            "de_dust2",
            ""
        ));
        assert!(is(GameMode::Kz, "CS2KZ | Global", "de_dust2", ""));
        // No partial words: "admin" is not "dm", "ze" is not "zero".
        assert!(!is(GameMode::Deathmatch, "Admin's server", "de_dust2", ""));
        assert!(!is(GameMode::Zombie, "Zero ping", "de_dust2", ""));
        assert!(!is(GameMode::Surf, "Surfers paradise", "de_dust2", ""));
    }

    #[test]
    fn several_modes() {
        let s = Signals::new("Surf & Bhop", "surf_beginner", "");
        assert!(s.is(GameMode::Surf) && s.is(GameMode::Bhop) && !s.is(GameMode::Kz));
    }

    #[test]
    fn every_mode_has_a_label_and_rule() {
        for m in GameMode::ALL {
            assert!(!m.label().is_empty());
            let r = m.rule();
            assert!(!r.tags.is_empty() && !r.words.is_empty());
        }
    }
}
