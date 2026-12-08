//! Profile und die zuletzt genutzte Auswahl, als einfache Textdateien in `~/.config/kaskade`.
//!
//! `profiles.conf` – ein Abschnitt pro Profil:
//! ```text
//! [Deutschland raus]
//! entry =
//! middle = se
//! exit = de, nl
//! exclude = us, gb             (nie verwenden; Zeile darf fehlen)
//! vpn = proton/NL-FREE-12      (oder „aus“; ohne Zeile bleibt das VPN, wie es ist)
//! ```
//!
//! `ui.toml` – Zustand beim Beenden: `marker`, `entry`, `middle`, `exit`, `vpn` (Werte in "…")
//! die gezogenen Fenstergrößen (`panel_breite`, `log_hoehe`, `profile_hoehe`, `land_hoehe`, `vpn_hoehe`)
//! und die Extras (`bridges`, `auto_neu_verbinden`, `neue_route_min`, `http_proxy`, `programm`, `sprache`).
//! Die Schlüssel und Werte bleiben in jeder Sprache gleich (deutsch), nur die Oberfläche wechselt.

use crate::bridges::BridgeMode;
use crate::countries;
use crate::i18n::Lang;
use crate::selection::{Role, Selection};

/// Höchstlänge eines Profilnamens (passt so ins Seitenpanel).
pub const MAX_NAME: usize = 24;

/// Was ein Profil mit dem VPN macht.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum VpnChoice {
    /// Nicht festgelegt (z. B. weil beim Speichern kein VPN eingerichtet war): nichts ändern.
    #[default]
    Keep,
    Off,
    /// `anbieter/name`, z. B. `proton/NL-FREE-12`.
    Server(String),
}

impl VpnChoice {
    fn parse(v: &str) -> Self {
        match v.trim() {
            "" => Self::Keep,
            "aus" | "off" | "kein" => Self::Off,
            s => Self::Server(s.to_string()),
        }
    }

    fn value(&self) -> Option<&str> {
        match self {
            Self::Keep => None,
            Self::Off => Some("aus"),
            Self::Server(s) => Some(s),
        }
    }

    /// Kurz fürs Panel: „VPN NL-FREE-12“, „ohne VPN“ oder leer.
    pub fn label(&self) -> String {
        match self {
            Self::Keep => String::new(),
            Self::Off => t!("ohne VPN", "no VPN").into(),
            Self::Server(s) => format!("VPN {}", s.rsplit('/').next().unwrap_or(s)),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub name: String,
    pub sel: Selection,
    pub vpn: VpnChoice,
}

/// Name bereinigen: keine Klammern (Abschnittsgrenzen), keine Steuerzeichen, begrenzte Länge.
pub fn clean_name(s: &str) -> String {
    let s: String = s.chars().filter(|c| !c.is_control() && *c != '[' && *c != ']').collect();
    s.trim().chars().take(MAX_NAME).collect::<String>().trim().to_string()
}

/// `key = value` oder `key = "value"`.
fn kv(line: &str) -> Option<(String, &str)> {
    let (k, v) = line.split_once('=')?;
    Some((k.trim().to_ascii_lowercase(), v.trim().trim_matches('"').trim()))
}

/// „de, nl ch“ → [de, nl, ch]; Unbekanntes fällt weg, Doppeltes auch.
fn codes(v: &str) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for t in v.split([',', ' ', ';']).filter(|t| !t.is_empty()) {
        if let Some(cc) = countries::normalize(t) {
            if !out.contains(&cc) {
                out.push(cc);
            }
        }
    }
    out
}

fn set_role(sel: &mut Selection, key: &str, v: &str) -> bool {
    let list = match key {
        "entry" => &mut sel.entry,
        "middle" => &mut sel.middle,
        "exit" => &mut sel.exit,
        "exclude" | "nie" => &mut sel.exclude,
        _ => return false,
    };
    *list = codes(v);
    true
}

fn role_value(sel: &Selection, r: Role) -> String {
    sel.get(r).join(", ")
}

pub fn parse_profiles(text: &str) -> Vec<Profile> {
    let mut out: Vec<Profile> = Vec::new();
    // Zeilen gehören zum letzten gültigen Abschnitt; vor dem ersten oder nach „[]“ zu keinem.
    let mut in_profile = false;
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            let name = clean_name(name);
            in_profile = !name.is_empty();
            if in_profile {
                out.push(Profile { name, sel: Selection::default(), vpn: VpnChoice::Keep });
            }
            continue;
        }
        if !in_profile {
            continue;
        }
        let (Some(p), Some((k, v))) = (out.last_mut(), kv(line)) else { continue };
        if k == "vpn" {
            p.vpn = VpnChoice::parse(v);
        } else {
            set_role(&mut p.sel, &k, v);
        }
    }
    // Gleicher Name zweimal: der spätere gewinnt.
    let mut seen: Vec<String> = Vec::new();
    let mut dedup: Vec<Profile> = Vec::new();
    for p in out.into_iter().rev() {
        let key = p.name.to_lowercase();
        if !seen.contains(&key) {
            seen.push(key);
            dedup.push(p);
        }
    }
    dedup.reverse();
    dedup
}

