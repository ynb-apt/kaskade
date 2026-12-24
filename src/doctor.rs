//! `kaskade --doctor`: prüft Tor, Bridges, VPN und Rechte und schreibt einen Bericht, den man in ein
//! Issue kopieren kann.
//!
//! Zwei Regeln gelten hier überall:
//! - Die Prüfung baut keine Verbindung ins Netz auf. Wer Tor hinter einem VPN oder Bridges verbirgt,
//!   soll nicht durch eine Diagnose auffallen.
//! - Im Bericht stehen keine IP-Adressen, Schlüssel, Server- und Benutzernamen, und die gewählten
//!   Länder nur als Zahl. Texte aus fremder Hand (Tors Log, Fehlermeldungen) laufen durch [`redact`].

use std::env;
use std::fs;
use std::net::{IpAddr, Ipv6Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use crate::bridges::{self, BridgeMode};
use crate::relays::RelayStats;
use crate::selection::{Role, MIN_RELAYS};
use crate::spread::{Spread, NARROW};
use crate::store::{UiState, VpnChoice};
use crate::vpn::{self, VpnKind};
use crate::{browser, i18n, notify, sys, tor};

/// Was die Prüfung wissen muss (main.rs hat das alles schon ermittelt).
pub struct Input<'a> {
    pub home: &'a Path,
    pub config_dir: &'a Path,
    pub run_dir: &'a Path,
    pub is_root: bool,
    /// User hinter sudo bzw. `--user`.
    pub sudo_ids: Option<(u32, u32)>,
    pub uid: u32,
    pub user: Option<String>,
    /// SOCKS, Control, HTTP.
    pub ports: [u16; 3],
    pub tor_browser: Option<&'a Path>,
    pub state: &'a UiState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Ok,
    Info,
    Warn,
    Bad,
}

/// Ein Abschnitt des Berichts.
#[derive(Default)]
pub struct Section {
    title: &'static str,
    items: Vec<(Mark, String)>,
}

impl Section {
    fn new(title: &'static str) -> Self {
        Section { title, items: Vec::new() }
    }

    fn add(&mut self, mark: Mark, text: impl Into<String>) {
        self.items.push((mark, text.into()));
    }
}

pub struct Report {
    pub sections: Vec<Section>,
}

impl Report {
    pub fn count(&self, mark: Mark) -> usize {
        self.sections.iter().flat_map(|s| &s.items).filter(|(m, _)| *m == mark).count()
    }

    pub fn render(&self, color: bool) -> String {
        let paint = |code: &str, text: &str| if color { format!("\x1b[{code}m{text}\x1b[0m") } else { text.to_string() };
        let v = env!("CARGO_PKG_VERSION");
        let mut out = paint("1", &tf!("kaskade {v} · Diagnosebericht", "kaskade {v} · diagnostic report"; v));
        out.push('\n');
        for s in &self.sections {
            out.push_str(&format!("\n{}\n", paint("1", s.title)));
            for (mark, text) in &s.items {
                let sign = match mark {
                    Mark::Ok => paint("32", "✓"),
                    Mark::Info => paint("2", "·"),
                    Mark::Warn => paint("33", "!"),
                    Mark::Bad => paint("31", "✗"),
                };
                // Folgezeilen eingerückt unter der ersten.
                out.push_str(&format!("  {sign} {}\n", text.replace('\n', "\n    ")));
            }
        }
        let (bad, warn) = (self.count(Mark::Bad), self.count(Mark::Warn));
        let result = match (bad, warn) {
            (0, 0) => t!("Ergebnis: alles in Ordnung", "Result: everything is fine").to_string(),
            (0, _) => tf!("Ergebnis: keine Probleme, Hinweise: {warn}", "Result: no problems, notes: {warn}"; warn),
            _ => tf!("Ergebnis: Probleme: {bad}, Hinweise: {warn}", "Result: problems: {bad}, notes: {warn}"; bad, warn),
        };
        out.push_str(&format!("\n{}\n", paint("1", &result)));
        out
    }
}

/// Was unter dem Bericht steht (nicht Teil des Berichts).
pub fn footer() -> &'static str {
    t!(
        "Der Bericht enthält keine IP-Adressen, Schlüssel, Server- oder Benutzernamen; Länder stehen nur als Zahl drin.\n\
         Fehler melden: https://github.com/ynb-apt/kaskade/issues",
        "The report contains no IP addresses, keys, server or user names; countries appear only as a number.\n\
         Report a bug: https://github.com/ynb-apt/kaskade/issues"
    )
}

/// Alle Prüfungen der Reihe nach.
pub fn report(inp: &Input) -> Report {
    let running = running(inp);
    let mut sections = vec![system(inp), check_tor(inp, running.is_some()), selection(inp), check_bridges(inp)];
    sections.push(check_vpn(inp, running.is_some()));
    sections.push(files(inp));
    sections.push(extras(inp));
    sections.push(last_run(inp, running));
    sections.retain(|s| !s.items.is_empty());
    Report { sections }
}

// ---------------------------------------------------------------- System

fn system(inp: &Input) -> Section {
    let mut s = Section::new(t!("System", "System"));
    s.add(Mark::Info, format!("{} · {}", os_name(), env::consts::ARCH));
    match (inp.is_root, inp.sudo_ids) {
        (true, None) => s.add(
            Mark::Warn,
            t!(
                "direkt als root gestartet: Tor liefe dann auch als root – besser mit sudo",
                "started directly as root: Tor would then run as root too – better use sudo"
            ),
        ),
        (true, Some(_)) => s.add(Mark::Info, t!("mit sudo gestartet", "started with sudo")),
        (false, _) => s.add(Mark::Info, t!("ohne sudo gestartet", "started without sudo")),
    }
    let mut term = env::var("TERM").unwrap_or_else(|_| "?".into());
    if let Ok(c) = env::var("COLORTERM") {
        term.push_str(&format!(" · {c}"));
    }
    if let Ok((w, h)) = ratatui::crossterm::terminal::size() {
        term.push_str(&format!(" · {w}×{h}"));
    }
    s.add(Mark::Info, format!("Terminal: {term} · {}", i18n::get().label()));
    if cfg!(unix) && !utf8_locale(|k| env::var(k).ok()) {
        s.add(
            Mark::Warn,
            t!(
                "die Locale ist nicht UTF-8: Karte und Rahmen sehen dann kaputt aus",
                "the locale is not UTF-8: map and frames will look broken"
            ),
        );
    }
    s
}

