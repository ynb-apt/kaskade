//! Einblick in Tors Verbindungen: welche Circuits gerade stehen, welche Ziele über welchen
//! Circuit laufen und wer die Relays darin sind.
//!
//! Quellen: `GETINFO circuit-status`, `GETINFO stream-status`, je Relay `GETINFO ns/id/<fp>`
//! (Konsens: Flags, Gewicht) und `GETINFO md/id/<fp>` (Microdescriptor: Familie, Exit-Ports).
//! Sobald eine Verbindung steht, nennt `stream-status` nur noch die IP des Ziels; den Namen
//! liefert das STREAM-Ereignis beim Öffnen ([`note_stream_event`]).
//! Nichts davon wird gespeichert; die Ziele stehen nur im Fenster.

use std::collections::HashMap;
use std::net::IpAddr;
use std::time::{SystemTime, UNIX_EPOCH};

/// Stream-ID → Ziel mit Namen (`host:port`), solange die Verbindung offen ist.
pub type StreamNames = HashMap<u64, String>;

/// Mehr offene Verbindungen gibt es praktisch nie; fehlen CLOSED-Ereignisse, fängt die Liste neu an.
const NAMES_MAX: usize = 4096;

/// Ein Relay in einem Circuit, wie `circuit-status` es nennt.
#[derive(Clone, Debug, PartialEq)]
pub struct HopRef {
    /// Identity-Fingerprint, Hex in Großbuchstaben.
    pub fp: String,
    pub nick: String,
}

/// Ein fertiger Circuit für normalen Verkehr.
#[derive(Clone, Debug, PartialEq)]
pub struct CircuitInfo {
    pub id: u64,
    pub hops: Vec<HopRef>,
    /// Entstehungszeit (Unix-Sekunden, UTC), aus `TIME_CREATED`.
    pub created: Option<u64>,
    /// Teil eines Conflux-Paars (zwei Circuits teilen sich die Verbindungen).
    pub conflux: bool,
    /// SOCKS-Benutzername: Tor Browser trennt so die Websites (meist die Domain in der Adresszeile).
    pub isolation: Option<String>,
    /// Ziele (Host:Port) mit Anzahl der Verbindungen, häufigste zuerst.
    pub streams: Vec<(String, usize)>,
}

impl CircuitInfo {
    pub fn stream_count(&self) -> usize {
        self.streams.iter().map(|(_, n)| n).sum()
    }
}

/// Was der Konsens und der Microdescriptor über ein Relay sagen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RelayInfo {
    pub nick: String,
    pub ip: Option<String>,
    pub cc: Option<&'static str>,
    /// Flags ohne die, die jedes nutzbare Relay hat (Running, Valid, V2Dir).
    pub flags: Vec<String>,
    /// Konsens-Gewicht (`w Bandwidth=`): danach wählt Tor Relays aus.
    pub bw: u32,
    /// Tor-Version, wenn Tor sie mitliefert.
    pub version: Option<String>,
    /// Relays derselben Betreiber-Familie: aus der alten `family`-Zeile oder, seit Tor 0.4.9, gezählt
    /// über alle Microdescriptors mit derselben `family-ids` (siehe [`family_counts`]).
    pub family: usize,
    /// Familienschlüssel (`family-ids`), um die Familie zu zählen.
    pub family_ids: Vec<String>,
    /// Exit-Ports laut Microdescriptor, z. B. „accept 80,443“.
    pub ports: Option<String>,
}

/// Momentaufnahme für den Dialog „Verbindungen“.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Insight {
    /// Circuits mit Verbindungen zuerst, sonst die neuesten.
    pub circuits: Vec<CircuitInfo>,
    pub relays: HashMap<String, RelayInfo>,
    /// Verbindungen, die gerade auf einen Circuit warten.
    pub waiting: usize,
    /// Zeitpunkt der Abfrage (Unix-Sekunden), für das Alter der Circuits.
    pub at: u64,
}

pub fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Zerlegt `circuit-status` (auch die einzeilige Antwort `circuit-status=7 BUILT …`).
pub fn parse_circuits(lines: &[String]) -> Vec<CircuitInfo> {
    let mut out: Vec<CircuitInfo> = lines
        .iter()
        .map(|l| l.strip_prefix("circuit-status=").unwrap_or(l))
        .filter_map(parse_circuit)
        .collect();
    out.sort_by(|a, b| b.id.cmp(&a.id));
    out
}

