//! Die Serverseite von SOCKS5 (RFC 1928) mit Benutzername und Passwort (RFC 1929), so weit Tor
//! sie für `Socks5Proxy` braucht: CONNECT zu einer IPv4- oder IPv6-Adresse. Namen löst Tor für
//! Relays nie auf, deshalb gibt es keine Namensauflösung durch den Tunnel.

use std::net::{IpAddr, SocketAddr};

pub const METHOD_NONE: u8 = 0x00;
pub const METHOD_USERPASS: u8 = 0x02;
pub const NO_ACCEPTABLE: u8 = 0xff;

pub const REP_OK: u8 = 0x00;
pub const REP_NET_UNREACHABLE: u8 = 0x03;
pub const REP_HOST_UNREACHABLE: u8 = 0x04;
pub const REP_REFUSED: u8 = 0x05;
pub const REP_COMMAND: u8 = 0x07;
pub const REP_ADDRESS_TYPE: u8 = 0x08;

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

/// Anfrage: `05 cmd 00 atyp addr port`. Ok(Err(code)), wenn die Anfrage gültig, aber nicht
/// erfüllbar ist: Dann geht `code` als Antwort zurück.
pub fn request(buf: &[u8]) -> Parsed<Result<SocketAddr, u8>> {
    if buf.len() < 4 {
        return if buf.first().is_some_and(|v| *v != 5) { Parsed::Bad } else { Parsed::Need };
    }
    if buf[0] != 5 || buf[2] != 0 {
        return Parsed::Bad;
    }
    let addr_len = match buf[3] {
        1 => 4,
        4 => 16,
        3 => match buf.get(4) {
            Some(n) => 1 + *n as usize,
            None => return Parsed::Need,
        },
        _ => return Parsed::Bad,
    };
    let end = 4 + addr_len + 2;
    if buf.len() < end {
        return Parsed::Need;
    }
    let addr = &buf[4..4 + addr_len];
    let ip = match buf[3] {
        1 => <[u8; 4]>::try_from(addr).ok().map(IpAddr::from),
        4 => <[u8; 16]>::try_from(addr).ok().map(IpAddr::from),
        _ => None,
    };
    let port = u16::from_be_bytes([buf[end - 2], buf[end - 1]]);
    let result = match (buf[1], ip) {
        (1, Some(ip)) => Ok(SocketAddr::new(ip, port)),
        (1, None) => Err(REP_ADDRESS_TYPE),
        _ => Err(REP_COMMAND),
    };
    Parsed::Ok(result, end)
}

/// Antwort auf die Anfrage, ohne gebundene Adresse (Tor braucht sie nicht).
pub fn reply(code: u8) -> [u8; 10] {
    [5, code, 0, 1, 0, 0, 0, 0, 0, 0]
}

/// Vergleich in konstanter Zeit: Die Dauer verrät nicht, wie viele Zeichen stimmen.
pub fn same(a: &[u8], b: &[u8]) -> bool {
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
    }

    #[test]
    fn requests() {
        let v4 = [5, 1, 0, 1, 198, 51, 100, 7, 0x01, 0xbb];
        assert_eq!(request(&v4[..6]), Parsed::Need);
        assert_eq!(request(&v4), Parsed::Ok(Ok("198.51.100.7:443".parse().unwrap()), 10));
        let mut v6 = vec![5, 1, 0, 4];
        v6.extend("2001:db8::9".parse::<Ipv6Addr>().unwrap().octets());
        v6.extend([0x23, 0x29]);
        assert_eq!(request(&v6), Parsed::Ok(Ok("[2001:db8::9]:9001".parse().unwrap()), 22));
        // Namen und andere Befehle: gültig, aber abgelehnt.
        let name = [&[5, 1, 0, 3, 11][..], b"example.org", &[0, 80]].concat();
        assert_eq!(request(&name), Parsed::Ok(Err(REP_ADDRESS_TYPE), name.len()));
        assert_eq!(request(&[5, 2, 0, 1, 1, 2, 3, 4, 0, 80]), Parsed::Ok(Err(REP_COMMAND), 10));
        assert_eq!(request(&[5, 1, 0, 9, 0, 0]), Parsed::Bad);
        assert_eq!(request(&[4, 1, 0]), Parsed::Bad);
        assert_eq!(reply(REP_OK)[..4], [5, 0, 0, 1]);
    }
}