fn os_name() -> String {
    let run = |cmd: &str, args: &[&str]| {
        let out = Command::new(cmd).args(args).output().ok()?;
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|t| !t.is_empty())
    };
    if cfg!(target_os = "linux") {
        let kernel = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
        let release = fs::read_to_string("/etc/os-release").unwrap_or_default();
        format!("{} · Linux {}", pretty_name(&release).unwrap_or("Linux"), kernel.trim())
    } else if cfg!(target_os = "macos") {
        format!("macOS {}", run("sw_vers", &["-productVersion"]).unwrap_or_default())
    } else if cfg!(windows) {
        run("cmd", &["/C", "ver"]).unwrap_or_else(|| "Windows".into())
    } else {
        env::consts::OS.into()
    }
}

fn pretty_name(os_release: &str) -> Option<&str> {
    os_release.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map(|v| v.trim_matches('"'))
}

/// Wie die C-Bibliothek: Die erste gesetzte Variable bestimmt den Zeichensatz.
fn utf8_locale(get: impl Fn(&str) -> Option<String>) -> bool {
    let v = ["LC_ALL", "LC_CTYPE", "LANG"].iter().find_map(|k| get(k).filter(|v| !v.is_empty())).unwrap_or_default();
    let v = v.to_ascii_lowercase();
    v.contains("utf-8") || v.contains("utf8")
}

// ---------------------------------------------------------------- Tor

fn check_tor(inp: &Input, running: bool) -> Section {
    let mut s = Section::new("Tor");
    match tor::version() {
        Some(v) => s.add(Mark::Ok, format!("Tor {v}")),
        None => {
            s.add(Mark::Bad, tor::install_hint());
            return s;
        }
    }
    if tor::supports_option("MiddleNodes") == Some(false) {
        s.add(
            Mark::Warn,
            t!("zu alt für die Middle-Rolle (ab Tor 0.4.3)", "too old for the middle role (needs Tor 0.4.3 or newer)"),
        );
    }
    let user = inp.sudo_ids.filter(|_| inp.is_root);
    match tor::probe(inp.run_dir, user, tor::bundle_geoip().as_deref()) {
        Ok(p) => {
            s.add(Mark::Ok, t!("startet und antwortet am Control-Port (Probelauf ohne Netz)", "starts and answers on the control port (dry run, no network)"));
            match (p.geoip4, p.geoip6) {
                (true, true) => s.add(Mark::Ok, t!("GeoIP-Daten geladen: Die Länderwahl geht", "GeoIP data loaded: choosing countries works")),
                (true, false) => s.add(Mark::Warn, t!("GeoIP-Daten nur für IPv4", "GeoIP data for IPv4 only")),
                _ => s.add(
                    Mark::Bad,
                    if cfg!(target_os = "linux") {
                        t!(
                            "keine GeoIP-Daten: Tor kennt keine Länder, die Länderwahl geht nicht (Debian/Ubuntu: sudo apt install tor-geoipdb)",
                            "no GeoIP data: Tor knows no countries, choosing them does not work (Debian/Ubuntu: sudo apt install tor-geoipdb)"
                        )
                    } else {
                        t!(
                            "keine GeoIP-Daten: Tor kennt keine Länder, die Länderwahl geht nicht",
                            "no GeoIP data: Tor knows no countries, choosing them does not work"
                        )
                    },
                ),
            }
        }
        Err(e) => {
            let e = redact(&e, inp.home, inp.user.as_deref());
            s.add(Mark::Bad, tf!("startet nicht: {e}", "does not start: {e}"; e));
        }
    }
    let names = ["SOCKS", "Control", "HTTP"];
    let taken: Vec<String> = names
        .iter()
        .zip(inp.ports)
        .filter(|(_, port)| TcpListener::bind(("127.0.0.1", *port)).is_err())
        .map(|(n, port)| format!("{n} {port}"))
        .collect();
    let list = taken.join(", ");
    if taken.is_empty() {
        let [a, b, c] = inp.ports;
        s.add(Mark::Ok, tf!("Ports {a}, {b} und {c} sind frei", "ports {a}, {b} and {c} are free"; a, b, c));
    } else if running {
        s.add(Mark::Info, tf!("Ports belegt, weil kaskade gerade läuft: {list}", "ports in use because kaskade is running: {list}"; list));
    } else {
        // Nur der HTTP-Proxy ist verzichtbar.
        let mark = if taken.iter().all(|t| t.starts_with("HTTP")) { Mark::Warn } else { Mark::Bad };
        s.add(
            mark,
            tf!(
                "Ports belegt: {list} – läuft kaskade schon (dann mit sudo prüfen) oder ein anderes Programm? Andere Ports: --socks-port, --control-port, --http-port",
                "ports in use: {list} – is kaskade already running (then check with sudo) or another program? Other ports: --socks-port, --control-port, --http-port"; list
            ),
        );
    }
    s
}

// ---------------------------------------------------------------- Länderwahl

