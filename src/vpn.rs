//! VPN-Configs finden, prüfen und als VPN nur für Tor schalten: WireGuard, AmneziaWG und OpenVPN.
//!
//! Das VPN gilt nicht systemweit: `kas0` liegt in einem eigenen Netz-Namespace (`kaskade`), in
//! dem nur Tor läuft. Dort ist `kas0` die einzige Route nach draußen. Fällt das VPN weg, hat Tor
//! gar keinen Weg mehr ins Netz (harter Kill Switch). Alle anderen Programme gehen direkt raus.
//!
//! WireGuard und AmneziaWG: das Interface entsteht im normalen Netz (dort bleibt sein UDP-Socket)
//! und wandert dann in den Namespace. OpenVPN läuft im normalen Netz; ein kleines Skript schiebt
//! sein tun-Gerät in den Namespace, sobald es steht.

use std::fs;
use std::io::Write;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::countries;

/// Name des WireGuard-Interfaces.
pub const IFACE: &str = "kas0";

/// Netz-Namespace, in dem Tor mit VPN läuft.
pub const NETNS: &str = "kaskade";

/// Tors GeoIP-Datenbank (Debian: Paket tor-geoipdb). Sie verrät das Land eines VPN-Servers,
/// wenn weder Config noch Dateiname es tun.
const GEOIP_PATH: &str = "/usr/share/tor/geoip";

/// So lange darf der erste Handshake mit dem VPN-Server dauern.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

/// OpenVPN braucht für TLS und Anmeldung länger als ein WireGuard-Handshake.
const OPENVPN_TIMEOUT: Duration = Duration::from_secs(30);

/// Zugangsdaten für OpenVPN im Anbieter-Ordner: Benutzername und Passwort, je eine Zeile.
pub const AUTH_FILE: &str = "auth.txt";

/// Der laufende OpenVPN-Prozess (kaskade startet ihn selbst, im normalen Netz) und wann zuletzt
/// etwas vom Server kam – das Gegenstück zum WireGuard-Handshake.
struct OpenVpn {
    child: Child,
    status: PathBuf,
    rx: u64,
    rx_at: Instant,
}
static OPENVPN: Mutex<Option<OpenVpn>> = Mutex::new(None);

fn openvpn_lock() -> std::sync::MutexGuard<'static, Option<OpenVpn>> {
    OPENVPN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Art des VPN, erkannt am Inhalt der Config.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VpnKind {
    #[default]
    WireGuard,
    /// WireGuard mit Verschleierung (Jc, S1, H1 …): amneziawg-tools und das Kernel-Modul amneziawg.
    AmneziaWg,
    OpenVpn,
}

impl VpnKind {
    /// Kurzname für die Liste; WireGuard ist der Normalfall und bleibt ohne.
    pub fn label(self) -> Option<&'static str> {
        match self {
            VpnKind::WireGuard => None,
            VpnKind::AmneziaWg => Some("AmneziaWG"),
            VpnKind::OpenVpn => Some("OpenVPN"),
        }
    }

    /// Werkzeug für setconf und show.
    pub fn tool(self) -> &'static str {
        if self == VpnKind::AmneziaWg {
            "awg"
        } else {
            "wg"
        }
    }
}

#[derive(Clone, Debug)]
pub struct VpnConfig {
    pub provider: String,
    pub name: String,
    pub country: Option<&'static str>,
    pub path: PathBuf,
    pub kind: VpnKind,
}

/// Hinweis zu einer Config oder zu einem Anbieter-Ordner. Im Text stehen `%A` für den Anbieter und
/// `%N` für den Namen der Config: So kann `kaskade --doctor` ihn ohne diese Namen zeigen.
#[derive(Clone, Debug, PartialEq)]
pub struct Warning {
    pub provider: String,
    /// None: gilt für den ganzen Ordner.
    pub name: Option<String>,
    text: String,
}

impl Warning {
    /// Nur der Hinweis, mit `…` statt der Namen.
    pub fn anonymous(&self) -> String {
        self.text.replace("%A", "…").replace("%N", "…")
    }
}

impl std::fmt::Display for Warning {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let name = self.name.as_deref().unwrap_or("");
        let text = self.text.replace("%N", name).replace("%A", &self.provider);
        match &self.name {
            Some(n) => write!(f, "{}/{n}: {text}", self.provider),
            None => write!(f, "{}: {text}", self.provider),
        }
    }
}

/// Was kaskade aus einer WireGuard-Config wissen muss.
#[derive(Debug, Default, PartialEq)]
pub struct ConfInfo {
    pub has_key: bool,
    pub endpoint: Option<String>,
    /// Erster Kommentar im `[Peer]`-Abschnitt. Proton schreibt dort den Server hin (`# NL-FREE#12`).
    pub peer_label: Option<String>,
    pub has_dns: bool,
    /// DNS-Server des Anbieters im Tunnel (nur IP-Adressen, keine Suchdomänen).
    pub dns: Vec<String>,
    /// Tunnel-Adressen (`Address = 10.2.0.2/32, 2a07:…/128`).
    pub addresses: Vec<String>,
    pub mtu: Option<String>,
    /// Geht der ganze IPv4-Verkehr durch den Tunnel? Sonst käme Tor nicht zu allen Relays.
    pub full_tunnel: bool,
    /// PreUp/PostUp/PreDown/PostDown: wg-quick-Befehle, die kaskade nicht ausführt.
    pub scripts: bool,
    /// AmneziaWG-Optionen (Jc, Jmin, Jmax, S1–S4, H1–H4, I1–I5) im `[Interface]`-Abschnitt.
    pub amnezia: bool,
}

/// Optionen, an denen AmneziaWG zu erkennen ist.
const AWG_KEYS: [&str; 16] = ["jc", "jmin", "jmax", "s1", "s2", "s3", "s4", "h1", "h2", "h3", "h4", "i1", "i2", "i3", "i4", "i5"];

/// Optionen nur für wg-quick; `wg setconf` bzw. `awg setconf` kennen sie nicht.
const WG_QUICK_ONLY: [&str; 9] = ["address", "dns", "mtu", "table", "preup", "postup", "predown", "postdown", "saveconfig"];

pub fn inspect(text: &str) -> ConfInfo {
    let mut info = ConfInfo::default();
    let mut section = String::new();
    let (mut low_half, mut high_half) = (false, false);
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line.to_ascii_lowercase();
            continue;
        }
        if let Some(comment) = line.strip_prefix('#') {
            let c = comment.trim();
            // "# Bouncing = 1" u. ä. sind Optionen, kein Servername.
            if section == "[peer]" && info.peer_label.is_none() && !c.is_empty() && !c.contains('=') {
                info.peer_label = Some(c.to_string());
            }
            continue;
        }
        let Some((key, val)) = line.split_once('=') else { continue };
        let (key, val) = (key.trim().to_ascii_lowercase(), val.trim());
        match (section.as_str(), key.as_str()) {
            ("[interface]", "privatekey") => info.has_key = !val.is_empty(),
            ("[interface]", "dns") => {
                info.has_dns = true;
                info.dns.extend(
                    val.split(',').map(str::trim).filter(|d| d.parse::<std::net::IpAddr>().is_ok()).map(String::from),
                );
            }
            ("[interface]", "address") => {
                info.addresses.extend(val.split(',').map(str::trim).filter(|a| !a.is_empty()).map(String::from))
            }
            ("[interface]", "mtu") => info.mtu = Some(val.to_string()),
            ("[interface]", "preup" | "postup" | "predown" | "postdown") => info.scripts = true,
            ("[interface]", k) if AWG_KEYS.contains(&k) => info.amnezia = true,
            ("[peer]", "endpoint") => info.endpoint = Some(val.to_string()),
            ("[peer]", "allowedips") => {
                for net in val.split(',').map(str::trim) {
                    match net {
                        "0.0.0.0/0" => info.full_tunnel = true,
                        "0.0.0.0/1" => low_half = true,
                        "128.0.0.0/1" => high_half = true,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    info.full_tunnel |= low_half && high_half;
    info
}

/// `1.2.3.4:51820` → 1.2.3.4. Hostnamen und IPv6 bleiben außen vor.
fn endpoint_v4(ep: &str) -> Option<Ipv4Addr> {
    ep.rsplit_once(':')?.0.trim().parse().ok()
}

/// Tors GeoIP-Format: `von,bis,CC` mit IPv4-Adressen als Zahl, aufsteigend sortiert.
struct GeoDb(Vec<(u32, u32, [u8; 2])>);

impl GeoDb {
    fn parse(text: &str) -> Self {
        let mut v: Vec<(u32, u32, [u8; 2])> = text
            .lines()
            .filter_map(|l| {
                let mut it = l.split(',');
                let lo = it.next()?.trim().parse().ok()?;
                let hi = it.next()?.trim().parse().ok()?;
                let cc: [u8; 2] = it.next()?.trim().as_bytes().try_into().ok()?;
                Some((lo, hi, cc))
            })
            .collect();
        v.sort_unstable_by_key(|e| e.0);
        GeoDb(v)
    }

    fn lookup(&self, ip: Ipv4Addr) -> Option<&'static str> {
        let ip = u32::from(ip);
        let i = self.0.partition_point(|e| e.0 <= ip).checked_sub(1)?;
        let (lo, hi, cc) = self.0[i];
        if lo <= ip && ip <= hi {
            countries::normalize(std::str::from_utf8(&cc).ok()?)
        } else {
            None
        }
    }
}

/// Was kaskade aus einer OpenVPN-Config wissen muss.
#[derive(Debug, Default, PartialEq)]
pub struct OvpnInfo {
    /// Server aus `remote` (Name oder IP), in der Reihenfolge der Config.
    pub remotes: Vec<String>,
    /// `client` oder `tls-client`: eine Config für die Gegenseite taugt nicht.
    pub client: bool,
    /// `dev tap`: Ethernet statt IP, das kann kaskade nicht in den Namespace legen.
    pub tap: bool,
    /// `auth-user-pass`: None = keine Anmeldung, Some(None) = ohne Datei (kaskade nimmt auth.txt),
    /// Some(Some(f)) = Datei aus der Config.
    pub auth: Option<Option<String>>,
    /// Zugangsdaten direkt in der Config (`<auth-user-pass>`).
    pub inline_auth: bool,
    /// Privater Schlüssel direkt in der Config (`<key>`).
    pub inline_key: bool,
    /// Befehle, die OpenVPN ausführen würde (up, down, …); kaskade lässt sie weg.
    pub scripts: bool,
}

/// Optionen, die kaskade aus der Kopie für OpenVPN entfernt: Befehle und Plugins (laufen sonst
/// als root), weitere Config-Dateien (`config` brächte all das durch die Hintertür zurück),
/// Bibliotheken (`engine`, `providers`, `pkcs11-providers`), Dateien, die OpenVPN als root
/// schreiben würde, Einstellungen, die kaskade selbst setzt, und alles, was am System etwas ändern würde.
const OVPN_DROP: [&str; 43] = [
    "up", "down", "route-up", "route-pre-down", "ipchange", "tls-verify", "auth-user-pass-verify", "client-connect",
    "client-disconnect", "learn-address", "plugin", "iproute", "script-security", "up-restart", "down-pre", "user",
    "group", "daemon", "log", "log-append", "writepid", "cd", "chroot", "dev", "dev-type", "dev-node", "status",
    "status-version", "management", "auth-user-pass", "syslog", "persist-tun", "disable-dco", "block-outside-dns",
    "register-dns", "verb", "config", "engine", "providers", "pkcs11-providers", "replay-persist", "tmp-dir",
    "setenv",
];
const OVPN_SCRIPTS: [&str; 11] = [
    "up", "down", "route-up", "route-pre-down", "ipchange", "tls-verify", "auth-user-pass-verify", "client-connect",
    "client-disconnect", "learn-address", "plugin",
];

/// Geht eine Zeile in einen eingebetteten Block (`<ca>` … `</ca>`)? Liefert dessen Namen.
fn block_start(line: &str) -> Option<&str> {
    let name = line.strip_prefix('<')?.strip_suffix('>')?;
    (!name.starts_with('/') && !name.is_empty()).then_some(name)
}

/// Option einer Zeile (ohne „--“, klein) und der Rest.
fn ovpn_option(line: &str) -> Option<(String, &str)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
        return None;
    }
    let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    Some((word.trim_start_matches("--").to_ascii_lowercase(), rest.trim()))
}

