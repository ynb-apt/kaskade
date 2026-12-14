#[macro_use]
mod i18n;

mod app;
mod appnet;
mod bridges;
mod browser;
mod countries;
mod fwd;
mod geo;
mod notify;
mod relays;
#[cfg(test)]
mod screenshots;
mod selection;
mod store;
mod theme;
mod tor;
mod ui;
mod vpn;
mod worker;

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;
use std::{env, fs, io};

use ratatui::crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event as TermEvent, KeyEventKind};
use ratatui::crossterm::execute;

use app::{App, MarkerStyle};
use i18n::Lang;
use relays::RelayStats;
use tor::TorSettings;
use worker::{Level, Worker};

const HELP_DE: &str = "\
kaskade – Tor mit frei wählbaren Entry-/Middle-/Exit-Ländern, optional hinter WireGuard-VPN

Benutzung:  kaskade [Optionen]          (nur Tor)
            sudo kaskade [Optionen]     (mit VPN aus ~/.config/kaskade/<anbieter>/*.conf,
                                         das VPN gilt nur für Tor)

Optionen:
  -c, --connect              Gleich nach dem Start verbinden
  --profile <name|nr>        Mit diesem gespeicherten Profil starten und verbinden
  --configs <dir>            WireGuard-Configs (Standard: ~/.config/kaskade)
                             Struktur: <dir>/mullvad/*.conf, <dir>/proton/*.conf
  --socks-port <port>        Tor-SOCKS-Port (Standard: 9250)
  --control-port <port>      Tor-Control-Port (Standard: 9251)
  --http-port <port>         HTTP-Proxy (Standard: SOCKS-Port + 2, also 9252; abschaltbar mit o)
  --tor-browser <ordner>     Tor Browser hier statt an den üblichen Orten suchen
  --marker <stil>            Kartenstil: braille (Standard), halfblock, dot
  --lang <de|en>             Sprache (Standard: Systemsprache; umschaltbar mit o)
  --allow-tor-without-vpn    Tor ohne VPN starten, obwohl VPN-Configs vorhanden sind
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
kaskade – Tor with selectable entry/middle/exit countries, optionally behind a WireGuard VPN

Usage:  kaskade [options]          (Tor only)
        sudo kaskade [options]     (with a VPN from ~/.config/kaskade/<provider>/*.conf,
                                    the VPN applies to Tor only)

Options:
  -c, --connect              Connect right after starting
  --profile <name|no>        Start and connect with this saved profile
  --configs <dir>            WireGuard configs (default: ~/.config/kaskade)
                             Layout: <dir>/mullvad/*.conf, <dir>/proton/*.conf
  --socks-port <port>        Tor SOCKS port (default: 9250)
  --control-port <port>      Tor control port (default: 9251)
  --http-port <port>         HTTP proxy (default: SOCKS port + 2, i.e. 9252; can be turned off with o)
  --tor-browser <dir>        Look for Tor Browser here instead of the usual places
  --marker <style>           Map style: braille (default), halfblock, dot
  --lang <de|en>             Language (default: system language; can be changed with o)
  --allow-tor-without-vpn    Start Tor without a VPN even though VPN configs exist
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
}

fn parse_args() -> Result<Args, String> {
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
    };
    let mut it = env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut val = |name: &str| it.next().ok_or(tf!("{name} braucht einen Wert", "{name} needs a value"));
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{}", t!(HELP_DE, HELP_EN));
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
                let e = tf!("unbekannter Stil {v} (braille, halfblock, dot)", "unknown style {v} (braille, halfblock, dot)");
                a.marker = Some(MarkerStyle::parse(&v).ok_or(e)?);
            }
            // Die Sprache gilt da schon (pick_lang), hier nur prüfen.
            "--lang" => {
                let v = val("--lang")?;
                Lang::parse(&v).ok_or(tf!("unbekannte Sprache {v} (de, en)", "unknown language {v} (de, en)"))?;
            }
            "--allow-tor-without-vpn" => a.allow_tor_without_vpn = true,
            "-c" | "--connect" => a.connect = true,
            "--profile" | "--profil" => a.profile = Some(val("--profile")?),
            "--http-port" => a.http_port = Some(val("--http-port")?.parse().map_err(|_| bad_port())?),
            "--tor-browser" => a.tor_browser = Some(PathBuf::from(val("--tor-browser")?)),
            other => return Err(tf!("Unbekannte Option: {other} (--help)", "Unknown option: {other} (--help)")),
        }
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

fn bad_port() -> String {
    t!("ungültiger Port", "invalid port").to_string()
}

/// Sprache vor allem anderen, damit schon --help und Fehlermeldungen passen:
/// `--lang`, sonst die gemerkte Wahl aus ui.toml, sonst die Systemsprache.
fn pick_lang(args: &[String], saved: Option<Lang>) -> Lang {
    let flag = args.iter().position(|a| a == "--lang").and_then(|i| args.get(i + 1)).and_then(|v| Lang::parse(v));
    flag.or(saved).unwrap_or_else(|| Lang::from_env(|k| env::var(k).ok()))
}

/// Effektive UID aus /proc (spart eine libc-Abhängigkeit).
pub fn euid() -> u32 {
    fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("Uid:"))
                .and_then(|l| l.split_whitespace().nth(2))
                .and_then(|v| v.parse().ok())
        })
        .unwrap_or(u32::MAX)
}

/// Home des aufrufenden Users – auch unter sudo.
fn user_home() -> PathBuf {
    if let Ok(user) = env::var("SUDO_USER") {
        if let Ok(passwd) = fs::read_to_string("/etc/passwd") {
            if let Some(home) = passwd
                .lines()
                .map(|l| l.split(':').collect::<Vec<_>>())
                .find(|f| f.first() == Some(&user.as_str()))
                .and_then(|f| f.get(5).map(|h| h.to_string()))
            {
                return PathBuf::from(home);
            }
        }
    }
    env::var("HOME").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("/root"))
}

/// Schreibt eine Datei im Home des Users. Unter sudo gehören Datei und neue Ordner dem User.
pub fn write_user_file(path: &Path, content: &str, owner: Option<(u32, u32)>) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        if !dir.exists() {
            fs::create_dir_all(dir)?;
            if let Some((u, g)) = owner {
                std::os::unix::fs::chown(dir, Some(u), Some(g))?;
            }
        }
    }
    fs::write(path, content)?;
    if let Some((u, g)) = owner {
        std::os::unix::fs::chown(path, Some(u), Some(g))?;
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
    let home = user_home();
    let ui_path = home.join(".config/kaskade/ui.toml");
    let state = fs::read_to_string(&ui_path).map(|t| store::parse_state(&t)).unwrap_or_default();
    i18n::set(pick_lang(&env::args().collect::<Vec<_>>(), state.settings.lang));
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };

    let uid = euid();
    let is_root = uid == 0;
    let sudo_ids: Option<(u32, u32)> = match (env::var("SUDO_UID"), env::var("SUDO_GID")) {
        (Ok(u), Ok(g)) => u.parse().ok().zip(g.parse().ok()),
        _ => None,
    };
    let run_dir = if is_root {
        PathBuf::from("/run/kaskade")
    } else {
        env::var("XDG_RUNTIME_DIR")
            .map(|d| PathBuf::from(d).join("kaskade"))
            .unwrap_or_else(|_| PathBuf::from(format!("/tmp/kaskade-{uid}")))
    };
    fs::create_dir_all(&run_dir)?;

    let owner = if is_root { sudo_ids } else { None };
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
                            "There is no profile “{want}” – no profiles saved yet (in kaskade: p)."
                        )
                    );
                } else {
                    let list = names.join("\n");
                    eprintln!("{}", tf!("Profil „{want}“ gibt es nicht. Vorhanden:\n{list}", "There is no profile “{want}”. Available:\n{list}"));
                }
                std::process::exit(2);
            }
        },
    };
    let cache_path = home.join(".cache/kaskade/relays.tsv");
    let config_dir = args.configs.clone().unwrap_or_else(|| home.join(".config/kaskade"));
    let (providers, configs, warnings) = vpn::discover(&config_dir);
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
    app.notifier = notify::Notifier::new(notify::find_tool(bridges::BIN_DIRS), owner, home.clone());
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
    // Letzte Auswahl wiederherstellen. „Ohne VPN“ wird bewusst nicht übernommen: Wer ohne VPN
    // will, wählt das pro Sitzung (s, Profil) oder startet mit --allow-tor-without-vpn.
    let mut restored = state.sel;
    if !app.middle_supported {
        restored.middle.clear();
    }
    let restored_note = (!restored.is_empty() && start_profile.is_none())
        .then(|| tf!("Letzte Auswahl: {} (a: alles automatisch).", "Last selection: {} (a: all automatic).", worker::summary(&restored)));
    if restored_note.is_some() {
        app.sel = restored;
    }
    if !args.allow_tor_without_vpn && matches!(state.vpn, store::VpnChoice::Server(_)) {
        app.apply_vpn_choice(&state.vpn);
    }

    match middle {
        None => app.log(Level::Err, t!("tor nicht gefunden – sudo apt install tor", "tor not found – sudo apt install tor")),
        Some(false) => app.log(
            Level::Warn,
            t!(
                "Diese Tor-Version kennt MiddleNodes nicht – Middle-Rolle deaktiviert (ab Tor 0.4.3 verfügbar).",
                "This Tor version does not know MiddleNodes – middle role disabled (available from Tor 0.4.3)."
            ),
        ),
        Some(true) => {}
    }
    if has_configs {
        let (n, dir) = (app.configs.len(), config_dir.display());
        app.log(Level::Info, tf!("{n} VPN-Configs aus {dir}", "{n} VPN configs from {dir}"));
        if args.allow_tor_without_vpn {
            app.log(
                Level::Info,
                t!(
                    "--allow-tor-without-vpn: VPN bleibt aus, bis du einen Server wählst (v, s).",
                    "--allow-tor-without-vpn: the VPN stays off until you pick a server (v, s)."
                ),
            );
        }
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
    if app.stats.is_some() {
        app.log(Level::Info, t!("Relay-Länder aus dem Cache; frische Daten nach dem Tor-Start.", "Relay countries from the cache; fresh data once Tor has started."));
    }
    if let Some(n) = restored_note {
        app.log(Level::Info, n);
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
            while let Ok(ev) = ev_rx.try_recv() {
                app.on_event(ev);
            }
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
    println!("{}", t!("kaskade: trenne Tor und VPN …", "kaskade: disconnecting Tor and VPN …"));
    let _ = cmd_tx.send(worker::Cmd::Quit);
    let _ = worker.join();
    println!("{}", t!("kaskade: fertig.", "kaskade: done."));
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lange Optionen aus einem Hilfetext („  -c, --connect  …“ → „--connect“).
    fn long_options(help: &str) -> Vec<&str> {
        help.lines()
            .map(str::trim_start)
            .filter(|l| l.starts_with('-'))
            .flat_map(|l| l.split_whitespace().take(2))
            .map(|w| w.trim_end_matches(','))
            .filter(|w| w.starts_with("--"))
            .collect()
    }

    #[test]
    fn completions_and_man_pages_know_every_option() {
        let opts = long_options(HELP_EN);
        assert!(opts.len() >= 12 && opts.contains(&"--allow-tor-without-vpn"), "{opts:?}");
        assert_eq!(opts, long_options(HELP_DE), "beide Hilfetexte haben dieselben Optionen");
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

    /// Das Debian- und das AUR-Paket bringen jede Manpage und jede Vervollständigung mit.
    #[test]
    fn packages_ship_man_pages_and_completions() {
        let scripts = [("tools/deb.sh", include_str!("../tools/deb.sh")), ("tools/aur.sh", include_str!("../tools/aur.sh"))];
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = Vec::new();
        for dir in ["completions", "man", "man/de"] {
            for entry in fs::read_dir(root.join(dir)).unwrap() {
                let path = entry.unwrap().path();
                if path.is_file() {
                    files.push(path.strip_prefix(root).unwrap().to_string_lossy().into_owned());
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

    #[test]
    fn language_choice() {
        let args = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
        assert_eq!(pick_lang(&args("kaskade --lang en"), Some(Lang::De)), Lang::En);
        assert_eq!(pick_lang(&args("kaskade -c"), Some(Lang::En)), Lang::En);
    }
}