/// Die Auswahl nur in Zahlen: Welche Länder jemand nimmt, gehört nicht in ein öffentliches Issue.
fn selection(inp: &Input) -> Section {
    let mut s = Section::new(t!("Länderwahl", "Countries"));
    let path = inp.home.join(".cache/kaskade/relays.tsv");
    let stats = fs::read_to_string(&path).ok().and_then(|t| RelayStats::from_tsv(&t));
    match &stats {
        Some(st) => {
            let age = fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok());
            let hours = age.map(|a| a.as_secs() / 3600).unwrap_or(0);
            let (total, ccs) = (st.total, st.by_cc.len());
            s.add(
                Mark::Info,
                tf!(
                    "Relay-Daten: {total} Relays in {ccs} Ländern, {hours} h alt",
                    "relay data: {total} relays in {ccs} countries, {hours} h old"; total, ccs, hours
                ),
            );
        }
        None => s.add(Mark::Info, t!("noch keine Relay-Daten (kommen mit der ersten Verbindung)", "no relay data yet (comes with the first connection)")),
    }
    let sel = &inp.state.sel;
    if sel.is_empty() {
        s.add(Mark::Info, t!("alles automatisch", "all automatic"));
    }
    let bridges = inp.state.settings.bridges != BridgeMode::Off;
    let spread = stats.as_ref().filter(|_| !sel.is_empty()).map(|st| Spread::new(sel, st, bridges, true));
    for r in Role::ALL {
        let (n, role) = (sel.get(r).len(), r.label());
        if n == 0 {
            continue;
        }
        // Keine genaue Relay-Zahl: Aus ihr ließe sich das Land ablesen.
        match spread.and_then(|sp| sp.get(r)) {
            Some(x) if x.relays < MIN_RELAYS => s.add(
                Mark::Warn,
                tf!("{role}: Länder: {n}, weniger als {MIN_RELAYS} passende Relays", "{role}: countries: {n}, fewer than {MIN_RELAYS} matching relays"; role, n, MIN_RELAYS),
            ),
            Some(_) => s.add(Mark::Ok, tf!("{role}: Länder: {n}, genug passende Relays", "{role}: countries: {n}, enough matching relays"; role, n)),
            None if bridges && r == Role::Entry => {
                s.add(Mark::Info, tf!("{role}: Länder: {n} (gilt mit Bridges nicht)", "{role}: countries: {n} (does not apply with bridges)"; role, n));
            }
            None => s.add(Mark::Info, tf!("{role}: Länder: {n}", "{role}: countries: {n}"; role, n)),
        }
    }
    let n = sel.exclude.len();
    if n > 0 {
        s.add(Mark::Info, tf!("gesperrte Länder: {n}", "blocked countries: {n}"; n));
    }
    if let Some(sp) = spread {
        let (mark, label) = (if sp.level() <= NARROW { Mark::Warn } else { Mark::Ok }, sp.label());
        s.add(mark, tf!("Spielraum der Auswahl: {label}", "room left by the choice: {label}"; label));
    }
    s
}

// ---------------------------------------------------------------- Bridges

fn check_bridges(inp: &Input) -> Section {
    let mut s = Section::new(t!("Bridges", "Bridges"));
    let mode = inp.state.settings.bridges;
    let dirs = bridges::search_dirs(inp.home, inp.tor_browser);
    let dirs: Vec<&str> = dirs.iter().map(String::as_str).collect();
    let custom = fs::read_to_string(inp.home.join(".config/kaskade/bridges.txt")).ok();
    let lines = bridges::parse_lines(custom.as_deref().unwrap_or(""));
    let known = |kind: &str| bridges::TRANSPORTS.contains(&kind) || kind == "vanilla";
    if mode == BridgeMode::Off {
        s.add(Mark::Info, t!("aus", "off"));
    } else {
        let label = mode.label();
        match bridges::torrc(mode, custom.as_deref(), &dirs) {
            Ok(_) => s.add(Mark::Ok, tf!("an: {label}", "on: {label}"; label)),
            // Die Meldung zu einer unbekannten Art zitiert die Zeile; das Problem steht unten ohne Zitat.
            Err(_) if lines.iter().any(|l| !known(bridges::check_line(l).0)) => {
                s.add(Mark::Bad, tf!("an: {label}, aber nicht jede Zeile ist brauchbar", "on: {label}, but not every line is usable"; label))
            }
            Err(e) => s.add(Mark::Bad, tf!("an: {label}, aber: {e}", "on: {label}, but: {e}"; label, e)),
        }
    }
    let mut found: Vec<String> = Vec::new();
    let mut missing: Vec<&str> = Vec::new();
    for t in bridges::TRANSPORTS {
        match bridges::plugin(t, &dirs) {
            Some(p) => found.push(format!("{t} ({})", p.file_name().unwrap_or_default().to_string_lossy())),
            None => missing.push(t),
        }
    }
    if !found.is_empty() {
        let list = found.join(", ");
        s.add(Mark::Info, tf!("Programme gefunden: {list}", "programs found: {list}"; list));
    }
    if !missing.is_empty() {
        let list = missing.join(", ");
        s.add(Mark::Info, tf!("Programme fehlen: {list}", "programs missing: {list}"; list));
    }
    // Eigene Bridges: nur Zahl und Art, nie die Zeilen.
    if !lines.is_empty() {
        let mut kinds: Vec<(&str, usize)> = Vec::new();
        let mark = if mode == BridgeMode::Custom { Mark::Bad } else { Mark::Warn };
        for (i, l) in lines.iter().enumerate() {
            let (kind, problem) = bridges::check_line(l);
            // Eine unbekannte Art kann auch ein Tippfehler mit Inhalt sein: nicht zitieren.
            let known = known(kind);
            let kind = if known { kind } else { "?" };
            match kinds.iter_mut().find(|(k, _)| *k == kind) {
                Some((_, n)) => *n += 1,
                None => kinds.push((kind, 1)),
            }
            if let Some(p) = problem {
                let p = if known { p } else { t!("unbekannter Transport", "unknown transport").into() };
                let n = i + 1;
                s.add(mark, tf!("bridges.txt, Bridge {n}: {p}", "bridges.txt, bridge {n}: {p}"; n, p));
            }
        }
        let list = kinds.iter().map(|(k, n)| format!("{n}× {k}")).collect::<Vec<_>>().join(", ");
        s.add(Mark::Info, tf!("eigene Bridges: {list}", "custom bridges: {list}"; list));
    }
    s
}