pub fn inspect_ovpn(text: &str) -> OvpnInfo {
    let mut info = OvpnInfo::default();
    let mut block: Option<String> = None;
    for line in text.lines().map(str::trim) {
        if let Some(b) = &block {
            if line.eq_ignore_ascii_case(&format!("</{b}>")) {
                block = None;
            } else if b == "connection" {
                // Ein <connection>-Block ist ein Server samt Protokoll und Port.
                if let Some(("remote", rest)) = ovpn_option(line).as_ref().map(|(o, r)| (o.as_str(), *r)) {
                    info.remotes.extend(rest.split_whitespace().next().map(String::from));
                }
            }
            continue;
        }
        if let Some(b) = block_start(line) {
            let b = b.to_ascii_lowercase();
            info.inline_auth |= b == "auth-user-pass";
            info.inline_key |= b == "key";
            block = Some(b);
            continue;
        }
        let Some((opt, rest)) = ovpn_option(line) else { continue };
        let first = rest.split_whitespace().next();
        match opt.as_str() {
            "remote" => info.remotes.extend(first.map(String::from)),
            "client" | "tls-client" => info.client = true,
            "dev" => info.tap |= first.is_some_and(|d| d.starts_with("tap")),
            "dev-type" => info.tap |= first == Some("tap"),
            "auth-user-pass" => info.auth = Some(first.map(String::from)),
            o if OVPN_SCRIPTS.contains(&o) => info.scripts = true,
            _ => {}
        }
    }
    info
}

/// Kopie der Config für OpenVPN ohne Befehle und ohne das, was kaskade selbst setzt.
/// Eingebettete Blöcke (Zertifikate, Schlüssel) bleiben, wie sie sind.
fn ovpn_sanitized(text: &str) -> String {
    // Ohne Kernel-Beschleunigung (DCO, ab OpenVPN 2.6) ist kas0 ein gewöhnliches tun-Gerät, das
    // sich in den Namespace verschieben lässt. Ältere Versionen kennen die Option nicht.
    let mut out = String::from("# kaskade: bereinigte Kopie\nignore-unknown-option disable-dco\ndisable-dco\n");
    let mut block: Option<String> = None;
    for line in text.lines() {
        let t = line.trim();
        if let Some(b) = &block {
            out.push_str(line);
            out.push('\n');
            if t.eq_ignore_ascii_case(&format!("</{b}>")) {
                block = None;
            }
            continue;
        }
        if let Some(b) = block_start(t) {
            block = Some(b.to_ascii_lowercase());
            out.push_str(line);
            out.push('\n');
            continue;
        }
        let Some((opt, _)) = ovpn_option(t) else { continue };
        if !OVPN_DROP.contains(&opt.as_str()) {
            out.push_str(t);
            out.push('\n');
        }
    }
    out
}

/// Skript, das OpenVPN aufruft, sobald das tun-Gerät steht (auch nach einem Neustart der
/// Verbindung): Gerät in den Namespace, dort Adressen, MTU und die einzige Route setzen.
/// OpenVPN übergibt alles in Umgebungsvariablen (siehe „Environmental Variables“ in man openvpn).
fn up_script(run_dir: &Path) -> String {
    let run = run_dir.to_string_lossy().replace('\'', "");
    format!(
        r#"#!/bin/sh
# Von kaskade geschrieben: schiebt OpenVPNs tun-Gerät in den Namespace {NETNS}, in dem nur Tor läuft.
PATH=/usr/local/sbin:/usr/sbin:/sbin:/usr/local/bin:/usr/bin:/bin
ns={NETNS}
run='{run}'
ip -n "$ns" link show "$dev" >/dev/null 2>&1 || ip link set dev "$dev" netns "$ns" || exit 1
ip -n "$ns" link set lo up
ip -n "$ns" addr flush dev "$dev"
if [ -n "$ifconfig_netmask" ]; then
    ip -n "$ns" addr add "$ifconfig_local/$ifconfig_netmask" dev "$dev" || exit 1
else
    ip -n "$ns" addr add "$ifconfig_local" peer "$ifconfig_remote" dev "$dev" || exit 1
fi
if [ -n "$ifconfig_ipv6_local" ]; then
    ip -n "$ns" -6 addr add "$ifconfig_ipv6_local/$ifconfig_ipv6_netbits" dev "$dev" nodad
fi
ip -n "$ns" link set dev "$dev" mtu "${{tun_mtu:-1500}}" up || exit 1
ip -n "$ns" -4 route replace default dev "$dev" || exit 1
if [ -n "$ifconfig_ipv6_local" ]; then
    ip -n "$ns" -6 route replace default dev "$dev"
fi
env | sed -n 's/^foreign_option_[0-9]*=dhcp-option DNS \([0-9.]*\)$/\1/p' > "$run/openvpn.dns"
touch "$run/openvpn.up"
"#
    )
}

/// Aufruf von OpenVPN: die bereinigte Kopie, Pfade relativ zum Ordner der Config, kein eigenes
/// ifconfig/route (das macht das Skript im Namespace), Protokoll und PID in `run_dir`.
fn openvpn_args(conf: &Path, dir: &Path, script: &Path, run_dir: &Path, auth: Option<&Path>) -> Vec<String> {
    let s = |p: &Path| p.to_string_lossy().into_owned();
    // --cd zuerst: OpenVPN wechselt das Verzeichnis schon beim Lesen der Optionen.
    let mut a: Vec<String> = vec![
        "--cd".into(),
        s(dir),
        "--config".into(),
        s(conf),
        "--dev".into(),
        IFACE.into(),
        "--dev-type".into(),
        "tun".into(),
        "--ifconfig-noexec".into(),
        "--route-noexec".into(),
        "--script-security".into(),
        "2".into(),
        "--up".into(),
        s(script),
        "--up-restart".into(),
        // Bei einem Neustart der Verbindung bleibt kas0 im Namespace: Tor bleibt dann ohne Weg
        // nach draußen, statt kurz gar kein Gerät zu haben.
        "--persist-tun".into(),
        "--status".into(),
        s(&run_dir.join("openvpn.status")),
        "10".into(),
        "--writepid".into(),
        s(&run_dir.join("openvpn.pid")),
        "--log".into(),
        s(&run_dir.join("openvpn.log")),
        "--verb".into(),
        "3".into(),
        "--auth-nocache".into(),
    ];
    if let Some(f) = auth {
        a.extend(["--auth-user-pass".into(), s(f)]);
    }
    a
}

