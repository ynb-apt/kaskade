//! Mullvad einrichten: Schlüssel erzeugen, beim Konto anmelden, Configs schreiben.
//!
//! Wie Mullvads eigenes Skript mullvad-wg.sh: ein POST an api.mullvad.net/wg mit Kontonummer
//! und öffentlichem Schlüssel liefert die Tunnel-Adressen, die öffentliche Serverliste die
//! Server. Daraus entstehen normale wg-quick-Configs in `<configs>/mullvad/`, die kaskade wie
//! von Hand geladene behandelt. Der private Schlüssel verlässt den Rechner nie und wird nie
//! ausgegeben; ein schon vorhandener wird wiederverwendet, damit kein weiteres Gerät entsteht.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use crate::countries;
use crate::vpn;

const API_WG: &str = "https://api.mullvad.net/wg";
const API_RELAYS: &str = "https://api.mullvad.net/public/relays/wireguard/v1/";
/// Mullvads DNS im Tunnel und der WireGuard-Port, wie in mullvad-wg.sh.
const DNS: &str = "10.64.0.1";
const PORT: u16 = 51820;
/// Erste Zeile jeder Config, die kaskade schreibt. Daran erkennt ein neuer Lauf seine alten.
const MARKER: &str = "# kaskade --setup-mullvad";
/// Standard: so viele Server je Land, verteilt auf die Städte.
pub const PER_COUNTRY: usize = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct Relay {
    pub hostname: String,
    pub country: &'static str,
    pub country_name: String,
    pub city: String,
    pub ipv4: String,
    pub public_key: String,
}

/// Serverliste von api.mullvad.net: countries → cities → relays.
pub fn parse_relays(json: &str) -> Result<Vec<Relay>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let str_of = |v: &serde_json::Value, k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let mut out = Vec::new();
    for c in v.get("countries").and_then(|c| c.as_array()).ok_or("countries fehlt")? {
        // Unbekannte Länder überspringen: kaskade könnte sie weder zeigen noch prüfen.
        let Some(cc) = countries::normalize(&str_of(c, "code")) else { continue };
        for city in c.get("cities").and_then(|x| x.as_array()).into_iter().flatten() {
            for r in city.get("relays").and_then(|x| x.as_array()).into_iter().flatten() {
                let relay = Relay {
                    hostname: str_of(r, "hostname"),
                    country: cc,
                    country_name: str_of(c, "name"),
                    city: str_of(city, "name"),
                    ipv4: str_of(r, "ipv4_addr_in"),
                    public_key: str_of(r, "public_key"),
                };
                if valid_hostname(&relay.hostname) && relay.ipv4.parse::<std::net::Ipv4Addr>().is_ok() && valid_key(&relay.public_key) {
                    out.push(relay);
                }
            }
        }
    }
    if out.is_empty() {
        return Err(t!("keine Server in der Liste", "no servers in the list").into());
    }
    Ok(out)
}

/// Der Hostname wird zum Dateinamen: nur Kleinbuchstaben, Ziffern und Bindestriche.
fn valid_hostname(h: &str) -> bool {
    !h.is_empty() && h.len() <= 40 && h.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// WireGuard-Schlüssel: 32 Bytes in Base64, also 43 Zeichen und ein „=“.
fn valid_key(k: &str) -> bool {
    k.len() == 44 && k.ends_with('=') && k.bytes().take(43).all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
}

/// Auswahl: nur die gewünschten Länder (leer = alle), je Land höchstens `per_country` Server
/// (0 = alle), reihum aus den Städten, damit große Länder nicht nur eine Stadt bekommen.
pub fn pick<'a>(relays: &'a [Relay], only: &[&str], per_country: usize) -> Vec<&'a Relay> {
    let mut by_country: BTreeMap<&str, BTreeMap<&str, Vec<&Relay>>> = BTreeMap::new();
    for r in relays.iter().filter(|r| only.is_empty() || only.contains(&r.country)) {
        by_country.entry(r.country).or_default().entry(r.city.as_str()).or_default().push(r);
    }
    let mut out = Vec::new();
    for cities in by_country.values() {
        let limit = if per_country == 0 { usize::MAX } else { per_country };
        let mut taken = 0;
        let deepest = cities.values().map(Vec::len).max().unwrap_or(0);
        'rounds: for i in 0..deepest {
            for list in cities.values() {
                if taken == limit {
                    break 'rounds;
                }
                if let Some(r) = list.get(i) {
                    out.push(*r);
                    taken += 1;
                }
            }
        }
    }
    out
}

