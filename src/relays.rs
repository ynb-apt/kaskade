//! Tor-Relay-Daten aus dem Konsens: pro Land die Anzahl Relays, Guards und Exits.
//!
//! Quelle ist `GETINFO ns/all` (ein Eintrag pro Relay, `r`-Zeile + `s`-Zeile mit Flags)
//! plus `GETINFO ip-to-country/<ip> …` im Batch. Der Parser arbeitet zeilenweise
//! (Streaming), damit die ~2 MB Antwort nicht erst als Vec<String> im Speicher landen.

use std::collections::{BTreeMap, HashMap};

use crate::countries;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub relays: u32,
    pub guards: u32,
    pub exits: u32,
    /// Summe der Konsens-Bandbreiten (Gewichte, grob kB/s) aller Relays bzw. der Exits.
    /// Tor wählt Relays nach diesem Gewicht: Der Anteil ist die Chance, gewählt zu werden.
    pub bw: u64,
    pub exit_bw: u64,
    /// Bandbreite der Guards ohne Exit-Flag: Nur die nimmt Tor als Einstieg, solange Exits knapp sind.
    pub guard_bw: u64,
}

/// Aggregierte Relay-Zahlen pro Land.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RelayStats {
    pub by_cc: BTreeMap<&'static str, Counts>,
    pub total: u32,
    /// Relays ohne bekanntes Land (GeoIP "??", Pseudo-Codes wie "eu").
    pub unknown: u32,
    /// true = aus dem Cache des letzten Laufs, noch nicht frisch vom laufenden Tor.
    pub from_cache: bool,
}

impl RelayStats {
    pub fn get(&self, cc: &str) -> Counts {
        self.by_cc.get(cc).copied().unwrap_or_default()
    }

    /// Länder nach Relay-Zahl absteigend.
    pub fn ranked(&self) -> Vec<&'static str> {
        let mut v: Vec<(&'static str, u32)> = self.by_cc.iter().map(|(cc, c)| (*cc, c.relays)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        v.into_iter().map(|(cc, _)| cc).collect()
    }

    /// Summe der Konsens-Gewichte aller Relays mit bekanntem Land.
    pub fn bw_total(&self) -> u64 {
        self.by_cc.values().map(|c| c.bw).sum()
    }

    /// Summe der Exit-Bandbreite aller Länder.
    pub fn exit_bw_total(&self) -> u64 {
        self.by_cc.values().map(|c| c.exit_bw).sum()
    }

    /// Anteil eines Landes an der Exit-Bandbreite (0…1); None ohne Bandbreiten-Daten.
    pub fn exit_share(&self, cc: &str) -> Option<f64> {
        let total = self.exit_bw_total();
        (total > 0).then(|| self.get(cc).exit_bw as f64 / total as f64)
    }

    /// Einfaches TSV für den Cache: `cc relays guards exits bw exit_bw guard_bw` (Tab-getrennt).
    pub fn to_tsv(&self) -> String {
        let mut s = String::from("# kaskade relay-cache: cc relays guards exits bw exit_bw guard_bw\n");
        for (cc, c) in &self.by_cc {
            s.push_str(&format!("{cc}\t{}\t{}\t{}\t{}\t{}\t{}\n", c.relays, c.guards, c.exits, c.bw, c.exit_bw, c.guard_bw));
        }
        s.push_str(&format!("??\t{}\t0\t0\t0\t0\t0\n", self.unknown));
        s
    }

    /// Liest auch die alten Formate mit vier (ohne Bandbreite) und sechs Spalten (ohne `guard_bw`).
    pub fn from_tsv(s: &str) -> Option<Self> {
        let mut st = RelayStats { from_cache: true, ..Default::default() };
        for line in s.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
            let f: Vec<&str> = line.split('\t').collect();
            if !matches!(f.len(), 4 | 6 | 7) {
                return None;
            }
            let n = |i: usize| f[i].parse::<u32>().ok();
            let b = |i: usize| f.get(i).map_or(Some(0), |v| v.parse::<u64>().ok());
            let c = Counts { relays: n(1)?, guards: n(2)?, exits: n(3)?, bw: b(4)?, exit_bw: b(5)?, guard_bw: b(6)? };
            st.total += c.relays;
            match countries::normalize(f[0]) {
                Some(cc) => {
                    st.by_cc.insert(cc, c);
                }
                None => st.unknown += c.relays,
            }
        }
        (!st.by_cc.is_empty()).then_some(st)
    }
}

