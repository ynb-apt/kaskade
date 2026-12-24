//! Bridges: Tor über obfs4, Snowflake oder meek, damit dein Netz nicht sieht, dass du Tor nutzt.
//!
//! Die eingebauten Bridges sind dieselben wie im Tor Browser: `conf/builtin.json` aus
//! <https://gitlab.torproject.org/tpo/anti-censorship/rdsys-admin>, zuletzt verglichen am
//! 2026-12-09 mit Commit 27a788f1d2ebafe9237d5fd6d8f44282d03acd47.
//! Eigene Bridges (z. B. von <https://bridges.torproject.org>, auch WebTunnel) kommen in
//! `~/.config/kaskade/bridges.txt`, eine pro Zeile. WebTunnel-Bridges gibt es nicht eingebaut:
//! Das Tor-Projekt verteilt sie einzeln, damit Zensoren sie nicht als Liste sammeln können.
//!
//! Die Transport-Programme sucht kaskade in den Systemordnern und im Tor Browser, der lyrebird
//! für alle Transporte mitbringt.

/// Eingebaute obfs4-Bridges.
pub const OBFS4: &[&str] = &[
    "obfs4 37.218.245.14:38224 D9A82D2F9C2F65A18407B1D2B764F130847F8B5D cert=bjRaMrr1BRiAW8IE9U5z27fQaYgOhX1UCmOpg2pFpoMvo6ZgQMzLsaTzzQNTlm7hNcb+Sg iat-mode=0",
    "obfs4 209.148.46.65:443 74FAD13168806246602538555B5521A0383A1875 cert=ssH+9rP8dG2NLDN2XuFw63hIO/9MNNinLmxQDpVa+7kTOa9/m+tGWT1SmSYpQ9uTBGa6Hw iat-mode=0",
    "obfs4 146.57.248.225:22 10A6CD36A537FCE513A322361547444B393989F0 cert=K1gDtDAIcUfeLqbstggjIw2rtgIKqdIhUlHp82XRqNSq/mtAjp1BIC9vHKJ2FAEpGssTPw iat-mode=0",
    "obfs4 45.145.95.6:27015 C5B7CD6946FF10C5B3E89691A7D3F2C122D2117C cert=TD7PbUO0/0k6xYHMPW3vJxICfkMZNdkRrb63Zhl5j9dW3iRGiCx0A7mPhe5T2EDzQ35+Zw iat-mode=0",
    "obfs4 51.222.13.177:80 5EDAC3B810E12B01F6FD8050D2FD3E277B289A08 cert=2uplIpLQ0q9+0qMFrK5pkaYRDOe460LL9WHBvatgkuRr/SL31wBOEupaMMJ6koRE6Ld0ew iat-mode=0",
    "obfs4 212.83.43.95:443 BFE712113A72899AD685764B211FACD30FF52C31 cert=ayq0XzCwhpdysn5o0EyDUbmSOx3X/oTEbzDMvczHOdBJKlvIdHHLJGkZARtT4dcBFArPPg iat-mode=1",
    "obfs4 212.83.43.74:443 39562501228A4D5E27FCA4C0C81A01EE23AE3EE4 cert=PBwr+S8JTVZo6MPdHnkTwXJPILWADLqfMGoVvhZClMq/Urndyd42BwX9YFJHZnBB3H0XCw iat-mode=1",
];

/// Eingebaute Snowflake-Bridges (Verbindung über WebRTC-Freiwillige, Domain-Fronting).
pub const SNOWFLAKE: &[&str] = &[
    "snowflake 192.0.2.3:80 2B280B23E1107BB62ABFC40DDCC8824814F80A72 fingerprint=2B280B23E1107BB62ABFC40DDCC8824814F80A72 url=https://1098762253.rsc.cdn77.org/ fronts=app.datapacket.com,www.datapacket.com ice=stun:stun.epygi.com:3478,stun:stun.uls.co.za:3478,stun:stun.voipgate.com:3478,stun:stun.mixvoip.com:3478,stun:stun.telnyx.com:3478,stun:stun.hot-chilli.net:3478,stun:stun.fitauto.ru:3478,stun:stun.m-online.net:3478 utls-imitate=hellorandomizedalpn",
    "snowflake 192.0.2.4:80 8838024498816A039FCBBAB14E6F40A0843051FA fingerprint=8838024498816A039FCBBAB14E6F40A0843051FA url=https://1098762253.rsc.cdn77.org/ fronts=app.datapacket.com,www.datapacket.com ice=stun:stun.epygi.com:3478,stun:stun.uls.co.za:3478,stun:stun.voipgate.com:3478,stun:stun.mixvoip.com:3478,stun:stun.telnyx.com:3478,stun:stun.hot-chilli.net:3478,stun:stun.fitauto.ru:3478,stun:stun.m-online.net:3478 utls-imitate=hellorandomizedalpn",
];