/// Zugangsdaten: die Datei aus der Config (relativ zum Ordner) oder auth.txt des Anbieters.
fn ovpn_auth(cfg: &VpnConfig, info: &OvpnInfo) -> Result<Option<PathBuf>, String> {
    let dir = cfg.path.parent().unwrap_or(Path::new("."));
    match &info.auth {
        None => Ok(None),
        Some(_) if info.inline_auth => Ok(None),
        Some(Some(f)) => Ok(Some(dir.join(f))),
        Some(None) => {
            let f = dir.join(AUTH_FILE);
            if f.is_file() {
                Ok(Some(f))
            } else {
                let p = f.display();
                Err(tf!(
                    "{}: braucht Benutzername und Passwort – in {p} schreiben (zwei Zeilen, chmod 600).",
                    "{}: needs a user name and password – put them in {p} (two lines, chmod 600).",
                    cfg.name; p
                ))
            }
        }
    }
}

/// Endung .ovpn, oder eine .conf ohne `[Interface]`, aber mit `remote`.
fn is_openvpn(path: &Path, text: &str) -> bool {
    path.extension().is_some_and(|e| e == "ovpn")
        || (!text.to_ascii_lowercase().contains("[interface]")
            && text.lines().filter_map(ovpn_option).any(|(o, _)| o == "remote"))
}

/// Erwartet `<dir>/<provider>/*.conf` (WireGuard, AmneziaWG) oder `*.ovpn` (OpenVPN), z. B.
/// `mullvad/de-fra-wg-001.conf`, `proton/DE-FREE-12.conf`, `proton/de.protonvpn.udp.ovpn`.
pub fn discover(dir: &Path) -> (Vec<String>, Vec<VpnConfig>, Vec<Warning>) {
    discover_with(dir, Path::new(GEOIP_PATH))
}

fn discover_with(dir: &Path, geoip: &Path) -> (Vec<String>, Vec<VpnConfig>, Vec<Warning>) {
    let mut providers = Vec::new();
    let mut configs = Vec::new();
    let mut warnings = Vec::new();
    // Kein Ordner = kein VPN eingerichtet. Das ist erlaubt, also keine Warnung.
    let Ok(entries) = fs::read_dir(dir) else {
        return (providers, configs, warnings);
    };
    // Die GeoIP-Datei ist ~10 MB groß: nur laden, wenn ein Land anders nicht erkennbar ist.
    let mut geo: Option<Option<GeoDb>> = None;
    let mut subdirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    subdirs.sort();
    for sub in subdirs {
        let provider = sub.file_name().unwrap().to_string_lossy().to_string();
        let mut files: Vec<PathBuf> = fs::read_dir(&sub)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "conf" || e == "ovpn"))
            .collect();
        files.sort();
        let before = configs.len();
        let mut warn = |name: Option<&str>, text: String| {
            warnings.push(Warning { provider: provider.clone(), name: name.map(String::from), text });
        };
        // Hinweise zu OpenVPN nur einmal je Anbieter, nicht für jeden der oft hundert Server.
        let (mut auth_missing, mut ovpn_scripts, mut ovpn_open) = (false, false, false);
        for f in files {
            let name = f.file_stem().unwrap().to_string_lossy().to_string();
            let text = match fs::read_to_string(&f) {
                Ok(t) => t,
                Err(e) => {
                    warn(Some(&name), tf!("nicht lesbar ({e})", "not readable ({e})"; e));
                    continue;
                }
            };
            if is_openvpn(&f, &text) {
                let info = inspect_ovpn(&text);
                if info.remotes.is_empty() || !info.client {
                    warn(
                        Some(&name),
                        t!(
                            "keine OpenVPN-Client-Config (client oder remote fehlt) – übersprungen",
                            "not an OpenVPN client config (client or remote missing) – skipped"
                        )
                        .into(),
                    );
                    continue;
                }
                if info.tap {
                    warn(
                        Some(&name),
                        t!(
                            "„dev tap“ geht nicht, nur tun – übersprungen",
                            "“dev tap” is not supported, only tun – skipped"
                        )
                        .into(),
                    );
                    continue;
                }
                auth_missing |= info.auth == Some(None) && !info.inline_auth && !sub.join(AUTH_FILE).is_file();
                ovpn_scripts |= info.scripts;
                ovpn_open |= (info.inline_key || info.inline_auth)
                    && fs::metadata(&f).is_ok_and(|m| crate::sys::others_can_access(&m));
                // Dateiname > Standort der Server-IP > Ländercode im Servernamen (de.example.net).
                let country = countries::from_filename(&name)
                    .or_else(|| {
                        let ip = info.remotes.iter().find_map(|r| r.parse::<Ipv4Addr>().ok())?;
                        let db = geo.get_or_insert_with(|| fs::read_to_string(geoip).ok().map(|t| GeoDb::parse(&t)));
                        db.as_ref()?.lookup(ip)
                    })
                    .or_else(|| info.remotes.iter().find_map(|r| countries::from_filename(r.split('.').next()?)));
                if country.is_none() {
                    warn(
                        Some(&name),
                        t!(
                            "Land nicht erkannt – Ländercode in den Dateinamen schreiben (z. B. DE-%N.ovpn)",
                            "country not recognised – put the country code in the file name (e.g. DE-%N.ovpn)"
                        )
                        .into(),
                    );
                }
                configs.push(VpnConfig { provider: provider.clone(), name, country, path: f, kind: VpnKind::OpenVpn });
                continue;
            }
            let info = inspect(&text);
            if !info.has_key || info.endpoint.is_none() || info.addresses.is_empty() {
                warn(
                    Some(&name),
                    t!(
                        "keine vollständige WireGuard-Config (PrivateKey, Address oder Endpoint fehlt) – übersprungen",
                        "not a complete WireGuard config (PrivateKey, Address or Endpoint missing) – skipped"
                    )
                    .into(),
                );
                continue;
            }
            if !info.full_tunnel {
                warn(
                    Some(&name),
                    t!(
                        "AllowedIPs ohne 0.0.0.0/0 – Tor käme nicht zu allen Relays, Config übersprungen",
                        "AllowedIPs without 0.0.0.0/0 – Tor could not reach all relays, config skipped"
                    )
                    .into(),
                );
                continue;
            }
            if fs::metadata(&f).is_ok_and(|m| crate::sys::others_can_access(&m)) {
                warn(
                    Some(&name),
                    t!(
                        "für andere lesbar (enthält den Private Key) → chmod 600 %A/%N.conf",
                        "readable by others (contains the private key) → chmod 600 %A/%N.conf"
                    )
                    .into(),
                );
            }
            if info.scripts {
                warn(
                    Some(&name),
                    t!(
                        "PreUp/PostUp-Befehle werden ignoriert (kaskade nutzt wg-quick nicht)",
                        "PreUp/PostUp commands are ignored (kaskade does not use wg-quick)"
                    )
                    .into(),
                );
            }
            // Servername in der Config > Dateiname > Standort der Server-IP.
            let country = info
                .peer_label
                .as_deref()
                .and_then(countries::upper_code)
                .or_else(|| countries::from_filename(&name))
                .or_else(|| {
                    let ip = info.endpoint.as_deref().and_then(endpoint_v4)?;
                    let db = geo.get_or_insert_with(|| fs::read_to_string(geoip).ok().map(|t| GeoDb::parse(&t)));
                    db.as_ref()?.lookup(ip)
                });
            if country.is_none() {
                warn(
                    Some(&name),
                    t!(
                        "Land nicht erkannt – Ländercode in den Dateinamen schreiben (z. B. DE-%N.conf)",
                        "country not recognised – put the country code in the file name (e.g. DE-%N.conf)"
                    )
                    .into(),
                );
            }
            let kind = if info.amnezia { VpnKind::AmneziaWg } else { VpnKind::WireGuard };
            configs.push(VpnConfig { provider: provider.clone(), name, country, path: f, kind });
        }
        if auth_missing {
            warn(
                None,
                tf!(
                    "OpenVPN braucht Benutzername und Passwort – in %A/{AUTH_FILE} schreiben (zwei Zeilen, chmod 600)",
                    "OpenVPN needs a user name and password – put them in %A/{AUTH_FILE} (two lines, chmod 600)"; AUTH_FILE
                ),
            );
        }
        let auth = sub.join(AUTH_FILE);
        if fs::metadata(&auth).is_ok_and(|m| crate::sys::others_can_access(&m)) || ovpn_open {
            warn(
                None,
                t!(
                    "Zugangsdaten bzw. Schlüssel sind für andere lesbar → chmod 600 %A/*",
                    "credentials or keys are readable by others → chmod 600 %A/*"
                )
                .into(),
            );
        }
        if ovpn_scripts {
            warn(
                None,
                t!(
                    "up/down-Befehle in den OpenVPN-Configs werden ignoriert (kaskade richtet das Netz selbst ein)",
                    "up/down commands in the OpenVPN configs are ignored (kaskade sets up the network itself)"
                )
                .into(),
            );
        }
        if configs.len() > before {
            providers.push(provider);
        }
    }
    (providers, configs, warnings)
}

/// Läuft das VPN? `kas0` liegt im Namespace, nicht im normalen Netz.
pub fn is_up() -> bool {
    sys("ip").args(["-n", NETNS, "link", "show", IFACE]).output().is_ok_and(|o| o.status.success())
}

/// Kann der laufende Kernel diese Art VPN? Ohne root nur nach den Listen der Module, `Err` nennt den Grund.
pub fn kernel_support(kind: VpnKind) -> Result<(), String> {
    let release = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    kernel_support_in(kind, Path::new("/"), release.trim())
}

