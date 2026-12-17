//! Ohne Fenster (`--headless`), z. B. als systemd-Dienst oder auf einem Raspberry Pi: dieselbe App
//! wie in der TUI (Auto-Neuverbinden, Routen-Timer, Exit-Prüfung, VPN-Wächter), nur geht das Log
//! nach stdout. Hängt stdout am Journal, bekommt jede Zeile ihre Priorität.
//!
//! Routen schreibt kaskade hier bewusst nicht mit: Im Journal stünde sonst dauerhaft der Guard.

use std::io::Write;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use crate::app::{Action, App};
use crate::signals;
use crate::worker::{Event, Level};

/// Hängt stdout am Journal? systemd setzt dann `JOURNAL_STREAM=<Gerät>:<Inode>` des Streams.
pub fn journal_stdout(journal_stream: Option<&str>) -> bool {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt;
        let Some((dev, ino)) = journal_stream.and_then(|v| v.trim().split_once(':')) else { return false };
        std::fs::metadata("/proc/self/fd/1").is_ok_and(|m| dev.parse() == Ok(m.dev()) && ino.parse() == Ok(m.ino()))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = journal_stream;
        false
    }
}

/// Logzeilen: fürs Journal mit Priorität (`<3>` Fehler … `<6>` Info), sonst mit den Zeichen der TUI.
/// Mehrzeilige Meldungen werden mehrere Zeilen, jede mit Kennung.
pub fn lines(level: Level, msg: &str, journal: bool) -> Vec<String> {
    let tag = match (journal, level) {
        (true, Level::Err) => "<3>",
        (true, Level::Warn) => "<4>",
        (true, Level::Ok) => "<5>",
        (true, Level::Info) => "<6>",
        (false, Level::Err) => "✗ ",
        (false, Level::Warn) => "! ",
        (false, Level::Ok) => "✓ ",
        (false, Level::Info) => "· ",
    };
    msg.lines().filter(|l| !l.trim().is_empty()).map(|l| format!("{tag}{l}")).collect()
}

/// Was einen Start ohne Fenster verhindert: Dort kann niemand mehr einen Server wählen.
pub fn problem(app: &App, tor_found: bool) -> Option<String> {
    if !tor_found {
        return Some(crate::tor::install_hint().into());
    }
    if app.configs.is_empty() || app.direct_ok {
        return None;
    }
    if !app.is_root {
        return Some(
            t!(
                "VPN-Configs gefunden, aber das VPN braucht root: mit sudo starten (als Dienst: kaskade@.service) oder --allow-tor-without-vpn.",
                "VPN configs found, but the VPN needs root: start with sudo (as a service: kaskade@.service) or use --allow-tor-without-vpn."
            )
            .into(),
        );
    }
    if app.vpn_sel.is_none() {
        return Some(
            t!(
                "Kein VPN-Server gewählt: einmal in der TUI wählen (s oder v, wird gemerkt), ein Profil mit VPN nehmen (--profile) oder --allow-tor-without-vpn.",
                "No VPN server chosen: pick one once in the TUI (s or v, it is remembered), use a profile with a VPN (--profile) or --allow-tor-without-vpn."
            )
            .into(),
        );
    }
    None
}

/// Verbindet und läuft, bis SIGTERM, SIGINT oder SIGHUP kommt. SIGUSR1 holt eine neue Route.
/// Trennen und Aufräumen macht danach der Aufrufer (wie nach der TUI).
pub fn run(app: &mut App, events: &Receiver<Event>, out: &mut impl Write, journal: bool) {
    app.act(Action::Connect);
    loop {
        match events.recv_timeout(Duration::from_millis(200)) {
            Ok(ev) => app.on_event(ev),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => app.quit = true,
        }
        while let Ok(ev) = events.try_recv() {
            app.on_event(ev);
        }
        if signals::take_new_route() {
            app.act(Action::NewRoute);
        }
        flush_log(app, out, journal);
        if signals::stop_requested() || app.quit {
            return;
        }
    }
}

/// Schreibt die neuen Logzeilen und leert das Log (ohne Fenster liest es sonst niemand).
pub fn flush_log(app: &mut App, out: &mut impl Write, journal: bool) {
    for (level, msg) in app.logs.drain(..) {
        for l in lines(level, &msg, journal) {
            // Ein geschlossenes stdout soll den Dienst nicht beenden.
            let _ = writeln!(out, "{l}");
        }
    }
    let _ = out.flush();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use std::sync::mpsc;

    #[test]
    fn log_lines_for_terminal_and_journal() {
        assert_eq!(lines(Level::Err, "kaputt", true), ["<3>kaputt"]);
        assert_eq!(lines(Level::Ok, "VPN steht", true), ["<5>VPN steht"]);
        assert_eq!(lines(Level::Info, "a\n\nb", false), ["· a", "· b"]);
        assert_eq!(lines(Level::Warn, "x", false), ["! x"]);
        assert!(lines(Level::Info, "  ", true).is_empty());
        // Ohne passenden Stream nie Journal-Format.
        assert!(!journal_stdout(None));
        assert!(!journal_stdout(Some("kaputt")));
        assert!(!journal_stdout(Some("1:1")));
    }

    #[test]
    fn problems_before_starting_without_a_window() {
        let (tx, _rx) = mpsc::channel();
        let mut app = App::new(tx, vec![], vec![]);
        assert!(problem(&app, false).is_some_and(|p| p.contains("tor")));
        assert_eq!(problem(&app, true), None, "ohne Configs: Tor direkt");

        let cfg = crate::vpn::VpnConfig {
            provider: "mullvad".into(),
            name: "se-sto".into(),
            path: "/x/se-sto.conf".into(),
            country: Some("se"),
            kind: crate::vpn::VpnKind::WireGuard,
        };
        let (tx, _rx) = mpsc::channel();
        app = App::new(tx, vec!["mullvad".into()], vec![cfg]);
        app.vpn_sel = None;
        assert!(problem(&app, true).is_some_and(|p| p.contains("root")), "VPN ohne root");
        app.is_root = true;
        assert!(problem(&app, true).is_some_and(|p| p.contains("--profile")), "kein Server gewählt");
        app.vpn_sel = Some(0);
        assert_eq!(problem(&app, true), None);
        app.vpn_sel = None;
        app.direct_ok = true;
        assert_eq!(problem(&app, true), None, "bewusst ohne VPN");
    }

    #[test]
    fn run_connects_and_drains_the_log() {
        let (tx, cmds) = mpsc::channel();
        let (ev_tx, events) = mpsc::channel();
        let mut app = App::new(tx, vec![], vec![]);
        app.log(Level::Info, "Start");
        ev_tx.send(Event::Log(Level::Ok, "Tor bereit".into())).unwrap();
        drop(ev_tx); // Worker weg: run endet.
        let mut out = Vec::new();
        run(&mut app, &events, &mut out, false);
        assert!(matches!(cmds.try_recv(), Ok(crate::worker::Cmd::Connect { .. })));
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("· Start\n") && text.contains("✓ Tor bereit\n"), "{text}");
        assert!(app.logs.is_empty());
    }
}
