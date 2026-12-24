//! Die Serverseite von SOCKS5 (RFC 1928) mit Benutzername und Passwort (RFC 1929), so weit Tor und
//! die Bridge-Transporte sie brauchen: Tor verbindet sich nur zu IP-Adressen. WebTunnel und meek
//! nennen Namen, die wgsocks dann im Tunnel auflöst. Snowflake braucht für WebRTC auch UDP.

use std::net::{IpAddr, SocketAddr};

pub const METHOD_NONE: u8 = 0x00;
pub const METHOD_USERPASS: u8 = 0x02;
pub const NO_ACCEPTABLE: u8 = 0xff;

pub const REP_OK: u8 = 0x00;
pub const REP_FAILURE: u8 = 0x01;
pub const REP_NET_UNREACHABLE: u8 = 0x03;
pub const REP_HOST_UNREACHABLE: u8 = 0x04;
pub const REP_REFUSED: u8 = 0x05;
pub const REP_COMMAND: u8 = 0x07;
pub const REP_ADDRESS_TYPE: u8 = 0x08;

/// Wohin eine Verbindung gehen soll.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    Addr(SocketAddr),
    Name(String, u16),
}

#[derive(Debug, PartialEq)]
pub enum Request {
    /// CONNECT: eine TCP-Verbindung.
    Connect(Target),
    /// UDP ASSOCIATE: Datagramme über einen eigenen lokalen Port.
    Associate,
}

/// Ergebnis beim Lesen einer Nachricht aus dem bisher Empfangenen.
#[derive(Debug, PartialEq)]
pub enum Parsed<T> {
    /// Noch nicht vollständig.
    Need,
    /// Kein gültiges SOCKS5: Verbindung schließen.
    Bad,
    /// Gelesen, mit der Zahl verbrauchter Bytes.
    Ok(T, usize),
}

/// Begrüßung: `05 n m1..mn`, liefert die angebotenen Methoden.
pub fn greeting(buf: &[u8]) -> Parsed<Vec<u8>> {
    match buf {
        [] | [5] => Parsed::Need,
        [5, n, rest @ ..] => {
            let n = *n as usize;
            if n == 0 {
                Parsed::Bad
            } else if rest.len() < n {
                Parsed::Need
            } else {
                Parsed::Ok(rest[..n].to_vec(), 2 + n)
            }
        }
        _ => Parsed::Bad,
    }
}

/// Anmeldung: `01 ulen user plen pass`.
pub fn auth(buf: &[u8]) -> Parsed<(Vec<u8>, Vec<u8>)> {
    if buf.is_empty() {
        return Parsed::Need;
    }
    if buf[0] != 1 {
        return Parsed::Bad;
    }
    let Some(&ulen) = buf.get(1) else { return Parsed::Need };
    let ulen = ulen as usize;
    let Some(&plen) = buf.get(2 + ulen) else { return Parsed::Need };
    let end = 3 + ulen + plen as usize;
    if buf.len() < end {
        return Parsed::Need;
    }
    Parsed::Ok((buf[2..2 + ulen].to_vec(), buf[3 + ulen..end].to_vec()), end)
}

/// Adresse in SOCKS5: `atyp addr port`. Ok(Err(code)) bei einem Namen, mit dem niemand etwas
/// anfangen kann.
fn address(buf: &[u8]) -> Parsed<Result<Target, u8>> {
    let len = match buf {
        [1, ..] => 4,
        [4, ..] => 16,
        [3, n, ..] => 1 + *n as usize,
        [] | [3] => return Parsed::Need,
        _ => return Parsed::Bad,
    };
    let end = 1 + len + 2;
    if buf.len() < end {
        return Parsed::Need;
    }
    let port = u16::from_be_bytes([buf[end - 2], buf[end - 1]]);
    let addr = &buf[1..1 + len];
    let ip = match buf[0] {
        1 => <[u8; 4]>::try_from(addr).ok().map(IpAddr::from),
        4 => <[u8; 16]>::try_from(addr).ok().map(IpAddr::from),
        // Eine Adresse als Name geschrieben ist trotzdem eine Adresse.
        _ => std::str::from_utf8(&addr[1..]).ok().and_then(|s| s.parse().ok()),
    };
    let target = match ip {
        Some(ip) => Ok(Target::Addr(SocketAddr::new(ip, port))),
        None => host_name(&addr[1..]).map(|name| Target::Name(name, port)).ok_or(REP_ADDRESS_TYPE),
    };
    Parsed::Ok(target, end)
}

/// Ein Name, nach dem man einen Nameserver fragen kann (Umlaute stehen darin als `xn--…`).
fn host_name(raw: &[u8]) -> Option<String> {
    let ok = |b: &u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.');
    let name = std::str::from_utf8(raw).ok()?.trim_end_matches('.');
    let labels = name.split('.').all(|l| (1..=63).contains(&l.len()));
    (name.len() <= 253 && labels && name.bytes().all(|b| ok(&b))).then(|| name.to_ascii_lowercase())
}