fn kernel_support_in(kind: VpnKind, root: &Path, release: &str) -> Result<(), String> {
    let module = match kind {
        VpnKind::WireGuard => "wireguard",
        VpnKind::AmneziaWg => "amneziawg",
        VpnKind::OpenVpn => "tun",
    };
    // Geladen oder fest eingebaut: dann gibt es /sys/module/<name>; tun zeigt sich auch als Gerät.
    if root.join("sys/module").join(module).exists() || (module == "tun" && root.join("dev/net/tun").exists()) {
        return Ok(());
    }
    let dir = root.join("lib/modules").join(release);
    if !dir.is_dir() {
        return Err(t!(
            "die Module des laufenden Kernels fehlen – nach einem Kernel-Update neu starten",
            "the modules of the running kernel are missing – restart after a kernel update"
        )
        .into());
    }
    let listed = ["modules.builtin", "modules.dep"].iter().any(|f| {
        // „kernel/drivers/net/wireguard/wireguard.ko.xz: kernel/…“
        fs::read_to_string(dir.join(f))
            .is_ok_and(|t| t.lines().any(|l| l.split(':').next().unwrap_or(l).contains(&format!("/{module}.ko"))))
    });
    if listed {
        Ok(())
    } else {
        Err(tf!("dem Kernel fehlt das Modul {module}", "the kernel lacks the {module} module"; module))
    }
}

/// Probe für `--doctor` als root: legt kurz einen eigenen Namespace mit einem Interface dieser Art an
/// und entfernt beides wieder. Ein laufendes kaskade (Namespace `kaskade`) stört das nicht.
pub fn probe(kind: VpnKind) -> Result<(), String> {
    const NS: &str = "kaskade-doctor";
    let del = || {
        let _ = sys("ip").args(["netns", "del", NS]).output();
    };
    del();
    run("ip", &["netns", "add", NS])?;
    let link = match kind {
        VpnKind::WireGuard => vec!["link", "add", IFACE, "type", "wireguard"],
        VpnKind::AmneziaWg => vec!["link", "add", IFACE, "type", "amneziawg"],
        VpnKind::OpenVpn => vec!["tuntap", "add", "dev", IFACE, "mode", "tun"],
    };
    let res = run("ip", &[vec!["-n", NS], link].concat());
    del();
    res
}

/// Liegt das Programm im PATH oder in einem sbin-Ordner?
pub fn has_program(name: &str) -> bool {
    sbin_path().split(':').any(|d| Path::new(d).join(name).is_file())
}

/// PATH plus sbin-Ordner: `ip` und `wg` liegen je nach System in sbin. Unter sudo ist das im
/// PATH, nach einem einfachen `su` oft nicht.
fn sbin_path() -> String {
    let mut path = std::env::var("PATH").unwrap_or_default();
    for d in ["/usr/local/sbin", "/usr/sbin", "/sbin", "/usr/bin", "/bin"] {
        if !path.split(':').any(|p| p == d) {
            if !path.is_empty() {
                path.push(':');
            }
            path.push_str(d);
        }
    }
    path
}

/// Befehl mit vollständigem PATH.
pub fn sys(program: &str) -> Command {
    let mut c = Command::new(program);
    c.env("PATH", sbin_path());
    c
}

/// Macht aus einer wg-quick-Config eine für `wg setconf`: ohne Address, DNS, MTU, Table und
/// Befehle, dafür mit PersistentKeepalive. Der Keepalive stößt den Handshake sofort an und hält
/// die Verbindung durch NAT-Router offen. Für AmneziaWG (`awg setconf`) bleiben alle übrigen
/// Optionen stehen, auch die Verschleierung, deren Liste mit den Versionen wächst.
fn wg_conf(text: &str, amnezia: bool) -> String {
    const KEEP: [&str; 8] =
        ["privatekey", "listenport", "fwmark", "publickey", "presharedkey", "allowedips", "endpoint", "persistentkeepalive"];
    let mut out = String::new();
    let (mut in_peer, mut keepalive) = (false, false);
    let close = |out: &mut String, in_peer: bool, keepalive: bool| {
        if in_peer && !keepalive {
            out.push_str("PersistentKeepalive = 25\n");
        }
    };
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            close(&mut out, in_peer, keepalive);
            in_peer = line.eq_ignore_ascii_case("[peer]");
            keepalive = false;
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        let Some((key, val)) = line.split_once('=') else { continue };
        let key = key.trim().to_ascii_lowercase();
        // „0“/„off“ hieße: kein Keepalive, dann käme der Handshake erst mit echtem Verkehr.
        if key == "persistentkeepalive" && matches!(val.trim(), "0" | "off") {
            continue;
        }
        let keep = if amnezia { !WG_QUICK_ONLY.contains(&key.as_str()) } else { KEEP.contains(&key.as_str()) };
        if keep {
            keepalive |= key == "persistentkeepalive";
            out.push_str(line);
            out.push('\n');
        }
    }
    close(&mut out, in_peer, keepalive);
    out
}

/// Baut das VPN nur für Tor auf und wartet auf den ersten Handshake. Gibt Hinweise fürs Log zurück.
///
/// Das Interface entsteht im normalen Netz, dort bleibt sein UDP-Socket zum VPN-Server. Danach
/// wandert es in den Namespace und wird dort zur einzigen Route. Am System ändert sich nichts:
/// keine Routing-Regeln, kein DNS, keine Firewall.
pub fn up(cfg: &VpnConfig, run_dir: &Path) -> Result<Vec<String>, String> {
    down(run_dir);
    if cfg.kind == VpnKind::OpenVpn {
        return up_openvpn(cfg, run_dir);
    }
    let text = fs::read_to_string(&cfg.path).map_err(|e| format!("{}: {e}", cfg.path.display()))?;
    let info = inspect(&text);
    if !info.full_tunnel {
        let n = &cfg.name;
        return Err(tf!("{n}: AllowedIPs ohne 0.0.0.0/0 – Tor käme nicht zu allen Relays.", "{n}: AllowedIPs without 0.0.0.0/0 – Tor could not reach all relays."; n));
    }
    if info.addresses.is_empty() {
        let n = &cfg.name;
        return Err(tf!("{n}: keine Address in der Config.", "{n}: no Address in the config."; n));
    }

    let conf = run_dir.join(format!("{IFACE}.wg"));
    let _ = fs::remove_file(&conf);
    crate::sys::create_mode(fs::OpenOptions::new().write(true).create_new(true), 0o600)
        .open(&conf)
        .and_then(|mut f| f.write_all(wg_conf(&text, info.amnezia).as_bytes()))
        .map_err(|e| format!("{}: {e}", conf.display()))?;
    let res = setup(&info, &conf, cfg.kind);
    // Der Schlüssel steckt jetzt im Kernel, die Datei wird nicht mehr gebraucht.
    let _ = fs::remove_file(&conf);
    if let Err(e) = res {
        down(run_dir);
        return Err(e);
    }
    let mut notes = Vec::new();
    // DNS im Namespace: Tor selbst braucht keins, aber Snowflake & Co. lösen Namen auf.
    if let Err(e) = write_netns_resolv(&info.dns) {
        notes.push(tf!(
            "DNS im VPN-Namespace nicht gesetzt ({e}) – Snowflake-Bridges gehen dann nicht.",
            "DNS in the VPN namespace not set ({e}) – Snowflake bridges will not work."; e
        ));
    }

    match wait_handshake(cfg.kind.tool(), HANDSHAKE_TIMEOUT) {
        Some(t) => {
            let s = crate::i18n::decimal(t.as_secs_f64(), 1);
            notes.insert(0, tf!("Handshake mit dem VPN-Server nach {s} s", "Handshake with the VPN server after {s} s"; s));
            Ok(notes)
        }
        None => {
            down(run_dir);
            Err(tf!(
                "Keine Antwort vom VPN-Server {} (kein Handshake nach {} s). Server überlastet, \
                 Config gelöscht oder UDP blockiert? Anderen Server wählen.",
                "No answer from VPN server {} (no handshake after {} s). Server overloaded, \
                 config deleted or UDP blocked? Pick another server.",
                info.endpoint.unwrap_or_default(),
                HANDSHAKE_TIMEOUT.as_secs()
            ))
        }
    }
}

fn setup(info: &ConfInfo, conf: &Path, kind: VpnKind) -> Result<(), String> {
    let conf = conf.to_string_lossy();
    let ns = |args: &[&str]| {
        let mut a = vec!["-n", NETNS];
        a.extend_from_slice(args);
        run("ip", &a)
    };
    run("ip", &["netns", "add", NETNS])?;
    if kind == VpnKind::AmneziaWg {
        // Wie awg-quick, aber nur mit dem Kernel-Modul: ob die Userspace-Variante amneziawg-go
        // es verträgt, dass ihr Interface in einen anderen Namespace wandert, ist ungeprüft.
        run("ip", &["link", "add", IFACE, "type", "amneziawg"]).map_err(|e| {
            tf!(
                "{e}\nAmneziaWG braucht das Kernel-Modul amneziawg (Paket amneziawg bzw. amneziawg-dkms) und amneziawg-tools.",
                "{e}\nAmneziaWG needs the amneziawg kernel module (package amneziawg or amneziawg-dkms) and amneziawg-tools."; e
            )
        })?;
    } else {
        run("ip", &["link", "add", IFACE, "type", "wireguard"])?;
    }
    run(kind.tool(), &["setconf", IFACE, &conf])?;
    run("ip", &["link", "set", IFACE, "netns", NETNS])?;
    ns(&["link", "set", "lo", "up"])?;
    for a in &info.addresses {
        ns(&["address", "add", a, "dev", IFACE])?;
    }
    ns(&["link", "set", IFACE, "mtu", info.mtu.as_deref().unwrap_or("1420"), "up"])?;
    ns(&["-4", "route", "add", "default", "dev", IFACE])?;
    if info.addresses.iter().any(|a| a.contains(':')) {
        ns(&["-6", "route", "add", "default", "dev", IFACE])?;
    }
    Ok(())
}

