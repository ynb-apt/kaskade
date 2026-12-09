//! Eigene Tor-Instanz + minimaler Control-Port-Client.

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::countries;
use crate::fwd::{Forward, Upstream};
use crate::relays::{self, NsParser, Relay};
use crate::selection::Selection;

pub struct TorSettings {
    pub socks_port: u16,
    pub control_port: u16,
    pub data_dir: PathBuf,
    /// Tor als dieser Benutzer starten (wenn kaskade per sudo läuft).
    pub run_as: Option<(u32, u32)>,
    /// Kennt diese Tor-Version `MiddleNodes`?
    pub middle_supported: bool,
}

/// Was zusätzlich zur Länderwahl in die Tor-Config kommt.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StartOpts {
    /// Fertige torrc-Zeilen für Bridges (`UseBridges 1`, `ClientTransportPlugin …`, `Bridge …`).
    pub bridges: Option<String>,
    /// HTTP-Proxy auf 127.0.0.1:<port>; kaskade reicht ihn per SOCKS an Tor weiter.
    pub http_port: Option<u16>,
}

pub struct TorInstance {
    child: Child,
    ctl: Control,
    middle_supported: bool,
    /// Mit Bridges ist die Bridge der Einstieg: dann kein EntryNodes.
    pub bridges: bool,
    /// Weiterleitungen 127.0.0.1 → Unix-Socket (VPN-Namespace) und der HTTP-Proxy.
    _fwd: Vec<Forward>,
    /// Der HTTP-Proxy ließ sich nicht starten (Tor läuft trotzdem).
    pub http_error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hop {
    pub nick: String,
    pub country: Option<String>,
    pub ip: Option<String>,
}

/// Fingerprint → (IP, Land).
pub type RelayIndex = HashMap<String, (String, Option<&'static str>)>;

/// Prüft per `tor --list-torrc-options`, ob die installierte Tor-Version eine Option kennt.
/// None = tor nicht ausführbar.
pub fn supports_option(name: &str) -> Option<bool> {
    let out = Command::new("tor").arg("--list-torrc-options").stderr(Stdio::null()).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).lines().any(|l| l.trim() == name))
}

/// Land einer IP laut Tors GeoIP, über eine eigene Control-Verbindung
/// (damit ein Hintergrund-Thread den Worker nicht blockiert).
pub fn geoip_lookup(control_port: u16, cookie: &Path, ip: &str) -> Result<Option<&'static str>, String> {
    if ip.is_empty() || !ip.chars().all(|c| c.is_ascii_hexdigit() || c == '.' || c == ':') {
        return Err(tf!("ungültige IP: {ip}", "invalid IP: {ip}"));
    }
    let mut c = Control::connect(control_port, cookie)?;
    let mut cc = None;
    c.command_with(&format!("GETINFO ip-to-country/{ip}"), |l| {
        if let Some((_, v)) = relays::parse_ip_country(l) {
            cc = countries::normalize(v);
        }
    })?;
    Ok(cc)
}

impl TorInstance {
    pub fn cookie_path(s: &TorSettings) -> PathBuf {
        s.data_dir.join("control_auth_cookie")
    }