/// Ein Relay aus `ns/all`.
#[derive(Clone, Debug, PartialEq)]
pub struct Relay {
    /// Identity-Fingerprint, Hex in Großbuchstaben (wie in `circuit-status`).
    pub fp: String,
    pub nick: String,
    pub ip: String,
    pub guard: bool,
    pub exit: bool,
    pub cc: Option<&'static str>,
    /// Konsens-Bandbreite (`w Bandwidth=`).
    pub bw: u32,
}

/// Streaming-Parser für die Datenzeilen von `GETINFO ns/all`.
#[derive(Default)]
pub struct NsParser {
    pub relays: Vec<Relay>,
}

impl NsParser {
    pub fn feed(&mut self, line: &str) {
        if let Some(rest) = line.strip_prefix("r ") {
            // r <nick> <identity b64> <digest> <date> <time> <ip> <orport> <dirport>
            let mut it = rest.split(' ');
            let nick = it.next();
            let id = it.next();
            let ip = it.nth(3);
            if let (Some(nick), Some(fp), Some(ip)) = (nick, id.and_then(b64_to_hex), ip) {
                self.relays.push(Relay {
                    fp,
                    nick: nick.to_string(),
                    ip: ip.to_string(),
                    guard: false,
                    exit: false,
                    cc: None,
                    bw: 0,
                });
            }
        } else if let Some(flags) = line.strip_prefix("s ") {
            if let Some(r) = self.relays.last_mut() {
                let mut exit = false;
                let mut bad_exit = false;
                for f in flags.split(' ') {
                    match f {
                        "Guard" => r.guard = true,
                        "Exit" => exit = true,
                        "BadExit" => bad_exit = true,
                        _ => {}
                    }
                }
                r.exit = exit && !bad_exit;
            }
        } else if let Some(w) = line.strip_prefix("w ") {
            if let Some(r) = self.relays.last_mut() {
                r.bw = w.split(' ').find_map(|kv| kv.strip_prefix("Bandwidth=")).and_then(|v| v.parse().ok()).unwrap_or(0);
            }
        }
    }
}

/// Wertet eine Zeile `ip-to-country/1.2.3.4=de` aus.
pub fn parse_ip_country(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix("ip-to-country/")?;
    rest.split_once('=')
}

pub fn aggregate(relays: &[Relay]) -> RelayStats {
    let mut st = RelayStats::default();
    for r in relays {
        st.total += 1;
        let Some(cc) = r.cc else {
            st.unknown += 1;
            continue;
        };
        let c = st.by_cc.entry(cc).or_default();
        c.relays += 1;
        c.guards += r.guard as u32;
        c.exits += r.exit as u32;
        c.bw += r.bw as u64;
        if r.exit {
            c.exit_bw += r.bw as u64;
        } else if r.guard {
            c.guard_bw += r.bw as u64;
        }
    }
    st
}

/// Fingerprint → (IP, Land), für die Länder der Circuit-Hops.
pub fn index(relays: &[Relay]) -> HashMap<String, (String, Option<&'static str>)> {
    relays.iter().map(|r| (r.fp.clone(), (r.ip.clone(), r.cc))).collect()
}

/// Base64 (ohne Padding, wie im Konsens) → Hex in Großbuchstaben.
pub fn b64_to_hex(s: &str) -> Option<String> {
    fn val(c: u8) -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    }
    let mut out = String::with_capacity(s.len() * 3 / 2);
    let (mut buf, mut bits) = (0u32, 0u32);
    for &c in s.trim_end_matches('=').as_bytes() {
        buf = (buf << 6) | val(c)?;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push_str(&format!("{:02X}", (buf >> bits) & 0xff));
        }
    }
    Some(out)
}