/// Antwort von /wg: „10.66.1.2/32,fc00:bbbb:bbbb:bb01::3:102/128“. Alles andere ist eine
/// Fehlermeldung von Mullvad (z. B. zu viele Geräte), die so weitergegeben wird.
pub fn parse_addresses(resp: &str) -> Result<Vec<String>, String> {
    let r = resp.trim();
    let ok = !r.is_empty() && r.chars().all(|c| c.is_ascii_hexdigit() || ":/.,".contains(c));
    let addrs: Vec<String> = r.split(',').map(str::trim).filter(|a| !a.is_empty()).map(String::from).collect();
    if ok && addrs.iter().any(|a| a.contains('.') && a.contains('/')) {
        return Ok(addrs);
    }
    // Nur druckbare Zeichen und begrenzt: die Meldung landet im Terminal.
    let msg: String = r.chars().filter(|c| !c.is_control()).take(300).collect();
    Err(if msg.is_empty() { t!("leere Antwort", "empty answer").into() } else { msg })
}

/// wg-quick-Config für einen Server.
pub fn config(private_key: &str, addresses: &[String], r: &Relay) -> String {
    format!(
        "{MARKER}: {host} ({city}, {country})\n[Interface]\nPrivateKey = {private_key}\nAddress = {addr}\nDNS = {DNS}\n\n\
         [Peer]\nPublicKey = {pk}\nAllowedIPs = 0.0.0.0/0,::0/0\nEndpoint = {ip}:{PORT}\n",
        host = r.hostname,
        city = r.city,
        country = r.country_name,
        addr = addresses.join(","),
        pk = r.public_key,
        ip = r.ipv4,
    )
}

/// Kontonummer: 16 Ziffern, Leerzeichen und Bindestriche dürfen drin sein.
pub fn normalize_account(s: &str) -> Option<String> {
    let digits: String = s.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
    (digits.len() == 16 && digits.chars().all(|c| c.is_ascii_digit())).then_some(digits)
}

/// Ein schon benutzter privater Schlüssel aus dem Ordner (eigene Configs zuerst).
fn existing_key(dir: &Path) -> Option<String> {
    let mut files = conf_files(dir);
    files.sort_by_key(|p| !is_ours(p));
    files.iter().find_map(|p| {
        let text = fs::read_to_string(p).ok()?;
        text.lines().find_map(|l| {
            let (k, v) = l.split_once('=')?;
            (k.trim().eq_ignore_ascii_case("privatekey") && valid_key(v.trim())).then(|| v.trim().to_string())
        })
    })
}

fn conf_files(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "conf"))
        .collect()
}

/// Hat kaskade diese Config geschrieben? Nur solche räumt ein neuer Lauf auf.
fn is_ours(p: &Path) -> bool {
    fs::read_to_string(p).is_ok_and(|t| t.starts_with(MARKER))
}

/// `wg genkey`: neuer privater Schlüssel.
fn genkey() -> Result<String, String> {
    let out = vpn::sys("wg").arg("genkey").output().map_err(|e| wg_missing(&e))?;
    let key = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if out.status.success() && valid_key(&key) {
        Ok(key)
    } else {
        Err("wg genkey".into())
    }
}

/// `wg pubkey`: der private Schlüssel geht über stdin, nie über die Kommandozeile.
fn pubkey(private: &str) -> Result<String, String> {
    let mut child = vpn::sys("wg")
        .arg("pubkey")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| wg_missing(&e))?;
    child.stdin.take().ok_or("wg pubkey")?.write_all(format!("{private}\n").as_bytes()).map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let key = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if out.status.success() && valid_key(&key) {
        Ok(key)
    } else {
        Err("wg pubkey".into())
    }
}