fn parse_circuit(line: &str) -> Option<CircuitInfo> {
    let mut words = line.split(' ');
    let id = words.next()?.parse().ok()?;
    if words.next()? != "BUILT" {
        return None;
    }
    let hops: Vec<HopRef> = words
        .next()?
        .split(',')
        .map(|h| {
            let h = h.trim_start_matches('$');
            let (fp, nick) = h.split_once(['~', '=']).unwrap_or((h, ""));
            HopRef { fp: fp.to_string(), nick: nick.to_string() }
        })
        .collect();
    let purpose = keyword(line, "PURPOSE").unwrap_or_default();
    let flags = keyword(line, "BUILD_FLAGS").unwrap_or_default();
    let general = purpose == "GENERAL" || purpose == "CONFLUX_LINKED";
    if !general || flags.split(',').any(|f| f == "IS_INTERNAL" || f == "ONEHOP_TUNNEL") || hops.len() < 3 {
        return None;
    }
    Some(CircuitInfo {
        id,
        hops,
        created: keyword(line, "TIME_CREATED").and_then(|t| parse_utc(&t)),
        conflux: purpose == "CONFLUX_LINKED",
        isolation: keyword(line, "SOCKS_USERNAME").filter(|u| !u.is_empty()),
        streams: Vec::new(),
    })
}

/// Wert von `KEY=wert` bzw. `KEY="wert mit Leerzeichen"` in einer Statuszeile.
fn keyword(line: &str, key: &str) -> Option<String> {
    let pat = format!(" {key}=");
    let rest = &line[line.find(&pat)? + pat.len()..];
    if let Some(q) = rest.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = q.chars();
        while let Some(c) = chars.next() {
            match c {
                '\\' => out.extend(chars.next()),
                '"' => return Some(out),
                c => out.push(c),
            }
        }
        None
    } else {
        Some(rest.split(' ').next().unwrap_or("").to_string())
    }
}

/// Ist das Ziel `1.2.3.4:443` bzw. `[2001:db8::1]:443` (statt eines Namens)?
fn is_ip_target(target: &str) -> bool {
    let host = target.rsplit_once(':').map_or(target, |(h, _)| h);
    host.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>().is_ok()
}

/// Wertet ein Ereignis `650 STREAM <ID> <Status> <Circuit> <Ziel> …` aus: Namen beim Öffnen merken,
/// beim Schließen vergessen.
pub fn note_stream_event(names: &mut StreamNames, line: &str) {
    let Some(ev) = line.trim_end().strip_prefix("650 STREAM ") else { return };
    let w: Vec<&str> = ev.split(' ').collect();
    let [id, status, _, target, ..] = w[..] else { return };
    let Ok(id) = id.parse::<u64>() else { return };
    match status {
        "NEW" | "NEWRESOLVE" if !is_ip_target(target) => {
            if names.len() >= NAMES_MAX {
                names.clear();
            }
            names.insert(id, target.to_string());
        }
        "CLOSED" | "FAILED" => {
            names.remove(&id);
        }
        _ => {}
    }
}