/// Eingebaute meek-Bridge: über ein CDN, langsam, aber der letzte Ausweg, wenn alles andere gesperrt ist.
pub const MEEK: &[&str] = &["meek_lite 192.0.2.20:80 url=https://1603026938.rsc.cdn77.org front=www.phpmyadmin.net utls=HelloRandomizedALPN"];

use std::path::{Path, PathBuf};

/// Wie Tor ins Netz kommt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BridgeMode {
    /// Direkt zu einem Guard (Standard).
    #[default]
    Off,
    Obfs4,
    Snowflake,
    Meek,
    /// Aus `~/.config/kaskade/bridges.txt`.
    Custom,
}

impl BridgeMode {
    pub const ALL: [BridgeMode; 5] = [BridgeMode::Off, BridgeMode::Obfs4, BridgeMode::Snowflake, BridgeMode::Meek, BridgeMode::Custom];

    /// Wert in ui.toml (in jeder Sprache gleich).
    pub fn key(self) -> &'static str {
        match self {
            BridgeMode::Off => "aus",
            BridgeMode::Obfs4 => "obfs4",
            BridgeMode::Snowflake => "snowflake",
            BridgeMode::Meek => "meek",
            BridgeMode::Custom => "eigene",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" => Some(BridgeMode::Off),
            "custom" => Some(BridgeMode::Custom),
            s => Self::ALL.into_iter().find(|m| m.key() == s),
        }
    }

    /// Kurz für die Statuszeile.
    pub fn short(self) -> &'static str {
        match self {
            BridgeMode::Off => t!("aus", "off"),
            BridgeMode::Obfs4 => "obfs4",
            BridgeMode::Snowflake => "snowflake",
            BridgeMode::Meek => "meek",
            BridgeMode::Custom => t!("eigene", "custom"),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            BridgeMode::Off => t!("aus", "off"),
            BridgeMode::Obfs4 => t!("obfs4 (eingebaut)", "obfs4 (built in)"),
            BridgeMode::Snowflake => "Snowflake",
            BridgeMode::Meek => t!("meek (eingebaut, langsam)", "meek (built in, slow)"),
            BridgeMode::Custom => t!("eigene (bridges.txt)", "custom (bridges.txt)"),
        }
    }
}

/// Wo nach den Transport-Programmen gesucht wird (unter sudo ist PATH ein anderer).
/// /opt/homebrew/bin: Homebrew auf Macs mit Apple-Chip.
pub const BIN_DIRS: &[&str] = &["/usr/bin", "/usr/local/bin", "/usr/sbin", "/usr/local/sbin", "/opt/homebrew/bin"];

/// Ordner aus PATH, dazu `pluggable_transports` neben tor(.exe) wie im Tor Expert Bundle (Windows).
pub fn path_dirs() -> Vec<String> {
    let mut v = Vec::new();
    for d in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        if d.join(format!("tor{}", std::env::consts::EXE_SUFFIX)).is_file() {
            v.push(d.join("pluggable_transports").display().to_string());
        }
        v.push(d.display().to_string());
    }
    v
}

/// Ordner der Transport-Programme im Tor Browser (zum Startskript von `browser::find`).
pub fn tor_browser_dir(script: &Path) -> Option<PathBuf> {
    let base = script.parent()?;
    // Linux und Windows: …/Browser/TorBrowser/Tor/…, macOS: Tor Browser.app/Contents/MacOS/Tor/….
    ["TorBrowser/Tor/PluggableTransports", "Browser/TorBrowser/Tor/PluggableTransports", "Tor/PluggableTransports"]
        .iter()
        .map(|d| base.join(d))
        .find(|d| d.is_dir())
}