fn wg_missing(e: &io::Error) -> String {
    tf!("wg: {e} (Paket wireguard-tools installiert?)", "wg: {e} (is wireguard-tools installed?)"; e)
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(20)).timeout(Duration::from_secs(40)).build()
}

/// Meldet den Schlüssel beim Konto an und liefert die Tunnel-Adressen. Ein schon angemeldeter
/// Schlüssel bekommt dieselben Adressen wie vorher.
fn register(account: &str, pubkey: &str) -> Result<Vec<String>, String> {
    let body = match agent().post(API_WG).send_form(&[("account", account), ("pubkey", pubkey)]) {
        Ok(r) => r.into_string().map_err(|e| e.to_string())?,
        // Mullvad schickt den Grund als Text, auch bei Fehler-Status.
        Err(ureq::Error::Status(_, r)) => r.into_string().unwrap_or_default(),
        Err(e) => return Err(tf!("api.mullvad.net nicht erreichbar: {e}", "cannot reach api.mullvad.net: {e}"; e)),
    };
    parse_addresses(&body).map_err(|m| tf!("Mullvad lehnt ab: {m}", "Mullvad refused: {m}"; m))
}

pub fn fetch_relays() -> Result<Vec<Relay>, String> {
    let text = agent()
        .get(API_RELAYS)
        .call()
        .map_err(|e| tf!("Serverliste nicht ladbar: {e}", "cannot load the server list: {e}"; e))?
        .into_string()
        .map_err(|e| e.to_string())?;
    parse_relays(&text).map_err(|e| tf!("Serverliste unlesbar: {e}", "server list unreadable: {e}"; e))
}

/// Datei nur für den User lesbar (enthält den privaten Schlüssel); unter sudo gehört sie ihm.
fn write_private(path: &Path, content: &str, owner: Option<(u32, u32)>) -> io::Result<()> {
    let mut f = crate::sys::create_mode(fs::OpenOptions::new().write(true).create(true).truncate(true), 0o600).open(path)?;
    // Eine schon vorhandene Datei behält sonst ihre alten Rechte.
    crate::sys::set_file_mode(&f, 0o600)?;
    f.write_all(content.as_bytes())?;
    if let Some(ids) = owner {
        crate::sys::chown(path, ids)?;
    }
    Ok(())
}

/// Liest eine Zeile ohne Echo (Sternchen statt Ziffern). Ohne Terminal: eine Zeile von stdin.
fn read_secret(prompt: &str) -> io::Result<String> {
    use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
    use ratatui::crossterm::terminal;
    let mut err = io::stderr();
    write!(err, "{prompt}")?;
    err.flush()?;
    if !io::stdin().is_terminal() {
        let mut s = String::new();
        io::stdin().take(200).read_to_string(&mut s)?;
        writeln!(err)?;
        return Ok(s.lines().next().unwrap_or("").to_string());
    }
    terminal::enable_raw_mode()?;
    let res = (|| {
        let mut s = String::new();
        loop {
            let Event::Key(k) = event::read()? else { continue };
            if k.kind != KeyEventKind::Press {
                continue;
            }
            match k.code {
                KeyCode::Enter => return Ok(s),
                KeyCode::Esc => return Err(io::Error::new(io::ErrorKind::Interrupted, "Esc")),
                KeyCode::Char('c' | 'd') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                    return Err(io::Error::new(io::ErrorKind::Interrupted, "Ctrl+C"))
                }
                KeyCode::Backspace => {
                    if s.pop().is_some() {
                        write!(err, "\x08 \x08")?;
                    }
                }
                KeyCode::Char(c) if s.len() < 64 => {
                    s.push(c);
                    write!(err, "*")?;
                }
                _ => {}
            }
            err.flush()?;
        }
    })();
    terminal::disable_raw_mode()?;
    write!(err, "\r\n")?;
    res
}