    /// Startet Tor. Mit `netns` (VPN aktiv) läuft Tor in diesem Netz-Namespace und lauscht auf
    /// Unix-Sockets; kaskade reicht sie an die gewohnten Ports auf 127.0.0.1 weiter.
    pub fn start(s: &TorSettings, sel: &Selection, netns: Option<&str>, opts: &StartOpts) -> Result<Self, String> {
        fs::create_dir_all(&s.data_dir).map_err(|e| format!("DataDirectory: {e}"))?;
        fs::set_permissions(&s.data_dir, fs::Permissions::from_mode(0o700)).ok();
        let torrc_path = s.data_dir.with_extension("torrc");
        fs::write(&torrc_path, torrc(s, sel, netns.is_some(), opts)).map_err(|e| format!("torrc: {e}"))?;
        fs::set_permissions(&torrc_path, fs::Permissions::from_mode(0o600)).ok();
        if let Some((uid, gid)) = s.run_as {
            let own = |p: &Path| std::os::unix::fs::chown(p, Some(uid), Some(gid));
            own(&s.data_dir).map_err(|e| format!("chown DataDirectory: {e}"))?;
            own(&torrc_path).map_err(|e| format!("chown torrc: {e}"))?;
            // Tor läuft als dein User und muss durch den root-Ordner (/run/kaskade) zu seinen
            // Dateien kommen. Bei umask 077 wäre der Ordner sonst nur für root offen.
            if let Some(parent) = s.data_dir.parent() {
                fs::set_permissions(parent, fs::Permissions::from_mode(0o711)).ok();
            }
        }

        let mut fwd = Vec::new();
        let mut cmd = match netns {
            Some(ns) => {
                for (port, name) in [(s.socks_port, SOCKS_SOCK), (s.control_port, CONTROL_SOCK)] {
                    let sock = s.data_dir.join(name);
                    let _ = fs::remove_file(&sock);
                    fwd.push(Forward::unix(port, sock).map_err(|e| tf!("127.0.0.1:{port}: {e} (Port belegt?)", "127.0.0.1:{port}: {e} (port in use?)"))?);
                }
                // `ip netns exec` und `setpriv` ersetzen sich per exec durch tor: Die PID ist Tors.
                let mut c = crate::vpn::sys("ip");
                c.args(["netns", "exec", ns]);
                if let Some((uid, gid)) = s.run_as {
                    c.args(["setpriv", &format!("--reuid={uid}"), &format!("--regid={gid}"), "--clear-groups", "--"]);
                }
                c.arg("tor");
                c
            }
            None => {
                let mut c = Command::new("tor");
                if let Some((uid, gid)) = s.run_as {
                    c.uid(uid).gid(gid);
                }
                c
            }
        };
        cmd.arg("-f").arg(&torrc_path);
        // Tors eigene Meldungen vor dem Laden der Config (z. B. „torrc nicht lesbar“) landen hier.
        let out_path = s.data_dir.with_extension("out");
        match fs::File::create(&out_path).and_then(|f| Ok((f.try_clone()?, f))) {
            Ok((a, b)) => cmd.stdout(a).stderr(b),
            Err(_) => cmd.stdout(Stdio::null()).stderr(Stdio::null()),
        };
        let mut child = cmd.spawn().map_err(|e| tf!("tor starten: {e} (ist tor installiert?)", "starting tor: {e} (is tor installed?)"))?;

        // Warten bis der Control-Port lauscht und das Cookie existiert.
        let cookie_path = Self::cookie_path(s);
        let deadline = Instant::now() + Duration::from_secs(20);
        let ctl = loop {
            if let Ok(Some(status)) = child.try_wait() {
                let why = last_problem(&[out_path.as_path(), &s.data_dir.join("notice.log")])
                    .unwrap_or_else(|| t!("Port belegt?", "port in use?").into());
                let p = torrc_path.display();
                return Err(tf!(
                    "tor beendet sich sofort ({status}): {why} – `tor -f {p}` manuell testen.",
                    "tor exits right away ({status}): {why} – try `tor -f {p}` by hand."
                ));
            }
            if cookie_path.exists() {
                if let Ok(c) = Control::connect(s.control_port, &cookie_path) {
                    break c;
                }
            }
            if Instant::now() > deadline {
                let _ = child.kill();
                return Err(t!("Timeout beim Verbinden mit dem Tor-Control-Port", "Timeout connecting to Tor's control port").into());
            }
            std::thread::sleep(Duration::from_millis(200));
        };
        let mut http_error = None;
        if let Some(port) = opts.http_port {
            let up = match netns {
                Some(_) => Upstream::Unix(s.data_dir.join(SOCKS_SOCK)),
                None => Upstream::Tcp(s.socks_port),
            };
            match Forward::http(port, up) {
                Ok(f) => fwd.push(f),
                Err(e) => http_error = Some(tf!("HTTP-Proxy 127.0.0.1:{port}: {e} (Port belegt?)", "HTTP proxy 127.0.0.1:{port}: {e} (port in use?)")),
            }
        }
        Ok(Self { child, ctl, middle_supported: s.middle_supported, bridges: opts.bridges.is_some(), _fwd: fwd, http_error })
    }

    /// Transparent-Ports für „Programm über Tor“: `Some(ip)` öffnet TransPort/DNSPort auf dieser
    /// Adresse, `None` schließt sie. .onion-Namen bekommen Adressen aus [`VIRTUAL_NET`]; Tors
    /// Standard 127.192.0.0/10 wäre im App-Namespace dessen eigenes loopback.
    pub fn set_trans(&mut self, on: Option<&str>) -> Result<(), String> {
        let cmd = match on {
            Some(ip) => format!(
                "SETCONF TransPort={ip}:{TRANS_PORT} DNSPort={ip}:{DNS_PORT} AutomapHostsOnResolve=1 \
                 VirtualAddrNetworkIPv4={VIRTUAL_NET}"
            ),
            None => "SETCONF TransPort DNSPort AutomapHostsOnResolve VirtualAddrNetworkIPv4".into(),
        };
        self.ctl.command(&cmd).map(|_| ())
    }

    pub fn bootstrap(&mut self) -> Result<u8, String> {
        let lines = self.ctl.getinfo("status/bootstrap-phase")?;
        let pct = lines
            .iter()
            .find_map(|l| l.split_whitespace().find_map(|w| w.strip_prefix("PROGRESS=")))
            .and_then(|p| p.parse().ok())
            .unwrap_or(0);
        Ok(pct)
    }

