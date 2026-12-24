#[macro_use]
mod i18n;

mod app;
mod appnet;
mod bridges;
mod browser;
mod countries;
mod doctor;
mod fwd;
mod geo;
mod headless;
mod insight;
mod mullvad;
mod notify;
mod relays;
#[cfg(test)]
mod screenshots;
mod selection;
mod signals;
mod spread;
mod store;
mod sys;
mod theme;
mod tor;
mod ui;
mod vpn;
mod worker;

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;
use std::{env, fs, io};

use ratatui::crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event as TermEvent, KeyEventKind};
use ratatui::crossterm::execute;

use app::{App, MarkerStyle};
use i18n::Lang;
use relays::RelayStats;
use selection::Selection;
use tor::TorSettings;
use worker::{Level, Worker};

const HELP_DE: &str = "\
kaskade – Tor mit frei wählbaren Entry-/Middle-/Exit-Ländern, optional hinter einem VPN

Benutzung:  kaskade [Optionen]          (nur Tor)
            sudo kaskade [Optionen]     (mit VPN aus ~/.config/kaskade/<anbieter>/*.conf
                                         oder *.ovpn, das VPN gilt nur für Tor)
            kaskade --headless [...]    (ohne Fenster, z. B. als systemd-Dienst)

Optionen:
  -c, --connect              Gleich nach dem Start verbinden
  --profile <name|nr>        Mit diesem gespeicherten Profil starten und verbinden
  --entry, --middle, --exit <de,nl,…>
                             Mit diesen Ländern je Rolle starten statt mit der letzten
                             Auswahl; Rollen ohne Angabe sind automatisch
  --exclude <de,nl,…>        Diese Länder nie benutzen
  --headless                 Ohne Fenster: verbindet sofort, Log nach stdout (unter systemd
                             ins Journal), Ende mit SIGTERM oder Strg+C, SIGUSR1 = neue Route
  --user <name>              Als root gestartet: Tor und Dateien gehören diesem User wie
                             unter sudo (für den systemd-Dienst kaskade@<name>)
  --configs <dir>            VPN-Configs (Standard: ~/.config/kaskade); WireGuard und
                             AmneziaWG als *.conf, OpenVPN als *.ovpn (Zugang: auth.txt)
                             Struktur: <dir>/mullvad/*.conf, <dir>/proton/*.ovpn
  --socks-port <port>        Tor-SOCKS-Port (Standard: 9250)
  --control-port <port>      Tor-Control-Port (Standard: 9251)
  --http-port <port>         HTTP-Proxy (Standard: SOCKS-Port + 2, also 9252; abschaltbar mit o)
  --tor-browser <ordner>     Tor Browser hier statt an den üblichen Orten suchen
  --marker <stil>            Kartenstil: braille (Standard), halfblock, dot
  --lang <de|en|es|fr>       Sprache (Standard: Systemsprache; umschaltbar mit o)
  --allow-tor-without-vpn    Tor ohne VPN starten, obwohl VPN-Configs vorhanden sind
  --setup-mullvad            Mullvad einrichten: fragt die Kontonummer (unsichtbar), meldet
                             einen Schlüssel an und schreibt Configs nach <configs>/mullvad/
    --countries <de,ch,…>    dabei nur diese Länder (Standard: alle)
    --per-country <n>        dabei Server je Land (Standard: 2, 0 = alle)
  --doctor                   Tor, Bridges, VPN und Rechte prüfen und einen Bericht ausgeben, der in ein
                             Issue passt (ohne IPs, Schlüssel und Namen; ohne Netzverbindung)
  -V, --version              Version anzeigen
  -h, --help                 Diese Hilfe

Ohne VPN-Configs startet Tor direkt (dein ISP sieht dann, dass du Tor nutzt;
dagegen helfen Bridges, siehe o).
In der TUI zeigt ? alle Tasten. Klick auf ein Land öffnet das Rollen-Menü,
/ sucht ein Land, p verwaltet Profile (gespeichert in ~/.config/kaskade/profiles.conf),
o öffnet die Extras: Tor Browser, Programm über Tor, Geschwindigkeit, Länder sperren,
Bridges, Auto-Neuverbinden, Benachrichtigungen, Routen-Timer, HTTP-Proxy, Farben, Sprache.
Ohne Farben: NO_COLOR=1. Mehr: man kaskade.
";

const HELP_EN: &str = "\
kaskade – Tor with selectable entry/middle/exit countries, optionally behind a VPN

Usage:  kaskade [options]          (Tor only)
        sudo kaskade [options]     (with a VPN from ~/.config/kaskade/<provider>/*.conf
                                    or *.ovpn, the VPN applies to Tor only)
        kaskade --headless [...]   (without a window, e.g. as a systemd service)

Options:
  -c, --connect              Connect right after starting
  --profile <name|no>        Start and connect with this saved profile
  --entry, --middle, --exit <de,nl,…>
                             Start with these countries per role instead of the last
                             choice; roles not given are automatic
  --exclude <de,nl,…>        Never use these countries
  --headless                 No window: connects at once, log to stdout (into the journal
                             under systemd), stop with SIGTERM or Ctrl+C, SIGUSR1 = new route
  --user <name>              Started as root: Tor and files belong to this user, as under
                             sudo (for the systemd service kaskade@<name>)
  --configs <dir>            VPN configs (default: ~/.config/kaskade); WireGuard and
                             AmneziaWG as *.conf, OpenVPN as *.ovpn (login: auth.txt)
                             Layout: <dir>/mullvad/*.conf, <dir>/proton/*.ovpn
  --socks-port <port>        Tor SOCKS port (default: 9250)
  --control-port <port>      Tor control port (default: 9251)
  --http-port <port>         HTTP proxy (default: SOCKS port + 2, i.e. 9252; can be turned off with o)
  --tor-browser <dir>        Look for Tor Browser here instead of the usual places
  --marker <style>           Map style: braille (default), halfblock, dot
  --lang <de|en|es|fr>       Language (default: system language; can be changed with o)
  --allow-tor-without-vpn    Start Tor without a VPN even though VPN configs exist
  --setup-mullvad            Set up Mullvad: asks for the account number (hidden), registers
                             a key and writes configs to <configs>/mullvad/
    --countries <de,ch,…>    only these countries (default: all)
    --per-country <n>        servers per country (default: 2, 0 = all)
  --doctor                   Check Tor, bridges, VPN and permissions and print a report that fits
                             into an issue (no IPs, keys or names; no network connection)
  -V, --version              Show the version
  -h, --help                 This help

Without VPN configs Tor connects directly (your ISP then sees that you use Tor;
bridges help against that, see o).
In the TUI, ? shows all keys. Clicking a country opens the role menu,
/ searches for a country, p manages profiles (saved in ~/.config/kaskade/profiles.conf),
o opens the extras: Tor Browser, run a program over Tor, speed test, block countries,
bridges, auto-reconnect, notifications, route timer, HTTP proxy, colors, language.
Without colors: NO_COLOR=1. More: man kaskade.
";

/// Text zu `--help`. In den Sprachdateien wäre er ein einziger riesiger Eintrag, deshalb eigene Dateien.
fn help(l: Lang) -> &'static str {
    match l {
        Lang::De => HELP_DE,
        Lang::En => HELP_EN,
        Lang::Es => include_str!("../lang/help.es.txt"),
        Lang::Fr => include_str!("../lang/help.fr.txt"),
    }
}

struct Args {
    configs: Option<PathBuf>,
    socks_port: u16,
    control_port: u16,
    marker: Option<MarkerStyle>,
    allow_tor_without_vpn: bool,
    connect: bool,
    profile: Option<String>,
    http_port: Option<u16>,
    tor_browser: Option<PathBuf>,
    setup_mullvad: bool,
    countries: Vec<&'static str>,
    per_country: Option<usize>,
    headless: bool,
    doctor: bool,
    user: Option<String>,
    /// Länder von der Kommandozeile, je Rolle; None: nicht angegeben.
    roles: [Option<Vec<&'static str>>; 4],
}

impl Args {
    /// Auswahl aus --entry/--middle/--exit/--exclude, wenn mindestens eine davon da ist.
    fn selection(&self) -> Option<Selection> {
        if self.roles.iter().all(Option::is_none) {
            return None;
        }
        let [entry, middle, exit, exclude] = self.roles.clone().map(Option::unwrap_or_default);
        Some(Selection { entry, middle, exit, exclude })
    }
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut a = Args {
        configs: None,
        socks_port: 9250,
        control_port: 9251,
        marker: None,
        allow_tor_without_vpn: false,
        connect: false,
        profile: None,
        http_port: None,
        tor_browser: None,
        setup_mullvad: false,
        countries: Vec::new(),
        per_country: None,
        headless: false,
        doctor: false,
        user: None,
        roles: Default::default(),
    };
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        let mut val = |name: &str| it.next().ok_or(tf!("{name} braucht einen Wert", "{name} needs a value"; name));
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{}", help(i18n::get()));
                std::process::exit(0);
            }
            "-V" | "--version" => {
                println!("kaskade {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "--configs" => a.configs = Some(PathBuf::from(val("--configs")?)),
            "--socks-port" => a.socks_port = val("--socks-port")?.parse().map_err(|_| bad_port())?,
            "--control-port" => a.control_port = val("--control-port")?.parse().map_err(|_| bad_port())?,
            "--marker" => {
                let v = val("--marker")?;
                let e = tf!("unbekannter Stil {v} (braille, halfblock, dot)", "unknown style {v} (braille, halfblock, dot)"; v);
                a.marker = Some(MarkerStyle::parse(&v).ok_or(e)?);
            }
            // Die Sprache gilt da schon (pick_lang), hier nur prüfen.
            "--lang" => {
                let v = val("--lang")?;
                let known = Lang::ALL.map(Lang::key).join(", ");
                Lang::parse(&v).ok_or(tf!("unbekannte Sprache {v} ({known})", "unknown language {v} ({known})"; v, known))?;
            }
            "--allow-tor-without-vpn" => a.allow_tor_without_vpn = true,
            "-c" | "--connect" => a.connect = true,
            "--profile" | "--profil" => a.profile = Some(val("--profile")?),
            "--http-port" => a.http_port = Some(val("--http-port")?.parse().map_err(|_| bad_port())?),
            "--tor-browser" => a.tor_browser = Some(PathBuf::from(val("--tor-browser")?)),
            "--setup-mullvad" => a.setup_mullvad = true,
            "--countries" => a.countries = country_list(&val("--countries")?)?,
            "--per-country" => {
                let v = val("--per-country")?;
                a.per_country = Some(v.parse().map_err(|_| tf!("--per-country: keine Zahl: {v}", "--per-country: not a number: {v}"; v))?);
            }
            "--headless" => a.headless = true,
            "--doctor" => a.doctor = true,
            "--user" => a.user = Some(val("--user")?),
            role @ ("--entry" | "--middle" | "--exit" | "--exclude") => {
                let i = ["--entry", "--middle", "--exit", "--exclude"].iter().position(|r| *r == role).unwrap_or(0);
                a.roles[i] = Some(country_list(&val(role)?)?);
            }
            other => return Err(tf!("Unbekannte Option: {other} (--help)", "Unknown option: {other} (--help)"; other)),
        }
    }
    if !a.setup_mullvad && (!a.countries.is_empty() || a.per_country.is_some()) {
        return Err(t!("--countries und --per-country gehören zu --setup-mullvad.", "--countries and --per-country belong to --setup-mullvad.").into());
    }
    if let Some(sel) = a.selection() {
        if a.profile.is_some() {
            return Err(t!(
                "--profile und --entry/--middle/--exit/--exclude schließen sich aus.",
                "--profile and --entry/--middle/--exit/--exclude exclude each other."
            )
            .into());
        }
        if let Some(cc) = sel.exclude.iter().find(|cc| sel.entry.contains(cc) || sel.middle.contains(cc) || sel.exit.contains(cc)) {
            return Err(tf!(
                "{cc} steht in --exclude und zugleich in einer Rolle.",
                "{cc} is in --exclude and in a role at the same time."; cc
            ));
        }
    }
    if a.setup_mullvad && !cfg!(target_os = "linux") {
        // Würde ein Gerät im Mullvad-Konto belegen, für Configs, die hier nie benutzt werden.
        return Err(t!("VPN vor Tor gibt es nur unter Linux – --setup-mullvad auch.", "A VPN in front of Tor is Linux only – so is --setup-mullvad.").into());
    }
    if a.headless && a.setup_mullvad {
        return Err(t!("--headless und --setup-mullvad passen nicht zusammen.", "--headless and --setup-mullvad don't go together.").into());
    }
    if a.doctor && (a.headless || a.setup_mullvad) {
        return Err(t!("--doctor geht nicht mit --headless oder --setup-mullvad.", "--doctor doesn't go together with --headless or --setup-mullvad.").into());
    }
    let ports = [a.socks_port, a.control_port, a.http_port.unwrap_or(a.socks_port.wrapping_add(2))];
    if ports[0] == ports[1] || ports[0] == ports[2] || ports[1] == ports[2] {
        return Err(tf!(
            "SOCKS-, Control- und HTTP-Port müssen verschieden sein ({}, {}, {}).",
            "SOCKS, control and HTTP port must differ ({}, {}, {}).",
            ports[0],
            ports[1],
            ports[2]
        ));
    }
    Ok(a)
}

/// „de, ch se“ → [de, ch, se]; ein unbekannter Code ist ein Fehler, kein stilles Weglassen.
fn country_list(v: &str) -> Result<Vec<&'static str>, String> {
    let mut out = Vec::new();
    for t in v.split([',', ' ', ';']).filter(|t| !t.is_empty()) {
        let cc = countries::normalize(t).ok_or(tf!("unbekanntes Land: {t} (ISO-Code wie de, ch, se)", "unknown country: {t} (ISO code like de, ch, se)"; t))?;
        if !out.contains(&cc) {
            out.push(cc);
        }
    }
    Ok(out)
}

fn bad_port() -> String {
    t!("ungültiger Port", "invalid port").to_string()
}

/// Sprache vor allem anderen, damit schon --help und Fehlermeldungen passen:
/// `--lang`, sonst die gemerkte Wahl aus ui.toml, sonst die Systemsprache.
fn pick_lang(args: &[String], saved: Option<Lang>) -> Lang {
    let flag = early_value(args, "--lang").and_then(|v| Lang::parse(&v));
    flag.or(saved).unwrap_or_else(|| Lang::from_env(|k| env::var(k).ok()))
}

/// Effektive UID (ohne libc-Crate; libc selbst ist immer gelinkt). Ohne Unix: u32::MAX, nie root.
pub fn euid() -> u32 {
    #[cfg(unix)]
    {
        extern "C" {
            fn geteuid() -> u32;
        }
        // SAFETY: geteuid hat keine Vorbedingungen und kann nicht fehlschlagen.
        unsafe { geteuid() }
    }
    #[cfg(not(unix))]
    {
        u32::MAX
    }
}

/// Laufzeitordner für Tors Daten: mit sudo unter Linux /run/kaskade, sonst der des Users.
fn runtime_dir(is_root: bool, uid: u32, xdg_runtime: Option<String>) -> PathBuf {
    if is_root && cfg!(target_os = "linux") {
        return PathBuf::from("/run/kaskade");
    }
    match xdg_runtime.filter(|d| !d.is_empty()) {
        Some(d) => PathBuf::from(d).join("kaskade"),
        None if uid == u32::MAX => env::temp_dir().join("kaskade"),
        None => env::temp_dir().join(format!("kaskade-{uid}")),
    }
}

/// UID, GID und Home eines Users laut /etc/passwd.
fn passwd_user(passwd: &str, name: &str) -> Option<(u32, u32, PathBuf)> {
    let f: Vec<&str> = passwd.lines().map(|l| l.split(':').collect::<Vec<_>>()).find(|f| f.first() == Some(&name))?;
    Some((f.get(2)?.parse().ok()?, f.get(3)?.parse().ok()?, PathBuf::from(f.get(5)?)))
}

/// Home des aufrufenden Users – auch unter sudo.
fn user_home() -> PathBuf {
    if let Ok(user) = env::var("SUDO_USER") {
        if let Some((_, _, home)) = fs::read_to_string("/etc/passwd").ok().and_then(|p| passwd_user(&p, &user)) {
            return home;
        }
    }
    // Windows kennt kein HOME, nur USERPROFILE.
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/root"))
}

/// Wert einer Option schon vor dem eigentlichen Parsen (Sprache, Dienst-User).
fn early_value(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

/// Schreibt eine Datei im Home des Users. Unter sudo gehören Datei und neue Ordner dem User.
pub fn write_user_file(path: &Path, content: &str, owner: Option<(u32, u32)>) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        if !dir.exists() {
            fs::create_dir_all(dir)?;
            if let Some(ids) = owner {
                sys::chown(dir, ids)?;
            }
        }
    }
    fs::write(path, content)?;
    if let Some(ids) = owner {
        sys::chown(path, ids)?;
    }
    Ok(())
}

/// Profil per Name (Groß-/Kleinschreibung egal) oder Nummer 1–n.
fn find_profile(list: &[store::Profile], want: &str) -> Option<usize> {
    let want = want.trim();
    list.iter().position(|p| p.name.eq_ignore_ascii_case(want)).or_else(|| {
        want.parse::<usize>().ok().filter(|n| (1..=list.len()).contains(n)).map(|n| n - 1)
    })
}

fn main() -> io::Result<()> {
    let raw: Vec<String> = env::args().collect();
    // Als Dienst (--user): Dateien, Tor und Benachrichtigungen gehören diesem User, wie unter sudo.
    let service_user = early_value(&raw, "--user").map(|name| {
        let entry = fs::read_to_string("/etc/passwd").ok().and_then(|p| passwd_user(&p, &name));
        (name, entry)
    });
    let home = match &service_user {
        Some((_, Some((_, _, home)))) => home.clone(),
        _ => user_home(),
    };
    let ui_path = home.join(".config/kaskade/ui.toml");
    let state = fs::read_to_string(&ui_path).map(|t| store::parse_state(&t)).unwrap_or_default();
    i18n::set(pick_lang(&raw, state.settings.lang));
    let args = match parse_args(raw.iter().skip(1).cloned()) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };

    let uid = euid();
    let is_root = uid == 0;
    if let Some((name, entry)) = &service_user {
        let why = match entry {
            _ if !is_root => t!(
                "--user geht nur als root (z. B. im systemd-Dienst kaskade@.service).",
                "--user only works as root (e.g. in the systemd service kaskade@.service)."
            )
            .to_string(),
            None => tf!("--user: unbekannter User {name}", "--user: unknown user {name}"; name),
            Some(_) => String::new(),
        };
        if !why.is_empty() {
            eprintln!("{why}");
            std::process::exit(2);
        }
    }
    let sudo_ids: Option<(u32, u32)> = match (&service_user, env::var("SUDO_UID"), env::var("SUDO_GID")) {
        (Some((_, Some((u, g, _)))), _, _) => Some((*u, *g)),
        (_, Ok(u), Ok(g)) => u.parse().ok().zip(g.parse().ok()),
        _ => None,
    };
    let run_dir = runtime_dir(is_root, uid, env::var("XDG_RUNTIME_DIR").ok());
    let owner = if is_root { sudo_ids } else { None };
    if args.setup_mullvad {
        let config_dir = args.configs.clone().unwrap_or_else(|| home.join(".config/kaskade"));
        match mullvad::setup(&config_dir, owner, &args.countries, args.per_country.unwrap_or(mullvad::PER_COUNTRY)) {
            Ok(summary) => {
                println!("{summary}");
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
    }
    if args.doctor {
        let user = service_user.as_ref().map(|(name, _)| name.clone());
        let env_user = || ["SUDO_USER", "USER", "USERNAME"].iter().find_map(|k| env::var(k).ok());
        let report = doctor::report(&doctor::Input {
            home: &home,
            config_dir: &args.configs.clone().unwrap_or_else(|| home.join(".config/kaskade")),
            run_dir: &run_dir,
            is_root,
            sudo_ids,
            uid,
            user: user.or_else(env_user),
            ports: [args.socks_port, args.control_port, args.http_port.unwrap_or(args.socks_port.wrapping_add(2))],
            tor_browser: args.tor_browser.as_deref(),
            state: &state,
        });
        let color = io::stdout().is_terminal() && env::var_os("NO_COLOR").is_none_or(|v| v.is_empty());
        println!("{}", report.render(color));
        // Nicht Teil des Berichts: So bleibt `kaskade --doctor > bericht.txt` sauber.
        eprintln!("{}", doctor::footer());
        std::process::exit(i32::from(report.count(doctor::Mark::Bad) > 0));
    }
    fs::create_dir_all(&run_dir)?;

    let profiles_path = home.join(".config/kaskade/profiles.conf");
    let profiles = fs::read_to_string(&profiles_path).map(|t| store::parse_profiles(&t)).unwrap_or_default();
    // Unbekanntes Profil: noch vor der TUI abbrechen, mit der Liste der vorhandenen.
    let start_profile = match &args.profile {
        None => None,
        Some(want) => match find_profile(&profiles, want) {
            Some(i) => Some(i),
            None => {
                let names: Vec<String> = profiles.iter().enumerate().map(|(i, p)| format!("  {}  {}", i + 1, p.name)).collect();
                if names.is_empty() {
                    eprintln!(
                        "{}",
                        tf!(
                            "Profil „{want}“ gibt es nicht – noch keine Profile gespeichert (in kaskade: p).",
                            "There is no profile “{want}” – no profiles saved yet (in kaskade: p)."; want
                        )
                    );
                } else {
                    let list = names.join("\n");
                    eprintln!("{}", tf!("Profil „{want}“ gibt es nicht. Vorhanden:\n{list}", "There is no profile “{want}”. Available:\n{list}"; want, list));
                }
                std::process::exit(2);
            }
        },
    };
    let cache_path = home.join(".cache/kaskade/relays.tsv");
    let config_dir = args.configs.clone().unwrap_or_else(|| home.join(".config/kaskade"));
    let (mut providers, mut configs, warnings) = vpn::discover(&config_dir);
    let mut warnings: Vec<String> = warnings.iter().map(vpn::Warning::to_string).collect();
    // Das VPN braucht Netz-Namespaces, die gibt es nur unter Linux. Sonst nur Tor.
    if !cfg!(target_os = "linux") && !configs.is_empty() {
        let dir = config_dir.display();
        warnings = vec![tf!(
            "VPN vor Tor gibt es nur unter Linux – die Configs in {dir} bleiben unbenutzt.",
            "A VPN in front of Tor is Linux only – the configs in {dir} stay unused."; dir
        )];
        providers.clear();
        configs.clear();
    }
    let has_configs = !configs.is_empty();

    let middle = tor::supports_option("MiddleNodes");
    let http_port = args.http_port.unwrap_or(args.socks_port.wrapping_add(2));

    let (cmd_tx, cmd_rx) = mpsc::channel();
    let (ev_tx, ev_rx) = mpsc::channel();
    let w = Worker {
        tor: TorSettings {
            socks_port: args.socks_port,
            control_port: args.control_port,
            data_dir: run_dir.join("tor"),
            // Tor nie als root laufen lassen.
            run_as: if is_root { sudo_ids } else { None },
            middle_supported: middle.unwrap_or(true),
            geoip: tor::bundle_geoip(),
        },
        run_dir: run_dir.clone(),
        is_root,
        has_configs,
        allow_tor_without_vpn: args.allow_tor_without_vpn,
        relay_cache: Some((cache_path.clone(), owner)),
        settings: state.settings.clone(),
        http_port,
        home: home.clone(),
        user: if is_root { sudo_ids } else { None },
        bridges_file: home.join(".config/kaskade/bridges.txt"),
        tor_browser: args.tor_browser.clone(),
    };
    let worker = std::thread::spawn(move || w.run(cmd_rx, ev_tx));

    let mut app = App::new(cmd_tx.clone(), providers, configs);
    app.socks_port = args.socks_port;
    app.http_port = http_port;
    app.settings = state.settings.clone();
    app.is_root = is_root;
    app.env_theme = theme::Theme::effective(None, env::var("NO_COLOR").ok().as_deref());
    // notify-send/gdbus sprechen den Linux-Desktop an; ein gdbus aus Homebrew hätte unter macOS niemanden.
    let tool = if cfg!(target_os = "linux") { notify::find_tool(bridges::BIN_DIRS) } else { None };
    app.notifier = notify::Notifier::new(tool, owner, home.clone());
    app.middle_supported = middle.unwrap_or(true);
    app.marker = args
        .marker
        .or_else(|| state.marker.as_deref().and_then(MarkerStyle::parse))
        .unwrap_or(MarkerStyle::Braille);
    app.ui_config = Some((ui_path, owner));
    app.layout = state.layout;
    // Mit gemerkter Höhe war die VPN-Liste beim Beenden offen.
    app.vpn_expanded = state.layout.vpn.is_some();
    app.profiles = profiles;
    app.profiles_file = Some((profiles_path, owner));
    app.direct_ok = args.allow_tor_without_vpn;
    app.stats = fs::read_to_string(&cache_path).ok().and_then(|s| RelayStats::from_tsv(&s));
    if args.allow_tor_without_vpn {
        app.vpn_sel = None;
    }
    // Länder von der Kommandozeile, sonst die letzte Auswahl. „Ohne VPN“ wird bewusst nicht
    // übernommen: Wer ohne VPN will, wählt das pro Sitzung (s, Profil) oder startet mit
    // --allow-tor-without-vpn.
    let from_args = args.selection();
    let mut restored = from_args.clone().unwrap_or(state.sel);
    if !app.middle_supported {
        restored.middle.clear();
    }
    let restored_note = (!restored.is_empty() && start_profile.is_none()).then(|| {
        let s = worker::summary(&restored);
        if from_args.is_some() || args.headless {
            tf!("Auswahl: {s}", "Selection: {s}"; s)
        } else {
            tf!("Letzte Auswahl: {s} (a: alles automatisch).", "Last selection: {s} (a: all automatic)."; s)
        }
    });
    if from_args.is_some() {
        app.take_sel(restored);
    } else if restored_note.is_some() {
        app.sel = restored;
    }
    if !args.allow_tor_without_vpn && matches!(state.vpn, store::VpnChoice::Server(_)) {
        app.apply_vpn_choice(&state.vpn);
    }

    match middle {
        None => app.log(Level::Err, tor::install_hint()),
        Some(false) => app.log(
            Level::Warn,
            t!(
                "Diese Tor-Version kennt MiddleNodes nicht – Middle-Rolle deaktiviert (ab Tor 0.4.3 verfügbar).",
                "This Tor version does not know MiddleNodes – middle role disabled (available from Tor 0.4.3)."
            ),
        ),
        Some(true) => {}
    }
    if is_root && !cfg!(target_os = "linux") {
        app.log(
            Level::Warn,
            t!(
                "sudo ist hier unnötig: Ohne Linux gibt es kein VPN, und Tor sollte nicht als root laufen.",
                "sudo is not needed here: without Linux there is no VPN, and Tor should not run as root."
            ),
        );
    }
    if has_configs {
        let (n, dir) = (app.configs.len(), config_dir.display());
        app.log(Level::Info, tf!("VPN-Configs aus {dir}: {n}", "VPN configs from {dir}: {n}"; dir, n));
        if args.allow_tor_without_vpn && !args.headless {
            app.log(
                Level::Info,
                t!(
                    "--allow-tor-without-vpn: VPN bleibt aus, bis du einen Server wählst (v, s).",
                    "--allow-tor-without-vpn: the VPN stays off until you pick a server (v, s)."
                ),
            );
        }
    } else if args.headless {
        app.log(Level::Info, t!("Kein VPN eingerichtet: Tor verbindet direkt über deinen ISP.", "No VPN set up: Tor connects directly through your ISP."));
    } else {
        app.log(
            Level::Info,
            t!(
                "Kein VPN eingerichtet: Tor verbindet direkt über deinen ISP. [c] startet Tor.",
                "No VPN set up: Tor connects directly through your ISP. [c] starts Tor."
            ),
        );
    }
    for w in warnings {
        app.log(Level::Warn, w);
    }
    if is_root && sudo_ids.is_none() {
        app.log(
            Level::Warn,
            t!(
                "Direkt als root gestartet – Tor läuft dann ebenfalls als root. Besser: sudo kaskade.",
                "Started directly as root – Tor then runs as root too. Better: sudo kaskade."
            ),
        );
    }
    if app.stats.is_some() && !args.headless {
        app.log(Level::Info, t!("Relay-Länder aus dem Cache; frische Daten nach dem Tor-Start.", "Relay countries from the cache; fresh data once Tor has started."));
    }
    if let Some(n) = restored_note {
        app.log(Level::Info, n);
    }
    signals::install_stop();
    if args.headless {
        return run_headless(app, start_profile, middle.is_some(), &cmd_tx, &ev_rx, worker);
    }
    if app.profiles.is_empty() {
        app.log(Level::Info, t!("Land anklicken oder / zum Suchen · c verbindet · ? zeigt alle Tasten.", "Click a country or / to search · c connects · ? shows all keys."));
    } else {
        app.log(
            Level::Info,
            t!(
                "Profile mit 1–9 laden · Land anklicken oder / zum Suchen · ? zeigt alle Tasten.",
                "Load profiles with 1–9 · click a country or / to search · ? shows all keys."
            ),
        );
    }
    match start_profile {
        Some(i) => app.apply_profile(i),
        None if args.connect => app.act(app::Action::Connect),
        None => {}
    }

    let mut terminal = ratatui::init();
    execute!(io::stdout(), EnableMouseCapture)?;
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = execute!(io::stdout(), DisableMouseCapture);
        hook(info);
    }));

    let res = (|| -> io::Result<()> {
        while !app.quit {
            // SIGTERM, SIGHUP (Terminal zu): wie q, damit Tor und VPN sauber getrennt werden.
            if signals::stop_requested() {
                app.quit = true;
                break;
            }
            while let Ok(ev) = ev_rx.try_recv() {
                app.on_event(ev);
            }
            app.tick();
            terminal.draw(|f| ui::draw(f, &mut app))?;
            if event::poll(Duration::from_millis(100))? {
                match event::read()? {
                    TermEvent::Key(k) if k.kind == KeyEventKind::Press => app.on_key(k),
                    TermEvent::Mouse(m) => app.on_mouse(m),
                    _ => {}
                }
            }
        }
        Ok(())
    })();

    let _ = execute!(io::stdout(), DisableMouseCapture);
    ratatui::restore();
    // Nach SIGHUP ist das Terminal weg: Schreibfehler dürfen das Aufräumen nicht verhindern.
    let mut out = io::stdout();
    let _ = writeln!(out, "{}", t!("kaskade: trenne Tor und VPN …", "kaskade: disconnecting Tor and VPN …"));
    let _ = cmd_tx.send(worker::Cmd::Quit);
    let _ = worker.join();
    let _ = writeln!(out, "{}", t!("kaskade: fertig.", "kaskade: done."));
    res
}

/// Ohne Fenster: prüfen, verbinden, bis zum Signal laufen, dann trennen.
fn run_headless(
    mut app: App,
    profile: Option<usize>,
    tor_found: bool,
    cmd_tx: &mpsc::Sender<worker::Cmd>,
    ev_rx: &mpsc::Receiver<worker::Event>,
    worker: std::thread::JoinHandle<()>,
) -> io::Result<()> {
    let mut out = io::stdout();
    let journal = headless::journal_stdout(env::var("JOURNAL_STREAM").ok().as_deref());
    if let Some(i) = profile {
        app.load_profile(i);
    }
    let ports = if app.settings.http_proxy {
        format!("SOCKS 127.0.0.1:{} · HTTP 127.0.0.1:{}", app.socks_port, app.http_port)
    } else {
        format!("SOCKS 127.0.0.1:{}", app.socks_port)
    };
    let v = env!("CARGO_PKG_VERSION");
    let hello = tf!(
        "kaskade {v} ohne Fenster: {ports} · Ende mit SIGTERM oder Strg+C, neue Route mit SIGUSR1",
        "kaskade {v} without a window: {ports} · stop with SIGTERM or Ctrl+C, new route with SIGUSR1"; v, ports
    );
    app.logs.insert(0, (Level::Info, hello));
    // Status 2 wie bei falschen Optionen: Die systemd-Units starten dann nicht endlos neu.
    if let Some(why) = headless::problem(&app, tor_found) {
        app.log(Level::Err, why);
        headless::flush_log(&mut app, &mut out, journal);
        std::process::exit(2);
    }
    signals::install_new_route();
    headless::run(&mut app, ev_rx, &mut out, journal);

    app.log(Level::Info, t!("Trenne Tor und VPN …", "Disconnecting Tor and VPN …"));
    headless::flush_log(&mut app, &mut out, journal);
    let _ = cmd_tx.send(worker::Cmd::Quit);
    let _ = worker.join();
    // Was der Worker beim Trennen noch gemeldet hat.
    while let Ok(ev) = ev_rx.try_recv() {
        app.on_event(ev);
    }
    app.log(Level::Ok, t!("Getrennt.", "Disconnected."));
    headless::flush_log(&mut app, &mut out, journal);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lange Optionen aus einem Hilfetext („  -c, --connect  …“ → „--connect“). Die Spalte mit den
    /// Optionen endet am ersten doppelten Leerzeichen; eine Zeile kann mehrere nennen.
    fn long_options(help: &str) -> Vec<&str> {
        help.lines()
            .map(str::trim_start)
            .filter(|l| l.starts_with('-'))
            .flat_map(|l| l.split("  ").next().unwrap_or("").split_whitespace())
            .map(|w| w.trim_end_matches(','))
            .filter(|w| w.starts_with("--"))
            .collect()
    }

    fn parse(s: &str) -> Result<Args, String> {
        parse_args(s.split_whitespace().map(String::from))
    }

    #[test]
    fn country_options_and_headless() {
        let a = parse("--headless --exit ch,uk --exclude ru").unwrap();
        assert!(a.headless && a.user.is_none());
        let sel = a.selection().unwrap();
        assert_eq!((sel.exit.as_slice(), sel.exclude.as_slice()), (["ch", "gb"].as_slice(), ["ru"].as_slice()));
        assert!(sel.entry.is_empty() && sel.middle.is_empty(), "Rollen ohne Angabe: automatisch");
        assert_eq!(parse("--entry de --middle se").unwrap().selection().unwrap().middle, ["se"]);
        assert!(parse("-c").unwrap().selection().is_none());
        assert!(parse("--exit xx").is_err(), "unbekanntes Land");
        assert!(parse("--exit de --exclude de").is_err(), "zugleich Rolle und gesperrt");
        assert!(parse("--profile 1 --exit de").is_err());
        assert!(parse("--headless --setup-mullvad").is_err());
        assert_eq!(parse("--setup-mullvad").is_ok(), cfg!(target_os = "linux"));
        assert_eq!(parse("--headless --user bob").unwrap().user.as_deref(), Some("bob"));
        assert!(parse("--user").is_err());
        assert!(parse("--doctor --configs /x").unwrap().doctor);
        assert!(parse("--doctor --headless").is_err());
        let opts = long_options(HELP_DE);
        for o in ["--entry", "--middle", "--exit", "--exclude", "--headless", "--user"] {
            assert!(opts.contains(&o), "{o} fehlt in der Hilfe");
        }
    }

    #[test]
    fn passwd_lookup() {
        let p = "root:x:0:0:root:/root:/bin/bash\nbob:x:1001:1002:Bob,,,:/home/bob:/bin/zsh\nkaputt\n";
        assert_eq!(passwd_user(p, "bob"), Some((1001, 1002, PathBuf::from("/home/bob"))));
        assert_eq!(passwd_user(p, "alice"), None);
        assert_eq!(passwd_user(p, "kaputt"), None);
        let args = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
        assert_eq!(early_value(&args("kaskade --headless --user bob"), "--user").as_deref(), Some("bob"));
        assert_eq!(early_value(&args("kaskade --user"), "--user"), None);
    }

    /// Die systemd-Units rufen kaskade mit Optionen auf, die es gibt, und starten nach einem
    /// Einrichtungsfehler (Status 2) nicht endlos neu.
    #[test]
    fn systemd_units() {
        let opts = long_options(HELP_EN);
        let units = [
            ("systemd/kaskade.service", include_str!("../systemd/kaskade.service")),
            ("systemd/kaskade@.service", include_str!("../systemd/kaskade@.service")),
        ];
        for (name, unit) in units {
            let exec = unit.lines().find_map(|l| l.strip_prefix("ExecStart=")).expect(name);
            assert!(exec.starts_with("/usr/bin/kaskade --headless"), "{name}: {exec}");
            for w in exec.split_whitespace().filter(|w| w.starts_with("--")) {
                assert!(opts.contains(&w), "{name}: {w} gibt es nicht");
            }
            for want in ["[Unit]", "[Service]", "[Install]", "RestartPreventExitStatus=2", "Documentation=man:kaskade(1)"] {
                assert!(unit.contains(want), "{name}: {want} fehlt");
            }
        }
        assert!(units[1].1.contains("--user %i"), "Systemdienst: Tor als der User hinter dem @");
    }

    #[test]
    fn completions_and_man_pages_know_every_option() {
        let opts = long_options(HELP_EN);
        assert!(opts.len() >= 12 && opts.contains(&"--allow-tor-without-vpn"), "{opts:?}");
        for l in Lang::ALL {
            assert_eq!(opts, long_options(help(l)), "der Hilfetext in {} hat dieselben Optionen", l.label());
            assert!(help(l).contains(&format!("--lang <{}>", Lang::ALL.map(Lang::key).join("|"))), "{}", l.label());
        }
        let files = [
            ("completions/kaskade.bash", include_str!("../completions/kaskade.bash")),
            ("completions/_kaskade", include_str!("../completions/_kaskade")),
            ("man/kaskade.1", include_str!("../man/kaskade.1")),
            ("man/de/kaskade.1", include_str!("../man/de/kaskade.1")),
        ];
        for (name, text) in files {
            // In roff steht „\-\-connect“.
            let plain = text.replace("\\-", "-");
            for o in &opts {
                assert!(plain.contains(o), "{o} fehlt in {name}");
            }
        }
        // Die Manpages nennen die aktuelle Version.
        let v = concat!("\"kaskade ", env!("CARGO_PKG_VERSION"), "\"");
        assert!(files[2].1.contains(v) && files[3].1.contains(v), "Version in den Manpages: {v}");
    }

    /// Das Debian- und das AUR-Paket bringen jede Manpage, jede Vervollständigung und die
    /// systemd-Units mit; das Release-Archiv (Quelle des AUR-Pakets) enthält ihre Ordner.
    #[test]
    fn packages_ship_man_pages_and_completions() {
        let scripts = [
            ("tools/deb.sh", include_str!("../tools/deb.sh")),
            ("tools/rpm.sh", include_str!("../tools/rpm.sh")),
            ("tools/aur.sh", include_str!("../tools/aur.sh")),
        ];
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        // Im crates.io-Paket fehlt .github/, dort entfällt diese Prüfung.
        if let Ok(release) = fs::read_to_string(root.join(".github/workflows/release.yml")) {
            assert!(release.contains("cp -r completions man systemd"), "Release-Archiv ohne systemd/");
        }
        let mut files = Vec::new();
        for dir in ["completions", "man", "man/de", "systemd"] {
            for entry in fs::read_dir(root.join(dir)).unwrap() {
                let path = entry.unwrap().path();
                if path.is_file() {
                    // Mit / wie in den Skripten, auch unter Windows.
                    files.push(path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
                }
            }
        }
        assert!(files.len() >= 4, "{files:?}");
        for f in &files {
            for (name, text) in scripts {
                assert!(text.contains(f.as_str()), "{name} packt {f} nicht ein");
            }
        }
    }

    /// Wird eine Vorabversion zur regulären, meldet GitHub nur „released“. Dann darf kein Job neu bauen
    /// und hochladen (die Dateien hätten andere Prüfsummen als die schon geladenen), nur die
    /// Paketquellen (apt, F-Droid) entstehen aus den angehängten Dateien.
    #[test]
    fn release_workflow_keeps_files_when_prerelease_becomes_regular() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        // Im crates.io-Paket fehlt .github/, dort entfällt diese Prüfung.
        let Ok(release) = fs::read_to_string(root.join(".github/workflows/release.yml")) else {
            return;
        };
        assert!(release.contains("types: [published, released]"), "Release-Workflow hört nicht auf „released“");
        // Jobs beginnen unter „jobs:“ mit zwei Leerzeichen und ihrem Namen.
        let mut jobs: Vec<(&str, String)> = Vec::new();
        // lines() statt Suche nach „\njobs:\n“: geht auch mit CRLF (Windows mit core.autocrlf).
        for line in release.lines().skip_while(|l| *l != "jobs:").skip(1) {
            let name = line.strip_prefix("  ").and_then(|l| l.strip_suffix(':'));
            match name {
                Some(n) if n.starts_with(|c: char| c.is_ascii_alphanumeric()) && !n.contains(' ') => {
                    jobs.push((n, String::new()))
                }
                _ => {
                    if let Some((_, body)) = jobs.last_mut() {
                        body.push_str(line);
                        body.push('\n');
                    }
                }
            }
        }
        let uploading: Vec<_> = jobs.iter().filter(|(_, body)| body.contains("gh release upload")).collect();
        assert!(uploading.len() >= 4, "{:?}", jobs.iter().map(|(n, _)| n).collect::<Vec<_>>());
        for (name, body) in uploading {
            assert!(
                body.contains("if: github.event.action != 'released' && !inputs.pages_tag"),
                "Job {name} baut auch bei „released“ neu"
            );
        }
        // Die Paketquellen warten auf die Jobs, deren Dateien sie brauchen (Debian-Pakete und APKs), und
        // laufen bei „released“ auch, wenn beide übersprungen wurden.
        let pages = &jobs.iter().find(|(n, _)| *n == "pages").expect("Job pages").1;
        assert!(pages.contains("needs: [build, android]"), "{pages}");
        assert!(
            pages.contains(
                "github.event.action == 'released' && needs.build.result == 'skipped' && needs.android.result == 'skipped'"
            ),
            "{pages}"
        );
    }

    #[test]
    fn runtime_dirs() {
        let linux = cfg!(target_os = "linux");
        assert_eq!(runtime_dir(true, 0, None) == Path::new("/run/kaskade"), linux);
        assert_eq!(runtime_dir(false, 1000, Some("/run/user/1000".into())), Path::new("/run/user/1000/kaskade"));
        assert_eq!(runtime_dir(false, 1000, Some(String::new())), env::temp_dir().join("kaskade-1000"));
        assert_eq!(runtime_dir(false, u32::MAX, None), env::temp_dir().join("kaskade"));
        #[cfg(unix)]
        {
            let id = std::process::Command::new("id").arg("-u").output().expect("id -u");
            assert_eq!(String::from_utf8_lossy(&id.stdout).trim(), euid().to_string());
        }
    }

    #[test]
    fn language_choice() {
        let args = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
        assert_eq!(pick_lang(&args("kaskade --lang en"), Some(Lang::De)), Lang::En);
        assert_eq!(pick_lang(&args("kaskade -c"), Some(Lang::En)), Lang::En);
        assert_eq!(pick_lang(&args("kaskade --lang es"), None), Lang::Es);
    }
}