/// Alle Ordner, in denen Transport-Programme liegen können: erst die Systemordner und PATH, dann
/// der Tor Browser (bringt lyrebird mit).
pub fn search_dirs(home: &Path, tor_browser: Option<&Path>) -> Vec<String> {
    let mut dirs: Vec<String> = BIN_DIRS.iter().map(|d| d.to_string()).collect();
    dirs.extend(path_dirs());
    let tb = crate::browser::find(home, tor_browser).and_then(|s| tor_browser_dir(&s));
    dirs.extend(tb.map(|d| d.display().to_string()));
    dirs
}

/// Transporte, die kaskade kennt.
pub const TRANSPORTS: [&str; 4] = ["obfs4", "snowflake", "webtunnel", "meek_lite"];

/// Programm für einen Transport, wenn es da ist.
pub fn plugin(transport: &str, dirs: &[&str]) -> Option<PathBuf> {
    find_in(dirs, plugins(transport)?.0)
}

/// Transport einer Bridge-Zeile und was an ihr nicht stimmt. Einfache Bridges (nur Adresse) heißen
/// hier „vanilla“ wie beim Tor-Projekt.
pub fn check_line(line: &str) -> (&str, Option<String>) {
    let mut words = line.split_whitespace().peekable();
    let transport = transport_of(line);
    if transport.is_some() {
        words.next();
    }
    let has = |key: &str| line.split_whitespace().any(|w| w.starts_with(key));
    let addr_ok = words.next().is_some_and(|a| a.parse::<std::net::SocketAddr>().is_ok());
    let fp_ok = words.next().is_none_or(|f| f.len() == 40 && f.bytes().all(|b| b.is_ascii_hexdigit()));
    let name = transport.unwrap_or("vanilla");
    let problem = if transport.is_some_and(|t| plugins(t).is_none()) {
        Some(tf!("unbekannter Transport „{name}“", "unknown transport “{name}”"; name))
    } else if !addr_ok {
        Some(t!("Adresse und Port fehlen oder sind kaputt", "address and port are missing or broken").into())
    } else if !fp_ok && transport != Some("meek_lite") {
        Some(t!("der Fingerprint hat nicht 40 Hex-Zeichen", "the fingerprint does not have 40 hex digits").into())
    } else if transport == Some("obfs4") && !has("cert=") && !has("node-id=") {
        Some(t!("„cert=…“ fehlt", "“cert=…” is missing").into())
    } else if matches!(transport, Some("webtunnel" | "snowflake" | "meek_lite")) && !has("url=") {
        Some(t!("„url=…“ fehlt", "“url=…” is missing").into())
    } else {
        None
    };
    (name, problem)
}

/// Programme je Transport, in dieser Reihenfolge versucht, und das Debian-Paket dazu
/// (webtunnel und lyrebird gibt es ab Debian 14).
fn plugins(transport: &str) -> Option<(&'static [&'static str], &'static str)> {
    Some(match transport {
        "obfs4" | "obfs3" | "meek_lite" | "scramblesuit" => (&["lyrebird", "obfs4proxy"], "obfs4proxy"),
        "webtunnel" => (&["webtunnel-client", "lyrebird"], "webtunnel"),
        "snowflake" => (&["snowflake-client", "lyrebird"], "snowflake-client"),
        _ => return None,
    })
}

fn find_in(dirs: &[&str], names: &[&str]) -> Option<PathBuf> {
    // Unter Windows heißen die Programme lyrebird.exe usw.
    let exe = std::env::consts::EXE_SUFFIX;
    names
        .iter()
        .flat_map(|n| dirs.iter().flat_map(move |d| [Path::new(d).join(n), Path::new(d).join(format!("{n}{exe}"))]))
        .find(|p| p.is_file())
}