    /// Bisher über Tor gelesene und geschriebene Bytes (für die Anzeige ↓/↑).
    pub fn traffic(&mut self) -> Result<(u64, u64), String> {
        let lines = self.ctl.getinfo("traffic/read traffic/written")?;
        Ok(parse_traffic(&lines))
    }

    /// Setzt Entry/Middle/Exit live – ohne Neustart. Gibt die Zahl geschlossener Circuits zurück.
    ///
    /// SETCONF allein lässt bestehende Circuits weiterlaufen, und NEWNYM drosselt Tor auf einmal
    /// pro 10 s. Damit neue Verbindungen sofort die neue Auswahl nutzen, werden alle normalen
    /// Circuits geschlossen (laufende Downloads brechen dabei ab, Onion-Dienste bleiben).
    pub fn set_nodes(&mut self, sel: &Selection) -> Result<usize, String> {
        self.ctl.command(&sel.setconf(self.middle_supported, !self.bridges))?;
        let lines = self.ctl.getinfo("circuit-status")?;
        let ids = general_circuit_ids(&lines);
        for id in &ids {
            // Kann schon zu sein – dann ist es auch gut.
            let _ = self.ctl.command(&format!("CLOSECIRCUIT {id}"));
        }
        self.new_identity()?;
        Ok(ids.len())
    }

    pub fn new_identity(&mut self) -> Result<(), String> {
        self.ctl.command("SIGNAL NEWNYM").map(|_| ())
    }

    /// Tor-Version und was das Tor-Netz laut Konsens davon hält (`status/version/current`):
    /// recommended, new, new in series, old, unrecommended, obsolete oder unknown.
    pub fn version_status(&mut self) -> Result<(String, String), String> {
        let lines = self.ctl.getinfo("version status/version/current")?;
        Ok(parse_version_status(&lines))
    }

    /// Liest den Konsens und ordnet jedem Relay sein Land zu.
    pub fn fetch_relays(&mut self) -> Result<Vec<Relay>, String> {
        let mut p = NsParser::default();
        self.ctl.command_with("GETINFO ns/all", |l| p.feed(l))?;
        let mut relays = p.relays;
        if relays.is_empty() {
            return Err(t!("Konsens leer (Tor noch nicht fertig?)", "Consensus empty (Tor not ready yet?)").into());
        }

        // Jede IP nur einmal fragen, 1000 pro Befehl.
        let mut ips: Vec<&str> = relays.iter().map(|r| r.ip.as_str()).collect();
        ips.sort_unstable();
        ips.dedup();
        let mut geo: HashMap<String, Option<&'static str>> = HashMap::with_capacity(ips.len());
        for chunk in ips.chunks(1000) {
            let mut cmd = String::with_capacity(chunk.len() * 30 + 8);
            cmd.push_str("GETINFO");
            for ip in chunk {
                cmd.push_str(" ip-to-country/");
                cmd.push_str(ip);
            }
            self.ctl.command_with(&cmd, |l| {
                if let Some((ip, cc)) = relays::parse_ip_country(l) {
                    geo.insert(ip.to_string(), countries::normalize(cc));
                }
            })?;
        }
        for r in &mut relays {
            r.cc = geo.get(&r.ip).copied().flatten();
        }
        Ok(relays)
    }

    /// Aktueller Pfad: jüngster fertiger, allgemeiner (nicht-interner) Circuit.
    pub fn current_circuit(&mut self, index: &RelayIndex) -> Result<Vec<Hop>, String> {
        let lines = self.ctl.getinfo("circuit-status")?;
        let fps = pick_circuit(&lines);
        let mut hops = Vec::new();
        for (fp, nick) in fps {
            let (ip, country) = match index.get(&fp) {
                Some((ip, cc)) => (Some(ip.clone()), cc.map(str::to_string)),
                None => self.relay_lookup(&fp).unwrap_or((None, None)),
            };
            hops.push(Hop { nick, country, ip });
        }
        Ok(hops)
    }

    /// Fallback, falls der Relay noch nicht im Index ist.
    fn relay_lookup(&mut self, fp: &str) -> Result<(Option<String>, Option<String>), String> {
        let ns = self.ctl.getinfo(&format!("ns/id/{fp}"))?;
        let ip = ns
            .iter()
            .find(|l| l.starts_with("r "))
            .and_then(|l| l.split_whitespace().nth(6))
            .map(str::to_string);
        let Some(ip) = ip else { return Ok((None, None)) };
        let cc = self.ctl.getinfo(&format!("ip-to-country/{ip}"))?;
        let cc = cc
            .iter()
            .find_map(|l| l.split_once('=').map(|(_, v)| v.trim().to_string()))
            .filter(|v| countries::normalize(v).is_some());
        Ok((Some(ip), cc))
    }