/// Datei mit festen Rechten schreiben (auch wenn es sie schon gibt).
fn write_mode(path: &Path, content: &str, mode: u32) -> Result<(), String> {
    crate::sys::create_mode(fs::OpenOptions::new().write(true).create(true).truncate(true), mode)
        .open(path)
        .and_then(|mut f| {
            crate::sys::set_file_mode(&f, mode)?;
            f.write_all(content.as_bytes())
        })
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// OpenVPN starten: Namespace anlegen, bereinigte Config und Skript nach `run_dir`, OpenVPN im
/// normalen Netz starten und warten, bis das Skript das tun-Gerät in den Namespace gelegt hat.
fn up_openvpn(cfg: &VpnConfig, run_dir: &Path) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(&cfg.path).map_err(|e| format!("{}: {e}", cfg.path.display()))?;
    let info = inspect_ovpn(&text);
    if info.remotes.is_empty() || !info.client || info.tap {
        let n = &cfg.name;
        return Err(tf!(
            "{n}: keine passende OpenVPN-Client-Config (remote, client, dev tun).",
            "{n}: not a usable OpenVPN client config (remote, client, dev tun)."; n
        ));
    }
    let auth = ovpn_auth(cfg, &info)?;
    let dir = cfg.path.parent().unwrap_or(Path::new("/")).to_path_buf();
    let conf = run_dir.join("openvpn.conf");
    let script = run_dir.join("openvpn-up.sh");
    for f in ["openvpn.up", "openvpn.dns", "openvpn.log", "openvpn.pid", "openvpn.status"] {
        let _ = fs::remove_file(run_dir.join(f));
    }
    write_mode(&conf, &ovpn_sanitized(&text), 0o600)?;
    write_mode(&script, &up_script(run_dir), 0o700)?;
    run("ip", &["netns", "add", NETNS])?;
    let child = sys("openvpn")
        .args(openvpn_args(&conf, &dir, &script, run_dir, auth.as_deref()))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            down(run_dir);
            tf!("openvpn: {e} (Paket openvpn installiert?)", "openvpn: {e} (is the openvpn package installed?)"; e)
        })?;
    let status = run_dir.join("openvpn.status");
    *openvpn_lock() = Some(OpenVpn { child, status, rx: 0, rx_at: Instant::now() });

    let start = Instant::now();
    let marker = run_dir.join("openvpn.up");
    while !(marker.exists() && is_up()) {
        let failed = if !openvpn_alive() {
            Some(tf!("OpenVPN hat aufgegeben: {}", "OpenVPN gave up: {}", log_tail(run_dir)))
        } else if start.elapsed() > OPENVPN_TIMEOUT {
            Some(tf!(
                "Keine Verbindung zum OpenVPN-Server nach {} s ({}). Anderen Server wählen.",
                "No connection to the OpenVPN server after {} s ({}). Pick another server.",
                OPENVPN_TIMEOUT.as_secs(),
                log_tail(run_dir)
            ))
        } else {
            None
        };
        if let Some(e) = failed {
            down(run_dir);
            return Err(e);
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    if let Some(p) = openvpn_lock().as_mut() {
        p.rx_at = Instant::now();
    }
    let secs = crate::i18n::decimal(start.elapsed().as_secs_f64(), 1);
    let mut notes = vec![tf!("OpenVPN verbunden nach {secs} s", "OpenVPN connected after {secs} s"; secs)];
    let dns: Vec<String> = fs::read_to_string(run_dir.join("openvpn.dns"))
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect();
    if let Err(e) = write_netns_resolv(&dns) {
        notes.push(tf!(
            "DNS im VPN-Namespace nicht gesetzt ({e}) – Snowflake-Bridges gehen dann nicht.",
            "DNS in the VPN namespace not set ({e}) – Snowflake bridges will not work."; e
        ));
    }
    if info.scripts {
        notes.push(t!("up/down-Befehle aus der Config ignoriert.", "Ignored up/down commands from the config.").into());
    }
    Ok(notes)
}

/// Läuft der von kaskade gestartete OpenVPN-Prozess noch?
fn openvpn_alive() -> bool {
    openvpn_lock().as_mut().is_some_and(|p| matches!(p.child.try_wait(), Ok(None)))
}

/// Sekunden, seit OpenVPN zuletzt etwas vom Server empfangen hat (laut Statusdatei, die es alle
/// 10 s schreibt). Server schicken mindestens alle paar Sekunden einen Ping, Tor ohnehin Verkehr.
fn openvpn_age() -> Option<u64> {
    let mut g = openvpn_lock();
    let p = g.as_mut()?;
    if !matches!(p.child.try_wait(), Ok(None)) {
        return None;
    }
    let rx = fs::read_to_string(&p.status).ok().and_then(|t| status_rx(&t));
    if let Some(rx) = rx.filter(|&rx| rx != p.rx) {
        p.rx = rx;
        p.rx_at = Instant::now();
    }
    Some(p.rx_at.elapsed().as_secs())
}

/// „TCP/UDP read bytes“ aus der Statusdatei: alles, was bisher vom Server kam.
fn status_rx(text: &str) -> Option<u64> {
    text.lines().find_map(|l| l.trim().strip_prefix("TCP/UDP read bytes,"))?.trim().parse().ok()
}

/// Beendet OpenVPN: den eigenen Prozess oder, nach einem Absturz, den aus der PID-Datei.
/// Erst höflich (OpenVPN meldet sich beim Server ab), nach 3 s hart.
fn stop_openvpn(run_dir: &Path) {
    let mut child = openvpn_lock().take().map(|p| p.child);
    let pid = child.as_ref().map(Child::id).or_else(|| {
        let p: u32 = fs::read_to_string(run_dir.join("openvpn.pid")).ok()?.trim().parse().ok()?;
        // PIDs werden wiederverwendet: nur, wenn es wirklich OpenVPN ist.
        let comm = fs::read_to_string(format!("/proc/{p}/comm")).ok()?;
        (comm.trim() == "openvpn").then_some(p)
    });
    if let Some(pid) = pid {
        let pid_s = pid.to_string();
        let gone = |child: &mut Option<Child>| match child {
            Some(c) => !matches!(c.try_wait(), Ok(None)),
            None => !Path::new("/proc").join(&pid_s).exists(),
        };
        let _ = sys("kill").args(["-TERM", &pid.to_string()]).output();
        let start = Instant::now();
        while !gone(&mut child) && start.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(100));
        }
        if !gone(&mut child) {
            let _ = sys("kill").args(["-KILL", &pid.to_string()]).output();
        }
        if let Some(mut c) = child {
            let _ = c.wait();
        }
    }
    // Das Protokoll bleibt für die Fehlersuche; die Config enthält womöglich Schlüssel.
    for f in ["openvpn.pid", "openvpn.up", "openvpn.dns", "openvpn.conf", "openvpn-up.sh", "openvpn.status"] {
        let _ = fs::remove_file(run_dir.join(f));
    }
}

/// Die aussagekräftigste Zeile aus OpenVPNs Protokoll, ohne Zeitstempel.
fn log_tail(run_dir: &Path) -> String {
    let text = fs::read_to_string(run_dir.join("openvpn.log")).unwrap_or_default();
    last_ovpn_error(&text)
}

fn last_ovpn_error(log: &str) -> String {
    // Nach Aussagekraft: die letzte Zeile mit dem wichtigsten Stichwort. Meldungen wie
    // „SIGUSR1[soft,tls-error] received“ sagen nur, dass OpenVPN neu anfängt.
    const KEYS: [&str; 7] = ["AUTH_FAILED", "TLS Error", "Cannot", "ERROR", "Error", "error", "failed"];
    let lines: Vec<&str> = log.lines().map(str::trim).filter(|l| !l.is_empty() && !l.contains("SIGUSR1[")).collect();
    let found = KEYS.iter().find_map(|k| lines.iter().rev().find(|l| l.contains(k)));
    let Some(line) = found.or(lines.last()) else {
        return t!("kein Protokoll", "no log").into();
    };
    if line.contains("AUTH_FAILED") {
        return t!(
            "Anmeldung abgelehnt (AUTH_FAILED) – Benutzername und Passwort in auth.txt prüfen",
            "login refused (AUTH_FAILED) – check user name and password in auth.txt"
        )
        .into();
    }
    // „2026-12-16 18:40:01 TLS Error …“ bzw. „Wed Dec 16 18:40:01 2026 TLS Error …“
    let words: Vec<&str> = line.split_whitespace().collect();
    let skip = if words.first().is_some_and(|w| w.len() == 10 && w.as_bytes()[4] == b'-') {
        2
    } else if words.get(4).is_some_and(|w| w.len() == 4 && w.chars().all(|c| c.is_ascii_digit())) {
        5
    } else {
        0
    };
    words[skip.min(words.len())..].join(" ").chars().filter(|c| !c.is_control()).take(200).collect()
}

