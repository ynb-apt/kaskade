//! WireGuard-Configs finden, prüfen und als VPN nur für Tor schalten.
//!
//! Das VPN gilt nicht systemweit: `kas0` liegt in einem eigenen Netz-Namespace (`kaskade`), in
//! dem nur Tor läuft. Dort ist `kas0` die einzige Route nach draußen. Fällt das VPN weg, hat Tor
//! gar keinen Weg mehr ins Netz (harter Kill Switch). Alle anderen Programme gehen direkt raus.

use std::fs;
use std::io::Write;
use std::net::Ipv4Addr;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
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

#[derive(Clone, Debug)]
pub struct VpnConfig {
    pub provider: String,
    pub name: String,
    pub country: Option<&'static str>,
    pub path: PathBuf,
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
}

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

/// Erwartet `<dir>/<provider>/*.conf`, z. B. `mullvad/de-fra-wg-001.conf`, `proton/DE-FREE-12.conf`.
pub fn discover(dir: &Path) -> (Vec<String>, Vec<VpnConfig>, Vec<String>) {
    discover_with(dir, Path::new(GEOIP_PATH))
}

fn discover_with(dir: &Path, geoip: &Path) -> (Vec<String>, Vec<VpnConfig>, Vec<String>) {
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
            .filter(|p| p.extension().is_some_and(|e| e == "conf"))
            .collect();
        files.sort();
        let before = configs.len();
        for f in files {
            let name = f.file_stem().unwrap().to_string_lossy().to_string();
            let text = match fs::read_to_string(&f) {
                Ok(t) => t,
                Err(e) => {
                    let p = f.display();
                    warnings.push(tf!("{p}: nicht lesbar ({e})", "{p}: not readable ({e})"));
                    continue;
                }
            };
            let info = inspect(&text);
            if !info.has_key || info.endpoint.is_none() || info.addresses.is_empty() {
                warnings.push(tf!(
                    "{provider}/{name}: keine vollständige WireGuard-Config (PrivateKey, Address oder Endpoint fehlt) – übersprungen",
                    "{provider}/{name}: not a complete WireGuard config (PrivateKey, Address or Endpoint missing) – skipped"
                ));
                continue;
            }
            if !info.full_tunnel {
                warnings.push(tf!(
                    "{provider}/{name}: AllowedIPs ohne 0.0.0.0/0 – Tor käme nicht zu allen Relays, Config übersprungen",
                    "{provider}/{name}: AllowedIPs without 0.0.0.0/0 – Tor could not reach all relays, config skipped"
                ));
                continue;
            }
            if let Ok(meta) = fs::metadata(&f) {
                if meta.permissions().mode() & 0o077 != 0 {
                    let p = f.display();
                    warnings.push(tf!(
                        "{p} ist für andere lesbar (enthält Private Key) → chmod 600",
                        "{p} is readable by others (contains the private key) → chmod 600"
                    ));
                }
            }
            if info.scripts {
                warnings.push(tf!(
                    "{provider}/{name}: PreUp/PostUp-Befehle werden ignoriert (kaskade nutzt wg-quick nicht)",
                    "{provider}/{name}: PreUp/PostUp commands are ignored (kaskade does not use wg-quick)"
                ));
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
                warnings.push(tf!(
                    "{provider}/{name}: Land nicht erkannt – Ländercode in den Dateinamen schreiben (z. B. DE-{name}.conf)",
                    "{provider}/{name}: country not recognised – put the country code in the file name (e.g. DE-{name}.conf)"
                ));
            }
            configs.push(VpnConfig { provider: provider.clone(), name, country, path: f });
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
/// die Verbindung durch NAT-Router offen.
fn wg_conf(text: &str) -> String {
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
        if KEEP.contains(&key.as_str()) {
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
    let text = fs::read_to_string(&cfg.path).map_err(|e| format!("{}: {e}", cfg.path.display()))?;
    let info = inspect(&text);
    if !info.full_tunnel {
        let n = &cfg.name;
        return Err(tf!("{n}: AllowedIPs ohne 0.0.0.0/0 – Tor käme nicht zu allen Relays.", "{n}: AllowedIPs without 0.0.0.0/0 – Tor could not reach all relays."));
    }
    if info.addresses.is_empty() {
        let n = &cfg.name;
        return Err(tf!("{n}: keine Address in der Config.", "{n}: no Address in the config."));
    }

    let conf = run_dir.join(format!("{IFACE}.wg"));
    let _ = fs::remove_file(&conf);
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&conf)
        .and_then(|mut f| f.write_all(wg_conf(&text).as_bytes()))
        .map_err(|e| format!("{}: {e}", conf.display()))?;
    let res = setup(&info, &conf);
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
            "DNS in the VPN namespace not set ({e}) – Snowflake bridges will not work."
        ));
    }

    match wait_handshake(HANDSHAKE_TIMEOUT) {
        Some(t) => {
            let s = crate::i18n::decimal(t.as_secs_f64(), 1);
            notes.insert(0, tf!("Handshake mit dem VPN-Server nach {s} s", "Handshake with the VPN server after {s} s"));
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

fn setup(info: &ConfInfo, conf: &Path) -> Result<(), String> {
    let conf = conf.to_string_lossy();
    let ns = |args: &[&str]| {
        let mut a = vec!["-n", NETNS];
        a.extend_from_slice(args);
        run("ip", &a)
    };
    run("ip", &["netns", "add", NETNS])?;
    run("ip", &["link", "add", IFACE, "type", "wireguard"])?;
    run("wg", &["setconf", IFACE, &conf])?;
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

/// WireGuard meldet beim Einrichten immer Erfolg, auch wenn der Server nie antwortet. Erst der
/// Handshake (angestoßen vom Keepalive) zeigt, dass der Server uns kennt.
fn wait_handshake(timeout: Duration) -> Option<Duration> {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if latest_handshake().is_some_and(|t| t > 0) {
            return Some(start.elapsed());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    None
}

/// Unix-Zeit des letzten Handshakes (0 = noch keiner).
fn latest_handshake() -> Option<u64> {
    let out = sys("ip")
        .args(["netns", "exec", NETNS, "wg", "show", IFACE, "latest-handshakes"])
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
/// Mit Keepalive erneuert WireGuard den Handshake alle zwei Minuten.
pub fn handshake_age() -> Option<u64> {
    let t = latest_handshake().filter(|&t| t > 0)?;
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
        .map_err(|e| tf!("{cmd}: {e} (wireguard-tools bzw. iproute2 installiert?)", "{cmd}: {e} (wireguard-tools and iproute2 installed?)"))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        let last = err.lines().rfind(|l| !l.trim().is_empty()).unwrap_or(t!("unbekannter Fehler", "unknown error"));
        Err(format!("{cmd} {}: {last}", args.join(" ")))
    }
}

#[cfg(test)]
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
Endpoint = 185.107.56.10:51820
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
        assert_eq!(p.endpoint.as_deref(), Some("185.107.56.10:51820"));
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
        let w = wg_conf(PROTON);
        for gone in ["Address", "DNS", "#"] {
            assert!(!w.contains(gone), "{gone} in\n{w}");
        }
        assert!(w.contains("PrivateKey = aGVsbG8gd29ybGQgdGhpcyBpcyBub3QgYSBrZXkgISE="), "Base64-'=' bleibt");
        assert!(w.contains("Endpoint = 185.107.56.10:51820") && w.contains("AllowedIPs = 0.0.0.0/0, ::/0"));
        assert_eq!(w.matches("PersistentKeepalive = 25").count(), 1);
        assert!(w.find("[Peer]").unwrap() < w.find("PersistentKeepalive").unwrap());

        // Wie Proton sie ausliefert: Keepalive hinter einem Kommentar, auskommentierter IPv6-Endpoint.
        let real = format!("{PROTON}\n# Endpoint = [2a0d:5600:19:37::10]:51820\nPersistentKeepalive = 25\n");
        let w = wg_conf(&real);
        assert_eq!(w.matches("PersistentKeepalive").count(), 1);
        assert_eq!(w.matches("Endpoint").count(), 1);

        let off = wg_conf(&format!("{MULLVAD}PersistentKeepalive = 0\n"));
        assert!(off.contains("PersistentKeepalive = 25") && !off.contains("PersistentKeepalive = 0"));
        assert!(!wg_conf(MULLVAD).contains("Address"));
    }

    #[test]
    fn geoip_lookup() {
        let db = GeoDb::parse("# Kommentar\n16777216,16777471,AU\n3110000000,3120000000,NL\n3120000001,3130000000,??\n");
        assert_eq!(db.lookup("1.0.0.5".parse().unwrap()), Some("au"));
        assert_eq!(db.lookup(Ipv4Addr::from(3115000000)), Some("nl"));
        assert_eq!(db.lookup(Ipv4Addr::from(3125000000)), None, "?? ist kein Land");
        assert_eq!(db.lookup("9.9.9.9".parse().unwrap()), None);
        assert_eq!(endpoint_v4("185.107.56.10:51820"), Some(Ipv4Addr::new(185, 107, 56, 10)));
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
            fs::set_permissions(&p, fs::Permissions::from_mode(0o600)).unwrap();
        };
        // Name ohne Land: Servername aus der Config.
        write("kaskade-1.conf", PROTON);
        // Weder Name noch Kommentar: Standort der Server-IP (hier eine Mini-GeoIP-Datei).
        write("server.conf", &PROTON.replace("# NL-FREE#12\n", ""));
        write("split.conf", &PROTON.replace("0.0.0.0/0, ::/0", "10.0.0.0/8"));
        write("kaputt.conf", "[Interface]\nAddress = 10.2.0.2/32\n");
        fs::create_dir_all(dir.join("leer")).unwrap();
        let geo = dir.join("geoip");
        // 185.107.56.0/24
        fs::write(&geo, "3110811648,3110811903,CH\n").unwrap();

        let (providers, configs, warnings) = discover_with(&dir, &geo);
        assert_eq!(providers, vec!["proton".to_string()], "leere Anbieter-Ordner zählen nicht");
        let names: Vec<(&str, Option<&str>)> = configs.iter().map(|c| (c.name.as_str(), c.country)).collect();
        assert_eq!(names, vec![("kaskade-1", Some("nl")), ("server", Some("ch"))]);
        assert!(warnings.iter().any(|w| w.contains("split") && w.contains("nicht zu allen Relays")), "{warnings:?}");
        assert!(warnings.iter().any(|w| w.contains("kaputt") && w.contains("übersprungen")), "{warnings:?}");
        assert!(!warnings.iter().any(|w| w.contains("chmod")), "{warnings:?}");
        fs::remove_dir_all(&dir).unwrap();
    }
}