/// Anfrage: `05 cmd 00 atyp addr port`. Ok(Err(code)), wenn die Anfrage gültig, aber nicht
/// erfüllbar ist: Dann geht `code` als Antwort zurück.
pub fn request(buf: &[u8]) -> Parsed<Result<Request, u8>> {
    if buf.len() < 4 {
        return if buf.first().is_some_and(|v| *v != 5) { Parsed::Bad } else { Parsed::Need };
    }
    if buf[0] != 5 || buf[2] != 0 {
        return Parsed::Bad;
    }
    let (target, n) = match address(&buf[3..]) {
        Parsed::Need => return Parsed::Need,
        Parsed::Bad => return Parsed::Bad,
        Parsed::Ok(target, n) => (target, 3 + n),
    };
    let result = match buf[1] {
        1 => target.map(Request::Connect),
        // Die Adresse nennt den künftigen Absender, meist 0.0.0.0:0. Sie wird nicht gebraucht.
        3 => Ok(Request::Associate),
        _ => Err(REP_COMMAND),
    };
    Parsed::Ok(result, n)
}

/// Antwort auf die Anfrage, ohne gebundene Adresse (für CONNECT braucht sie niemand).
pub fn reply(code: u8) -> [u8; 10] {
    [5, code, 0, 1, 0, 0, 0, 0, 0, 0]
}

/// Antwort auf UDP ASSOCIATE: An diese Adresse gehen die Datagramme.
pub fn reply_bound(addr: SocketAddr) -> Vec<u8> {
    let mut out = vec![5, REP_OK, 0];
    push_address(&mut out, addr);
    out
}

fn push_address(out: &mut Vec<u8>, addr: SocketAddr) {
    match addr.ip() {
        IpAddr::V4(ip) => {
            out.push(1);
            out.extend_from_slice(&ip.octets());
        }
        IpAddr::V6(ip) => {
            out.push(4);
            out.extend_from_slice(&ip.octets());
        }
    }
    out.extend_from_slice(&addr.port().to_be_bytes());
}

/// Ein Datagramm vom Programm: `00 00 frag atyp addr port daten`. Bruchstücke (frag ≠ 0) und
/// Namen als Ziel braucht Snowflake nicht, sie fallen weg.
pub fn datagram(buf: &[u8]) -> Option<(SocketAddr, &[u8])> {
    let rest = buf.strip_prefix(&[0, 0, 0])?;
    match address(rest) {
        Parsed::Ok(Ok(Target::Addr(addr)), n) => Some((addr, &rest[n..])),
        _ => None,
    }
}

/// Dasselbe in Gegenrichtung: Kopf mit dem Absender, dann die Daten.
pub fn wrap_datagram(from: SocketAddr, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(22 + data.len());
    out.extend_from_slice(&[0, 0, 0]);
    push_address(&mut out, from);
    out.extend_from_slice(data);
    out
}

/// Stimmt die Anmeldung? Entweder Name und Passwort (`Socks5ProxyUsername` in der torrc und die
/// Proxy-Adresse der Transporte) oder das Passwort als Argument `key=` einer Bridge-Zeile. Tor kann
/// einen Proxy und fremde Transporte nicht gleichzeitig: Neben Bridges mit obfs4 & Co. laufen die
/// einfachen deshalb über wgsocks als Transport. Dessen Argumente schickt Tor als Namen und dazu
/// ein Nullbyte als Passwort.
pub fn login_ok(user: &[u8], pass: &[u8], login: &(String, String)) -> bool {
    let key = [b"key=", login.1.as_bytes()].concat();
    // Immer alles vergleichen, auch wenn der Name schon falsch ist (gleiche Dauer).
    (same(user, login.0.as_bytes()) & same(pass, login.1.as_bytes())) | (same(user, &key) & same(pass, &[0]))
}