// ---------------------------------------------------------------- VPN

/// Ordnernamen, die im Bericht stehen dürfen, weil sie nur den Anbieter nennen.
const PROVIDERS: [&str; 20] = [
    "airvpn", "amnezia", "azirevpn", "cryptostorm", "cyberghost", "expressvpn", "hide.me", "ivpn", "mullvad", "nordvpn",
    "openvpn", "ovpn", "pia", "proton", "protonvpn", "riseup", "surfshark", "torguard", "windscribe", "wireguard",
];

fn provider_label(name: &str, i: usize) -> String {
    if PROVIDERS.contains(&name.to_ascii_lowercase().as_str()) {
        name.to_string()
    } else {
        tf!("Ordner {}", "folder {}", i + 1)
    }
}

fn check_vpn(inp: &Input, running: bool) -> Section {
    let mut s = Section::new("VPN");
    if !cfg!(target_os = "linux") {
        s.add(Mark::Info, t!("VPN vor Tor gibt es nur unter Linux", "a VPN in front of Tor is Linux only"));
        return s;
    }
    let (providers, configs, warnings) = vpn::discover(inp.config_dir);
    if configs.is_empty() && warnings.is_empty() {
        s.add(Mark::Info, t!("keine VPN-Configs: Tor verbindet direkt", "no VPN configs: Tor connects directly"));
        return s;
    }
    let mut kinds: Vec<VpnKind> = Vec::new();
    for (i, p) in providers.iter().enumerate() {
        let mut parts = Vec::new();
        for kind in [VpnKind::WireGuard, VpnKind::AmneziaWg, VpnKind::OpenVpn] {
            let n = configs.iter().filter(|c| c.provider == *p && c.kind == kind).count();
            if n > 0 {
                parts.push(format!("{n}× {}", kind.label().unwrap_or("WireGuard")));
                if !kinds.contains(&kind) {
                    kinds.push(kind);
                }
            }
        }
        s.add(Mark::Ok, format!("{}: {}", provider_label(p, i), parts.join(", ")));
    }
    // Gleiche Hinweise nur einmal, mit Anzahl.
    let mut seen: Vec<(String, usize)> = Vec::new();
    for w in warnings.iter().map(vpn::Warning::anonymous) {
        match seen.iter_mut().find(|(t, _)| *t == w) {
            Some((_, n)) => *n += 1,
            None => seen.push((w, 1)),
        }
    }
    for (text, n) in seen {
        s.add(Mark::Warn, if n > 1 { format!("{n}× {text}") } else { text });
    }
    if let VpnChoice::Server(want) = &inp.state.vpn {
        if !configs.iter().any(|c| format!("{}/{}", c.provider, c.name) == *want) {
            s.add(Mark::Warn, t!("der zuletzt gewählte Server ist nicht mehr da", "the server chosen last is no longer there"));
        }
    }
    let mut tools = vec![("ip", "iproute2"), ("setpriv", "util-linux")];
    for k in &kinds {
        tools.push(match k {
            VpnKind::WireGuard => ("wg", "wireguard-tools"),
            VpnKind::AmneziaWg => ("awg", "amneziawg-tools"),
            VpnKind::OpenVpn => ("openvpn", "openvpn"),
        });
    }
    for (tool, package) in tools {
        if !vpn::has_program(tool) {
            s.add(Mark::Bad, tf!("{tool} fehlt (Paket {package})", "{tool} is missing (package {package})"; tool, package));
        }
    }
    for k in &kinds {
        let label = k.label().unwrap_or("WireGuard");
        // Als root wirklich ausprobieren, sonst nur nachsehen, ob es das Modul gibt.
        let res = if inp.is_root { vpn::probe(*k) } else { vpn::kernel_support(*k) };
        match res {
            Ok(()) => s.add(Mark::Ok, tf!("der Kernel kann {label}", "the kernel supports {label}"; label)),
            Err(e) => s.add(Mark::Bad, tf!("{label} geht nicht: {e}", "{label} does not work: {e}"; label, e)),
        }
    }
    if !inp.is_root {
        s.add(
            Mark::Info,
            t!(
                "Das VPN braucht root: sudo kaskade (für die ganze Prüfung: sudo kaskade --doctor)",
                "The VPN needs root: sudo kaskade (for the full check: sudo kaskade --doctor)"
            ),
        );
    }
    if !running && Path::new("/run/netns").join(vpn::NETNS).exists() {
        s.add(
            Mark::Info,
            t!(
                "Reste eines früheren Laufs (Namespace kaskade) – der nächste Start mit sudo räumt sie weg",
                "leftovers of an earlier run (namespace kaskade) – the next start with sudo removes them"
            ),
        );
    }
    s
}

// ---------------------------------------------------------------- Dateien und Rechte

fn files(inp: &Input) -> Section {
    let mut s = Section::new(t!("Dateien und Rechte", "Files and permissions"));
    let want = inp.sudo_ids.map_or(inp.uid, |(u, _)| u);
    for dir in [".config/kaskade", ".cache/kaskade"] {
        let path = inp.home.join(dir);
        if !path.is_dir() {
            s.add(Mark::Info, tf!("~/{dir} gibt es noch nicht", "~/{dir} does not exist yet"; dir));
            continue;
        }
        let mut entries = vec![path.clone()];
        entries.extend(fs::read_dir(&path).into_iter().flatten().flatten().map(|e| e.path()));
        let foreign = entries.iter().filter(|p| fs::metadata(p).ok().and_then(|m| sys::owner(&m)).is_some_and(|u| u != want)).count();
        if foreign > 0 {
            s.add(
                Mark::Warn,
                tf!(
                    "~/{dir}: Einträge, die dir nicht gehören: {foreign} (sudo chown -R \"$USER:\" ~/{dir})",
                    "~/{dir}: entries not owned by you: {foreign} (sudo chown -R \"$USER:\" ~/{dir})"; dir, foreign
                ),
            );
        } else {
            s.add(Mark::Ok, tf!("~/{dir} gehört dir", "~/{dir} is yours"; dir));
        }
    }
    let probe = inp.run_dir.join("doctor-test");
    match fs::create_dir_all(inp.run_dir).and_then(|_| fs::write(&probe, "")) {
        Ok(()) => {
            let _ = fs::remove_file(&probe);
        }
        Err(e) => s.add(Mark::Bad, tf!("der Ordner für Tors Daten ist nicht beschreibbar ({e})", "the folder for Tor's data is not writable ({e})"; e)),
    }
    s
}