/// WireGuard meldet beim Einrichten immer Erfolg, auch wenn der Server nie antwortet. Erst der
/// Handshake (angestoßen vom Keepalive) zeigt, dass der Server uns kennt.
fn wait_handshake(tool: &str, timeout: Duration) -> Option<Duration> {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if latest_handshake(tool).is_some_and(|t| t > 0) {
            return Some(start.elapsed());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    None
}

/// Unix-Zeit des letzten Handshakes (0 = noch keiner).
fn latest_handshake(tool: &str) -> Option<u64> {
    let out = sys("ip")
        .args(["netns", "exec", NETNS, tool, "show", IFACE, "latest-handshakes"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.split_whitespace().nth(1)?.parse().ok())
        .max()
}

/// Sekunden seit dem letzten Handshake; None, wenn es keinen gab oder das VPN aus ist.
/// Mit Keepalive erneuert WireGuard den Handshake alle zwei Minuten. Bei OpenVPN zählt, wann
/// zuletzt etwas vom Server kam.
pub fn handshake_age(cfg: &VpnConfig) -> Option<u64> {
    if cfg.kind == VpnKind::OpenVpn {
        return openvpn_age();
    }
    let t = latest_handshake(cfg.kind.tool()).filter(|&t| t > 0)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    Some(now.saturating_sub(t))
}

/// Baut das VPN ab. Räumt auch Reste ab: nach einem Absturz, oder ein systemweites `kas0` aus
/// älteren kaskade-Versionen, die noch wg-quick benutzt haben.
pub fn down(run_dir: &Path) {
    let quiet = |cmd: &str, args: &[&str]| {
        let _ = sys(cmd).args(args).output();
    };
    let old = run_dir.join(format!("{IFACE}.conf"));
    if Path::new("/sys/class/net").join(IFACE).exists() {
        if old.exists() {
            quiet("wg-quick", &["down", &old.to_string_lossy()]);
        }
        quiet("ip", &["link", "del", IFACE]);
    }
    let _ = fs::remove_file(old);
    let _ = fs::remove_file(run_dir.join(format!("{IFACE}.wg")));
    stop_openvpn(run_dir);
    quiet("ip", &["-n", NETNS, "link", "del", IFACE]);
    quiet("ip", &["netns", "del", NETNS]);
    let _ = fs::remove_dir_all(Path::new("/etc/netns").join(NETNS));
    // /etc/netns selbst nur, wenn es jetzt leer ist.
    let _ = fs::remove_dir(Path::new("/etc/netns"));
}

/// Inhalt von resolv.conf im VPN-Namespace: die DNS-Server des Anbieters (nur IPv4, der Namespace
/// hat nicht immer IPv6), sonst Quad9.
pub fn resolv_conf(dns: &[String]) -> String {
    let mut v: Vec<&str> = dns.iter().map(String::as_str).filter(|d| d.parse::<Ipv4Addr>().is_ok()).take(3).collect();
    if v.is_empty() {
        v.push("9.9.9.9");
    }
    let mut s = String::from("# kaskade: DNS im VPN-Namespace (nur für Programme, die Tor startet)\n");
    for d in v {
        s.push_str(&format!("nameserver {d}\n"));
    }
    s
}

/// `ip netns exec` legt /etc/netns/<ns>/resolv.conf über /etc/resolv.conf. Ohne die Datei sähe
/// der Namespace die resolv.conf des Systems, oft 127.0.0.53, und das gibt es dort nicht.
fn write_netns_resolv(dns: &[String]) -> std::io::Result<()> {
    let dir = Path::new("/etc/netns").join(NETNS);
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("resolv.conf"), resolv_conf(dns))
}

fn run(cmd: &str, args: &[&str]) -> Result<(), String> {
    let out = sys(cmd)
        .args(args)
        .output()
        .map_err(|e| {
            let pkg = match cmd {
                "awg" => "amneziawg-tools",
                "wg" => "wireguard-tools",
                _ => "iproute2",
            };
            tf!("{cmd}: {e} (Paket {pkg} installiert?)", "{cmd}: {e} (is the {pkg} package installed?)"; cmd, e, pkg)
        })?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        let last = err.lines().rfind(|l| !l.trim().is_empty()).unwrap_or(t!("unbekannter Fehler", "unknown error"));
        Err(format!("{cmd} {}: {last}", args.join(" ")))
    }
}

// Das VPN gibt es nur unter Linux; die Tests brauchen sh und Unix-Pfade (unter macOS laufen sie mit).
#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// So sieht eine Config aus Protons Konto-Seite aus (Schlüssel gekürzt und erfunden).
    const PROTON: &str = "[Interface]
# Key for kaskade
# Bouncing = 1
# NetShield = 0
# Moderate NAT = off
# NAT-PMP (Port Forwarding) = off
# VPN Accelerator = on
PrivateKey = aGVsbG8gd29ybGQgdGhpcyBpcyBub3QgYSBrZXkgISE=
Address = 10.2.0.2/32
DNS = 10.2.0.1

[Peer]
# NL-FREE#12
PublicKey = c2VydmVyIGtleSBub3QgcmVhbCBhdCBhbGwgISEhISE=
AllowedIPs = 0.0.0.0/0, ::/0
Endpoint = 203.0.113.10:51820
";

    const MULLVAD: &str = "[Interface]
PrivateKey = aGVsbG8gd29ybGQgdGhpcyBpcyBub3QgYSBrZXkgISE=
Address = 10.64.1.2/32,fc00:bbbb:bbbb:bb01::1:102/128
DNS = 10.64.0.1

[Peer]
PublicKey = c2VydmVyIGtleSBub3QgcmVhbCBhdCBhbGwgISEhISE=
AllowedIPs = 0.0.0.0/0,::0/0
Endpoint = 185.213.154.68:51820
";

    #[test]
    fn inspect_proton_and_mullvad() {
        let p = inspect(PROTON);
        assert!(p.has_key && p.has_dns && p.full_tunnel && !p.scripts);
        assert_eq!(p.dns, vec!["10.2.0.1"]);
        assert_eq!(resolv_conf(&p.dns), "# kaskade: DNS im VPN-Namespace (nur für Programme, die Tor startet)\nnameserver 10.2.0.1\n");
        let m = inspect(MULLVAD);
        assert!(resolv_conf(&m.dns).contains("nameserver 10.64.0.1\n"));
        assert!(resolv_conf(&["fc00::1".into(), "example.org".into()]).ends_with("nameserver 9.9.9.9\n"), "ohne IPv4: Quad9");
        assert_eq!(p.peer_label.as_deref(), Some("NL-FREE#12"));
        assert_eq!(p.endpoint.as_deref(), Some("203.0.113.10:51820"));
        assert_eq!(p.addresses, vec!["10.2.0.2/32"]);

        let m = inspect(MULLVAD);
        assert!(m.has_key && m.full_tunnel && m.peer_label.is_none());
        assert_eq!(m.addresses, vec!["10.64.1.2/32", "fc00:bbbb:bbbb:bb01::1:102/128"]);

        let split = inspect(&PROTON.replace("0.0.0.0/0, ::/0", "10.0.0.0/8"));
        assert!(!split.full_tunnel);
        let halves = inspect(&PROTON.replace("0.0.0.0/0, ::/0", "0.0.0.0/1, 128.0.0.0/1"));
        assert!(halves.full_tunnel);
        let script = inspect(&PROTON.replace("DNS = 10.2.0.1", "PostUp = iptables -A x"));
        assert!(script.scripts && !script.has_dns);
    }

    #[test]
    fn wg_conf_for_setconf() {
        let w = wg_conf(PROTON, false);
        for gone in ["Address", "DNS", "#"] {
            assert!(!w.contains(gone), "{gone} in\n{w}");
        }
        assert!(w.contains("PrivateKey = aGVsbG8gd29ybGQgdGhpcyBpcyBub3QgYSBrZXkgISE="), "Base64-'=' bleibt");
        assert!(w.contains("Endpoint = 203.0.113.10:51820") && w.contains("AllowedIPs = 0.0.0.0/0, ::/0"));
        assert_eq!(w.matches("PersistentKeepalive = 25").count(), 1);
        assert!(w.find("[Peer]").unwrap() < w.find("PersistentKeepalive").unwrap());

        // Wie Proton sie ausliefert: Keepalive hinter einem Kommentar, auskommentierter IPv6-Endpoint.
        let real = format!("{PROTON}\n# Endpoint = [2a0d:5600:19:37::10]:51820\nPersistentKeepalive = 25\n");
        let w = wg_conf(&real, false);
        assert_eq!(w.matches("PersistentKeepalive").count(), 1);
        assert_eq!(w.matches("Endpoint").count(), 1);

        let off = wg_conf(&format!("{MULLVAD}PersistentKeepalive = 0\n"), false);
        assert!(off.contains("PersistentKeepalive = 25") && !off.contains("PersistentKeepalive = 0"));
        assert!(!wg_conf(MULLVAD, false).contains("Address"));
    }

    /// AmneziaWG: WireGuard plus Verschleierung im [Interface]-Abschnitt.
    const AMNEZIA: &str = "[Interface]
PrivateKey = aGVsbG8gd29ybGQgdGhpcyBpcyBub3QgYSBrZXkgISE=
Address = 10.8.1.2/32
DNS = 1.1.1.1
MTU = 1280
Jc = 4
Jmin = 40
Jmax = 70
S1 = 0
S2 = 0
H1 = 1
H2 = 2
H3 = 3
H4 = 4