/// Ordnet die Verbindungen aus `stream-status` ihren Circuits zu. Gibt zurück, wie viele noch auf
/// einen Circuit warten. Zeilen: `<StreamID> <Status> <CircuitID> <Ziel>`.
pub fn attach_streams(circuits: &mut [CircuitInfo], lines: &[String], names: &StreamNames) -> usize {
    let mut waiting = 0;
    let mut by_circ: HashMap<u64, Vec<String>> = HashMap::new();
    for line in lines.iter().map(|l| l.strip_prefix("stream-status=").unwrap_or(l)) {
        let w: Vec<&str> = line.split(' ').collect();
        let [id, status, circ, target, ..] = w[..] else { continue };
        if matches!(status, "CLOSED" | "FAILED" | "DETACHED") {
            continue;
        }
        // Nach dem Aufbau steht hier die IP; der Name kam mit dem Ereignis beim Öffnen.
        let named = id.parse::<u64>().ok().and_then(|id| names.get(&id)).filter(|_| is_ip_target(target));
        let target = named.map_or(target, String::as_str);
        let target = match target.strip_suffix(":0") {
            // Namensauflösung über Tor (RESOLVE), kein Port.
            Some(host) if status.contains("RESOLVE") => format!("{host} (DNS)"),
            _ => target.to_string(),
        };
        match circ.parse::<u64>() {
            Ok(id) if id > 0 => by_circ.entry(id).or_default().push(target),
            _ => waiting += 1,
        }
    }
    for c in circuits.iter_mut() {
        let Some(list) = by_circ.remove(&c.id) else { continue };
        let mut counts: Vec<(String, usize)> = Vec::new();
        for t in list {
            match counts.iter_mut().find(|(x, _)| *x == t) {
                Some((_, n)) => *n += 1,
                None => counts.push((t, 1)),
            }
        }
        counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        c.streams = counts;
    }
    // Verbindungen auf Circuits, die nicht in der Liste sind (z. B. Onion-Dienste), zählen nicht.
    circuits.sort_by(|a, b| (b.stream_count() > 0).cmp(&(a.stream_count() > 0)).then(b.id.cmp(&a.id)));
    waiting
}

/// Liest die Antworten von `ns/id/<fp>` und `md/id/<fp>`. Das Land setzt der Aufrufer (GeoIP).
pub fn parse_relay(ns: &[String], md: &[String]) -> RelayInfo {
    let mut info = RelayInfo::default();
    for line in ns {
        if let Some(r) = line.strip_prefix("r ") {
            // r <nick> <identity> <digest> <datum> <zeit> <ip> <orport> <dirport>
            let f: Vec<&str> = r.split(' ').collect();
            info.nick = f.first().map(|s| s.to_string()).unwrap_or_default();
            info.ip = f.get(5).filter(|ip| ip.parse::<std::net::Ipv4Addr>().is_ok()).map(|s| s.to_string());
        } else if let Some(s) = line.strip_prefix("s ") {
            info.flags = s.split(' ').filter(|f| !matches!(*f, "Running" | "Valid" | "V2Dir" | "")).map(String::from).collect();
        } else if let Some(v) = line.strip_prefix("v ") {
            info.version = Some(v.trim().to_string());
        } else if let Some(w) = line.strip_prefix("w ") {
            info.bw = w.split(' ').find_map(|kv| kv.strip_prefix("Bandwidth=")).and_then(|v| v.parse().ok()).unwrap_or(0);
        }
    }
    for line in md {
        if let Some(fam) = line.strip_prefix("family ") {
            info.family = fam.split_whitespace().count();
        } else if let Some(ids) = line.strip_prefix("family-ids ") {
            info.family_ids = ids.split_whitespace().map(String::from).collect();
        } else if let Some(p) = line.strip_prefix("p ") {
            info.ports = Some(p.trim().to_string());
        }
    }
    info
}

/// Zählt, wie viele Microdescriptors (aus `GETINFO md/all`, zeilenweise) je Familienschlüssel es gibt.
#[derive(Default)]
pub struct FamilyCounter {
    pub counts: HashMap<String, usize>,
}

impl FamilyCounter {
    pub fn feed(&mut self, line: &str) {
        if let Some(ids) = line.strip_prefix("family-ids ") {
            for id in ids.split_whitespace() {
                *self.counts.entry(id.to_string()).or_default() += 1;
            }
        }
    }
}

/// Größe der Familie laut Familienschlüssel; die alte `family`-Zeile zählt, wenn es keinen gibt.
pub fn family_counts(relays: &mut HashMap<String, RelayInfo>, counts: &HashMap<String, usize>) {
    for r in relays.values_mut() {
        if let Some(n) = r.family_ids.iter().filter_map(|id| counts.get(id)).max() {
            r.family = *n;
        }
    }
}

