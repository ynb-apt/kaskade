//! Spielraum: Wie viel von Tors Netz eine Länderwahl übrig lässt.
//!
//! Tor wählt Relays nach Bandbreite. Der Anteil der erlaubten Länder an der Bandbreite einer
//! Position ist deshalb die Chance, dass Tor dort auch ohne Auswahl ein passendes Relay nähme; alle
//! drei Anteile zusammen sagen, wie viele der normalen Tor-Wege zur Auswahl passen. Je weniger das
//! sind, desto leichter fällst du auf, und desto öfter triffst du auf dieselben Relays.
//!
//! Das ist ein grobes Maß: Verwandte Relays (Familie, /16-Netz) und Tors genaue Gewichte fehlen.
//! Gegen den Konsens vom 2026-12-24 gerechnet lag es bei typischen Auswahlen höchstens ein Fünftel daneben.

use crate::app::percent;
use crate::i18n;
use crate::relays::{Counts, RelayStats};
use crate::selection::{Role, Selection};

/// Was für eine Position übrig bleibt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoleSpread {
    /// Zahl passender Relays.
    pub relays: u32,
    /// Ihr Anteil an Tors Bandbreite für diese Position (0…1).
    pub share: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spread {
    /// Entry, Middle, Exit; None = die Auswahl gilt dort nicht (Bridge als Einstieg).
    roles: [Option<RoleSpread>; 3],
}

/// Ab dieser Stufe abwärts ist die Auswahl einen Hinweis wert.
pub const NARROW: u8 = 2;

/// (Zahl, Bandbreite) der Relays eines Landes, die Tor für die Position nimmt. Guards mit Exit-Flag
/// setzt Tor als Exit ein, und Exits nicht als Middle, solange Exits knapp sind (seit Jahren so).
fn usable(r: Role, c: &Counts) -> (u32, u64) {
    match r {
        Role::Entry => (c.guards, c.guard_bw),
        Role::Middle => (c.relays, c.bw.saturating_sub(c.exit_bw)),
        Role::Exit => (c.exits, c.exit_bw),
    }
}

impl Spread {
    /// `bridges`: Die Bridge ist der Einstieg. `middle_ok`: Tor kennt MiddleNodes.
    pub fn new(sel: &Selection, st: &RelayStats, bridges: bool, middle_ok: bool) -> Self {
        let roles = Role::ALL.map(|r| {
            if bridges && r == Role::Entry {
                return None;
            }
            let free = sel.get(r).is_empty() || (r == Role::Middle && !middle_ok);
            let (mut relays, mut bw, mut all, mut all_bw) = (0, 0, 0, 0);
            for (cc, c) in &st.by_cc {
                let (n, b) = usable(r, c);
                all += n;
                all_bw += b;
                if !sel.is_excluded(cc) && (free || sel.has(r, cc)) {
                    relays += n;
                    bw += b;
                }
            }
            // Alte Caches kennen keine Bandbreite: dann zählt die Anzahl.
            let share = if all_bw > 0 {
                bw as f64 / all_bw as f64
            } else if all > 0 {
                f64::from(relays) / f64::from(all)
            } else {
                1.0
            };
            Some(RoleSpread { relays, share })
        });
        Spread { roles }
    }

    pub fn get(&self, r: Role) -> Option<RoleSpread> {
        self.roles[r as usize]
    }

    /// Anteil der normalen Tor-Wege, die zur Auswahl passen (0…1).
    pub fn fraction(&self) -> f64 {
        self.roles.iter().flatten().map(|r| r.share).product()
    }

    /// 5 = breit … 1 = sehr eng, eine Stufe je Zehnerpotenz.
    pub fn level(&self) -> u8 {
        match self.fraction() {
            p if p >= 0.5 => 5,
            p if p >= 0.1 => 4,
            p if p >= 0.01 => 3,
            p if p >= 0.001 => 2,
            _ => 1,
        }
    }

    pub fn label(&self) -> &'static str {
        match self.level() {
            5 => t!("breit", "wide"),
            4 => t!("recht breit", "fairly wide"),
            3 => t!("mittel", "medium"),
            2 => t!("eng", "narrow"),
            _ => t!("sehr eng", "very narrow"),
        }
    }

    /// „38 % der Wege“, „1 von 110 Wegen“
    pub fn odds(&self) -> String {
        let p = self.fraction();
        if p <= 0.0 {
            t!("kein Weg passt", "no route fits").into()
        } else if p >= 0.1 {
            tf!("{} der Wege", "{} of routes", percent(p))
        } else if p < 1e-6 {
            t!("1 von über 1 Mio. Wegen", "1 in over 1 million routes").into()
        } else {
            tf!("1 von {} Wegen", "1 in {} routes", i18n::thousands(two_digits(1.0 / p)))
        }
    }

    /// Die engste Position: Dort bringt ein weiteres Land am meisten.
    pub fn tightest(&self) -> Option<(Role, RoleSpread)> {
        Role::ALL
            .into_iter()
            .filter_map(|r| Some((r, self.get(r)?)))
            .min_by(|a, b| a.1.share.total_cmp(&b.1.share))
    }
}