pub fn write_profiles(list: &[Profile]) -> String {
    let mut s = String::from("# kaskade-Profile: Länder je Rolle (ISO-Codes) und optional ein VPN-Server.\n");
    for p in list {
        s.push_str(&format!("\n[{}]\n", p.name));
        for (r, key) in [(Role::Entry, "entry"), (Role::Middle, "middle"), (Role::Exit, "exit")] {
            s.push_str(&format!("{key} = {}\n", role_value(&p.sel, r)));
        }
        if !p.sel.exclude.is_empty() {
            s.push_str(&format!("exclude = {}\n", p.sel.exclude.join(", ")));
        }
        if let Some(v) = p.vpn.value() {
            s.push_str(&format!("vpn = {v}\n"));
        }
    }
    s
}

/// Vom User gezogene Größen (Spalten bzw. Zeilen). `None` = automatisch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayoutPrefs {
    /// Breite des Seitenpanels.
    pub side: Option<u16>,
    /// Höhe des Logs (mit Rahmen).
    pub log: Option<u16>,
    pub profiles: Option<u16>,
    pub land: Option<u16>,
    /// Höhe der aufgeklappten VPN-Liste.
    pub vpn: Option<u16>,
}

const LAYOUT_KEYS: [&str; 5] = ["panel_breite", "log_hoehe", "profile_hoehe", "land_hoehe", "vpn_hoehe"];

impl LayoutPrefs {
    fn slot(&mut self, key: &str) -> Option<&mut Option<u16>> {
        Some(match key {
            "panel_breite" => &mut self.side,
            "log_hoehe" => &mut self.log,
            "profile_hoehe" => &mut self.profiles,
            "land_hoehe" => &mut self.land,
            "vpn_hoehe" => &mut self.vpn,
            _ => return None,
        })
    }
}

/// Schalter aus dem Extras-Dialog (o).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub bridges: BridgeMode,
    /// Nach einem Abbruch (Tor beendet, VPN weg) selbst neu verbinden – wie bei einem VPN-Client.
    pub auto_reconnect: bool,
    /// Alle n Minuten eine neue Route; 0 = aus.
    pub rotate_min: u16,
    /// HTTP-Proxy neben SOCKS.
    pub http_proxy: bool,
    /// Zuletzt über Tor gestartetes Programm.
    pub app_cmd: String,
    /// In den Extras gewählte Sprache; None = Systemsprache.
    pub lang: Option<Lang>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            bridges: BridgeMode::Off,
            auto_reconnect: true,
            rotate_min: 0,
            http_proxy: true,
            app_cmd: String::new(),
            lang: None,
        }
    }
}

/// Wahlmöglichkeiten für „Neue Route alle …“.
pub const ROTATE_STEPS: [u16; 4] = [0, 10, 30, 60];

fn on_off(v: &str) -> Option<bool> {
    match v.to_ascii_lowercase().as_str() {
        "an" | "ja" | "on" | "true" | "1" => Some(true),
        "aus" | "nein" | "off" | "false" | "0" => Some(false),
        _ => None,
    }
}

fn an_aus(b: bool) -> &'static str {
    if b {
        "an"
    } else {
        "aus"
    }
}

/// Zustand aus ui.toml.
#[derive(Debug, Default, PartialEq)]
pub struct UiState {
    pub marker: Option<String>,
    pub sel: Selection,
    pub vpn: VpnChoice,
    pub layout: LayoutPrefs,
    pub settings: Settings,
}

