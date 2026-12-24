//! Sprache der Oberfläche: Deutsch, Englisch, Spanisch oder Französisch.
//!
//! Gewählt wird beim Start: `--lang`, sonst die in ui.toml gemerkte Wahl (Extras), sonst die
//! Systemsprache (LANGUAGE, LC_ALL, LC_MESSAGES, LANG); ist die nicht dabei, Englisch.
//!
//! Deutsch und Englisch stehen im Code direkt nebeneinander: `t!("Deutsch", "English")`, mit
//! Platzhaltern `tf!("{n} Länder", "{n} countries"; n)`. Jede andere Sprache ist eine Datei im
//! gettext-Format, lang/<code>.po; der englische Text ist dort der Schlüssel. Was in der Datei fehlt,
//! erscheint auf Englisch. tools/lang.py gleicht die Dateien mit dem Code ab.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;

/// Text je nach Sprache: `t!("Trennen", "Disconnect")`.
macro_rules! t {
    ($de:expr, $en:expr $(,)?) => {
        $crate::i18n::pick($de, $en)
    };
}

/// Text für eine Tabelle, die es nur einmal gibt: `tr!("Karte", "Map")`, gelesen mit `.get()`.
macro_rules! tr {
    ($de:literal, $en:literal $(,)?) => {
        $crate::i18n::Text($de, $en)
    };
}

/// `format!` je nach Sprache: `tf!("{n} Relays in {} Ländern", "{n} relays in {} countries", cc; n)`.
/// Hinter dem Semikolon stehen die Namen aus dem Text noch einmal: Eine Übersetzung wird erst zur
/// Laufzeit gelesen und kann Variablen nicht selbst einfangen wie `format!`.
macro_rules! tf {
    ($de:literal, $en:literal $(, $arg:expr)* $(,)? $(; $($name:ident),+)?) => {
        match $crate::i18n::translated($en) {
            Some(text) => $crate::i18n::fill(
                [text, $en],
                &[$($((stringify!($name), &$name as &dyn std::fmt::Display)),+)?],
                &[$(&$arg as &dyn std::fmt::Display),*],
            ),
            None if $crate::i18n::get() == $crate::i18n::Lang::De => format!($de $(, $arg)*),
            None => format!($en $(, $arg)*),
        }
    };
}

/// Deutscher und englischer Text aus [`tr!`].
#[derive(Clone, Copy)]
pub struct Text(pub &'static str, pub &'static str);

impl Text {
    pub fn get(self) -> &'static str {
        pick(self.0, self.1)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Lang {
    #[default]
    De,
    En,
    Es,
    Fr,
}

impl Lang {
    /// Reihenfolge wie im enum (siehe [`get`]).
    pub const ALL: [Lang; 4] = [Lang::De, Lang::En, Lang::Es, Lang::Fr];

    /// Wert in ui.toml / `--lang`.
    pub fn key(self) -> &'static str {
        match self {
            Lang::De => "de",
            Lang::En => "en",
            Lang::Es => "es",
            Lang::Fr => "fr",
        }
    }

    /// Name in der eigenen Sprache, damit man ihn immer findet.
    pub fn label(self) -> &'static str {
        match self {
            Lang::De => "Deutsch",
            Lang::En => "English",
            Lang::Es => "Español",
            Lang::Fr => "Français",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "de" | "deu" | "ger" | "deutsch" | "german" => Some(Lang::De),
            "en" | "eng" | "englisch" | "english" => Some(Lang::En),
            "es" | "spa" | "spanisch" | "spanish" | "español" | "espanol" => Some(Lang::Es),
            "fr" | "fra" | "fre" | "französisch" | "french" | "français" | "francais" => Some(Lang::Fr),
            _ => None,
        }
    }

    /// Systemsprache nach den Regeln von gettext: die erste gesetzte Variable zählt.
    /// `get` liefert den Wert einer Umgebungsvariable (im Test eine Tabelle).
    pub fn from_env(get: impl Fn(&str) -> Option<String>) -> Self {
        for key in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
            let Some(v) = get(key) else { continue };
            // LANGUAGE ist eine Liste („de:en“), die anderen ein Locale („de_DE.UTF-8“).
            let first = v.split(':').next().unwrap_or("").trim().to_ascii_lowercase();
            if first.is_empty() {
                continue;
            }
            let code = first.split(['_', '.', '@', '-']).next().unwrap_or("");
            return Self::ALL.into_iter().find(|l| l.key() == code).unwrap_or(Lang::En);
        }
        Lang::En
    }

    /// Die Übersetzungen; Deutsch und Englisch stehen im Code.
    fn po(self) -> Option<&'static str> {
        match self {
            Lang::De | Lang::En => None,
            Lang::Es => Some(include_str!("../lang/es.po")),
            Lang::Fr => Some(include_str!("../lang/fr.po")),
        }
    }

    fn table(self) -> Option<&'static HashMap<String, String>> {
        static TABLES: [OnceLock<HashMap<String, String>>; Lang::ALL.len()] = [const { OnceLock::new() }; Lang::ALL.len()];
        let po = self.po()?;
        Some(TABLES[self as usize].get_or_init(|| parse_po(po).into_iter().collect()))
    }
}

