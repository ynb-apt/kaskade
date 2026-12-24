//! Rollen-Auswahl: welche Länder für Entry (Guard), Middle und Exit erlaubt sind.
//! Leere Liste = automatisch (Tor wählt frei). Dazu Länder, die Tor nie benutzen soll.

use crate::spread::{share, Spread, NARROW};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Entry,
    Middle,
    Exit,
}

impl Role {
    pub const ALL: [Role; 3] = [Role::Entry, Role::Middle, Role::Exit];

    pub fn label(self) -> &'static str {
        match self {
            Role::Entry => "Entry",
            Role::Middle => "Middle",
            Role::Exit => "Exit",
        }
    }

    pub fn torrc_key(self) -> &'static str {
        match self {
            Role::Entry => "EntryNodes",
            Role::Middle => "MiddleNodes",
            Role::Exit => "ExitNodes",
        }
    }
}

/// Unterhalb dieser Zahl passender Relays wird gewarnt.
pub const MIN_RELAYS: u32 = 5;

/// Geheimdienst-Allianzen zum Ausschließen (Five, Nine, Fourteen Eyes).
pub const PRESETS: &[(&str, &[&str])] = &[
    ("Five Eyes", &["us", "gb", "ca", "au", "nz"]),
    ("Nine Eyes", &["us", "gb", "ca", "au", "nz", "dk", "fr", "nl", "no"]),
    ("Fourteen Eyes", &["us", "gb", "ca", "au", "nz", "dk", "fr", "nl", "no", "de", "be", "it", "es", "se"]),
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub entry: Vec<&'static str>,
    pub middle: Vec<&'static str>,
    pub exit: Vec<&'static str>,
    /// Nie verwenden, in keiner Rolle (`ExcludeNodes`).
    pub exclude: Vec<&'static str>,
}

impl Selection {
    pub fn get(&self, r: Role) -> &[&'static str] {
        match r {
            Role::Entry => &self.entry,
            Role::Middle => &self.middle,
            Role::Exit => &self.exit,
        }
    }