pub fn parse_state(text: &str) -> UiState {
    let mut st = UiState::default();
    for line in text.lines().map(str::trim) {
        if line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = kv(line) else { continue };
        match k.as_str() {
            "marker" => st.marker = Some(v.to_string()),
            "vpn" => st.vpn = VpnChoice::parse(v),
            "bridges" => st.settings.bridges = BridgeMode::parse(v).unwrap_or_default(),
            "auto_neu_verbinden" => st.settings.auto_reconnect = on_off(v).unwrap_or(true),
            "neue_route_min" => st.settings.rotate_min = v.parse().ok().filter(|n| *n <= 24 * 60).unwrap_or(0),
            "http_proxy" => st.settings.http_proxy = on_off(v).unwrap_or(true),
            "sprache" | "lang" | "language" => st.settings.lang = Lang::parse(v),
            "programm" => {
                // Anführungszeichen im Befehl bleiben erhalten, nur das äußere Paar fällt weg.
                let raw = line.split_once('=').map(|x| x.1.trim()).unwrap_or("");
                let raw = raw.strip_prefix('"').and_then(|r| r.strip_suffix('"')).unwrap_or(raw);
                st.settings.app_cmd = raw.trim().to_string();
            }
            _ => {
                if let Some(slot) = st.layout.slot(&k) {
                    // Unsinn (0, Text, riesig) heißt: automatisch.
                    *slot = v.parse().ok().filter(|n| (1..=500).contains(n));
                } else {
                    set_role(&mut st.sel, &k, v);
                }
            }
        }
    }
    st
}

