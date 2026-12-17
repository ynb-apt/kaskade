//! Tor Browser mit kaskades Tor starten, und die Umgebung für Programme des Users.
//!
//! Der Tor Browser startet dann kein eigenes Tor (`TOR_SKIP_LAUNCH=1`) und nutzt SOCKS- und
//! Control-Port von kaskade. Ohne Control-Port ignoriert er die SOCKS-Angaben (Tor-Browser-Issue
//! 42160), darum bekommt er auch Port und Cookie.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Übliche Orte: torbrowser-launcher (Debian), entpacktes Archiv im Home oder in Downloads, /opt.
fn candidates(home: &Path) -> Vec<PathBuf> {
    let mut v = vec![
        home.join(".local/share/torbrowser/tbb/x86_64/tor-browser"),
        home.join(".local/opt/tor-browser"),
        home.join("tor-browser"),
        home.join("Downloads/tor-browser"),
        PathBuf::from("/opt/tor-browser"),
        // macOS und Windows
        PathBuf::from("/Applications/Tor Browser.app"),
        home.join("Applications/Tor Browser.app"),
        home.join("Desktop/Tor Browser"),
    ];
    // Auch tor-browser_de, tor-browser-linux-x86_64-14.0 …
    for dir in [home.to_path_buf(), home.join("Downloads"), home.join("Desktop"), home.join("Schreibtisch")] {
        if let Ok(rd) = fs::read_dir(&dir) {
            let mut found: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("tor-browser")))
                .collect();
            found.sort();
            for p in found {
                v.push(p.join("tor-browser"));
                v.push(p);
            }
        }
    }
    v
}

/// Startskript in einem Tor-Browser-Ordner (oder das Skript selbst).
fn script_in(p: &Path) -> Option<PathBuf> {
    if p.is_file() {
        return Some(p.to_path_buf());
    }
    // Linux: das Startskript. macOS: firefox im App-Bundle. Windows: firefox.exe im Ordner.
    ["Browser/start-tor-browser", "start-tor-browser", "Contents/MacOS/firefox", "Browser/firefox.exe"]
        .iter()
        .map(|s| p.join(s))
        .find(|s| s.is_file())
}

/// Findet das Startskript. `explicit` (Option `--tor-browser`) hat Vorrang.
pub fn find(home: &Path, explicit: Option<&Path>) -> Option<PathBuf> {
    match explicit {
        Some(p) => script_in(p),
        None => candidates(home).iter().find_map(|p| script_in(p)),
    }
}

/// Umgebung für ein grafisches Programm des Users. Unter sudo fehlt davon einiges
/// (Wayland, D-Bus); das wird aus der UID wieder hergestellt.
pub fn desktop_env(uid: u32, home: &Path, user: Option<&str>) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = Vec::new();
    let keep = |k: &str| std::env::var(k).ok().map(|v| (k.to_string(), v));
    for k in ["DISPLAY", "XAUTHORITY", "LANG", "LC_ALL", "LANGUAGE", "TERM", "XDG_CURRENT_DESKTOP", "XDG_SESSION_TYPE"] {
        env.extend(keep(k));
    }
    let runtime = PathBuf::from(format!("/run/user/{uid}"));
    env.push(("HOME".into(), home.display().to_string()));
    env.push(("PATH".into(), "/usr/local/bin:/usr/bin:/bin:/usr/local/games:/usr/games".into()));
    if let Some(u) = user {
        env.push(("USER".into(), u.into()));
        env.push(("LOGNAME".into(), u.into()));
    }
    if runtime.is_dir() {
        env.push(("XDG_RUNTIME_DIR".into(), runtime.display().to_string()));
        let wayland = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
        if runtime.join(&wayland).exists() {
            env.push(("WAYLAND_DISPLAY".into(), wayland));
        }
        if runtime.join("bus").exists() {
            env.push(("DBUS_SESSION_BUS_ADDRESS".into(), format!("unix:path={}", runtime.join("bus").display())));
        }
    }
    env
}

/// Benutzername zur UID aus /etc/passwd.
pub fn user_name(uid: u32) -> Option<String> {
    fs::read_to_string("/etc/passwd").ok()?.lines().find_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        (f.get(2) == Some(&uid.to_string().as_str())).then(|| f[0].to_string())
    })
}