// ---------------------------------------------------------------- Extras

fn extras(inp: &Input) -> Section {
    let mut s = Section::new("Extras");
    let yes_no = |b: bool| if b { t!("ja", "yes") } else { t!("nein", "no") };
    let tb = yes_no(browser::find(inp.home, inp.tor_browser).is_some());
    s.add(Mark::Info, tf!("Tor Browser gefunden: {tb}", "Tor Browser found: {tb}"; tb));
    if cfg!(target_os = "linux") {
        match notify::find_tool(bridges::BIN_DIRS) {
            Some(notify::Tool::NotifySend(_)) => s.add(Mark::Info, t!("Benachrichtigungen: notify-send", "notifications: notify-send")),
            Some(notify::Tool::Gdbus(_)) => s.add(Mark::Info, t!("Benachrichtigungen: gdbus", "notifications: gdbus")),
            None if inp.state.settings.notify => s.add(Mark::Warn, notify::missing_hint()),
            None => {}
        }
        let nft = yes_no(vpn::has_program("nft"));
        s.add(Mark::Info, tf!("nft für „Programm über Tor“: {nft}", "nft for “run a program over Tor”: {nft}"; nft));
    }
    let set = &inp.state.settings;
    let on = |b: bool| if b { t!("an", "on") } else { t!("aus", "off") };
    let (re, http, min) = (on(set.auto_reconnect), on(set.http_proxy), set.rotate_min);
    s.add(
        Mark::Info,
        tf!(
            "Auto-Neuverbinden {re} · HTTP-Proxy {http} · Routen-Timer {min} min",
            "auto-reconnect {re} · HTTP proxy {http} · route timer {min} min"; re, http, min
        ),
    );
    s
}

// ---------------------------------------------------------------- Laufendes kaskade und letzter Lauf

/// Ordner, in denen Tors Daten eines laufenden oder früheren kaskade liegen können: der eigene und
/// der von `sudo kaskade` (gehört dort dem User, ist also auch ohne root lesbar).
fn run_dirs(inp: &Input) -> Vec<PathBuf> {
    let mut v = vec![inp.run_dir.to_path_buf()];
    if cfg!(target_os = "linux") && inp.run_dir != Path::new("/run/kaskade") && !cfg!(test) {
        v.push("/run/kaskade".into());
    }
    v
}

fn running(inp: &Input) -> Option<tor::Status> {
    run_dirs(inp).iter().find_map(|d| tor::status(inp.ports[1], &d.join("tor/control_auth_cookie")).ok())
}

fn last_run(inp: &Input, running: Option<tor::Status>) -> Section {
    let mut s = Section::new(if running.is_some() { t!("Läuft gerade", "Running now") } else { t!("Letzter Lauf", "Last run") });
    if let Some(st) = &running {
        let (p, sum, n) = (st.progress, &st.summary, st.circuits);
        let mark = if p == 100 { Mark::Ok } else { Mark::Warn };
        s.add(mark, tf!("Tor bei {p} % ({sum}), Circuits: {n}", "Tor at {p}% ({sum}), circuits: {n}"; p, sum, n));
        if let Some(w) = tor::version_warning(&st.version, &st.recommended) {
            s.add(Mark::Warn, w);
        }
    }
    let newest = run_dirs(inp)
        .into_iter()
        .map(|d| d.join("tor/notice.log"))
        .filter_map(|p| Some((fs::metadata(&p).ok()?.modified().ok()?, p)))
        .max();
    let Some(log) = newest.and_then(|(_, p)| fs::read_to_string(p).ok()) else {
        return s;
    };
    let (progress, problems) = tor_log(&log);
    if running.is_none() {
        if let Some(p) = progress {
            s.add(if p == 100 { Mark::Ok } else { Mark::Warn }, tf!("Tor kam bis {p} %", "Tor got to {p}%"; p));
        }
    }
    for p in problems {
        let p = redact(&p, inp.home, inp.user.as_deref());
        s.add(Mark::Info, tf!("Tor meldet: {p}", "Tor says: {p}"; p));
    }
    s
}

/// So viele Warnungen aus Tors Log kommen höchstens in den Bericht.
const LOG_MAX: usize = 5;

/// Fortschritt und die letzten Warnungen seit Tors letztem Start, ohne Zeitstempel und Wiederholungen.
fn tor_log(text: &str) -> (Option<u8>, Vec<String>) {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.iter().rposition(|l| l.contains("opening log file")).unwrap_or(0);
    let lines = &lines[start..];
    let progress = lines
        .iter()
        .rev()
        .find_map(|l| l.split_once("Bootstrapped ")?.1.split_once('%')?.0.parse().ok());
    // „count 1“, „count 2“ …: Zahlen zählen beim Vergleich nicht.
    let shape = |s: &str| s.chars().filter(|c| !c.is_ascii_digit()).collect::<String>();
    let mut out: Vec<String> = Vec::new();
    for l in lines.iter().rev() {
        let Some((_, msg)) = l.split_once("[warn] ").or_else(|| l.split_once("[err] ")) else { continue };
        if !out.iter().any(|o| shape(o) == shape(msg)) {
            out.push(msg.trim().to_string());
        }
        if out.len() == LOG_MAX {
            break;
        }
    }
    out.reverse();
    (progress, out)
}

// ---------------------------------------------------------------- Schwärzen