/// `2026-12-16T18:40:01.123456` (UTC) → Unix-Sekunden.
pub fn parse_utc(s: &str) -> Option<u64> {
    let (date, time) = s.split_once('T')?;
    let mut d = date.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let mut t = time.split(':');
    let h: i64 = t.next()?.parse().ok()?;
    let min: i64 = t.next()?.parse().ok()?;
    let sec: i64 = t.next()?.split('.').next()?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&day) || h > 23 || min > 59 || sec > 60 {
        return None;
    }
    // Tage seit 1970-01-01 (Algorithmus von Howard Hinnant, proleptischer Gregorianischer Kalender).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + h * 3600 + min * 60 + sec).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn circuits_and_streams() {
        let circ = v(&[
            "circuit-status=",
            "3 BUILT $AAA~guard1,$BBB~mid1 BUILD_FLAGS=IS_INTERNAL,NEED_CAPACITY PURPOSE=GENERAL",
            "4 BUILT $AAA~guard1,$CCC~mid2,$DDD~exit2 BUILD_FLAGS=NEED_CAPACITY PURPOSE=GENERAL TIME_CREATED=2026-12-16T18:40:01.123456",
            "5 EXTENDED $AAA~guard1 PURPOSE=GENERAL",
            "7 BUILT $AAA~guard1,$EEE~mid3,$FFF~exit3 PURPOSE=CONFLUX_LINKED SOCKS_USERNAME=\"example.org\" SOCKS_PASSWORD=\"x\"",
            "8 BUILT $AAA~guard1,$GGG~hs,$HHH~rend PURPOSE=HS_CLIENT_REND",
            "9 BUILT $AAA~guard1,$III~m,$JJJ~e BUILD_FLAGS=ONEHOP_TUNNEL PURPOSE=GENERAL",
        ]);
        let mut c = parse_circuits(&circ);
        assert_eq!(c.iter().map(|c| c.id).collect::<Vec<_>>(), [7, 4], "nur fertige allgemeine, neueste zuerst");
        assert_eq!(c[1].hops[2], HopRef { fp: "DDD".into(), nick: "exit2".into() });
        assert_eq!(c[1].created, parse_utc("2026-12-16T18:40:01"));
        assert!(c[0].conflux && !c[1].conflux);
        assert_eq!(c[0].isolation.as_deref(), Some("example.org"));

        let streams = v(&[
            "stream-status=",
            "21 SUCCEEDED 4 www.example.com:443",
            "22 SUCCEEDED 4 www.example.com:443",
            "23 SENTCONNECT 4 1.2.3.4:80",
            "24 SENTRESOLVE 4 torproject.org:0",
            "25 NEW 0 waiting.example:443",
            "26 CLOSED 4 old.example:443",
            "27 SUCCEEDED 8 xyz.onion:80",
        ]);
        let mut names = StreamNames::new();
        // Ereignisse wie Tor sie schickt: erst mit Namen, nach dem Aufbau mit IP.
        for ev in [
            "650 STREAM 23 NEW 0 www.example.com:80 SOURCE_ADDR=127.0.0.1:40001 PURPOSE=USER",
            "650 STREAM 23 SENTCONNECT 4 www.example.com:80",
            "650 STREAM 23 REMAP 4 1.2.3.4:80 SOURCE=EXIT",
            "650 STREAM 23 SUCCEEDED 4 1.2.3.4:80",
            "650 STREAM 30 NEW 0 gone.example:443 SOURCE_ADDR=127.0.0.1:40002 PURPOSE=USER",
            "650 STREAM 30 CLOSED 4 9.9.9.9:443 REASON=DONE",
            "650 STREAM 31 NEW 0 5.6.7.8:443 SOURCE_ADDR=127.0.0.1:40003 PURPOSE=USER",
            "650 CIRC 4 BUILT $A~a,$B~b,$C~c",
            "kaputt",
        ] {
            note_stream_event(&mut names, ev);
        }
        assert_eq!(names.len(), 1, "{names:?}");
        let waiting = attach_streams(&mut c, &streams, &names);
        assert_eq!(waiting, 1);
        assert_eq!(c[0].id, 4, "Circuits mit Verbindungen nach vorn");
        assert_eq!(
            c[0].streams,
            vec![("www.example.com:443".into(), 2), ("torproject.org (DNS)".into(), 1), ("www.example.com:80".into(), 1)]
        );
        assert_eq!(c[0].stream_count(), 4);
        assert!(c[1].streams.is_empty());

        // Einzeilige Antworten.
        let one = parse_circuits(&v(&["circuit-status=12 BUILT $A~a,$B~b,$C~c PURPOSE=GENERAL"]));
        assert_eq!(one.len(), 1);
        let mut one = one;
        assert_eq!(attach_streams(&mut one, &v(&["stream-status=1 SUCCEEDED 12 example.net:443"]), &names), 0);
        assert_eq!(one[0].streams, vec![("example.net:443".into(), 1)]);
        assert_eq!(attach_streams(&mut one, &v(&["stream-status="]), &names), 0);
        assert!(is_ip_target("[2001:db8::1]:443") && is_ip_target("1.2.3.4:80") && !is_ip_target("example.org:443"));
    }

    #[test]
    fn relay_details() {
        let ns = v(&[
            "ns/id/ABCD=",
            "r Hilda AAoQ1DAR6kkoo19hBAX5K0QztNw 3KOxbVj7WrCjq+WbDiefnTSWr2s 2026-12-16 12:00:00 185.220.101.4 9001 0",
            "a [2001:db8::4]:9001",
            "s Exit Fast Guard HSDir Running Stable V2Dir Valid",
            "w Bandwidth=42000",
        ]);
        let md = v(&[
            "md/id/ABCD=",
            "onion-key",
            "ntor-onion-key x",
            "family $AAAA $BBBB $CCCC",
            "p accept 80,443",
            "p6 accept 80,443",
        ]);
        let r = parse_relay(&ns, &md);
        assert_eq!(r.nick, "Hilda");
        assert_eq!(r.ip.as_deref(), Some("185.220.101.4"));
        assert_eq!(r.flags, ["Exit", "Fast", "Guard", "HSDir", "Stable"]);
        assert_eq!(r.bw, 42000);
        assert_eq!(r.family, 3);
        assert_eq!(r.ports.as_deref(), Some("accept 80,443"));
        assert_eq!(r.version, None);
        assert_eq!(parse_relay(&ns, &[]).family, 0);

        // Seit Tor 0.4.9: Familienschlüssel statt Mitgliederliste, gezählt über alle Microdescriptors.
        let md_new = v(&["md/id/X=", "family-ids ed25519:FAM1", "p accept 443"]);
        let mut relays = HashMap::new();
        relays.insert("X".to_string(), parse_relay(&ns, &md_new));
        relays.insert("Y".to_string(), parse_relay(&ns, &md));
        assert_eq!(relays["X"].family_ids, ["ed25519:FAM1"]);
        let mut fc = FamilyCounter::default();
        for l in ["onion-key", "family-ids ed25519:FAM1", "id ed25519 a", "family-ids ed25519:FAM1 ed25519:FAM2", "family-ids ed25519:FAM1", "p accept 80"] {
            fc.feed(l);
        }
        assert_eq!(fc.counts["ed25519:FAM1"], 3);
        family_counts(&mut relays, &fc.counts);
        assert_eq!(relays["X"].family, 3);
        assert_eq!(relays["Y"].family, 3, "alte family-Zeile bleibt");
        assert_eq!(parse_relay(&v(&["v Tor 0.4.8.14"]), &[]).version.as_deref(), Some("Tor 0.4.8.14"));
    }

    #[test]
    fn utc_times() {
        assert_eq!(parse_utc("1970-01-01T00:00:00"), Some(0));
        assert_eq!(parse_utc("2000-03-01T00:00:00.5"), Some(951_868_800));
        assert_eq!(parse_utc("2026-12-16T18:40:01.123456"), Some(1_797_446_401));
        assert_eq!(parse_utc("2024-02-29T12:00:00"), Some(1_709_208_000), "Schalttag");
        assert_eq!(parse_utc("2026-13-01T00:00:00"), None);
        assert_eq!(parse_utc("gestern"), None);
        assert!(now_unix() > 1_700_000_000);
    }

    #[test]
    fn quoted_keywords() {
        assert_eq!(keyword("1 BUILT x SOCKS_USERNAME=\"a \\\"b\\\" c\" PURPOSE=GENERAL", "SOCKS_USERNAME").as_deref(), Some("a \"b\" c"));
        assert_eq!(keyword("1 BUILT x PURPOSE=GENERAL", "PURPOSE").as_deref(), Some("GENERAL"));
        assert_eq!(keyword("1 BUILT x PURPOSE=GENERAL", "REASON"), None);
    }
}