    pub fn stop(mut self) {
        let _ = self.ctl.command("SIGNAL SHUTDOWN");
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Grund für einen gescheiterten Tor-Start aus dessen Ausgaben, ohne Zeitstempel. Die letzte
/// Warnung zählt: Die `[err]`-Zeile danach sagt meist nur „see warnings above“.
fn last_problem(files: &[&Path]) -> Option<String> {
    let lines: Vec<String> = files
        .iter()
        .filter_map(|f| fs::read_to_string(f).ok())
        .flat_map(|t| t.lines().map(str::to_string).collect::<Vec<_>>())
        .collect();
    let pick = |tag: &str| lines.iter().rev().find(|l| l.contains(tag)).cloned();
    // Ohne Tor-Meldung (z. B. scheitert schon `ip netns exec`): letzte Zeile der Ausgabe.
    let line = pick("[warn]").or_else(|| pick("[err]")).or_else(|| lines.iter().rev().find(|l| !l.trim().is_empty()).cloned())?;
    Some(line.split_once("] ").map(|(_, m)| m.trim().to_string()).unwrap_or(line))
}

/// Unix-Sockets im DataDirectory, wenn Tor im VPN-Namespace läuft. Tor verlangt dafür einen
/// privaten Ordner (700), das ist das DataDirectory ohnehin.
const SOCKS_SOCK: &str = "socks.sock";
/// Ports für „Programm über Tor“ (auf der Adresse der App-Verbindung, nicht 127.0.0.1).
/// Der DNSPort ist nicht 5353, das belegt oft schon avahi (mDNS).
pub const TRANS_PORT: u16 = 9040;
pub const DNS_PORT: u16 = 9053;
/// Adressen für .onion-Namen im App-Namespace (überschneidet sich nicht mit 10.201.0.0/30).
pub const VIRTUAL_NET: &str = "10.128.0.0/10";
const CONTROL_SOCK: &str = "control.sock";

fn torrc(s: &TorSettings, sel: &Selection, unix_sockets: bool, opts: &StartOpts) -> String {
    let (socks, control) = if unix_sockets {
        (
            format!("unix:{}", s.data_dir.join(SOCKS_SOCK).display()),
            format!("unix:{}", s.data_dir.join(CONTROL_SOCK).display()),
        )
    } else {
        (format!("127.0.0.1:{}", s.socks_port), format!("127.0.0.1:{}", s.control_port))
    };
    let mut t = format!(
        "SocksPort {socks}\nControlPort {control}\nCookieAuthentication 1\nDataDirectory {}\n\
         __OwningControllerProcess {}\nLog notice file {}\n",
        s.data_dir.display(),
        std::process::id(),
        s.data_dir.join("notice.log").display(),
    );
    t.push_str(&sel.torrc(s.middle_supported, opts.bridges.is_none()));
    if let Some(b) = &opts.bridges {
        t.push_str(b);
    }
    t
}

/// Zwecke von Circuits, über die normaler Verkehr läuft. Seit Tor 0.4.8 nutzt Web-Verkehr
/// meist Conflux (zwei gekoppelte Circuits zum selben Exit).
const TRAFFIC_PURPOSES: [&str; 3] = ["PURPOSE=GENERAL", "PURPOSE=CONFLUX_LINKED", "PURPOSE=CONFLUX_UNLINKED"];

fn is_traffic(l: &str) -> bool {
    l.split_whitespace().any(|w| TRAFFIC_PURPOSES.contains(&w))
}

/// IDs aller Circuits für normalen Verkehr (auch noch im Aufbau).
fn general_circuit_ids(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .map(|l| l.strip_prefix("circuit-status=").unwrap_or(l))
        .filter(|l| is_traffic(l))
        .filter_map(|l| l.split_whitespace().next())
        .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()))
        .map(str::to_string)
        .collect()
}

/// Liefert (Fingerprint, Nick) des jüngsten fertigen Circuits für normalen Verkehr
/// (höchste ID; die Reihenfolge in circuit-status ist nicht sortiert).
fn pick_circuit(lines: &[String]) -> Vec<(String, String)> {
    let mut cands: Vec<(u64, &str)> = lines
        .iter()
        .map(|l| l.strip_prefix("circuit-status=").unwrap_or(l))
        .filter(|l| {
            l.contains(" BUILT ")
                && (l.contains("PURPOSE=GENERAL") || l.contains("PURPOSE=CONFLUX_LINKED"))
                && !l.contains("IS_INTERNAL")
                && !l.contains("ONEHOP_TUNNEL")
        })
        .filter_map(|l| Some((l.split_whitespace().next()?.parse().ok()?, l)))
        .collect();
    cands.sort_by(|a, b| b.0.cmp(&a.0));
    cands
        .into_iter()
        .find_map(|(_, l)| {
            let path = l.split_whitespace().nth(2)?;
            let hops: Vec<(String, String)> = path
                .split(',')
                .map(|h| {
                    let h = h.trim_start_matches('$');
                    let (fp, nick) = h.split_once(['~', '=']).unwrap_or((h, ""));
                    (fp.to_string(), nick.to_string())
                })
                .collect();
            (hops.len() >= 3).then_some(hops)
        })
        .unwrap_or_default()
}