[Peer]
PublicKey = c2VydmVyIGtleSBub3QgcmVhbCBhdCBhbGwgISEhISE=
PresharedKey = cHJlc2hhcmVkIGtleSBub3QgcmVhbCBhdCBhbGwgISE=
AllowedIPs = 0.0.0.0/0, ::/0
Endpoint = 203.0.113.7:51820
";

    #[test]
    fn amnezia_keeps_obfuscation() {
        let info = inspect(AMNEZIA);
        assert!(info.amnezia && info.full_tunnel && info.has_key);
        assert_eq!(info.mtu.as_deref(), Some("1280"));
        assert!(!inspect(PROTON).amnezia);
        let w = wg_conf(AMNEZIA, true);
        for keep in ["Jc = 4", "Jmin = 40", "Jmax = 70", "S1 = 0", "S2 = 0", "H1 = 1", "H4 = 4", "PresharedKey", "Endpoint"] {
            assert!(w.contains(keep), "{keep} fehlt in\n{w}");
        }
        for gone in ["Address", "DNS", "MTU"] {
            assert!(!w.contains(gone), "{gone} in\n{w}");
        }
        assert_eq!(w.matches("PersistentKeepalive = 25").count(), 1);
        // Ohne AmneziaWG: unbekannte Optionen fliegen raus, sonst scheitert `wg setconf`.
        assert!(!wg_conf(AMNEZIA, false).contains("Jc"));
        assert_eq!(VpnKind::AmneziaWg.tool(), "awg");
        assert_eq!(VpnKind::WireGuard.tool(), "wg");
        assert_eq!(VpnKind::WireGuard.label(), None);
    }

    /// So sehen OpenVPN-Configs der Anbieter aus (gekürzt): Zertifikate eingebettet,
    /// Anmeldung mit Benutzername und Passwort, Skripte für resolv.conf.
    const OVPN: &str = "# Anbieter-Config