/// Erste zwei Oktette einer IPv4-Adresse ("1.2.3.4" → "1.2").
pub fn slash16(ip: &str) -> Option<&str> {
    let mut dots = ip.match_indices('.');
    dots.next()?;
    let (i, _) = dots.next()?;
    Some(&ip[..i])
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
r BaumiMiddleRelays AARRU4FvZE54rWG9Lt78faKFh6Q eix/SBJMXl6v9jToqznd2Ux9QSw 2038-01-01 00:00:00 91.66.247.27 9006 0
a [2a02:810c:82:aa00:be24:11ff:fe7f:e9a3]:9006
s Fast Running V2Dir Valid
w Bandwidth=3400
r Quintex152 AAjZZA/klH9z41X2fiDC0pC7xyw BDFFvjHa6+cyWRE+vo5pVxwriRk 2038-01-01 00:00:00 204.8.96.141 444 0
a [2620:7:6003::141]:81
s Exit Fast Guard Running Stable V2Dir Valid
w Bandwidth=12000
r badone AAoQ1DAR6kkoo19hBAX5K0QztNw 6QuhQBYyojOsiAubcSZD/ccPYqU 2038-01-01 00:00:00 104.53.221.159 9001 0
s BadExit Exit Fast Guard Running Stable Valid
w Bandwidth=200
r kaputt
s Fast Running
r anon AAoQ1DAR6kkoo19hBAX5K0QztNw 6QuhQBYyojOsiAubcSZD/ccPYqU 2038-01-01 00:00:00 10.1.2.3 9001 0
s Fast Running Valid";

    #[test]
    fn ns_parse() {
        let mut p = NsParser::default();
        for l in SAMPLE.lines() {
            p.feed(l);
        }
        let r = &p.relays;
        assert_eq!(r.len(), 4, "kaputte r-Zeile wird übersprungen");
        assert_eq!(r[0].nick, "BaumiMiddleRelays");
        assert_eq!(r[0].ip, "91.66.247.27");
        assert_eq!(r[0].fp, "00045153816F644E78AD61BD2EDEFC7DA28587A4");
        assert!(!r[0].guard && !r[0].exit);
        assert!(r[1].guard && r[1].exit);
        assert!(r[2].guard && !r[2].exit, "BadExit zählt nicht als Exit");
        assert_eq!((r[0].bw, r[1].bw, r[2].bw, r[3].bw), (3400, 12000, 200, 0));
        // Die s-Zeile nach der kaputten r-Zeile darf nicht auf badone landen.
        assert!(r[2].guard);
    }

    #[test]
    fn country_aggregate() {
        let mut p = NsParser::default();
        for l in SAMPLE.lines() {
            p.feed(l);
        }
        let geo: HashMap<&str, &str> = [
            "ip-to-country/91.66.247.27=de",
            "ip-to-country/204.8.96.141=us",
            "ip-to-country/104.53.221.159=US",
            "ip-to-country/10.1.2.3=??",
        ]
        .iter()
        .filter_map(|l| parse_ip_country(l))
        .collect();
        for r in &mut p.relays {
            r.cc = geo.get(r.ip.as_str()).and_then(|c| countries::normalize(c));
        }
        let st = aggregate(&p.relays);
        assert_eq!(st.total, 4);
        assert_eq!(st.unknown, 1);
        assert_eq!(st.get("de"), Counts { relays: 1, guards: 0, exits: 0, bw: 3400, exit_bw: 0, guard_bw: 0 });
        let us = Counts { relays: 2, guards: 2, exits: 1, bw: 12200, exit_bw: 12000, guard_bw: 200 };
        assert_eq!(st.get("us"), us, "BadExit zählt nicht als Exit-Kapazität, ein Exit nicht als Guard-Kapazität");
        assert_eq!(st.ranked(), vec!["us", "de"]);

        let back = RelayStats::from_tsv(&st.to_tsv()).unwrap();
        assert_eq!(back.by_cc, st.by_cc);
        assert_eq!(back.unknown, 1);
        assert!(back.from_cache);

        let idx = index(&p.relays);
        assert_eq!(idx["00045153816F644E78AD61BD2EDEFC7DA28587A4"], ("91.66.247.27".to_string(), Some("de")));
    }

    #[test]
    fn b64_and_subnet() {
        assert_eq!(b64_to_hex("AAAA").as_deref(), Some("000000"));
        assert_eq!(b64_to_hex("/w").as_deref(), Some("FF"));
        assert_eq!(b64_to_hex("a!b"), None);
        assert_eq!(slash16("91.66.247.27"), Some("91.66"));
        assert_eq!(slash16("nix"), None);
    }

    #[test]
    fn tsv_rejects_garbage() {
        assert!(RelayStats::from_tsv("").is_none());
        assert!(RelayStats::from_tsv("de\tx\t1\t1\n").is_none());
        // Alte Caches: ohne Bandbreite, ohne Guard-Bandbreite.
        let old = RelayStats::from_tsv("de\t3\t2\t1\t90\t40\nch\t1\t1\t0\n").unwrap();
        assert_eq!(old.get("de"), Counts { relays: 3, guards: 2, exits: 1, bw: 90, exit_bw: 40, guard_bw: 0 });
        assert_eq!(old.get("ch").bw, 0);
    }
}