struct Control {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
}

impl Control {
    fn connect(port: u16, cookie: &Path) -> Result<Self, String> {
        let stream = TcpStream::connect(("127.0.0.1", port)).map_err(|e| e.to_string())?;
        stream.set_read_timeout(Some(Duration::from_secs(10))).ok();
        let writer = stream.try_clone().map_err(|e| e.to_string())?;
        let mut c = Self { reader: BufReader::with_capacity(64 * 1024, stream), writer };
        let cookie = fs::read(cookie).map_err(|e| tf!("Cookie lesen: {e}", "Reading cookie: {e}"))?;
        let hex = cookie.iter().fold(String::with_capacity(cookie.len() * 2), |mut s, b| {
            use std::fmt::Write as _;
            let _ = write!(s, "{b:02X}");
            s
        });
        c.command(&format!("AUTHENTICATE {hex}"))?;
        Ok(c)
    }

    fn getinfo(&mut self, key: &str) -> Result<Vec<String>, String> {
        self.command(&format!("GETINFO {key}"))
    }

    /// Sendet einen Befehl und sammelt die Antwortzeilen.
    fn command(&mut self, cmd: &str) -> Result<Vec<String>, String> {
        let mut out = Vec::new();
        self.command_with(cmd, |l| out.push(l.to_string()))?;
        Ok(out)
    }

    /// Sendet einen Befehl und reicht jede Antwortzeile an `f` weiter, ohne sie zu sammeln.
    /// `f` bekommt den Inhalt ohne Statuscode: bei `250-key=val` also `key=val`,
    /// bei `250+key=` erst `key=`, dann jede Datenzeile. Das abschließende `250 OK` nicht.
    fn command_with(&mut self, cmd: &str, f: impl FnMut(&str)) -> Result<(), String> {
        self.writer
            .write_all(format!("{cmd}\r\n").as_bytes())
            .map_err(|e| tf!("Control-Port: {e}", "Control port: {e}"))?;
        read_reply(&mut self.reader, f)
    }
}

fn parse_traffic(lines: &[String]) -> (u64, u64) {
    let get = |key: &str| {
        lines
            .iter()
            .find_map(|l| l.strip_prefix(key).and_then(|v| v.strip_prefix('=')))
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0)
    };
    (get("traffic/read"), get("traffic/written"))
}