/// Liest eine PO-Datei: Paare aus englischem Text und Übersetzung. Leere und als „fuzzy“ (unsicher)
/// markierte Übersetzungen fehlen, wie bei gettext.
fn parse_po(po: &str) -> Vec<(String, String)> {
    #[derive(Default)]
    struct Entry {
        id: String,
        text: String,
        fuzzy: bool,
    }
    let (mut entries, mut e, mut in_text) = (Vec::new(), Entry::default(), false);
    for line in po.lines().map(str::trim) {
        if let Some(flags) = line.strip_prefix("#,") {
            e.fuzzy = flags.contains("fuzzy");
        } else if let Some(s) = line.strip_prefix("msgid ") {
            in_text = false;
            e.id = unquote(s);
        } else if let Some(s) = line.strip_prefix("msgstr ") {
            in_text = true;
            e.text = unquote(s);
        } else if line.starts_with('"') {
            // Fortsetzung eines langen Textes
            if in_text { &mut e.text } else { &mut e.id }.push_str(&unquote(line));
        } else if line.is_empty() {
            entries.push(std::mem::take(&mut e));
        }
    }
    entries.push(e);
    entries.into_iter().filter(|e| !e.fuzzy && !e.id.is_empty() && !e.text.is_empty()).map(|e| (e.id, e.text)).collect()
}

/// Inhalt einer Zeichenkette aus einer PO-Datei, mit den Ersatzzeichen aus C.
fn unquote(s: &str) -> String {
    let s = s.trim();
    let s = s.strip_prefix('"').unwrap_or(s);
    let mut chars = s.strip_suffix('"').unwrap_or(s).chars();
    let mut out = String::with_capacity(s.len());
    while let Some(c) = chars.next() {
        match if c == '\\' { chars.next() } else { None } {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other),
            None => out.push(c),
        }
    }
    out
}

/// Übersetzung eines englischen Textes; None auf Deutsch und Englisch und wenn sie fehlt.
pub fn translated(en: &str) -> Option<&'static str> {
    get().table()?.get(en).map(String::as_str)
}

pub fn pick(de: &'static str, en: &'static str) -> &'static str {
    match get() {
        Lang::De => de,
        _ => translated(en).unwrap_or(en),
    }
}

/// „12 %“ überall, nur auf Englisch „12%“.
pub fn percent_space() -> &'static str {
    if get() == Lang::En { "" } else { " " }
}

/// Setzt Werte in die Übersetzung ein. Passt ein Platzhalter nicht, erscheint der englische Text.
pub fn fill([text, en]: [&str; 2], named: &[(&str, &dyn Display)], positional: &[&dyn Display]) -> String {
    try_fill(text, named, positional).or_else(|| try_fill(en, named, positional)).unwrap_or_else(|| en.into())
}