/// Vergleich in konstanter Zeit: Die Dauer verrät nicht, wie viele Zeichen stimmen.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv6Addr;

    #[test]
    fn greeting_in_pieces() {
        assert_eq!(greeting(&[]), Parsed::Need);
        assert_eq!(greeting(&[5, 2, 0]), Parsed::Need);
        assert_eq!(greeting(&[5, 2, 0, 2, 0x16]), Parsed::Ok(vec![0, 2], 4));
        assert_eq!(greeting(&[4, 1, 0]), Parsed::Bad, "SOCKS4");
        assert_eq!(greeting(&[5, 0]), Parsed::Bad);
    }

    #[test]
    fn login() {
        let msg = [&[1, 7][..], b"kaskade", &[3], b"abc"].concat();
        assert_eq!(auth(&msg[..5]), Parsed::Need);
        assert_eq!(auth(&msg[..10]), Parsed::Need);
        assert_eq!(auth(&msg), Parsed::Ok((b"kaskade".to_vec(), b"abc".to_vec()), msg.len()));
        assert_eq!(auth(&[5, 1]), Parsed::Bad);
        assert!(same(b"geheim", b"geheim") && !same(b"geheim", b"geheiM") && !same(b"geheim", b"geheim!"));
        let ok = |user: &[u8], pass: &[u8]| login_ok(user, pass, &("kaskade".into(), "geheim".into()));
        assert!(ok(b"kaskade", b"geheim") && ok(b"key=geheim", &[0]), "als Proxy und als Transport");
        for (user, pass) in [(&b"kaskade"[..], &b"falsch"[..]), (b"", b"geheim"), (b"key=falsch", &[0]), (b"key=geheim", b"x"), (b"kaskade", &[0])] {
            assert!(!ok(user, pass), "{user:?} {pass:?}");
        }
    }

    fn name_request(name: &[u8], port: u16) -> Vec<u8> {
        [&[5, 1, 0, 3, name.len() as u8][..], name, &port.to_be_bytes()].concat()
    }

    #[test]
    fn requests() {
        let addr = |s: &str| Ok(Request::Connect(Target::Addr(s.parse().unwrap())));
        let v4 = [5, 1, 0, 1, 198, 51, 100, 7, 0x01, 0xbb];
        assert_eq!(request(&v4[..6]), Parsed::Need);
        assert_eq!(request(&v4), Parsed::Ok(addr("198.51.100.7:443"), 10));
        let mut v6 = vec![5, 1, 0, 4];
        v6.extend("2001:db8::9".parse::<Ipv6Addr>().unwrap().octets());
        v6.extend([0x23, 0x29]);
        assert_eq!(request(&v6), Parsed::Ok(addr("[2001:db8::9]:9001"), 22));
        assert_eq!(request(&[5, 2, 0, 1, 1, 2, 3, 4, 0, 80]), Parsed::Ok(Err(REP_COMMAND), 10), "BIND");
        assert_eq!(request(&[5, 3, 0, 1, 0, 0, 0, 0, 0, 0]), Parsed::Ok(Ok(Request::Associate), 10));
        assert_eq!(request(&[5, 1, 0, 9, 0, 0]), Parsed::Bad);
        assert_eq!(request(&[4, 1, 0]), Parsed::Bad);
        assert_eq!(reply(REP_OK)[..4], [5, 0, 0, 1]);
        assert_eq!(reply_bound("127.0.0.1:258".parse().unwrap()), [5, 0, 0, 1, 127, 0, 0, 1, 1, 2]);
    }

    #[test]
    fn names() {
        let name = name_request(b"Bridge.Example.org.", 443);
        for n in [4, 5, 10, name.len() - 1] {
            assert_eq!(request(&name[..n]), Parsed::Need, "{n} Bytes");
        }
        let want = Request::Connect(Target::Name("bridge.example.org".into(), 443));
        assert_eq!(request(&name), Parsed::Ok(Ok(want), name.len()));
        let ip = name_request(b"192.0.2.4", 80);
        let want = Request::Connect(Target::Addr("192.0.2.4:80".parse().unwrap()));
        assert_eq!(request(&ip), Parsed::Ok(Ok(want), ip.len()));
        let long = [b'a'; 64];
        for bad in [&b""[..], b"zwei worte", b"a..b", b"\xff\xfe", b"a\0b", &long] {
            let msg = name_request(bad, 80);
            assert_eq!(request(&msg), Parsed::Ok(Err(REP_ADDRESS_TYPE), msg.len()), "{bad:?}");
        }
    }

    #[test]
    fn datagrams() {
        for addr in ["198.51.100.7:3478", "[2001:db8::9]:53"] {
            let addr: SocketAddr = addr.parse().unwrap();
            let msg = wrap_datagram(addr, b"stun");
            assert_eq!(datagram(&msg), Some((addr, &b"stun"[..])));
            assert_eq!(datagram(&msg[..8]), None, "abgeschnitten");
        }
        let addr: SocketAddr = "198.51.100.7:3478".parse().unwrap();
        assert_eq!(datagram(&wrap_datagram(addr, b"")), Some((addr, &b""[..])));
        let mut fragment = wrap_datagram(addr, b"x");
        fragment[2] = 1;
        assert_eq!(datagram(&fragment), None);
        assert_eq!(datagram(&[&[0, 0, 0, 3, 7][..], b"example", &[0, 53, 1]].concat()), None, "Name");
        assert_eq!(datagram(&[]), None);
    }
}