/// `version=0.4.9.15 (git-…)` und `status/version/current=recommended` → („0.4.9.15“, „recommended“).
fn parse_version_status(lines: &[String]) -> (String, String) {
    let get = |key: &str| {
        lines
            .iter()
            .find_map(|l| l.strip_prefix(key).and_then(|v| v.strip_prefix('=')))
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let version = get("version").split_whitespace().next().unwrap_or("").to_string();
    (version, get("status/version/current"))
}

/// Warnung, wenn das Tor-Netz die laufende Tor-Version nicht mehr empfiehlt; sonst None.
pub fn version_warning(version: &str, status: &str) -> Option<String> {
    let v = if version.is_empty() { "?" } else { version };
    match status {
        "obsolete" => Some(tf!(
            "Tor {v} ist veraltet und wird nicht mehr unterstützt – bitte aktualisieren (z. B. aus deb.torproject.org).",
            "Tor {v} is obsolete and no longer supported – please update (e.g. from deb.torproject.org)."
        )),
        "old" | "unrecommended" => Some(tf!(
            "Tor {v} wird vom Tor-Netz nicht mehr empfohlen – ein Update bringt Sicherheitskorrekturen (z. B. aus deb.torproject.org).",
            "Tor {v} is no longer recommended by the Tor network – an update brings security fixes (e.g. from deb.torproject.org)."
        )),
        _ => None,
    }
}

/// Liest eine (ggf. mehrzeilige) Control-Port-Antwort. Eine Zeile, ein Puffer.
fn read_reply(r: &mut impl BufRead, mut f: impl FnMut(&str)) -> Result<(), String> {
    let mut buf = String::with_capacity(256);
    let mut in_data = false;
    loop {
        buf.clear();
        let n = r.read_line(&mut buf).map_err(|e| tf!("Control-Port: {e}", "Control port: {e}"))?;
        if n == 0 {
            return Err(t!("Control-Port geschlossen", "Control port closed").into());
        }
        let line = buf.trim_end_matches(['\r', '\n']);
        if in_data {
            if line == "." {
                in_data = false;
            } else {
                // Dot-Stuffing rückgängig machen.
                f(line.strip_prefix('.').filter(|_| line.starts_with("..")).unwrap_or(line));
            }
            continue;
        }
        if line.len() < 4 || !line.is_char_boundary(4) {
            continue;
        }
        let (code, sep, rest) = (&line[..3], &line[3..4], &line[4..]);
        if !code.starts_with('2') {
            return Err(format!("Tor: {line}"));
        }
        match sep {
            "+" => {
                in_data = true;
                f(rest);
            }
            "-" => f(rest),
            _ => {
                if rest != "OK" {
                    f(rest);
                }
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traffic_is_parsed() {
        let lines = vec!["traffic/read=123456".to_string(), "traffic/written=789".to_string()];
        assert_eq!(parse_traffic(&lines), (123456, 789));
        assert_eq!(parse_traffic(&[]), (0, 0));
    }

    #[test]
    fn version_status_and_warning() {
        let lines = vec!["version=0.4.8.9 (git-0123456789abcdef)".to_string(), "status/version/current=obsolete".to_string()];
        assert_eq!(parse_version_status(&lines), ("0.4.8.9".into(), "obsolete".into()));
        assert_eq!(parse_version_status(&[]), (String::new(), String::new()));
        let w = version_warning("0.4.8.9", "obsolete").unwrap();
        assert!(w.contains("0.4.8.9") && w.contains("veraltet"), "{w}");
        assert!(version_warning("0.4.8.9", "unrecommended").unwrap().contains("nicht mehr empfohlen"));
        assert!(version_warning("", "old").unwrap().starts_with("Tor ? "));
        for ok in ["recommended", "new", "new in series", "unknown", ""] {
            assert_eq!(version_warning("0.4.9.15", ok), None, "{ok}");
        }
        crate::i18n::set(crate::i18n::Lang::En);
        assert!(version_warning("0.4.8.9", "obsolete").unwrap().contains("is obsolete"));
        crate::i18n::set(crate::i18n::Lang::De);
    }

    #[test]
    fn startup_problem_is_reported() {
        let dir = std::env::temp_dir().join(format!("kaskade-torout-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let out = dir.join("tor.out");
        fs::write(
            &out,
            "Dec 05 12:48:09.226 [notice] Tor 0.4.9 running\n\
             Dec 05 12:48:09.226 [warn] Unable to open configuration file \"/run/kaskade/tor.torrc\".\n\
             Dec 05 12:48:09.226 [err] Reading config failed--see warnings above.\n",
        )
        .unwrap();
        let why = last_problem(&[out.as_path(), &dir.join("fehlt.log")]);
        assert_eq!(why.as_deref(), Some("Unable to open configuration file \"/run/kaskade/tor.torrc\"."));
        fs::write(&out, "x [err] Nur ein Fehler\n").unwrap();
        assert_eq!(last_problem(&[out.as_path()]).as_deref(), Some("Nur ein Fehler"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn circuit_parse() {
        let lines = vec![
            "circuit-status=".to_string(),
            "3 BUILT $AAA~guard1,$BBB~mid1 BUILD_FLAGS=IS_INTERNAL,NEED_CAPACITY PURPOSE=GENERAL".into(),
            "4 BUILT $AAA~guard1,$CCC~mid2,$DDD~exit2 BUILD_FLAGS=NEED_CAPACITY PURPOSE=GENERAL TIME_CREATED=x".into(),
            "5 EXTENDED $AAA~guard1 PURPOSE=GENERAL".into(),
        ];
        let c = pick_circuit(&lines);
        assert_eq!(c.len(), 3);
        assert_eq!(c[2], ("DDD".into(), "exit2".into()));
        assert_eq!(general_circuit_ids(&lines), ["3", "4", "5"]);
        // Conflux zählt mit, die höchste ID gewinnt, egal wo sie in der Liste steht.
        let conflux = vec![
            "circuit-status=".to_string(),
            "45 BUILT $A~a,$B~b,$NL~nlexit PURPOSE=CONFLUX_LINKED CONFLUX_ID=1".into(),
            "59 BUILT $A~a,$C~c,$US~usexit PURPOSE=GENERAL".into(),
            "60 BUILT $A~a,$D~d,$US2~usexit2 PURPOSE=CONFLUX_LINKED CONFLUX_ID=2".into(),
            "54 EXTENDED $A~a,$E~e PURPOSE=MEASURE_TIMEOUT".into(),
        ];
        assert_eq!(pick_circuit(&conflux)[2].1, "usexit2");
        assert_eq!(general_circuit_ids(&conflux), ["45", "59", "60"]);
        // Einzeilige Antwort: der Circuit steht direkt hinter "circuit-status=".
        let one = vec!["circuit-status=7 BUILT $A~a,$B~b,$C~c PURPOSE=GENERAL".to_string(), "8 BUILT $X~x PURPOSE=HS_CLIENT_REND".into()];
        assert_eq!(general_circuit_ids(&one), ["7"]);
    }

    #[test]
    fn reply_streaming() {
        let raw = "250+ns/all=\r\nr a b\r\n..dot\r\ns Exit\r\n.\r\n250-ip-to-country/1.2.3.4=de\r\n250 OK\r\n";
        let mut lines = Vec::new();
        read_reply(&mut raw.as_bytes(), |l| lines.push(l.to_string())).unwrap();
        assert_eq!(lines, ["ns/all=", "r a b", ".dot", "s Exit", "ip-to-country/1.2.3.4=de"]);

        let mut n = 0;
        let err = read_reply(&mut "552 Unrecognized key\r\n".as_bytes(), |_| n += 1).unwrap_err();
        assert!(err.contains("552"));
        assert_eq!(n, 0);
        assert!(read_reply(&mut "250-x\r\n".as_bytes(), |_| {}).is_err(), "abgebrochene Antwort");
    }

    #[test]
    fn torrc_has_nodes() {
        let s = TorSettings {
            socks_port: 1,
            control_port: 2,
            data_dir: "/tmp/x".into(),
            run_as: None,
            middle_supported: true,
        };
        let sel = Selection { exit: vec!["de"], ..Default::default() };
        let none = StartOpts::default();
        let t = torrc(&s, &sel, false, &none);
        assert!(t.contains("ExitNodes {de}\nStrictNodes 1\n"), "{t}");
        assert!(t.contains("SocksPort 127.0.0.1:1\nControlPort 127.0.0.1:2\n"), "{t}");
        assert!(!torrc(&s, &Selection::default(), false, &none).contains("Nodes"));
        // Mit Bridges: Bridge-Zeilen dazu, Entry-Länder fallen weg.
        let sel2 = Selection { entry: vec!["ch"], exit: vec!["de"], ..Default::default() };
        let br = StartOpts { bridges: Some("UseBridges 1\nBridge 1.2.3.4:1 AA\n".into()), http_port: None };
        let t = torrc(&s, &sel2, false, &br);
        assert!(!t.contains("EntryNodes") && t.ends_with("StrictNodes 1\nUseBridges 1\nBridge 1.2.3.4:1 AA\n"), "{t}");
        // Im VPN-Namespace: Unix-Sockets im DataDirectory.
        let t = torrc(&s, &sel, true, &none);
        assert!(t.contains("SocksPort unix:/tmp/x/socks.sock\nControlPort unix:/tmp/x/control.sock\n"), "{t}");
    }
}

#[cfg(test)]
mod live {
    use super::*;
    use crate::relays;
    use crate::selection::Role;

    fn wait_bootstrap(t: &mut TorInstance) {
        let deadline = Instant::now() + Duration::from_secs(180);
        loop {
            let p = t.bootstrap().expect("bootstrap");
            if p == 100 {
                return;
            }
            assert!(Instant::now() < deadline, "Bootstrap hängt bei {p}%");
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    /// Wartet auf einen Circuit, dessen Länder zur Auswahl passen.
    fn wait_circuit(t: &mut TorInstance, idx: &RelayIndex, sel: &Selection) -> Vec<Hop> {
        let deadline = Instant::now() + Duration::from_secs(90);
        // Verkehr erzeugen, damit Tor einen neuen GENERAL-Circuit baut.
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(20))
            .proxy(ureq::Proxy::new("socks5://127.0.0.1:19250").unwrap())
            .build();
        match agent.get("https://check.torproject.org/api/ip").call() {
            Ok(r) => println!("check.torproject.org: {}", r.into_string().unwrap_or_default().trim()),
            Err(e) => println!("check.torproject.org: {e}"),
        }
        loop {
            let c = t.current_circuit(idx).expect("circuit");
            let ok = c.len() >= 3
                && [(Role::Entry, 0), (Role::Middle, 1), (Role::Exit, c.len() - 1)].iter().all(|(r, i)| {
                    let want = sel.get(*r);
                    want.is_empty() || c[*i].country.as_deref().is_some_and(|cc| want.contains(&cc))
                });
            if ok {
                return c;
            }
            assert!(Instant::now() < deadline, "kein passender Circuit: {c:?}");
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    /// Eingebaute Bridges wirklich benutzen (braucht obfs4proxy und snowflake-client):
    /// cargo test bridges_bootstrap -- --ignored --nocapture
    #[test]
    #[ignore]
    fn bridges_bootstrap() {
        use crate::bridges::{self, BridgeMode};
        for mode in [BridgeMode::Obfs4, BridgeMode::Snowflake, BridgeMode::Meek] {
            let opts = StartOpts { bridges: bridges::torrc(mode, None, bridges::BIN_DIRS).expect("Transport-Programm"), http_port: None };
            let s = TorSettings {
                socks_port: 19350,
                control_port: 19351,
                data_dir: std::env::temp_dir().join(format!("kaskade-test-bridges-{}", mode.key())),
                run_as: None,
                middle_supported: true,
            };
            let started = Instant::now();
            let mut t = TorInstance::start(&s, &Selection::default(), None, &opts).expect("start");
            assert!(t.bridges);
            wait_bootstrap(&mut t);
            let secs = started.elapsed().as_secs();
            let chk = crate::worker::verify_exit(19350, 19351, &TorInstance::cookie_path(&s), Selection::default());
            println!("{}: Bootstrap in {secs} s, Prüfung {chk:?}", mode.key());
            assert!(chk.is_tor, "{chk:?}");
            t.stop();
        }
    }

    /// Braucht ein installiertes `tor` und Internet: cargo test -- --ignored --nocapture
    #[test]
    #[ignore]
    fn start_and_control() {
        let middle = supports_option("MiddleNodes").expect("tor nicht gefunden");
        println!("MiddleNodes unterstützt: {middle}");
        let s = TorSettings {
            socks_port: 19250,
            control_port: 19251,
            data_dir: std::env::temp_dir().join("kaskade-test-tor"),
            run_as: None,
            middle_supported: middle,
        };
        let start_sel = Selection { exit: vec!["de"], ..Default::default() };
        let mut t = TorInstance::start(&s, &start_sel, None, &StartOpts::default()).expect("start");
        wait_bootstrap(&mut t);
        let (version, status) = t.version_status().expect("version");
        println!("Tor {version}: {status}");
        assert!(version.starts_with("0.") && !status.is_empty(), "{version:?} {status:?}");

        let rel = t.fetch_relays().expect("relays");
        let st = relays::aggregate(&rel);
        println!("{} Relays, {} Länder, {} ohne Land", st.total, st.by_cc.len(), st.unknown);
        assert!(st.total > 1000 && st.by_cc.len() > 20);
        assert!(st.get("de").exits > 0 && st.get("us").guards > 0);
        let idx = relays::index(&rel);

        // Rollen live setzen – Länder mit sehr vielen Relays, damit es sicher klappt.
        let sel = Selection {
            entry: vec!["de", "nl"],
            middle: if middle { vec!["us", "fr"] } else { vec![] },
            exit: vec!["nl", "de"],
            exclude: vec![],
        };
        t.set_nodes(&sel).expect("SETCONF Entry/Middle/Exit");
        let conf = t.ctl.command("GETCONF EntryNodes MiddleNodes ExitNodes StrictNodes").expect("getconf");
        println!("{conf:?}");
        assert!(conf.iter().any(|l| l == "ExitNodes={nl},{de}"));
        assert!(conf.iter().any(|l| l == "StrictNodes=1"));
        let c = wait_circuit(&mut t, &idx, &sel);
        println!("Circuit mit Auswahl: {c:?}");
        let cookie = TorInstance::cookie_path(&s);

        // Wechsel wie in der TUI: Rollen setzen, kurz warten, sofort prüfen. Alte Circuits
        // (auch Conflux) dürfen nicht weiterbenutzt werden.
        for exit in ["us", "de", "us"] {
            let sel = Selection { exit: vec![exit], ..Default::default() };
            let closed = t.set_nodes(&sel).expect("set exit");
            std::thread::sleep(Duration::from_secs(2));
            let chk = crate::worker::verify_exit(19250, 19251, &cookie, sel.clone());
            println!("Exit {exit}: {closed} Circuits geschlossen, Prüfung {chk:?}");
            assert!(chk.error.is_none() && chk.is_tor, "{chk:?}");
            assert_eq!(chk.cc, Some(exit), "Exit-IP liegt nicht im gewählten Land: {chk:?}");
            let c = wait_circuit(&mut t, &idx, &sel);
            println!("Circuit Exit {exit}: {c:?}");
        }

        // Alles zurück auf automatisch.
        t.set_nodes(&Selection::default()).expect("reset");
        let conf = t.ctl.command("GETCONF ExitNodes StrictNodes").expect("getconf");
        assert!(conf.iter().any(|l| l == "StrictNodes=0"), "{conf:?}");
        t.stop();
    }
}