    fn get_mut(&mut self, r: Role) -> &mut Vec<&'static str> {
        match r {
            Role::Entry => &mut self.entry,
            Role::Middle => &mut self.middle,
            Role::Exit => &mut self.exit,
        }
    }

    pub fn has(&self, r: Role, cc: &str) -> bool {
        self.get(r).contains(&cc)
    }

    pub fn roles_of(&self, cc: &str) -> Vec<Role> {
        Role::ALL.into_iter().filter(|r| self.has(*r, cc)).collect()
    }

    /// Fügt das Land der Rolle hinzu oder nimmt es heraus, wenn es schon drin ist.
    /// Ein gesperrtes Land wird dabei entsperrt.
    pub fn toggle(&mut self, r: Role, cc: &'static str) {
        let v = self.get_mut(r);
        match v.iter().position(|c| *c == cc) {
            Some(i) => {
                v.remove(i);
            }
            None => {
                v.push(cc);
                self.exclude.retain(|c| *c != cc);
            }
        }
    }

    pub fn is_excluded(&self, cc: &str) -> bool {
        self.exclude.contains(&cc)
    }

    /// Land sperren (aus allen Rollen nehmen) oder wieder freigeben.
    pub fn toggle_exclude(&mut self, cc: &'static str) {
        if self.is_excluded(cc) {
            self.exclude.retain(|c| *c != cc);
        } else {
            for r in Role::ALL {
                self.remove_from(r, cc);
            }
            self.exclude.push(cc);
        }
    }

    /// Vorlage übernehmen: genau diese Länder sperren. Gibt zurück, welche dafür aus Rollen fielen.
    pub fn apply_preset(&mut self, ccs: &[&'static str]) -> Vec<&'static str> {
        let mut dropped = Vec::new();
        for cc in ccs {
            if !self.roles_of(cc).is_empty() {
                dropped.push(*cc);
            }
            for r in Role::ALL {
                self.remove_from(r, cc);
            }
        }
        self.exclude = ccs.to_vec();
        dropped
    }

    /// Name der Vorlage, die genau den gesperrten Ländern entspricht.
    pub fn preset_name(&self) -> Option<&'static str> {
        PRESETS.iter().find_map(|(name, ccs)| {
            (ccs.len() == self.exclude.len() && ccs.iter().all(|c| self.is_excluded(c))).then_some(*name)
        })
    }

    pub fn remove_from(&mut self, r: Role, cc: &str) {
        self.get_mut(r).retain(|c| *c != cc);
    }

    /// Aus allen Rollen nehmen und entsperren.
    pub fn remove(&mut self, cc: &str) {
        for r in Role::ALL {
            self.remove_from(r, cc);
        }
        self.exclude.retain(|c| *c != cc);
    }

    pub fn is_empty(&self) -> bool {
        self.entry.is_empty() && self.middle.is_empty() && self.exit.is_empty() && self.exclude.is_empty()
    }

    /// Wert für torrc/SETCONF: `{de},{nl}`.
    fn node_list(ccs: &[&str]) -> String {
        ccs.iter().map(|c| format!("{{{c}}}")).collect::<Vec<_>>().join(",")
    }

    /// Optionen mit ihren Werten (leer = zurücksetzen). Mit Bridges ist die Bridge der Einstieg,
    /// dann entfällt `EntryNodes` (`entry_ok = false`).
    fn options(&self, middle_supported: bool, entry_ok: bool) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        for r in Role::ALL {
            if (r == Role::Middle && !middle_supported) || (r == Role::Entry && !entry_ok) {
                continue;
            }
            out.push((r.torrc_key(), Self::node_list(self.get(r))));
        }
        out.push(("ExcludeNodes", Self::node_list(&self.exclude)));
        out
    }

    /// Ein einziger SETCONF für alle Rollen, damit Tor nie einen Zwischenzustand sieht.
    /// Ein Schlüssel ohne Wert setzt die Option zurück (leer = automatisch).
    pub fn setconf(&self, middle_supported: bool, entry_ok: bool) -> String {
        let mut parts = vec!["SETCONF".to_string()];
        for (k, v) in self.options(middle_supported, entry_ok) {
            parts.push(if v.is_empty() { k.to_string() } else { format!("{k}={v}") });
        }
        parts.push(format!("StrictNodes={}", u8::from(!self.is_empty())));
        parts.join(" ")
    }

    pub fn torrc(&self, middle_supported: bool, entry_ok: bool) -> String {
        let mut t = String::new();
        for (k, v) in self.options(middle_supported, entry_ok) {
            if !v.is_empty() {
                t.push_str(&format!("{k} {v}\n"));
            }
        }
        if !self.is_empty() {
            t.push_str("StrictNodes 1\n");
        }
        t
    }

    /// Kurze Datenschutz-/Funktionshinweise zur aktuellen Auswahl; `spread` fehlt ohne Relay-Daten.
    /// Mit `bridges` ist die Bridge der Einstieg, dann gelten die Entry-Länder nicht.
    pub fn warnings(&self, spread: Option<&Spread>, bridges: bool) -> Vec<String> {
        let mut w = Vec::new();
        if bridges && !self.entry.is_empty() {
            w.push(t!("Bridges aktiv: Entry-Länder gelten nicht", "Bridges on: entry countries do not apply").into());
        } else if !self.entry.is_empty() {
            w.push(t!("Entry fest: ersetzt deine Guards, leichter zu fingerprinten", "Fixed entry: replaces your guards, easier to fingerprint").into());
        }
        let same: Vec<String> =
            self.entry.iter().filter(|c| !bridges && self.exit.contains(c)).map(|c| c.to_uppercase()).collect();
        if !same.is_empty() {
            w.push(tf!("Entry und Exit im selben Land ({})", "Entry and exit in the same country ({})", same.join(", ")));
        }
        let Some(spread) = spread else { return w };
        // Zu wenige Relays, oder die Auswahl ist insgesamt eng: dann die engste Position nennen.
        let few = |r: Role| !self.get(r).is_empty() && spread.get(r).is_some_and(|x| x.relays < MIN_RELAYS);
        match spread.tightest() {
            Some((r, x)) if spread.level() <= NARROW && !few(r) => {
                let (role, p) = (r.label(), share(x.share));
                w.push(if self.get(r).is_empty() {
                    tf!("Gesperrt: nur noch {p} der {role}-Kapazität übrig", "Blocked: only {p} of {role} capacity left"; p, role)
                } else {
                    tf!(
                        "{role} hat nur {p} von Tors Kapazität: mehr Länder fallen weniger auf",
                        "{role} has only {p} of Tor's capacity: more countries stand out less"; role, p
                    )
                });
            }
            _ => {}
        }
        for r in Role::ALL.into_iter().filter(|r| few(*r)) {
            let what = match r {
                Role::Entry => t!("Guards", "guards"),
                Role::Middle => t!("Relays", "relays"),
                Role::Exit => t!("Exits", "exits"),
            };
            let (role, n) = (r.label(), spread.get(r).map_or(0, |x| x.relays));
            w.push(tf!("Nur {n} {what} für {role} – evtl. kein Circuit", "Only {n} {what} for {role} – maybe no circuit"; n, what, role));
        }
        w
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::relays::{Counts, RelayStats};

    #[test]
    fn toggle_and_remove() {
        let mut s = Selection::default();
        s.toggle(Role::Exit, "de");
        s.toggle(Role::Exit, "nl");
        s.toggle(Role::Entry, "de");
        assert_eq!(s.exit, vec!["de", "nl"]);
        assert_eq!(s.roles_of("de"), vec![Role::Entry, Role::Exit]);
        s.toggle(Role::Exit, "de");
        assert_eq!(s.exit, vec!["nl"]);
        s.remove("nl");
        assert!(s.exit.is_empty());
        assert_eq!(s.entry, vec!["de"]);
    }

    #[test]
    fn setconf_strings() {
        let mut s = Selection::default();
        assert_eq!(s.setconf(true, true), "SETCONF EntryNodes MiddleNodes ExitNodes ExcludeNodes StrictNodes=0");
        s.exit = vec!["de", "nl", "ch"];
        s.middle = vec!["se"];
        assert_eq!(
            s.setconf(true, true),
            "SETCONF EntryNodes MiddleNodes={se} ExitNodes={de},{nl},{ch} ExcludeNodes StrictNodes=1"
        );
        assert_eq!(s.setconf(false, true), "SETCONF EntryNodes ExitNodes={de},{nl},{ch} ExcludeNodes StrictNodes=1");
        assert_eq!(s.torrc(true, true), "MiddleNodes {se}\nExitNodes {de},{nl},{ch}\nStrictNodes 1\n");
        assert_eq!(Selection::default().torrc(true, true), "");
        // Gesperrte Länder; mit Bridges kein EntryNodes.
        s.entry = vec!["ch"];
        s.exclude = vec!["us", "gb"];
        assert_eq!(
            s.setconf(true, false),
            "SETCONF MiddleNodes={se} ExitNodes={de},{nl},{ch} ExcludeNodes={us},{gb} StrictNodes=1"
        );
        assert!(s.torrc(true, false).ends_with("ExcludeNodes {us},{gb}\nStrictNodes 1\n"));
        let only_ex = Selection { exclude: vec!["ru"], ..Default::default() };
        assert_eq!(only_ex.torrc(true, true), "ExcludeNodes {ru}\nStrictNodes 1\n");
    }

    #[test]
    fn exclude_and_presets() {
        let mut s = Selection { exit: vec!["de", "nl"], entry: vec!["us"], ..Default::default() };
        s.toggle_exclude("us");
        assert!(s.entry.is_empty() && s.is_excluded("us"), "Sperren nimmt aus den Rollen");
        s.toggle(Role::Exit, "us");
        assert!(!s.is_excluded("us") && s.exit.contains(&"us"), "Rolle wählen entsperrt");
        let dropped = s.apply_preset(PRESETS[2].1);
        assert_eq!(dropped, vec!["us", "nl", "de"]);
        assert!(s.exit.is_empty());
        assert_eq!(s.preset_name(), Some("Fourteen Eyes"));
        s.toggle_exclude("se");
        assert_eq!(s.preset_name(), None);
        s.remove("us");
        assert!(!s.is_excluded("us"));
    }

    #[test]
    fn warnings() {
        let mut st = RelayStats::default();
        st.by_cc.insert("de", Counts { relays: 1700, guards: 900, exits: 380, ..Default::default() });
        st.by_cc.insert("is", Counts { relays: 25, guards: 7, exits: 3, ..Default::default() });
        let warn = |s: &Selection| s.warnings(Some(&Spread::new(s, &st, false, true)), false);
        let mut s = Selection::default();
        assert!(warn(&s).is_empty());
        s.exit = vec!["is"];
        let w = warn(&s);
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("Nur 3 Exits"), "{w:?}");
        s.exit.push("de");
        assert!(warn(&s).is_empty());
        s.entry = vec!["de"];
        let w = warn(&s);
        assert!(w.iter().any(|x| x.contains("Guards")));
        assert!(w.iter().any(|x| x.contains("selben Land (DE)")));
        // Mit Bridges ist die Bridge der Einstieg: zu wenige Guards stören dann nicht.
        s = Selection { entry: vec!["at"], ..Default::default() };
        assert!(warn(&s).iter().any(|x| x.contains("Nur 0 Guards")));
        assert_eq!(s.warnings(Some(&Spread::new(&s, &st, true, true)), true), ["Bridges aktiv: Entry-Länder gelten nicht"]);
        // Ohne Relay-Daten keine Zahlen-Warnung.
        s = Selection { exit: vec!["is"], ..Default::default() };
        assert!(s.warnings(None, false).is_empty());
    }

    /// Mit echten Relay-Zahlen: Der Hinweis nennt die engste Position und was hilft.
    #[test]
    fn narrow_choices_name_the_bottleneck() {
        let st = RelayStats::from_tsv(include_str!("../tools/demo-relays.tsv")).unwrap();
        let warn = |s: &Selection| s.warnings(Some(&Spread::new(s, &st, false, true)), false);
        let ch = Selection { exit: vec!["ch"], ..Default::default() };
        let w = warn(&ch);
        assert!(w.len() == 1 && w[0].starts_with("Exit hat nur 0,") && w[0].contains("mehr Länder"), "{w:?}");
        let de = Selection { exit: vec!["de"], ..Default::default() };
        assert!(warn(&de).is_empty(), "ein großes Exit-Land ist kein Problem");
        let eyes = Selection { exclude: PRESETS[2].1.to_vec(), ..Default::default() };
        let w = warn(&eyes);
        assert!(w.len() == 1 && w[0].starts_with("Gesperrt: nur noch") && w[0].contains("Exit-Kapazität"), "{w:?}");
        assert!(warn(&Selection { exclude: PRESETS[0].1.to_vec(), ..Default::default() }).is_empty());
    }
}
