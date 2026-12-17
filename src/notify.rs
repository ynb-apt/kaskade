//! Desktop-Benachrichtigungen (abschaltbar in den Extras): bei Verbindungsabbruch, VPN-Ausfall,
//! falschem Exit und wenn die Verbindung wieder steht.
//!
//! Gesendet wird mit `notify-send` (Paket libnotify-bin), sonst mit `gdbus` (libglib2.0-bin, auf
//! fast jedem Desktop da) direkt an org.freedesktop.Notifications. Unter sudo läuft das als der
//! aufrufende User mit seinem D-Bus, nie als root.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::browser;

/// Wie dringend: bestimmt Symbol und Dringlichkeit der Meldung.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Etwas ist wieder in Ordnung.
    Ok,
    /// Verbindung weg, falscher Exit …
    Problem,
    /// Kill Switch hat ausgelöst: bleibt stehen, bis man sie wegklickt.
    Alarm,
}

impl Kind {
    fn icon(self) -> &'static str {
        match self {
            Kind::Ok => "network-idle",
            Kind::Problem | Kind::Alarm => "network-error",
        }
    }

    /// Dringlichkeit nach der Notification-Spezifikation: 1 normal, 2 kritisch.
    fn urgency(self) -> (u8, &'static str) {
        match self {
            Kind::Alarm => (2, "critical"),
            _ => (1, "normal"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tool {
    NotifySend(PathBuf),
    Gdbus(PathBuf),
}

/// Sucht notify-send, sonst gdbus.
pub fn find_tool(dirs: &[&str]) -> Option<Tool> {
    let find = |name: &str| dirs.iter().map(|d| Path::new(d).join(name)).find(|p| p.is_file());
    find("notify-send").map(Tool::NotifySend).or_else(|| find("gdbus").map(Tool::Gdbus))
}

/// Warum es keine Benachrichtigungen gibt.
pub fn missing_hint() -> &'static str {
    if cfg!(target_os = "linux") {
        t!(
            "Weder notify-send noch gdbus gefunden: sudo apt install libnotify-bin",
            "Neither notify-send nor gdbus found: sudo apt install libnotify-bin"
        )
    } else {
        t!("Desktop-Benachrichtigungen gibt es nur unter Linux.", "Desktop notifications are Linux only.")
    }
}

/// String im GVariant-Textformat für gdbus: in '…', mit \ und ' maskiert.
fn gvariant_str(s: &str) -> String {
    format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
}

/// Gleicher Text höchstens einmal in dieser Zeit (z. B. bei mehreren Abbrüchen hintereinander).
const REPEAT: Duration = Duration::from_secs(60);

pub struct Notifier {
    pub tool: Option<Tool>,
    /// Als dieser User senden (kaskade läuft per sudo).
    pub run_as: Option<(u32, u32)>,
    pub home: PathBuf,
    last: Option<(String, Instant)>,
    /// In Tests: statt zu senden, hier sammeln.
    #[cfg(test)]
    pub sent: Vec<(Kind, String)>,
}

impl Notifier {
    pub fn new(tool: Option<Tool>, run_as: Option<(u32, u32)>, home: PathBuf) -> Self {
        Self {
            tool,
            run_as,
            home,
            last: None,
            #[cfg(test)]
            sent: Vec::new(),
        }
    }

    /// Der Befehl, ohne ihn zu starten (testbar). None: kein Werkzeug, oder kaskade läuft in einer
    /// root-Shell ohne sudo – dann gibt es keinen Desktop-User, an den die Meldung gehen könnte.
    pub fn command(&self, kind: Kind, text: &str) -> Option<Command> {
        if self.run_as.is_none() && crate::euid() == 0 {
            return None;
        }
        let (level, name) = kind.urgency();
        let mut c = match self.tool.as_ref()? {
            Tool::NotifySend(bin) => {
                let mut c = Command::new(bin);
                c.args(["--app-name=kaskade", &format!("--urgency={name}"), &format!("--icon={}", kind.icon()), "kaskade", text]);
                c
            }
            Tool::Gdbus(bin) => {
                let mut c = Command::new(bin);
                c.args([
                    "call",
                    "--session",
                    "--dest",
                    "org.freedesktop.Notifications",
                    "--object-path",
                    "/org/freedesktop/Notifications",
                    "--method",
                    "org.freedesktop.Notifications.Notify",
                    "'kaskade'",
                    "0",
                    &gvariant_str(kind.icon()),
                    "'kaskade'",
                    &gvariant_str(text),
                    "[]",
                    &format!("{{'urgency': <byte {level}>}}"),
                    // Ablaufzeit: Standard des Servers. Mit Typ davor, sonst hält gdbus „-1“ für eine Option.
                    "int32 -1",
                ]);
                c
            }
        };
        if let Some((uid, gid)) = self.run_as {
            crate::sys::run_as(&mut c, (uid, gid));
            c.env_clear();
            c.envs(browser::desktop_env(uid, &self.home, browser::user_name(uid).as_deref()));
        }
        c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        Some(c)
    }

    /// Sendet die Meldung im Hintergrund. false: nicht gesendet (Wiederholung, kein Werkzeug).
    pub fn send(&mut self, kind: Kind, text: &str) -> bool {
        if self.last.as_ref().is_some_and(|(t, at)| t == text && at.elapsed() < REPEAT) {
            return false;
        }
        self.last = Some((text.to_string(), Instant::now()));
        #[cfg(test)]
        {
            self.sent.push((kind, text.to_string()));
            self.tool.is_some()
        }
        #[cfg(not(test))]
        {
            let Some(mut child) = self.command(kind, text).and_then(|mut c| c.spawn().ok()) else { return false };
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(c: &Command) -> Vec<String> {
        c.get_args().map(|a| a.to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn finds_notify_send_then_gdbus() {
        let dir = std::env::temp_dir().join(format!("kaskade-notify-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let d = dir.display().to_string();
        assert_eq!(find_tool(&[&d]), None);
        std::fs::write(dir.join("gdbus"), "").unwrap();
        assert_eq!(find_tool(&[&d]), Some(Tool::Gdbus(dir.join("gdbus"))));
        std::fs::write(dir.join("notify-send"), "").unwrap();
        assert_eq!(find_tool(&[&d]), Some(Tool::NotifySend(dir.join("notify-send"))));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn commands() {
        let n = Notifier::new(Some(Tool::NotifySend("/usr/bin/notify-send".into())), None, "/home/u".into());
        let c = n.command(Kind::Alarm, "VPN weg").unwrap();
        assert_eq!(args(&c), ["--app-name=kaskade", "--urgency=critical", "--icon=network-error", "kaskade", "VPN weg"]);
        let n = Notifier::new(Some(Tool::Gdbus("/usr/bin/gdbus".into())), Some((1000, 1000)), "/home/u".into());
        let c = n.command(Kind::Ok, "Wieder verbunden – it's “fine” \\o/").unwrap();
        let a = args(&c);
        assert_eq!(a[..9].join(" "), "call --session --dest org.freedesktop.Notifications --object-path /org/freedesktop/Notifications --method org.freedesktop.Notifications.Notify 'kaskade'");
        assert_eq!(a[10], "'network-idle'");
        assert_eq!(a[12], r"'Wieder verbunden – it\'s “fine” \\o/'");
        assert_eq!(a[14], "{'urgency': <byte 1>}");
        assert_eq!(a[15], "int32 -1");
        // Unter sudo: Umgebung des Users (HOME), nicht die von root.
        let home = c.get_envs().find(|(k, _)| *k == "HOME").and_then(|(_, v)| v).map(|v| v.to_string_lossy().into_owned());
        assert_eq!(home.as_deref(), Some("/home/u"));
        assert!(Notifier::new(None, None, "/home/u".into()).command(Kind::Ok, "x").is_none());
    }

    /// Echte Meldung auf dem Desktop: cargo test live_desktop -- --ignored
    #[test]
    #[ignore]
    fn live_desktop() {
        let tool = find_tool(crate::bridges::BIN_DIRS).expect("weder notify-send noch gdbus");
        println!("{tool:?}");
        let n = Notifier::new(Some(tool), None, std::env::var("HOME").unwrap().into());
        let status = n.command(Kind::Ok, "Test: Benachrichtigungen von kaskade funktionieren – it's “fine”.").unwrap().status().unwrap();
        assert!(status.success(), "{status}");
    }

    #[test]
    fn same_text_only_once_a_minute() {
        let mut n = Notifier::new(Some(Tool::NotifySend("/x".into())), None, "/h".into());
        assert!(n.send(Kind::Problem, "Tor-Verbindung abgebrochen."));
        assert!(!n.send(Kind::Problem, "Tor-Verbindung abgebrochen."));
        assert!(n.send(Kind::Ok, "Wieder verbunden."));
        assert!(n.send(Kind::Problem, "Tor-Verbindung abgebrochen."), "anderer Text dazwischen");
        assert_eq!(n.sent.len(), 3);
        // Ohne Werkzeug: nichts gesendet, aber vermerkt (für die Tests der TUI).
        let mut none = Notifier::new(None, None, "/h".into());
        assert!(!none.send(Kind::Ok, "x"));
    }
}