/// `kaskade --setup-mullvad`: alles von der Kontonummer bis zu den Configs. Gibt die
/// Zusammenfassung für die Konsole zurück.
pub fn setup(config_dir: &Path, owner: Option<(u32, u32)>, only: &[&str], per_country: usize) -> Result<String, String> {
    let dir = config_dir.join("mullvad");
    let input = read_secret(t!("Mullvad-Kontonummer (16 Ziffern, wird nicht angezeigt): ", "Mullvad account number (16 digits, not shown): "))
        .map_err(|e| tf!("abgebrochen ({e})", "cancelled ({e})"; e))?;
    let account = normalize_account(&input)
        .ok_or(t!("Das ist keine Mullvad-Kontonummer (16 Ziffern).", "That is not a Mullvad account number (16 digits)."))?;

    // Vorhandenen Schlüssel weiter benutzen: Mullvad erlaubt nur wenige Geräte je Konto.
    let (private, reused) = match existing_key(&dir) {
        Some(k) => (k, true),
        None => (genkey()?, false),
    };
    let public = pubkey(&private)?;
    let addresses = register(&account, &public)?;
    eprintln!(
        "{}",
        if reused {
            t!("Schlüssel aus mullvad/ wiederverwendet (kein neues Gerät).", "Reused the key from mullvad/ (no new device).")
        } else {
            t!("Neuer Schlüssel angemeldet; Mullvad zeigt ihn als neues Gerät.", "New key registered; Mullvad lists it as a new device.")
        }
    );
    let relays = fetch_relays()?;
    let chosen = pick(&relays, only, per_country);
    if chosen.is_empty() {
        let list = only.join(", ");
        return Err(tf!("Mullvad hat keine Server in: {list}", "Mullvad has no servers in: {list}"; list));
    }

    let created = !dir.exists();
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    if created {
        let _ = crate::sys::set_mode(&dir, 0o700);
        if let Some(ids) = owner {
            let _ = crate::sys::chown(&dir, ids);
        }
    }
    let mut written = Vec::new();
    for r in &chosen {
        let path = dir.join(format!("{}.conf", r.hostname));
        write_private(&path, &config(&private, &addresses, r), owner).map_err(|e| format!("{}: {e}", path.display()))?;
        written.push(path);
    }
    // Eigene Configs von früher, die nicht mehr dabei sind (Server weg, andere Länder), löschen.
    // Von Hand geladene bleiben.
    let mut removed = 0;
    for p in conf_files(&dir) {
        if !written.contains(&p) && is_ours(&p) && fs::remove_file(&p).is_ok() {
            removed += 1;
        }
    }
    let n = written.len();
    let lands = chosen.iter().map(|r| r.country).collect::<std::collections::BTreeSet<_>>().len();
    let path = dir.display();
    let mut s = tf!("{n} Mullvad-Server aus {lands} Ländern in {path}", "{n} Mullvad servers from {lands} countries in {path}"; n, lands, path);
    if removed > 0 {
        s.push_str(&tf!(" ({removed} alte entfernt)", " ({removed} old ones removed)"; removed));
    }
    s.push_str(t!(
        ".\nStarten mit: sudo kaskade (v klappt die VPN-Liste auf, s wählt einen Server).",
        ".\nStart with: sudo kaskade (v expands the VPN list, s picks a server)."
    ));
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Aufbau wie api.mullvad.net/public/relays/wireguard/v1/ (Adressen aus Dokumentations-Netzen,
    /// Schlüssel erfunden).
    const RELAYS: &str = r#"{"countries":[
      {"name":"Germany","code":"de","cities":[
        {"name":"Berlin","code":"ber","latitude":52.5,"longitude":13.4,"relays":[
          {"hostname":"de-ber-wg-001","ipv4_addr_in":"192.0.2.1","ipv6_addr_in":"2001:db8::1","public_key":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=","multihop_port":3001},
          {"hostname":"de-ber-wg-002","ipv4_addr_in":"192.0.2.2","ipv6_addr_in":"2001:db8::2","public_key":"BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB=","multihop_port":3002}]},
        {"name":"Frankfurt","code":"fra","latitude":50.1,"longitude":8.7,"relays":[
          {"hostname":"de-fra-wg-001","ipv4_addr_in":"192.0.2.3","ipv6_addr_in":"2001:db8::3","public_key":"CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC=","multihop_port":3003}]}]},
      {"name":"Switzerland","code":"ch","cities":[
        {"name":"Zurich","code":"zrh","latitude":47.4,"longitude":8.5,"relays":[
          {"hostname":"ch-zrh-wg-001","ipv4_addr_in":"198.51.100.1","ipv6_addr_in":"2001:db8::4","public_key":"DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD=","multihop_port":3004},
          {"hostname":"../evil","ipv4_addr_in":"198.51.100.2","ipv6_addr_in":"","public_key":"EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE=","multihop_port":3005},
          {"hostname":"ch-zrh-wg-003","ipv4_addr_in":"kein","ipv6_addr_in":"","public_key":"FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF=","multihop_port":3006}]}]},
      {"name":"Atlantis","code":"xx","cities":[{"name":"Poseidonis","code":"pos","relays":[
          {"hostname":"xx-pos-wg-001","ipv4_addr_in":"198.51.100.9","public_key":"GGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGG="}]}]}
    ]}"#;

    #[test]
    fn parse_relays_skips_bad_entries() {
        let r = parse_relays(RELAYS).unwrap();
        let hosts: Vec<&str> = r.iter().map(|r| r.hostname.as_str()).collect();
        // Kein Pfad im Hostnamen, keine kaputte IP, kein unbekanntes Land.
        assert_eq!(hosts, ["de-ber-wg-001", "de-ber-wg-002", "de-fra-wg-001", "ch-zrh-wg-001"]);
        assert_eq!(r[2].country, "de");
        assert_eq!(r[2].city, "Frankfurt");
        assert_eq!(r[3].country_name, "Switzerland");
        assert!(parse_relays("{}").is_err());
        assert!(parse_relays(r#"{"countries":[]}"#).is_err());
    }

    #[test]
    fn pick_spreads_over_cities() {
        let r = parse_relays(RELAYS).unwrap();
        let names = |v: Vec<&Relay>| v.iter().map(|r| r.hostname.clone()).collect::<Vec<_>>();
        // Je Land zwei: Berlin und Frankfurt statt zweimal Berlin. Länder nach Code sortiert.
        assert_eq!(names(pick(&r, &[], 2)), ["ch-zrh-wg-001", "de-ber-wg-001", "de-fra-wg-001"]);
        assert_eq!(names(pick(&r, &[], 1)), ["ch-zrh-wg-001", "de-ber-wg-001"]);
        assert_eq!(names(pick(&r, &["de"], 0)), ["de-ber-wg-001", "de-fra-wg-001", "de-ber-wg-002"]);
        assert!(pick(&r, &["se"], 2).is_empty());
    }

    #[test]
    fn addresses() {
        assert_eq!(
            parse_addresses("10.66.1.2/32,fc00:bbbb:bbbb:bb01::3:102/128\n").unwrap(),
            ["10.66.1.2/32", "fc00:bbbb:bbbb:bb01::3:102/128"]
        );
        assert_eq!(parse_addresses("10.66.1.2/32").unwrap(), ["10.66.1.2/32"]);
        assert_eq!(parse_addresses("You have too many WireGuard keys").unwrap_err(), "You have too many WireGuard keys");
        assert_eq!(parse_addresses("bad\x1b[31m").unwrap_err(), "bad[31m");
        assert!(parse_addresses("").is_err());
        // Nur IPv6 reicht nicht: Tor braucht IPv4 im Tunnel.
        assert!(parse_addresses("fc00::1/128").is_err());
    }

    #[test]
    fn config_is_complete_for_kaskade() {
        let r = &parse_relays(RELAYS).unwrap()[0];
        let key = "aGVsbG8gd29ybGQgdGhpcyBpcyBub3QgYSBrZXkgISE=";
        let text = config(key, &["10.66.1.2/32".into(), "fc00:bbbb:bbbb:bb01::3:102/128".into()], r);
        assert!(text.starts_with(MARKER));
        let info = vpn::inspect(&text);
        assert!(info.has_key && info.full_tunnel && info.has_dns);
        assert_eq!(info.endpoint.as_deref(), Some("192.0.2.1:51820"));
        assert_eq!(info.addresses, ["10.66.1.2/32", "fc00:bbbb:bbbb:bb01::3:102/128"]);
        assert_eq!(info.dns, ["10.64.0.1"]);
        // Kein Kommentar im [Peer]-Abschnitt: das Land kommt aus dem Dateinamen.
        assert_eq!(info.peer_label, None);
        assert_eq!(countries::from_filename(&r.hostname), Some("de"));
    }

    #[test]
    fn account_numbers() {
        assert_eq!(normalize_account("1234 5678 9012 3456").as_deref(), Some("1234567890123456"));
        assert_eq!(normalize_account(" 1234-5678-9012-3456\n").as_deref(), Some("1234567890123456"));
        assert_eq!(normalize_account("123456789012345"), None);
        assert_eq!(normalize_account("12345678901234ab"), None);
        assert_eq!(normalize_account(""), None);
    }

    #[test]
    fn keys_and_cleanup() {
        let dir = std::env::temp_dir().join(format!("kaskade-mullvad-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(existing_key(&dir), None);
        let r = &parse_relays(RELAYS).unwrap()[0];
        let ours = "aGVsbG8gd29ybGQgdGhpcyBpcyBub3QgYSBrZXkgISE=";
        let manual = "c2VydmVyIGtleSBub3QgcmVhbCBhdCBhbGwgISEhISE=";
        fs::write(dir.join("aaa-manual.conf"), format!("[Interface]\nPrivateKey = {manual}\n")).unwrap();
        // Ohne eigene Config: der Schlüssel aus der von Hand geladenen.
        assert_eq!(existing_key(&dir).as_deref(), Some(manual));
        write_private(&dir.join("de-ber-wg-001.conf"), &config(ours, &["10.66.1.2/32".into()], r), None).unwrap();
        // Eigene zuerst.
        assert_eq!(existing_key(&dir).as_deref(), Some(ours));
        assert!(is_ours(&dir.join("de-ber-wg-001.conf")));
        assert!(!is_ours(&dir.join("aaa-manual.conf")));
        assert!(!crate::sys::others_can_access(&fs::metadata(dir.join("de-ber-wg-001.conf")).unwrap()));
        // Auch eine vorhandene Datei mit zu offenen Rechten wird 600.
        let p = dir.join("open.conf");
        fs::write(&p, "x").unwrap();
        crate::sys::set_mode(&p, 0o644).unwrap();
        write_private(&p, "y", None).unwrap();
        assert!(!crate::sys::others_can_access(&fs::metadata(&p).unwrap()));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn key_format() {
        assert!(valid_key("aGVsbG8gd29ybGQgdGhpcyBpcyBub3QgYSBrZXkgISE="));
        assert!(!valid_key("aGVsbG8gd29ybGQgdGhpcyBpcyBub3QgYSBrZXkgISE"));
        assert!(!valid_key("aGVsbG8gd29ybGQgdGhpcyBpcyBub3QgYSBrZXkgIS$="));
    }

    /// Echte Serverliste laden (Netz nötig): `cargo test mullvad_live -- --ignored`.
    #[test]
    #[ignore]
    fn mullvad_live_relays() {
        let r = fetch_relays().unwrap();
        assert!(r.len() > 100, "{} Server", r.len());
        let p = pick(&r, &[], PER_COUNTRY);
        assert!(p.len() > 40, "{} ausgewählt", p.len());
        eprintln!("{} Server, Auswahl {} aus {} Ländern", r.len(), p.len(), p.iter().map(|r| r.country).collect::<std::collections::BTreeSet<_>>().len());
    }
}
