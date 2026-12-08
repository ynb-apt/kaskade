//! Sprache der Oberfläche: Deutsch oder Englisch.
//!
//! Gewählt wird beim Start: `--lang`, sonst die in ui.toml gemerkte Wahl (Extras), sonst die
//! Systemsprache (LANGUAGE, LC_ALL, LC_MESSAGES, LANG: „de…“ → Deutsch, alles andere Englisch).
//! Die Texte stehen im Code direkt nebeneinander: `t!("Deutsch", "English")`, mit Platzhaltern
//! `tf!("{n} Länder", "{n} countries")`.

/// Text je nach Sprache: `t!("Trennen", "Disconnect")`. Geht mit jedem Ausdruck, nicht nur `&str`.
macro_rules! t {
    ($de:expr, $en:expr $(,)?) => {
        if $crate::i18n::en() {
            $en
        } else {
            $de
        }
    };
}

/// `format!` je nach Sprache: `tf!("{n} Relays in {} Ländern", "{n} relays in {} countries", cc)`.
macro_rules! tf {
    ($de:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::i18n::en() {
            format!($en $(, $arg)*)
        } else {
            format!($de $(, $arg)*)
        }
    };
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    De,
    En,
}

impl Lang {
    /// Wert in ui.toml / `--lang`.
    pub fn key(self) -> &'static str {
        match self {
            Lang::De => "de",
            Lang::En => "en",
        }
    }

    /// Name in der eigenen Sprache, damit man ihn immer findet.
    pub fn label(self) -> &'static str {
        match self {
            Lang::De => "Deutsch",
            Lang::En => "English",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Lang::De => Lang::En,
            Lang::En => Lang::De,
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "de" | "deu" | "ger" | "deutsch" | "german" => Some(Lang::De),
            "en" | "eng" | "englisch" | "english" => Some(Lang::En),
            _ => None,
        }
    }

    /// Systemsprache nach den Regeln von gettext: die erste gesetzte Variable zählt.
    /// `get` liefert den Wert einer Umgebungsvariable (im Test eine Tabelle).
    pub fn from_env(get: impl Fn(&str) -> Option<String>) -> Self {
        for key in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
            let Some(v) = get(key) else { continue };
            // LANGUAGE ist eine Liste („de:en“), die anderen ein Locale („de_DE.UTF-8“).
            let first = v.split(':').next().unwrap_or("").trim();
            if first.is_empty() {
                continue;
            }
            return if first.to_ascii_lowercase().starts_with("de") { Lang::De } else { Lang::En };
        }
        Lang::En
    }
}

// Im Programm gilt die Sprache für alle Threads (der Worker schreibt Log-Zeilen).
// In Tests hat jeder Test-Thread seine eigene, damit parallele Tests sich nicht stören;
// Standard ist dort Deutsch, wie die meisten Erwartungen in den Tests.
#[cfg(not(test))]
static LANG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
thread_local! {
    static LANG: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn set(l: Lang) {
    #[cfg(not(test))]
    LANG.store(l == Lang::En, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    LANG.with(|c| c.set(l == Lang::En));
}

/// Ist die Oberfläche gerade englisch?
pub fn en() -> bool {
    #[cfg(not(test))]
    return LANG.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    return LANG.with(|c| c.get());
}

pub fn get() -> Lang {
    if en() {
        Lang::En
    } else {
        Lang::De
    }
}

/// Dezimalzahl mit Komma (Deutsch) bzw. Punkt (Englisch): `decimal(12.34, 1)` → „12,3“ / „12.3“.
pub fn decimal(x: f64, places: usize) -> String {
    let s = format!("{x:.places$}");
    if en() {
        s
    } else {
        s.replace('.', ",")
    }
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
        assert_eq!(Lang::from_env(env(&[("LANG", "fr_FR.UTF-8")])), Lang::En);
        assert_eq!(Lang::from_env(env(&[])), Lang::En);
        assert_eq!(Lang::from_env(env(&[("LANG", "C.UTF-8")])), Lang::En);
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
        assert_eq!(Lang::parse("fr"), None);
        for l in [Lang::De, Lang::En] {
            assert_eq!(Lang::parse(l.key()), Some(l));
            assert_eq!(l.next().next(), l);
        }
        assert_eq!(get(), Lang::De, "Tests laufen standardmäßig auf Deutsch");
        set(Lang::En);
        assert!(en());
        assert_eq!(t!("Trennen", "Disconnect"), "Disconnect");
        let n = 3;
        assert_eq!(tf!("{n} Länder", "{n} countries"), "3 countries");
        assert_eq!(decimal(12.34, 1), "12.3");
        set(Lang::De);
        assert_eq!(tf!("{n} Länder", "{n} countries"), "3 Länder");
        assert_eq!(decimal(12.34, 1), "12,3");
    }
}