/// Zeilen einer bridges.txt: Kommentare und Leerzeilen weg, ein vorangestelltes `Bridge` auch.
pub fn parse_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.strip_prefix("Bridge ").unwrap_or(l).trim().to_string())
        .collect()
}

/// Transport einer Bridge-Zeile; `None` bei einer einfachen Bridge (`1.2.3.4:443 FP`).
fn transport_of(line: &str) -> Option<&str> {
    let first = line.split_whitespace().next()?;
    (!first.contains(':') && !first.contains('.')).then_some(first)
}

/// Fertige torrc-Zeilen für den Modus, oder eine verständliche Fehlermeldung.
/// `custom`: Inhalt von bridges.txt (falls vorhanden).
pub fn torrc(mode: BridgeMode, custom: Option<&str>, dirs: &[&str]) -> Result<Option<String>, String> {
    let lines: Vec<String> = match mode {
        BridgeMode::Off => return Ok(None),
        BridgeMode::Obfs4 => OBFS4.iter().map(|s| s.to_string()).collect(),
        BridgeMode::Snowflake => SNOWFLAKE.iter().map(|s| s.to_string()).collect(),
        BridgeMode::Meek => MEEK.iter().map(|s| s.to_string()).collect(),
        BridgeMode::Custom => {
            let l = parse_lines(custom.unwrap_or(""));
            if l.is_empty() {
                return Err(t!(
                    "Eigene Bridges: ~/.config/kaskade/bridges.txt fehlt oder ist leer \
                     (Bridges gibt es auf https://bridges.torproject.org).",
                    "Custom bridges: ~/.config/kaskade/bridges.txt is missing or empty \
                     (get bridges at https://bridges.torproject.org)."
                )
                .into());
            }
            l
        }
    };
    // Ein Programm kann mehrere Transporte: pro Programm eine ClientTransportPlugin-Zeile.
    let mut by_bin: Vec<(PathBuf, Vec<String>)> = Vec::new();
    for t in lines.iter().filter_map(|l| transport_of(l)) {
        let Some((names, pkg)) = plugins(t) else {
            return Err(tf!(
                "Unbekannter Bridge-Transport „{t}“ (geht: obfs4, snowflake, webtunnel, meek_lite).",
                "Unknown bridge transport “{t}” (supported: obfs4, snowflake, webtunnel, meek_lite)."; t
            ));
        };
        let Some(bin) = find_in(dirs, names) else {
            let alt = names.join(t!(" oder ", " or "));
            if !cfg!(target_os = "linux") {
                return Err(tf!(
                    "{t}-Bridges brauchen {alt}: liegt im Tor Expert Bundle (Ordner pluggable_transports neben tor) und im Tor Browser.",
                    "{t} bridges need {alt}: it comes with the Tor Expert Bundle (folder pluggable_transports next to tor) and with Tor Browser."; t, alt
                ));
            }
            return Err(tf!(
                "{t}-Bridges brauchen {alt}: sudo apt install {pkg} – oder den Tor Browser installieren, kaskade nimmt dann dessen lyrebird.",
                "{t} bridges need {alt}: sudo apt install {pkg} – or install Tor Browser, kaskade then uses its lyrebird."; t, alt, pkg
            ));
        };
        match by_bin.iter_mut().find(|(b, _)| *b == bin) {
            Some((_, ts)) if ts.iter().any(|x| x == t) => {}
            Some((_, ts)) => ts.push(t.to_string()),
            None => by_bin.push((bin, vec![t.to_string()])),
        }
    }
    let mut out = String::from("UseBridges 1\n");
    for (bin, ts) in by_bin {
        out.push_str(&format!("ClientTransportPlugin {} exec {}\n", ts.join(","), bin.display()));
    }
    for l in &lines {
        out.push_str(&format!("Bridge {l}\n"));
    }
    Ok(Some(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_bins(names: &[&str]) -> (PathBuf, String) {
        let dir = std::env::temp_dir().join(format!("kaskade-bins-{}-{}", std::process::id(), names.join("-")));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for n in names {
            std::fs::write(dir.join(n), "#!/bin/sh\n").unwrap();
        }
        let s = dir.display().to_string();
        (dir, s)
    }

    #[test]
    fn builtin_lists_look_right() {
        assert!(OBFS4.len() >= 3 && OBFS4.iter().all(|l| l.starts_with("obfs4 ") && l.contains("cert=")));
        assert!(SNOWFLAKE.len() >= 2 && SNOWFLAKE.iter().all(|l| l.starts_with("snowflake ") && l.contains("fingerprint=")));
        assert!(MEEK.iter().all(|l| l.starts_with("meek_lite ") && l.contains("url=https://") && l.contains("front=")));
    }

    #[test]
    fn finds_tor_browser_transports() {
        let base = std::env::temp_dir().join(format!("kaskade-tbpt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let browser = base.join("tor-browser/Browser");
        std::fs::create_dir_all(&browser).unwrap();
        assert_eq!(tor_browser_dir(&browser.join("start-tor-browser")), None);
        let pt = browser.join("TorBrowser/Tor/PluggableTransports");
        std::fs::create_dir_all(&pt).unwrap();
        assert_eq!(tor_browser_dir(&browser.join("start-tor-browser")), Some(pt.clone()));
        // Startskript eine Ebene höher (tor-browser/start-tor-browser).
        assert_eq!(tor_browser_dir(&base.join("tor-browser/start-tor-browser")), Some(pt));
        // macOS: firefox in Tor Browser.app/Contents/MacOS, die Transporte in …/MacOS/Tor.
        let macos = base.join("Tor Browser.app/Contents/MacOS");
        let pt = macos.join("Tor/PluggableTransports");
        std::fs::create_dir_all(&pt).unwrap();
        assert_eq!(tor_browser_dir(&macos.join("firefox")), Some(pt));
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn torrc_lines() {
        // Pfade wie im Code gebaut (Windows trennt mit \), Hinweise je System.
        let bin = |d: &str, n: &str| Path::new(d).join(n).display().to_string();
        let hint = |pkg: &str| if cfg!(target_os = "linux") { format!("sudo apt install {pkg}") } else { "Tor Expert Bundle".into() };
        let (dir, d) = fake_bins(&["obfs4proxy", "snowflake-client"]);
        let dirs = [d.as_str()];
        assert_eq!(torrc(BridgeMode::Off, None, &dirs), Ok(None));
        let t = torrc(BridgeMode::Obfs4, None, &dirs).unwrap().unwrap();
        assert!(t.starts_with(&format!("UseBridges 1\nClientTransportPlugin obfs4 exec {}\nBridge obfs4 ", bin(&d, "obfs4proxy"))), "{t}");
        assert_eq!(t.matches("\nBridge ").count(), OBFS4.len());
        let t = torrc(BridgeMode::Snowflake, None, &dirs).unwrap().unwrap();
        assert!(t.contains(&format!("ClientTransportPlugin snowflake exec {}\n", bin(&d, "snowflake-client"))), "{t}");
        // Eigene: gemischt, mit Kommentaren und „Bridge“-Präfix; einfache Bridges brauchen kein Programm.
        let custom = "# meine\nBridge obfs4 1.2.3.4:443 AAAA cert=x iat-mode=0\n\n5.6.7.8:9001 BBBB\nobfs4 9.9.9.9:80 CCCC cert=y iat-mode=0\n";
        let t = torrc(BridgeMode::Custom, Some(custom), &dirs).unwrap().unwrap();
        assert_eq!(t.matches("ClientTransportPlugin").count(), 1);
        assert!(t.ends_with("Bridge obfs4 1.2.3.4:443 AAAA cert=x iat-mode=0\nBridge 5.6.7.8:9001 BBBB\nBridge obfs4 9.9.9.9:80 CCCC cert=y iat-mode=0\n"), "{t}");
        assert!(torrc(BridgeMode::Custom, Some("# nichts\n"), &dirs).unwrap_err().contains("bridges.txt"));
        // webtunnel braucht webtunnel-client oder lyrebird.
        let e = torrc(BridgeMode::Custom, Some("webtunnel 1.2.3.4:443 FP url=https://x\n"), &dirs).unwrap_err();
        assert!(e.contains("webtunnel-client oder lyrebird: ") && e.contains(&hint("webtunnel")) && e.contains("Tor Browser"), "{e}");
        // meek läuft über obfs4proxy (meek_lite), eine Bridge.
        let t = torrc(BridgeMode::Meek, None, &dirs).unwrap().unwrap();
        assert!(t.contains(&format!("ClientTransportPlugin meek_lite exec {}\nBridge meek_lite ", bin(&d, "obfs4proxy"))), "{t}");
        assert_eq!(t.matches("\nBridge ").count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
        let (dir, d) = fake_bins(&["webtunnel-client"]);
        let t = torrc(BridgeMode::Custom, Some("webtunnel [2001:db8::1]:443 FP url=https://x ver=0.0.1\n"), &[d.as_str()]).unwrap().unwrap();
        assert!(t.contains(&format!("ClientTransportPlugin webtunnel exec {}\n", bin(&d, "webtunnel-client"))), "{t}");
        std::fs::remove_dir_all(&dir).unwrap();
        // Ohne Programme: klare Ansage.
        let (dir, d) = fake_bins(&[]);
        let e = torrc(BridgeMode::Snowflake, None, &[d.as_str()]).unwrap_err();
        assert!(e.contains(&hint("snowflake-client")), "{e}");
        let e = torrc(BridgeMode::Obfs4, None, &[d.as_str()]).unwrap_err();
        assert!(e.contains(&hint("obfs4proxy")), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
        // lyrebird kann beides.
        let (dir, d) = fake_bins(&["lyrebird"]);
        let t = torrc(BridgeMode::Custom, Some("obfs4 1.1.1.1:1 A cert=x\nwebtunnel 2.2.2.2:443 B url=https://y\n"), &[d.as_str()]).unwrap().unwrap();
        assert!(t.contains(&format!("ClientTransportPlugin obfs4,webtunnel exec {}\n", bin(&d, "lyrebird"))), "{t}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn lines_are_checked() {
        for l in OBFS4.iter().chain(SNOWFLAKE).chain(MEEK) {
            assert_eq!(check_line(l).1, None, "{l}");
        }
        let fp = "D9A82D2F9C2F65A18407B1D2B764F130847F8B5D";
        assert_eq!(check_line(&format!("5.6.7.8:9001 {fp}")), ("vanilla", None));
        assert_eq!(check_line("5.6.7.8:9001"), ("vanilla", None), "der Fingerprint darf fehlen");
        assert_eq!(check_line(&format!("webtunnel [2001:db8::1]:443 {fp} url=https://x")), ("webtunnel", None));
        let bad = |l: &str, want: &str| {
            let (_, p) = check_line(l);
            assert!(p.as_deref().is_some_and(|p| p.contains(want)), "{l}: {p:?}");
        };
        bad(&format!("obfs4 1.2.3.4:443 {fp} iat-mode=0"), "cert=");
        bad(&format!("webtunnel 1.2.3.4:443 {fp}"), "url=");
        bad("obfs4 1.2.3.4:443 ABCD cert=x", "40 Hex");
        bad(&format!("obfs4 1.2.3.4 {fp} cert=x"), "Port");
        bad(&format!("conjure 1.2.3.4:443 {fp}"), "conjure");
    }

    #[test]
    fn modes_roundtrip() {
        for m in BridgeMode::ALL {
            assert_eq!(BridgeMode::parse(m.key()), Some(m));
        }
        assert_eq!(BridgeMode::parse("Snowflake"), Some(BridgeMode::Snowflake));
        assert_eq!(BridgeMode::parse("quatsch"), None);
        // Englische Werte von Hand in ui.toml geschrieben.
        assert_eq!(BridgeMode::parse("off"), Some(BridgeMode::Off));
        assert_eq!(BridgeMode::parse("Custom"), Some(BridgeMode::Custom));
        crate::i18n::set(crate::i18n::Lang::En);
        assert_eq!(BridgeMode::Custom.label(), "custom (bridges.txt)");
        assert_eq!(BridgeMode::Custom.key(), "eigene", "Dateiwert bleibt");
        crate::i18n::set(crate::i18n::Lang::De);
    }
}