pub fn write_state(marker: &str, sel: &Selection, vpn: &VpnChoice, layout: &LayoutPrefs, set: &Settings) -> String {
    let mut s = format!("# kaskade: Einstellungen und zuletzt genutzte Auswahl\nmarker = \"{marker}\"\n");
    for (r, key) in [(Role::Entry, "entry"), (Role::Middle, "middle"), (Role::Exit, "exit")] {
        s.push_str(&format!("{key} = \"{}\"\n", role_value(sel, r)));
    }
    if !sel.exclude.is_empty() {
        s.push_str(&format!("exclude = \"{}\"\n", sel.exclude.join(", ")));
    }
    if let Some(v) = vpn.value() {
        s.push_str(&format!("vpn = \"{v}\"\n"));
    }
    let mut l = *layout;
    for key in LAYOUT_KEYS {
        if let Some(Some(n)) = l.slot(key).map(|v| *v) {
            s.push_str(&format!("{key} = {n}\n"));
        }
    }
    s.push_str(&format!(
        "bridges = \"{}\"\nauto_neu_verbinden = \"{}\"\nneue_route_min = {}\nhttp_proxy = \"{}\"\n",
        set.bridges.key(),
        an_aus(set.auto_reconnect),
        set.rotate_min,
        an_aus(set.http_proxy)
    ));
    let cmd: String = set.app_cmd.chars().filter(|c| !c.is_control()).collect();
    if !cmd.trim().is_empty() {
        s.push_str(&format!("programm = \"{}\"\n", cmd.trim()));
    }
    if let Some(l) = set.lang {
        s.push_str(&format!("sprache = \"{}\"\n", l.key()));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sel(entry: &[&'static str], middle: &[&'static str], exit: &[&'static str]) -> Selection {
        Selection { entry: entry.to_vec(), middle: middle.to_vec(), exit: exit.to_vec(), exclude: vec![] }
    }

    #[test]
    fn profiles_roundtrip() {
        let list = vec![
            Profile { name: "Deutschland raus".into(), sel: sel(&[], &["se"], &["de", "nl"]), vpn: VpnChoice::Server("proton/NL-FREE-12".into()) },
            Profile { name: "Schweiz".into(), sel: sel(&["ch"], &[], &["ch"]), vpn: VpnChoice::Off },
            Profile { name: "Nur Exit US".into(), sel: sel(&[], &[], &["us"]), vpn: VpnChoice::Keep },
            Profile {
                name: "Ohne Five Eyes".into(),
                sel: Selection { exclude: vec!["us", "gb", "ca", "au", "nz"], ..sel(&[], &[], &["ch"]) },
                vpn: VpnChoice::Keep,
            },
        ];
        let text = write_profiles(&list);
        assert!(text.contains("[Deutschland raus]\nentry = \nmiddle = se\nexit = de, nl\nvpn = proton/NL-FREE-12\n"), "{text}");
        assert_eq!(parse_profiles(&text), list);
    }

    #[test]
    fn profiles_tolerate_handwritten_files() {
        let text = "# Kommentar\nexit = de\n\n[  Urlaub ]\nEXIT = UK de xx\nentry = \"ch\"\nvpn = off\nmüll\n[]\nexit = us\n[Urlaub]\nexit = fr\n[Zweites]\nmiddle=se;nl\n";
        let p = parse_profiles(text);
        assert_eq!(p.len(), 2, "{p:?}");
        assert_eq!(p[0].name, "Urlaub");
        assert_eq!(p[0].sel, sel(&[], &[], &["fr"]), "gleicher Name: der spätere gewinnt");
        assert_eq!(p[1].sel, sel(&[], &["se", "nl"], &[]));
        assert_eq!(p[1].vpn, VpnChoice::Keep);
        let first = parse_profiles("[A]\nexit = UK de xx\nentry = \"ch\"\nvpn = off\n");
        assert_eq!(first[0].sel, sel(&["ch"], &[], &["gb", "de"]), "uk → gb, xx fällt weg");
        assert_eq!(first[0].vpn, VpnChoice::Off);
    }

    #[test]
    fn names_are_cleaned() {
        assert_eq!(clean_name("  [Mein] Profil\n "), "Mein Profil");
        assert_eq!(clean_name(&"x".repeat(40)).len(), MAX_NAME);
        assert_eq!(clean_name("   "), "");
    }

    #[test]
    fn state_roundtrip_and_old_format() {
        let s = sel(&["de"], &[], &["nl", "ch"]);
        let layout = LayoutPrefs { side: Some(44), log: Some(12), land: Some(9), ..LayoutPrefs::default() };
        let set = Settings {
            bridges: BridgeMode::Snowflake,
            auto_reconnect: false,
            rotate_min: 30,
            http_proxy: false,
            app_cmd: "firefox -P \"Über Tor\" --no-remote".into(),
            lang: Some(Lang::En),
        };
        let text = write_state("braille", &s, &VpnChoice::Server("proton/NL-FREE-12".into()), &layout, &set);
        assert!(text.contains("panel_breite = 44\nlog_hoehe = 12\nland_hoehe = 9\n"), "{text}");
        assert!(text.contains("bridges = \"snowflake\"\nauto_neu_verbinden = \"aus\"\nneue_route_min = 30\n"), "{text}");
        assert!(text.ends_with("sprache = \"en\"\n"), "{text}");
        let st = parse_state(&text);
        assert_eq!(st.layout, layout);
        assert_eq!(st.settings, set);
        assert_eq!(parse_state(&write_state("dot", &s, &VpnChoice::Keep, &layout, &Settings::default())).settings, Settings::default());
        assert_eq!(st.marker.as_deref(), Some("braille"));
        assert_eq!(st.sel, s);
        assert_eq!(st.vpn, VpnChoice::Server("proton/NL-FREE-12".into()));
        // Alte ui.toml mit nur dem Kartenstil.
        let old = parse_state("# kaskade UI-Einstellungen\nmarker = \"halfblock\"\n");
        assert_eq!(old.marker.as_deref(), Some("halfblock"));
        assert!(old.sel.is_empty() && old.vpn == VpnChoice::Keep);
        assert_eq!(old.layout, LayoutPrefs::default());
        assert_eq!(old.settings, Settings::default(), "ohne Einträge: Standard (Auto-Neuverbinden und HTTP an)");
        // Kaputte Werte: automatisch.
        let bad = parse_state("log_hoehe = 0\npanel_breite = viel\nland_hoehe = 99999\nvpn_hoehe = 7\n");
        assert_eq!(bad.layout, LayoutPrefs { vpn: Some(7), ..LayoutPrefs::default() });
    }

    #[test]
    fn vpn_labels() {
        assert_eq!(VpnChoice::Server("proton/NL-FREE-12".into()).label(), "VPN NL-FREE-12");
        assert_eq!(VpnChoice::Off.label(), "ohne VPN");
        assert_eq!(VpnChoice::Keep.label(), "");
        crate::i18n::set(Lang::En);
        assert_eq!(VpnChoice::Off.label(), "no VPN");
        // Die Dateien bleiben in jeder Sprache gleich.
        let text = write_state("dot", &Selection::default(), &VpnChoice::Off, &LayoutPrefs::default(), &Settings::default());
        assert!(text.contains("vpn = \"aus\"\n") && text.contains("http_proxy = \"an\"\n") && !text.contains("sprache"), "{text}");
        crate::i18n::set(Lang::De);
    }
}