/// Text aus fremder Hand für den Bericht: ohne IP-Adressen, Servernamen, URLs, Relays, Schlüssel und
/// Benutzernamen. Ports und Pfade bleiben stehen, die helfen bei der Suche. Die App schwärzt nach
/// denselben Regeln (Redact.kt), geprüft mit denselben Beispielen (tools/redact-cases.tsv).
pub fn redact(text: &str, home: &Path, user: Option<&str>) -> String {
    let home = home.to_string_lossy();
    let text = if home.len() > 1 { text.replace(home.as_ref(), "~") } else { text.to_string() };
    text.split('\n').map(|l| redact_line(l, user)).collect::<Vec<_>>().join("\n")
}

fn redact_line(line: &str, user: Option<&str>) -> String {
    if is_stack_frame(line) {
        return line.to_string();
    }
    let tokens = tokens(line);
    let nicks = relay_names(&tokens);
    tokens
        .iter()
        .map(|t| if is_word(t) { redact_word(t, &nicks, user) } else { t.to_string() })
        .collect()
}

/// „    at java.lang.Thread.run(Thread.java:1012)“: nur Namen aus dem Programm.
fn is_stack_frame(line: &str) -> bool {
    let Some((name, place)) = line.trim_start().strip_prefix("at ").and_then(|l| l.strip_suffix(')')).and_then(|l| l.split_once('(')) else {
        return false;
    };
    line.starts_with([' ', '\t'])
        && name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "._$<>/-".contains(c))
        && place.chars().all(|c| c.is_ascii_alphanumeric() || "._:$ -".contains(c))
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || ".:-_+/=%@$~[]#&?".contains(c)
}

fn is_word(token: &str) -> bool {
    token.starts_with(word_char)
}

/// Zerlegt eine Zeile in Wörter und das, was dazwischen steht.
fn tokens(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut last = None;
    for (i, c) in line.char_indices() {
        let w = word_char(c);
        if last.is_some_and(|l| l != w) {
            out.push(&line[start..i]);
            start = i;
        }
        last = Some(w);
    }
    if start < line.len() {
        out.push(&line[start..]);
    }
    out
}

/// „$FINGERPRINT~nick“, „$FINGERPRINT=nick“ oder nur „FINGERPRINT“ → der Teil dahinter.
fn fingerprint(word: &str) -> Option<&str> {
    let w = word.trim_start_matches('$');
    let (fp, rest) = (w.get(..40)?, &w[40..]);
    let nick = rest.strip_prefix(['~', '=']).unwrap_or(rest);
    (fp.bytes().all(|b| b.is_ascii_hexdigit()) && (rest.is_empty() || nick.len() < rest.len())).then_some(nick)
}

/// Namen von Relays in dieser Zeile: hinter ihrem Fingerprint oder direkt davor („nick ($FP)“).
/// Der eigene Guard bleibt monatelang derselbe, sein Name gehört nicht in ein Issue.
fn relay_names<'a>(tokens: &[&'a str]) -> Vec<&'a str> {
    let mut v = Vec::new();
    for (i, t) in tokens.iter().enumerate() {
        let Some(nick) = fingerprint(t) else { continue };
        v.push(nick);
        if i >= 2 && tokens[i - 1] == " (" {
            v.push(tokens[i - 2]);
        }
    }
    v.retain(|n| !n.is_empty());
    v
}

fn redact_word(w: &str, nicks: &[&str], user: Option<&str>) -> String {
    // Satzzeichen am Ende gehören nicht zum Wort, das „::“ einer IPv6-Adresse („2001:db8::“) schon.
    let mut core = w.trim_end_matches(['.', ':', '?']);
    if w[core.len()..].starts_with("::") {
        core = &w[..core.len() + 2];
    }
    let tail = &w[core.len()..];
    let with = |s: &str| format!("{s}{tail}");
    if core.is_empty() {
        return w.to_string();
    }
    if core.contains("://") {
        // Auch „url=https://…“.
        let key = core.split("://").next().and_then(|k| k.rsplit_once('=')).map(|(k, _)| format!("{k}=")).unwrap_or_default();
        return with(&format!("{key}[URL]"));
    }
    if core.contains('@') {
        return with("[…]");
    }
    if fingerprint(core).is_some() {
        return with("[Fingerprint]");
    }
    if nicks.contains(&core) {
        return with("[Relay]");
    }
    // „cert=…“: nur den Wert ansehen. „=“ am Ende gehört dagegen zu Base64.
    if let Some((k, v)) = core.split_once('=').filter(|(k, v)| !k.is_empty() && !v.trim_matches('=').is_empty()) {
        return with(&format!("{k}={}", redact_word(v, nicks, user)));
    }
    if looks_like_key(core) {
        return with("[Key]");
    }
    if let Some(ip) = redact_ip(core) {
        return with(&ip);
    }
    if user.is_some_and(|u| u.len() > 2 && core.eq_ignore_ascii_case(u)) {
        return with("[User]");
    }
    if core.contains('/') {
        let parts: Vec<String> = core
            .split('/')
            .map(|p| match p.rsplit_once('.') {
                // Namen von VPN-Configs verraten den Server.
                Some((name, ext @ ("conf" | "ovpn"))) if !name.is_empty() && name != "profiles" => format!("….{ext}"),
                _ if user.is_some_and(|u| u.len() > 2 && p == u) => "[User]".into(),
                _ => p.to_string(),
            })
            .collect();
        return with(&parts.join("/"));
    }
    if is_host(core) {
        let port = core.rsplit_once(':').map(|(_, p)| format!(":{p}")).unwrap_or_default();
        return with(&format!("[Host]{port}"));
    }
    w.to_string()
}