/// `{name}`, `{}` der Reihe nach, `{0}` nach Nummer; None, wenn der Wert dazu fehlt.
fn try_fill(text: &str, named: &[(&str, &dyn Display)], positional: &[&dyn Display]) -> Option<String> {
    use std::fmt::Write;
    let mut out = String::with_capacity(text.len() + 32);
    let (mut rest, mut next) = (text, 0);
    while let Some(i) = rest.find(['{', '}']) {
        out.push_str(&rest[..i]);
        let brace = &rest[i..i + 1];
        rest = &rest[i + 1..];
        // „{{“ und „}}“ stehen für die Klammer selbst.
        if let Some(r) = rest.strip_prefix(brace) {
            out.push_str(brace);
            rest = r;
            continue;
        }
        if brace == "}" {
            return None;
        }
        let end = rest.find('}')?;
        let value = match &rest[..end] {
            "" => {
                next += 1;
                *positional.get(next - 1)?
            }
            key => match key.parse::<usize>() {
                Ok(n) => *positional.get(n)?,
                Err(_) => named.iter().find(|(n, _)| *n == key)?.1,
            },
        };
        write!(out, "{value}").ok()?;
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    Some(out)
}

// Im Programm gilt die Sprache für alle Threads (der Worker schreibt Log-Zeilen).
// In Tests hat jeder Test-Thread seine eigene, damit parallele Tests sich nicht stören;
// Standard ist dort Deutsch, wie die meisten Erwartungen in den Tests.
#[cfg(not(test))]
static LANG: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

#[cfg(test)]
thread_local! {
    static LANG: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

pub fn set(l: Lang) {
    #[cfg(not(test))]
    LANG.store(l as u8, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    LANG.with(|c| c.set(l as u8));
}

pub fn get() -> Lang {
    #[cfg(not(test))]
    let i = LANG.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    let i = LANG.with(|c| c.get());
    Lang::ALL[i as usize]
}

/// Dezimalzahl mit Komma oder Punkt (Englisch): `decimal(12.34, 1)` → „12,3“ / „12.3“.
pub fn decimal(x: f64, places: usize) -> String {
    let s = format!("{x:.places$}");
    if get() == Lang::En {
        s
    } else {
        s.replace('.', ",")
    }
}

/// Große Zahl mit Trennzeichen: `thousands(27000)` → „27.000“, „27,000“ oder „27 000“.
pub fn thousands(n: u64) -> String {
    let sep = match get() {
        Lang::De => '.',
        Lang::En => ',',
        // Geschütztes Leerzeichen: In Spanisch sind Punkt und Komma je nach Land vertauscht.
        Lang::Es | Lang::Fr => '\u{a0}',
    };
    let digits = n.to_string();
    let mut s = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            s.push(sep);
        }
        s.push(c);
    }
    s
}

/// Alle Texte für Tests: englischer Schlüssel und der Text in jeder Sprache (Reihenfolge [`Lang::ALL`]).
/// Der deutsche steht als Kommentar in den PO-Dateien.
#[cfg(test)]
pub fn all_texts() -> Vec<(String, [String; Lang::ALL.len()])> {
    let german: HashMap<String, String> = include_str!("../lang/es.po")
        .split("\n\n")
        .filter_map(|e| {
            let de = e.lines().find_map(|l| l.strip_prefix("#. Deutsch: "))?;
            let en = e.lines().find_map(|l| l.strip_prefix("msgid "))?;
            Some((unquote(en), unquote(de)))
        })
        .collect();
    let text = |l: Lang, en: &str| match l {
        Lang::De => german[en].clone(),
        _ => l.table().and_then(|t| t.get(en)).map_or(en, String::as_str).to_string(),
    };
    german.keys().map(|en| (en.clone(), Lang::ALL.map(|l| text(l, en)))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string())
    }

    #[test]
    fn system_language() {
        assert_eq!(Lang::from_env(env(&[("LANG", "de_DE.UTF-8")])), Lang::De);
        assert_eq!(Lang::from_env(env(&[("LANG", "de_AT.UTF-8")])), Lang::De);
        assert_eq!(Lang::from_env(env(&[("LANG", "en_US.UTF-8")])), Lang::En);
        assert_eq!(Lang::from_env(env(&[("LANG", "fr_FR.UTF-8")])), Lang::Fr);
        assert_eq!(Lang::from_env(env(&[("LANG", "es_MX@euro")])), Lang::Es);
        assert_eq!(Lang::from_env(env(&[("LANG", "es")])), Lang::Es);
        assert_eq!(Lang::from_env(env(&[("LANG", "pl_PL.UTF-8")])), Lang::En);
        assert_eq!(Lang::from_env(env(&[])), Lang::En);
        assert_eq!(Lang::from_env(env(&[("LANG", "C.UTF-8")])), Lang::En);
        // Nordfriesisch ist kein Französisch.
        assert_eq!(Lang::from_env(env(&[("LANG", "frr_DE.UTF-8")])), Lang::En);
        // Reihenfolge wie bei gettext; leere Werte zählen nicht.
        assert_eq!(Lang::from_env(env(&[("LANG", "en_US.UTF-8"), ("LC_MESSAGES", "de_DE.UTF-8")])), Lang::De);
        assert_eq!(Lang::from_env(env(&[("LANG", "de_DE.UTF-8"), ("LC_ALL", "C")])), Lang::En);
        assert_eq!(Lang::from_env(env(&[("LANG", "de_DE.UTF-8"), ("LANGUAGE", "")])), Lang::De);
        assert_eq!(Lang::from_env(env(&[("LANG", "en_GB.UTF-8"), ("LANGUAGE", "de:en")])), Lang::De);
    }

    #[test]
    fn parse_and_switch() {
        assert_eq!(Lang::parse("EN"), Some(Lang::En));
        assert_eq!(Lang::parse("deutsch"), Some(Lang::De));
        assert_eq!(Lang::parse("Français"), Some(Lang::Fr));
        assert_eq!(Lang::parse("fa"), None);
        assert_eq!(get(), Lang::De, "Tests laufen standardmäßig auf Deutsch");
        for l in Lang::ALL {
            assert_eq!([Lang::parse(l.key()), Lang::parse(l.label())], [Some(l); 2]);
            set(l);
            assert_eq!(get(), l);
        }
        set(Lang::En);
        assert_eq!(t!("Trennen", "Disconnect"), "Disconnect");
        let n = 3;
        assert_eq!(tf!("{n} Länder", "{n} countries"; n), "3 countries");
        assert_eq!(decimal(12.34, 1), "12.3");
        assert_eq!([thousands(7), thousands(110), thousands(27_000)], ["7", "110", "27,000"]);
        set(Lang::Fr);
        assert_eq!([decimal(12.34, 1), thousands(27_000)], ["12,3", "27\u{a0}000"]);
        // Ohne Übersetzung: Englisch.
        assert_eq!(t!("Gibt es nicht.", "Does not exist."), "Does not exist.");
        assert_eq!(tf!("{n} gibt es {} nicht", "{n} does not exist {}", "!"; n), "3 does not exist !");
        set(Lang::De);
        assert_eq!(thousands(1_250_000), "1.250.000");
        assert_eq!(tf!("{n} Länder", "{n} countries"; n), "3 Länder");
        assert_eq!(decimal(12.34, 1), "12,3");
        assert_eq!(tr!("Karte", "Map").get(), "Karte");
    }

    #[test]
    fn fills_in_values() {
        let named: &[(&str, &dyn Display)] = &[("n", &3), ("cc", &"CH")];
        let fill = |text| fill([text, "English {n} {}"], named, &[&10, &"x"]);
        assert_eq!(fill("{cc}: {n} de {}, {}"), "CH: 3 de 10, x");
        assert_eq!(fill("{1} {0} {{n}} é"), "x 10 {n} é");
        assert_eq!(fill("ohne"), "ohne");
        for broken in ["{x}", "{} {} {}", "{n", "n}", "{2}"] {
            assert_eq!(fill(broken), "English 3 10", "{broken}");
        }
    }

    #[test]
    fn po_format() {
        let po = "# Kommentar\nmsgid \"\"\nmsgstr \"\"\n\"Language: es\\n\"\n\n#. Deutsch: Karte\n#: src/ui.rs\nmsgid \"Map\"\nmsgstr \"Mapa\"\n\n\
                  msgid \"\"\n\"a \\\"b\\\"\\n\"\n\"c\"\nmsgstr \"\"\n\"d\\\\\"\n\"e\"\n\n#, fuzzy\nmsgid \"unsure\"\nmsgstr \"?\"\n\nmsgid \"open\"\nmsgstr \"\"\n";
        let want = [("Map", "Mapa"), ("a \"b\"\nc", "d\\e")].map(|(a, b)| (a.to_string(), b.to_string()));
        assert_eq!(parse_po(po), want);
    }

    /// Platzhalter eines Textes, sortiert.
    fn holes(s: &str) -> Vec<&str> {
        let mut v: Vec<&str> = s.split('{').skip(1).filter_map(|p| p.split_once('}')).map(|(h, _)| h).collect();
        v.sort_unstable();
        v
    }

    /// Jede Übersetzung gehört zu einem Text, den es im Code noch gibt, und hat dieselben Platzhalter.
    /// Fehlende sind kein Fehler: Dann erscheint der englische Text.
    #[test]
    fn translations_fit_the_code() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut code = String::new();
        for f in std::fs::read_dir(root.join("src")).unwrap() {
            // Ein \ am Zeilenende verbindet zwei Zeilen eines Textes.
            let text = std::fs::read_to_string(f.unwrap().path()).unwrap();
            code.extend(text.split("\\\n").enumerate().map(|(i, part)| if i > 0 { part.trim_start() } else { part }));
        }
        for l in Lang::ALL {
            let Some(po) = l.po() else { continue };
            let entries = parse_po(po);
            assert!(entries.len() > 500, "{}: nur {} Texte", l.key(), entries.len());
            for (en, text) in &entries {
                let literal = format!("\"{}\"", en.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"));
                assert!(code.contains(&literal), "{}: {literal} steht nicht mehr im Code (tools/lang.py)", l.key());
                assert_eq!(holes(en), holes(text), "{}: Platzhalter in „{text}“", l.key());
            }
            assert_eq!(l.table().unwrap().len(), entries.len(), "{}: ein Text steht doppelt da", l.key());
        }
    }
}