client
dev tun
proto udp
remote 185.159.157.10 1194
remote 185.159.157.11 443
remote-random
resolv-retry infinite
nobind
cipher AES-256-GCM
auth-user-pass
script-security 2
up /etc/openvpn/update-resolv-conf
down /etc/openvpn/update-resolv-conf
user nobody
log /var/log/openvpn.log
verb 4
<ca>
-----BEGIN CERTIFICATE-----
MIIFozCCA4ugAwIBAgIBATANBgkqhkiG9w0BAQ0FADBAMQswCQYDVQQGEwJDSDEV
-----END CERTIFICATE-----
</ca>
key-direction 1
<tls-crypt>
-----BEGIN OpenVPN Static key V1-----
6acef03f62675b4b1bbd03e53b187727
-----END OpenVPN Static key V1-----
</tls-crypt>
";

    #[test]
    fn openvpn_configs() {
        let i = inspect_ovpn(OVPN);
        assert_eq!(i.remotes, vec!["185.159.157.10", "185.159.157.11"]);
        assert!(i.client && !i.tap && i.scripts && !i.inline_auth && !i.inline_key);
        assert_eq!(i.auth, Some(None));

        let tap = inspect_ovpn(&OVPN.replace("dev tun", "dev tap0"));
        assert!(tap.tap);
        let file = inspect_ovpn(&OVPN.replace("auth-user-pass\n", "auth-user-pass login.txt\n"));
        assert_eq!(file.auth, Some(Some("login.txt".into())));
        let inline = inspect_ovpn("client\n<connection>\nremote vpn.example.net 1194 udp\n</connection>\n<auth-user-pass>\nich\ngeheim\n</auth-user-pass>\n<key>\nx\n</key>\n");
        assert_eq!(inline.remotes, vec!["vpn.example.net"], "remote aus <connection>");
        assert!(inline.inline_auth && inline.inline_key && inline.auth.is_none() && !inline.scripts);
        assert!(!inspect_ovpn("remote 1.2.3.4\n").client, "ohne client keine Client-Config");

        assert!(is_openvpn(Path::new("x.ovpn"), ""));
        assert!(is_openvpn(Path::new("x.conf"), OVPN), ".conf mit OpenVPN-Inhalt");
        assert!(!is_openvpn(Path::new("x.conf"), PROTON));
    }

    #[test]
    fn openvpn_copy_without_commands() {
        let c = ovpn_sanitized(OVPN);
        assert!(c.starts_with("# kaskade: bereinigte Kopie\nignore-unknown-option disable-dco\ndisable-dco\n"));
        for gone in ["update-resolv-conf", "script-security", "user nobody", "log /var", "verb 4", "dev tun", "auth-user-pass", "# Anbieter"] {
            assert!(!c.contains(gone), "{gone} in\n{c}");
        }
        for keep in ["client\n", "remote 185.159.157.11 443\n", "cipher AES-256-GCM\n", "key-direction 1\n"] {
            assert!(c.contains(keep), "{keep} fehlt in\n{c}");
        }
        // Eingebettete Blöcke unverändert, auch Zeilen, die wie Optionen aussehen.
        assert!(c.contains("<ca>\n-----BEGIN CERTIFICATE-----\nMIIFozCCA4ugAwIBAgIBATANBgkqhkiG9w0BAQ0FADBAMQswCQYDVQQGEwJDSDEV\n-----END CERTIFICATE-----\n</ca>\n"));
        let odd = ovpn_sanitized("client\n<tls-auth>\nup /bin/false\n</tls-auth>\n--up /bin/true\n");
        assert!(odd.contains("<tls-auth>\nup /bin/false\n</tls-auth>") && !odd.contains("/bin/true"), "{odd}");
        // Was Befehle durch die Hintertür brächte: weitere Configs, Bibliotheken, Dateien als root.
        let sneaky = ovpn_sanitized(
            "client\nconfig /tmp/x.conf\n--engine dynamic\nproviders legacy default\npkcs11-providers /tmp/p.so\n\
             replay-persist /etc/x\ntmp-dir /etc\nsetenv PATH /tmp\nCONFIG /tmp/y\nremote 192.0.2.1 1194\n",
        );
        for gone in ["/tmp/x.conf", "dynamic", "legacy", "/tmp/p.so", "/etc/x", "tmp-dir", "setenv", "/tmp/y"] {
            assert!(!sneaky.contains(gone), "{gone} in\n{sneaky}");
        }
        assert!(sneaky.contains("remote 192.0.2.1 1194\n"), "{sneaky}");
    }

    #[test]
    fn openvpn_command_and_script() {
        let run = Path::new("/run/kaskade");
        let script = run.join("openvpn-up.sh");
        let a = openvpn_args(&run.join("openvpn.conf"), Path::new("/home/x/.config/kaskade/proton"), &script, run, None);
        let pos = |o: &str| a.iter().position(|x| x == o).unwrap_or_else(|| panic!("{o} fehlt: {a:?}"));
        assert!(pos("--cd") < pos("--config"), "--cd vor --config, sonst stimmen relative Pfade nicht");
        assert_eq!(a[pos("--dev") + 1], IFACE);
        assert_eq!(a[pos("--dev-type") + 1], "tun");
        assert_eq!(a[pos("--up") + 1], "/run/kaskade/openvpn-up.sh");
        assert_eq!(a[pos("--script-security") + 1], "2");
        assert_eq!(a[pos("--status") + 2], "10");
        for flag in ["--ifconfig-noexec", "--route-noexec", "--persist-tun", "--up-restart", "--auth-nocache"] {
            pos(flag);
        }
        assert!(!a.contains(&"--auth-user-pass".to_string()));
        let with = openvpn_args(&run.join("openvpn.conf"), Path::new("/p"), &script, run, Some(Path::new("/p/auth.txt")));
        assert!(with.ends_with(&["--auth-user-pass".to_string(), "/p/auth.txt".to_string()]));

        let sh = up_script(run);
        for part in [
            "ip link set dev \"$dev\" netns \"$ns\"",
            "ns=kaskade",
            "run='/run/kaskade'",
            "route replace default dev \"$dev\"",
            "touch \"$run/openvpn.up\"",
        ] {
            assert!(sh.contains(part), "{part} fehlt in\n{sh}");
        }
        // Syntax prüfen, ohne etwas auszuführen.
        let dir = std::env::temp_dir().join(format!("kaskade-ovpn-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let f = dir.join("up.sh");
        fs::write(&f, &sh).unwrap();
        let ok = Command::new("sh").arg("-n").arg(&f).status().unwrap();
        assert!(ok.success(), "sh -n meldet Fehler in\n{sh}");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn openvpn_login_and_log() {
        let dir = std::env::temp_dir().join(format!("kaskade-ovpn-auth-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let cfg = VpnConfig {
            provider: "p".into(),
            name: "de-1".into(),
            country: Some("de"),
            path: dir.join("de-1.ovpn"),
            kind: VpnKind::OpenVpn,
        };
        let none = inspect_ovpn("client\nremote 1.2.3.4\n");
        assert_eq!(ovpn_auth(&cfg, &none), Ok(None));
        let need = inspect_ovpn(OVPN);
        let e = ovpn_auth(&cfg, &need).unwrap_err();
        assert!(e.contains("auth.txt") && e.contains("de-1"), "{e}");
        fs::write(dir.join(AUTH_FILE), "ich\ngeheim\n").unwrap();
        assert_eq!(ovpn_auth(&cfg, &need), Ok(Some(dir.join(AUTH_FILE))));
        let own = inspect_ovpn(&OVPN.replace("auth-user-pass\n", "auth-user-pass login.txt\n"));
        assert_eq!(ovpn_auth(&cfg, &own), Ok(Some(dir.join("login.txt"))));
        fs::remove_dir_all(&dir).unwrap();

        let status = "OpenVPN STATISTICS\nUpdated,2026-12-16 18:40:01\nTUN/TAP read bytes,1200\nTCP/UDP read bytes,98765\nEND\n";
        assert_eq!(status_rx(status), Some(98765));
        assert_eq!(status_rx("OpenVPN STATISTICS\nEND\n"), None);

        let log = "2026-12-16 18:40:01 OpenVPN 2.6.14 x86_64-pc-linux-gnu\n\
                   2026-12-16 18:40:02 TCP/UDP: Preserving recently used remote address\n\
                   2026-12-16 18:40:12 TLS Error: TLS key negotiation failed to occur within 60 seconds\n\
                   2026-12-16 18:40:12 SIGUSR1[soft,tls-error] received, process restarting\n";
        assert_eq!(last_ovpn_error(log), "TLS Error: TLS key negotiation failed to occur within 60 seconds");
        let old = "Wed Dec 16 18:40:01 2026 Cannot resolve host address: vpn.example.net:1194\n";
        assert_eq!(last_ovpn_error(old), "Cannot resolve host address: vpn.example.net:1194");
        assert!(last_ovpn_error("2026-12-16 18:40:01 AUTH: Received control message: AUTH_FAILED\n").contains("auth.txt"));
        assert_eq!(last_ovpn_error(""), t!("kein Protokoll", "no log"));
    }

    #[test]
    fn kernel_modules() {
        let root = std::env::temp_dir().join(format!("kaskade-modules-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let has = |k| kernel_support_in(k, &root, "6.12.1");
        assert!(has(VpnKind::WireGuard).unwrap_err().contains("neu starten"), "ohne Ordner zum laufenden Kernel");
        let dir = root.join("lib/modules/6.12.1");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("modules.dep"), "kernel/drivers/net/wireguard/wireguard.ko.xz: kernel/lib/x.ko.xz\n").unwrap();
        fs::write(dir.join("modules.builtin"), "kernel/drivers/net/tun.ko\n").unwrap();
        assert_eq!(has(VpnKind::WireGuard), Ok(()));
        assert_eq!(has(VpnKind::OpenVpn), Ok(()));
        assert!(has(VpnKind::AmneziaWg).unwrap_err().contains("amneziawg"));
        // Nur als Abhängigkeit eines anderen Moduls genannt: zählt nicht.
        fs::write(dir.join("modules.dep"), "kernel/net/a.ko: kernel/net/amneziawg.ko\n").unwrap();
        assert!(has(VpnKind::AmneziaWg).is_err());
        fs::create_dir_all(root.join("sys/module/amneziawg")).unwrap();
        assert_eq!(has(VpnKind::AmneziaWg), Ok(()), "geladen");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn warnings_without_names() {
        let w = Warning { provider: "arbeit".into(), name: Some("se-1".into()), text: "chmod 600 %A/%N.conf".into() };
        assert_eq!(w.to_string(), "arbeit/se-1: chmod 600 arbeit/se-1.conf");
        assert_eq!(w.anonymous(), "chmod 600 …/….conf");
        let w = Warning { name: None, ..w };
        assert_eq!(w.to_string(), "arbeit: chmod 600 arbeit/.conf");
    }

    #[test]
    fn geoip_lookup() {
        let db = GeoDb::parse("# Kommentar\n16777216,16777471,AU\n3110000000,3120000000,NL\n3120000001,3130000000,??\n");
        assert_eq!(db.lookup("1.0.0.5".parse().unwrap()), Some("au"));
        assert_eq!(db.lookup(Ipv4Addr::from(3115000000)), Some("nl"));
        assert_eq!(db.lookup(Ipv4Addr::from(3125000000)), None, "?? ist kein Land");
        assert_eq!(db.lookup("9.9.9.9".parse().unwrap()), None);
        assert_eq!(endpoint_v4("203.0.113.10:51820"), Some(Ipv4Addr::new(203, 0, 113, 10)));
        assert_eq!(endpoint_v4("nl.example.net:51820"), None);
    }

    #[test]
    fn discover_proton_folder() {
        let dir = std::env::temp_dir().join(format!("kaskade-vpn-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let proton = dir.join("proton");
        fs::create_dir_all(&proton).unwrap();
        let write = |name: &str, text: &str| {
            let p = proton.join(name);
            fs::write(&p, text).unwrap();
            crate::sys::set_mode(&p, 0o600).unwrap();
        };
        // Name ohne Land: Servername aus der Config.
        write("kaskade-1.conf", PROTON);
        // Weder Name noch Kommentar: Standort der Server-IP (hier eine Mini-GeoIP-Datei).
        write("server.conf", &PROTON.replace("# NL-FREE#12\n", ""));
        write("split.conf", &PROTON.replace("0.0.0.0/0, ::/0", "10.0.0.0/8"));
        write("kaputt.conf", "[Interface]\nAddress = 10.2.0.2/32\n");
        fs::create_dir_all(dir.join("leer")).unwrap();
        let geo = dir.join("geoip");
        // 203.0.113.0/24
        fs::write(&geo, "3405803776,3405804031,CH\n").unwrap();

        let (providers, configs, warnings) = discover_with(&dir, &geo);
        let warnings: Vec<String> = warnings.iter().map(Warning::to_string).collect();
        assert_eq!(providers, vec!["proton".to_string()], "leere Anbieter-Ordner zählen nicht");
        let names: Vec<(&str, Option<&str>)> = configs.iter().map(|c| (c.name.as_str(), c.country)).collect();
        assert_eq!(names, vec![("kaskade-1", Some("nl")), ("server", Some("ch"))]);
        assert!(warnings.iter().any(|w| w.contains("split") && w.contains("nicht zu allen Relays")), "{warnings:?}");
        assert!(warnings.iter().any(|w| w.contains("kaputt") && w.contains("übersprungen")), "{warnings:?}");
        assert!(!warnings.iter().any(|w| w.contains("chmod")), "{warnings:?}");
        assert!(configs.iter().all(|c| c.kind == VpnKind::WireGuard));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn discover_openvpn_and_amnezia() {
        let dir = std::env::temp_dir().join(format!("kaskade-vpn-test2-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let write = |path: &str, text: &str| {
            let p = dir.join(path);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, text).unwrap();
            crate::sys::set_mode(&p, 0o600).unwrap();
        };
        // Protons Dateinamen tragen das Land vorn.
        write("proton/de.protonvpn.udp.ovpn", OVPN);
        write("proton/ch.protonvpn.tcp.ovpn", OVPN);
        write("proton/tap.ovpn", &OVPN.replace("dev tun", "dev tap"));
        // Weder Dateiname noch IP: Land aus dem ersten Teil des Servernamens.
        write("eigene/server.ovpn", "client\ndev tun\nremote se-sto-01.example.io 1194\n");
        // Endung .conf, aber OpenVPN.
        write("eigene/arbeit.conf", "client\ndev tun\nremote vpn.example.io 1194\n");
        write("amnezia/nl-ams.conf", AMNEZIA);
        let geo = dir.join("geoip");
        fs::write(&geo, "").unwrap();

        let (providers, configs, warnings) = discover_with(&dir, &geo);
        let warnings: Vec<String> = warnings.iter().map(Warning::to_string).collect();
        assert_eq!(providers, vec!["amnezia", "eigene", "proton"]);
        let found: Vec<(&str, Option<&str>, VpnKind)> = configs.iter().map(|c| (c.name.as_str(), c.country, c.kind)).collect();
        assert_eq!(
            found,
            vec![
                ("nl-ams", Some("nl"), VpnKind::AmneziaWg),
                ("arbeit", None, VpnKind::OpenVpn),
                ("server", Some("se"), VpnKind::OpenVpn),
                ("ch.protonvpn.tcp", Some("ch"), VpnKind::OpenVpn),
                ("de.protonvpn.udp", Some("de"), VpnKind::OpenVpn),
            ]
        );
        let has = |a: &str, b: &str| warnings.iter().any(|w| w.contains(a) && w.contains(b));
        assert!(has("tap", "übersprungen"), "{warnings:?}");
        assert!(has("arbeit", "Land nicht erkannt"), ".io ist kein Land: {warnings:?}");
        assert_eq!(warnings.iter().filter(|w| w.contains(AUTH_FILE)).count(), 1, "ein Hinweis je Anbieter: {warnings:?}");
        assert!(has("proton", "up/down"), "{warnings:?}");
        assert!(!has("proton", "chmod 600 proton/*"), "{warnings:?}");

        // Mit auth.txt kein Hinweis mehr, aber offen lesbar ist sie ein Problem (Unix-Rechte).
        fs::write(dir.join("proton").join(AUTH_FILE), "ich\ngeheim\n").unwrap();
        crate::sys::set_mode(&dir.join("proton").join(AUTH_FILE), 0o644).unwrap();
        let (_, _, warnings) = discover_with(&dir, &geo);
        let warnings: Vec<String> = warnings.iter().map(Warning::to_string).collect();
        assert!(!warnings.iter().any(|w| w.contains("braucht Benutzername")), "{warnings:?}");
        assert_eq!(warnings.iter().any(|w| w.contains("chmod 600 proton/*")), cfg!(unix), "{warnings:?}");
        fs::remove_dir_all(&dir).unwrap();
    }
}