/// `1.2.3.4`, `1.2.3.4:443`, `1.2.3.0/24`, `[2001:db8::1]:443`, `fe80::1%wlan0` → `[IP]` mit dem Rest.
/// Loopback und 0.x bleiben: Das ist der eigene Rechner bzw. eine Tor-Version wie 0.4.9.15.
fn redact_ip(w: &str) -> Option<String> {
    let harmless = |ip: IpAddr| ip.is_loopback() || ip.is_unspecified() || matches!(ip, IpAddr::V4(v) if v.octets()[0] == 0);
    let done = |ip: IpAddr, rest: &str| Some(if harmless(ip) { w.to_string() } else { format!("[IP]{rest}") });
    if let Some((inner, rest)) = w.strip_prefix('[').and_then(|r| r.split_once(']')) {
        if let Ok(ip) = inner.split('%').next().unwrap_or(inner).parse::<Ipv6Addr>() {
            return done(ip.into(), rest);
        }
        // „[1zOHpg…]“: der Ed25519-Schlüssel eines Relays.
        return (inner.len() >= 32 && inner.chars().all(base64_char)).then(|| format!("[Key]{rest}"));
    }
    let (addr, net) = w.split_once('/').map_or((w, ""), |(a, _)| (a, &w[a.len()..]));
    if let Ok(ip) = addr.split('%').next().unwrap_or(addr).parse::<IpAddr>() {
        return done(ip, net);
    }
    let (addr, port) = addr.rsplit_once(':')?;
    let ip = addr.parse::<IpAddr>().ok()?;
    done(ip, &format!(":{port}{net}"))
}

fn base64_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "+/=_-".contains(c)
}

/// Base64 mit mindestens 32 Zeichen, mit „=“ am Ende oder allem gemischt: Schlüssel, Zertifikate,
/// Cookies. Ein Pfad kann auch so aussehen; er hat aber kurze Teile zwischen den Schrägstrichen.
fn looks_like_key(w: &str) -> bool {
    let has = |f: fn(&char) -> bool| w.chars().any(|c| f(&c));
    let mixed = w.ends_with('=') || has(char::is_ascii_digit) && has(char::is_ascii_lowercase) && has(char::is_ascii_uppercase);
    let path = w.starts_with(['/', '~']) && !w.ends_with('=') && w.split('/').all(|p| p.len() < 32);
    w.len() >= 32 && w.chars().all(base64_char) && mixed && !path
}