/// Auf zwei Stellen gerundet (27 215 → 27 000): Genauer ist das Maß nicht.
fn two_digits(n: f64) -> u64 {
    let mut unit = 1.0;
    while n / unit >= 100.0 {
        unit *= 10.0;
    }
    ((n / unit).round() * unit) as u64
}

/// Anteil mit einer Stelle, wo es darauf ankommt: „38 %“, „7,1 %“, „0,3 %“, „<0,1 %“.
pub fn share(x: f64) -> String {
    let sp = i18n::percent_space();
    let p = x * 100.0;
    if p > 0.0 && p < 0.1 {
        format!("<{}{sp}%", i18n::decimal(0.1, 1))
    } else if p < 9.95 {
        format!("{}{sp}%", i18n::decimal(p, 1))
    } else {
        format!("{p:.0}{sp}%")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selection::PRESETS;

    fn demo() -> RelayStats {
        RelayStats::from_tsv(include_str!("../tools/demo-relays.tsv")).unwrap()
    }

    fn sel(entry: &[&'static str], middle: &[&'static str], exit: &[&'static str], exclude: &[&'static str]) -> Selection {
        Selection { entry: entry.to_vec(), middle: middle.to_vec(), exit: exit.to_vec(), exclude: exclude.to_vec() }
    }

    /// Typische Auswahlen mit echten Relay-Zahlen: So sollen die Stufen liegen.
    #[test]
    fn levels_for_typical_choices() {
        let st = demo();
        let level = |s: &Selection| Spread::new(s, &st, false, true).level();
        assert_eq!(level(&Selection::default()), 5);
        assert_eq!(level(&sel(&[], &[], &[], &["ru"])), 5);
        assert_eq!(level(&sel(&[], &[], &[], PRESETS[0].1)), 5, "Five Eyes sperren");
        assert_eq!(level(&sel(&[], &[], &["nl"], &[])), 4);
        assert_eq!(level(&sel(&[], &[], &["de"], &[])), 4);
        assert_eq!(level(&sel(&[], &[], &["at"], &[])), 3);
        assert_eq!(level(&sel(&[], &[], &["ch"], &[])), 2);
        assert_eq!(level(&sel(&[], &[], &[], PRESETS[2].1)), 2, "Fourteen Eyes sperren");
        assert_eq!(level(&sel(&["de"], &["se"], &["ch"], &[])), 1);
    }

    #[test]
    fn shares_and_odds() {
        let mut st = RelayStats::default();
        let c = |relays, guards, exits, guard_bw, exit_bw, bw| Counts { relays, guards, exits, bw, exit_bw, guard_bw };
        st.by_cc.insert("de", c(100, 60, 20, 600, 200, 1000));
        st.by_cc.insert("ch", c(10, 5, 2, 200, 50, 300));
        st.by_cc.insert("nl", c(50, 10, 30, 200, 750, 1000));
        let s = Spread::new(&sel(&["de"], &[], &["ch"], &["nl"]), &st, false, true);
        assert_eq!(s.get(Role::Entry), Some(RoleSpread { relays: 60, share: 0.6 }));
        // Middle automatisch, aber ohne NL: (800 + 250) von (800 + 250 + 250).
        let m = s.get(Role::Middle).unwrap();
        assert_eq!((m.relays, (m.share * 1000.0).round()), (110, 808.0));
        assert_eq!(s.get(Role::Exit), Some(RoleSpread { relays: 2, share: 0.05 }));
        assert_eq!(s.tightest().map(|(r, _)| r), Some(Role::Exit));
        assert_eq!((s.level(), s.label(), s.odds().as_str()), (3, "mittel", "1 von 41 Wegen"));
        // Mit Bridges zählt der Entry nicht; ohne MiddleNodes gilt die Middle-Wahl nicht.
        let s = Spread::new(&sel(&["ch"], &["ch"], &[], &[]), &st, true, false);
        assert_eq!((s.get(Role::Entry), s.fraction()), (None, 1.0));
        // Kein passendes Relay.
        let s = Spread::new(&sel(&[], &[], &["at"], &[]), &st, false, true);
        assert_eq!((s.level(), s.odds().as_str()), (1, "kein Weg passt"));
        // Alter Cache ohne Bandbreite: nach Anzahl.
        for c in st.by_cc.values_mut() {
            (c.bw, c.exit_bw, c.guard_bw) = (0, 0, 0);
        }
        let s = Spread::new(&sel(&[], &[], &["ch"], &[]), &st, false, true);
        assert_eq!(s.odds(), "1 von 26 Wegen");
    }

    #[test]
    fn numbers() {
        assert_eq!([two_digits(9.6), two_digits(41.2), two_digits(112.2), two_digits(27_215.0)], [10, 41, 110, 27_000]);
        assert_eq!([share(0.256), share(0.0706), share(0.0028), share(0.0002), share(0.0), share(1.0)], ["26 %", "7,1 %", "0,3 %", "<0,1 %", "0,0 %", "100 %"]);
        i18n::set(i18n::Lang::En);
        assert_eq!([share(0.0706), share(0.0002)], ["7.1%", "<0.1%"]);
        i18n::set(i18n::Lang::De);
    }
}