pub struct Launch<'a> {
    pub script: &'a Path,
    pub socks_port: u16,
    pub control_port: u16,
    pub cookie: &'a Path,
    /// Als dieser User starten (kaskade läuft per sudo). Nie als root.
    pub run_as: Option<(u32, u32)>,
    pub home: &'a Path,
}

/// Der Befehl, ohne ihn zu starten (testbar).
pub fn command(l: &Launch) -> Command {
    let mut c = Command::new(l.script);
    // Nur das Linux-Startskript kennt --detach; firefox selbst läuft ohnehin eigenständig.
    if l.script.file_name().is_some_and(|n| n == "start-tor-browser") {
        c.arg("--detach");
    }
    if let Some((uid, gid)) = l.run_as {
        crate::sys::run_as(&mut c, (uid, gid));
        c.env_clear();
        c.envs(desktop_env(uid, l.home, user_name(uid).as_deref()));
    }
    c.env("TOR_SKIP_LAUNCH", "1")
        .env("TOR_SOCKS_HOST", "127.0.0.1")
        .env("TOR_SOCKS_PORT", l.socks_port.to_string())
        .env("TOR_CONTROL_HOST", "127.0.0.1")
        .env("TOR_CONTROL_PORT", l.control_port.to_string())
        .env("TOR_CONTROL_COOKIE_AUTH_FILE", l.cookie)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(dir) = l.script.parent() {
        c.current_dir(dir);
    }
    c
}

pub fn launch(l: &Launch) -> Result<(), String> {
    if l.run_as.is_none() && crate::euid() == 0 {
        return Err(t!(
            "Tor Browser nicht als root: kaskade mit sudo (nicht als root-Shell) starten.",
            "Not running Tor Browser as root: start kaskade with sudo (not from a root shell)."
        )
        .into());
    }
    let mut child = command(l).spawn().map_err(|e| format!("Tor Browser: {e}"))?;
    // Das Skript forkt mit --detach in den Hintergrund; den Rest einsammeln, damit kein Zombie bleibt.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_common_layouts() {
        let home = std::env::temp_dir().join(format!("kaskade-tb-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        assert!(find(&home, None).is_none());
        let dir = home.join("Downloads/tor-browser-linux-x86_64-14.5/tor-browser/Browser");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("start-tor-browser"), "#!/bin/sh\n").unwrap();
        assert_eq!(find(&home, None), Some(dir.join("start-tor-browser")));
        // torbrowser-launcher hat Vorrang.
        let tbl = home.join(".local/share/torbrowser/tbb/x86_64/tor-browser/Browser");
        fs::create_dir_all(&tbl).unwrap();
        fs::write(tbl.join("start-tor-browser"), "#!/bin/sh\n").unwrap();
        assert_eq!(find(&home, None), Some(tbl.join("start-tor-browser")));
        // Ausdrücklich angegeben: Ordner oder Skript.
        let explicit = home.join("Downloads/tor-browser-linux-x86_64-14.5/tor-browser");
        assert_eq!(find(&home, Some(&explicit)), Some(dir.join("start-tor-browser")));
        assert_eq!(find(&home, Some(&home.join("gibtsnicht"))), None);
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn command_points_browser_at_kaskade() {
        let l = Launch {
            script: Path::new("/x/Browser/start-tor-browser"),
            socks_port: 9250,
            control_port: 9251,
            cookie: Path::new("/run/kaskade/tor/control_auth_cookie"),
            run_as: Some((1000, 1000)),
            home: Path::new("/home/u"),
        };
        let c = command(&l);
        let env: Vec<(String, String)> = c
            .get_envs()
            .filter_map(|(k, v)| Some((k.to_str()?.to_string(), v?.to_str()?.to_string())))
            .collect();
        let get = |k: &str| env.iter().find(|(a, _)| a == k).map(|(_, b)| b.as_str());
        assert_eq!(get("TOR_SKIP_LAUNCH"), Some("1"));
        assert_eq!(get("TOR_SOCKS_PORT"), Some("9250"));
        assert_eq!(get("TOR_CONTROL_PORT"), Some("9251"));
        assert_eq!(get("TOR_CONTROL_COOKIE_AUTH_FILE"), Some("/run/kaskade/tor/control_auth_cookie"));
        assert_eq!(get("HOME"), Some("/home/u"));
        assert_eq!(c.get_args().collect::<Vec<_>>(), vec!["--detach"]);
        assert_eq!(c.get_current_dir(), Some(Path::new("/x/Browser")));
    }
}