/// Sieht das Wort wie ein Name im Netz aus (`nl.example.net:443`)? Dateinamen, Java-Ausnahmen und
/// die Adressen des Tor-Projekts nicht.
fn is_host(w: &str) -> bool {
    const FILES: [&str; 16] = [
        "log", "conf", "sock", "toml", "txt", "ovpn", "exe", "sh", "torrc", "out", "service", "so", "tsv", "wg", "rs", "yml",
    ];
    let host = w.rsplit_once(':').map_or(w, |(h, p)| if p.bytes().all(|b| b.is_ascii_digit()) { h } else { w });
    let labels: Vec<&str> = host.split('.').collect();
    let last = labels.last().copied().unwrap_or("");
    labels.len() >= 2
        && labels.iter().all(|l| !l.is_empty() && l.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_'))
        && last.len() >= 2
        && last.chars().all(|c| c.is_ascii_alphabetic())
        && !FILES.contains(&last)
        && !last.ends_with("Exception")
        && !last.ends_with("Error")
        && !host.ends_with(".torproject.org")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selection::Selection;

    #[test]
    fn redacts_what_identifies() {
        let cases = include_str!("../tools/redact-cases.tsv").lines().filter(|l| !l.starts_with('#'));
        let mut n = 0;
        for l in cases {
            let (text, want) = l.split_once('\t').expect("Tab fehlt");
            assert_eq!(redact(text, Path::new("/"), None), want, "{text}");
            n += 1;
        }
        assert!(n > 20, "{n} Beispiele");
        // Nur auf dem Desktop: Home-Ordner und Benutzername.
        for (text, want) in [
            ("/home/bob/.config/kaskade/proton/NL-FREE-12.conf: nicht lesbar", "~/.config/kaskade/proton/….conf: nicht lesbar"),
            ("/media/bob/tor-browser/Browser", "/media/[User]/tor-browser/Browser"),
            ("User Bob, tor -f /run/user/1000/kaskade/tor.torrc", "User [User], tor -f /run/user/1000/kaskade/tor.torrc"),
            ("kaskade@bob.service", "[…]"),
            ("eins 192.0.2.1\nzwei 192.0.2.2\n", "eins [IP]\nzwei [IP]\n"),
        ] {
            assert_eq!(redact(text, Path::new("/home/bob"), Some("bob")), want, "{text}");
        }
    }

    #[test]
    fn tor_log_since_last_start() {
        let log = "\
Dec 24 09:00:00.000 [notice] Tor 0.4.9.15 opening log file.
Dec 24 09:00:01.000 [warn] alt und erledigt
Dec 24 09:00:02.000 [notice] Bootstrapped 100% (done): Done
Dec 24 10:00:00.000 [notice] Tor 0.4.9.15 opening log file.
Dec 24 10:00:01.000 [notice] Bootstrapped 5% (conn): Connecting to a relay
Dec 24 10:00:02.000 [warn] Problem bootstrapping. (count 1)
Dec 24 10:00:03.000 [warn] Problem bootstrapping. (count 2)
Dec 24 10:00:04.000 [notice] Bootstrapped 10% (conn_done): Connected to a relay
Dec 24 10:00:05.000 [err] Aus.
";
        assert_eq!(tor_log(log), (Some(10), vec!["Problem bootstrapping. (count 2)".to_string(), "Aus.".into()]));
        assert_eq!(tor_log(""), (None, vec![]));
        let many: Vec<String> = (0..20).map(|i| format!("x [warn] Fehler {}", "a".repeat(i))).collect();
        assert_eq!(tor_log(&many.join("\n")).1.len(), LOG_MAX);
    }

    #[test]
    fn small_helpers() {
        let env = |vars: &'static [(&'static str, &'static str)]| {
            move |k: &str| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string())
        };
        assert!(utf8_locale(env(&[("LANG", "de_DE.UTF-8")])));
        assert!(utf8_locale(env(&[("LC_ALL", ""), ("LC_CTYPE", "C.utf8")])));
        assert!(!utf8_locale(env(&[("LANG", "de_DE.UTF-8"), ("LC_ALL", "C")])));
        assert!(!utf8_locale(env(&[])));
        assert_eq!(pretty_name("ID=debian\nPRETTY_NAME=\"Debian GNU/Linux 13 (trixie)\"\n"), Some("Debian GNU/Linux 13 (trixie)"));
        assert_eq!(provider_label("Mullvad", 0), "Mullvad");
        assert_eq!(provider_label("firma-xy", 1), "Ordner 2");
    }

    #[test]
    fn rendering() {
        let mut a = Section::new("Tor");
        a.add(Mark::Ok, "Tor 0.4.9.15");
        a.add(Mark::Bad, "zwei\nZeilen");
        let rep = Report { sections: vec![a] };
        let text = rep.render(false);
        assert!(text.contains("\nTor\n  ✓ Tor 0.4.9.15\n  ✗ zwei\n    Zeilen\n"), "{text}");
        assert!(text.ends_with("Ergebnis: Probleme: 1, Hinweise: 0\n") && !text.contains('\x1b'), "{text}");
        assert!(rep.render(true).contains("\x1b[31m✗\x1b[0m"));
        assert_eq!(rep.count(Mark::Bad), 1);
    }

    /// Der ganze Bericht über ein Home voller Geheimnisse: Nichts davon darf darin stehen.
    #[test]
    fn report_has_no_secrets() {
        let home = env::temp_dir().join(format!("kaskade-doctor-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let write = |path: &str, text: &str| {
            let p = home.join(path);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, text).unwrap();
        };
        let wg = "[Interface]\nPrivateKey = aGVsbG8gd29ybGQgdGhpcyBpcyBub3QgYSBrZXkgISE=\nAddress = 10.2.0.2/32\n\
                  [Peer]\nPublicKey = c2VydmVyIGtleSBub3QgcmVhbCBhdCBhbGwgISEhISE=\nAllowedIPs = 0.0.0.0/0\nEndpoint = 203.0.113.10:51820\n";
        write(".config/kaskade/proton/NL-FREE-12.conf", wg);
        write(".config/kaskade/proton/geheimserver.conf", "[Interface]\nPrivateKey = x\n");
        write(".config/kaskade/firma-xy/ch-zrh.conf", wg);
        let fp = "D9A82D2F9C2F65A18407B1D2B764F130847F8B5D";
        write(
            ".config/kaskade/bridges.txt",
            &format!("obfs4 37.218.245.14:38224 {fp} cert=bjRaMrr1BRiAW8IE9U5z27fQaYgOhX1UCmOpg2pFpoMvo6ZgQMzLsaTz iat-mode=0\ngeheimtransport 1.2.3.4:1 {fp}\n"),
        );
        write(".cache/kaskade/relays.tsv", "ch\t100\t50\t3\t1000\t40\nde\t900\t500\t300\t9000\t3000\n");
        write(
            "run/tor/notice.log",
            &format!("x [notice] Tor 0.4.9.15 opening log file.\nx [warn] unable to connect with 37.218.245.14:38224 RSA_ID={fp}\n"),
        );
        let state = UiState {
            sel: Selection { exit: vec!["ch"], exclude: vec!["us", "ru"], ..Default::default() },
            vpn: VpnChoice::Server("proton/weg".into()),
            settings: crate::store::Settings { bridges: BridgeMode::Custom, ..Default::default() },
            ..Default::default()
        };
        let (config_dir, run_dir) = (home.join(".config/kaskade"), home.join("run"));
        let rep = report(&Input {
            home: &home,
            config_dir: &config_dir,
            run_dir: &run_dir,
            is_root: false,
            sudo_ids: None,
            uid: crate::euid(),
            user: Some("geheimuser".into()),
            // Port 0 ist immer frei und nie ein laufendes kaskade.
            ports: [0, 0, 0],
            tor_browser: None,
            state: &state,
        });
        let text = rep.render(false);
        for secret in [
            "203.0.113", "37.218", "1.2.3.4", "aGVsbG8", "c2VydmVy", "bjRaMrr", "D9A82D2F", "NL-FREE", "geheim", "firma", "zrh", "proton/weg",
            home.to_str().unwrap(),
        ] {
            assert!(!text.contains(secret), "„{secret}“ steht im Bericht:\n{text}");
        }
        let has = |s: &str| assert!(text.contains(s), "„{s}“ fehlt:\n{text}");
        has("Exit: Länder: 1, weniger als 5 passende Relays");
        has("Spielraum der Auswahl: mittel");
        has("gesperrte Länder: 2");
        has("eigene Bridges: 1× obfs4, 1× ?");
        has("Bridge 2: unbekannter Transport");
        has("Tor meldet: unable to connect with [IP]:38224 RSA_ID=[Fingerprint]");
        if cfg!(target_os = "linux") {
            has("proton: 1× WireGuard");
            has("Ordner 1: 1× WireGuard");
            has("keine vollständige WireGuard-Config");
            has("der zuletzt gewählte Server ist nicht mehr da");
        }
        assert!(rep.count(Mark::Bad) >= 1);
        // Ein leeres Home ist kein Problem.
        let empty = home.join("leer");
        fs::create_dir_all(&empty).unwrap();
        let state = UiState::default();
        let rep = report(&Input {
            home: &empty,
            config_dir: &empty.join(".config/kaskade"),
            run_dir: &empty.join("run"),
            is_root: false,
            sudo_ids: None,
            uid: crate::euid(),
            user: None,
            ports: [0, 0, 0],
            tor_browser: None,
            state: &state,
        });
        let text = rep.render(false);
        assert!(text.contains("alles automatisch"), "{text}");
        fs::remove_dir_all(&home).unwrap();
    }
}
