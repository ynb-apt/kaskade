//! Ports auf `127.0.0.1`, die kaskade selbst bedient.
//!
//! - [`Forward::unix`]: leitet an einen Unix-Socket weiter. Mit VPN läuft Tor in einem eigenen
//!   Netz-Namespace. Dessen `127.0.0.1` ist von außen nicht erreichbar, ein Unix-Socket im
//!   Dateisystem dagegen schon. So bleiben SOCKS- und Control-Port unter den gewohnten Adressen.
//! - [`Forward::http`]: ein HTTP-Proxy für Programme, die kein SOCKS können. Er nimmt
//!   `CONNECT host:port` (HTTPS) und einfache `http://`-Anfragen an und reicht sie per SOCKS5 an
//!   Tor weiter. Tors eigener `HTTPTunnelPort` geht nicht auf Unix-Sockets, also nicht im Namespace.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Wohin der HTTP-Proxy seine SOCKS-Verbindungen aufbaut.
#[derive(Clone, Debug)]
pub enum Upstream {
    Tcp(u16),
    Unix(PathBuf),
}

/// Ein Stream, den man klonen und halb schließen kann (TCP oder Unix).
trait Sock: Read + Write + Send + 'static {
    fn clone_box(&self) -> io::Result<Box<dyn Sock>>;
    fn close_write(&self);
}

impl Sock for TcpStream {
    fn clone_box(&self) -> io::Result<Box<dyn Sock>> {
        Ok(Box::new(self.try_clone()?))
    }
    fn close_write(&self) {
        let _ = self.shutdown(Shutdown::Write);
    }
}

/// Ohne Unix-Sockets (Windows) gibt es weder VPN noch Tor im Namespace: Verbinden scheitert.
#[cfg(not(unix))]
struct UnixStream;

#[cfg(not(unix))]
impl UnixStream {
    fn connect<P: AsRef<std::path::Path>>(_: P) -> io::Result<Self> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "Unix sockets need Linux or macOS"))
    }
    fn try_clone(&self) -> io::Result<Self> {
        Ok(UnixStream)
    }
    fn shutdown(&self, _: Shutdown) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(not(unix))]
impl Read for UnixStream {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Ok(0)
    }
}

#[cfg(not(unix))]
impl Write for UnixStream {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Sock for UnixStream {
    fn clone_box(&self) -> io::Result<Box<dyn Sock>> {
        Ok(Box::new(self.try_clone()?))
    }
    fn close_write(&self) {
        let _ = self.shutdown(Shutdown::Write);
    }
}

impl Upstream {
    fn connect(&self) -> io::Result<Box<dyn Sock>> {
        Ok(match self {
            Upstream::Tcp(port) => Box::new(TcpStream::connect(("127.0.0.1", *port))?),
            Upstream::Unix(p) => Box::new(UnixStream::connect(p)?),
        })
    }
}

pub struct Forward {
    port: u16,
    stop: Arc<AtomicBool>,
    accept: Option<JoinHandle<()>>,
}

impl Forward {
    /// `127.0.0.1:port` → Unix-Socket.
    pub fn unix(port: u16, target: PathBuf) -> io::Result<Self> {
        Self::serve(port, move |tcp| {
            let unix = UnixStream::connect(&target)?;
            pipe(Box::new(tcp), Box::new(unix))
        })
    }

    /// HTTP-Proxy auf `127.0.0.1:port`, alles geht per SOCKS5 an Tor.
    pub fn http(port: u16, upstream: Upstream) -> io::Result<Self> {
        Self::serve(port, move |tcp| http_client(tcp, &upstream))
    }

    fn serve(port: u16, handle: impl Fn(TcpStream) -> io::Result<()> + Send + Sync + 'static) -> io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", port))?;
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let handle = Arc::new(handle);
        let accept = thread::spawn(move || {
            for conn in listener.incoming() {
                if flag.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(tcp) = conn else { continue };
                let h = handle.clone();
                thread::spawn(move || {
                    let _ = h(tcp);
                });
            }
        });
        Ok(Self { port, stop, accept: Some(accept) })
    }
}

impl Drop for Forward {
    /// Gibt den Port sofort frei, damit ein neues Tor ihn gleich wieder belegen kann.
    /// Offene Verbindungen enden, sobald Tor seine Seite schließt.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // accept() wartet blockierend; eine Verbindung zu uns selbst weckt es auf.
        if TcpStream::connect(("127.0.0.1", self.port)).is_ok() {
            if let Some(h) = self.accept.take() {
                let _ = h.join();
            }
        }
    }
}

/// Kopiert in beide Richtungen, bis beide Seiten fertig sind.
fn pipe(a: Box<dyn Sock>, b: Box<dyn Sock>) -> io::Result<()> {
    let (mut a_in, a_out) = (a.clone_box()?, a);
    let (mut b_in, b_out) = (b.clone_box()?, b);
    let up = thread::spawn(move || {
        let mut b_out = b_out;
        let _ = io::copy(&mut a_in, &mut b_out);
        b_out.close_write();
    });
    let mut a_out = a_out;
    let _ = io::copy(&mut b_in, &mut a_out);
    a_out.close_write();
    let _ = up.join();
    Ok(())
}

// ---------------------------------------------------------------- HTTP → SOCKS5

/// Erste Zeile und Kopfzeilen einer Anfrage.
struct Head {
    method: String,
    target: String,
    version: String,
    headers: Vec<String>,
}

fn read_head(r: &mut impl BufRead) -> io::Result<Head> {
    let bad = |m: &str| io::Error::new(io::ErrorKind::InvalidData, m.to_string());
    let mut line = String::new();
    let mut size = 0;
    r.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let (Some(method), Some(target), Some(version)) = (parts.next(), parts.next(), parts.next()) else {
        return Err(bad(t!("keine HTTP-Anfrage", "not an HTTP request")));
    };
    let mut head = Head { method: method.into(), target: target.into(), version: version.into(), headers: Vec::new() };
    loop {
        let mut l = String::new();
        let n = r.read_line(&mut l)?;
        size += n;
        if n == 0 || size > 32 * 1024 {
            return Err(bad(t!("Kopfzeilen unvollständig oder zu groß", "headers incomplete or too large")));
        }
        let l = l.trim_end_matches(['\r', '\n']);
        if l.is_empty() {
            return Ok(head);
        }
        head.headers.push(l.to_string());
    }
}

/// `host:port`, auch `[v6]:port`; ohne Port gilt `default`.
fn split_host(s: &str, default: u16) -> Option<(String, u16)> {
    if let Some(rest) = s.strip_prefix('[') {
        let (h, after) = rest.split_once(']')?;
        let port = match after.strip_prefix(':') {
            Some(p) => p.parse().ok()?,
            None => default,
        };
        return Some((h.to_string(), port));
    }
    match s.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') => Some((h.to_string(), p.parse().ok()?)),
        _ => Some((s.to_string(), default)),
    }
    .filter(|(h, _)| !h.is_empty())
}

/// SOCKS5 ohne Anmeldung, Ziel als Name: Tor löst ihn selbst auf (kein DNS-Leck).
fn socks_connect(up: &Upstream, host: &str, port: u16) -> Result<Box<dyn Sock>, String> {
    let mut s = up.connect().map_err(|e| tf!("Tor nicht erreichbar: {e}", "Tor not reachable: {e}"; e))?;
    let io = |e: io::Error| format!("SOCKS: {e}");
    if host.len() > 255 {
        return Err(t!("Hostname zu lang", "host name too long").into());
    }
    s.write_all(&[5, 1, 0]).map_err(io)?;
    let mut hello = [0u8; 2];
    s.read_exact(&mut hello).map_err(io)?;
    if hello != [5, 0] {
        return Err(t!("SOCKS-Server verlangt eine Anmeldung", "SOCKS server asks for authentication").into());
    }
    let mut req = vec![5, 1, 0, 3, host.len() as u8];
    req.extend_from_slice(host.as_bytes());
    req.extend_from_slice(&port.to_be_bytes());
    s.write_all(&req).map_err(io)?;
    let mut rep = [0u8; 4];
    s.read_exact(&mut rep).map_err(io)?;
    if rep[1] != 0 {
        return Err(match rep[1] {
            1 => t!("Tor: allgemeiner Fehler (Exit erreicht das Ziel nicht)", "Tor: general failure (exit cannot reach the target)").into(),
            2 => t!("Tor: vom Exit nicht erlaubt", "Tor: not allowed by the exit").into(),
            3 | 4 => t!("Tor: Ziel nicht erreichbar", "Tor: target unreachable").into(),
            5 => t!("Tor: Verbindung abgelehnt", "Tor: connection refused").into(),
            6 => t!("Tor: Zeitüberschreitung", "Tor: timed out").into(),
            n => tf!("Tor: SOCKS-Fehler {n}", "Tor: SOCKS error {n}"; n),
        });
    }
    // Gebundene Adresse überspringen.
    let skip = match rep[3] {
        1 => 4 + 2,
        4 => 16 + 2,
        3 => {
            let mut l = [0u8; 1];
            s.read_exact(&mut l).map_err(io)?;
            l[0] as usize + 2
        }
        _ => return Err(t!("SOCKS: unbekannte Antwort", "SOCKS: unknown reply").into()),
    };
    let mut rest = vec![0u8; skip];
    s.read_exact(&mut rest).map_err(io)?;
    Ok(s)
}

fn http_error(tcp: &mut TcpStream, code: &str, msg: &str) {
    let body = format!("kaskade: {msg}\n");
    let _ = write!(
        tcp,
        "HTTP/1.1 {code}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

fn http_client(tcp: TcpStream, up: &Upstream) -> io::Result<()> {
    tcp.set_read_timeout(Some(Duration::from_secs(30)))?;
    let mut reader = BufReader::new(tcp.try_clone()?);
    let mut tcp = tcp;
    let head = match read_head(&mut reader) {
        Ok(h) => h,
        Err(e) => {
            http_error(&mut tcp, "400 Bad Request", &e.to_string());
            return Ok(());
        }
    };
    // Was der Client schon nach dem Kopf geschickt hat (z. B. ein POST-Body), geht mit.
    let early = reader.buffer().to_vec();
    tcp.set_read_timeout(None)?;

    if head.method.eq_ignore_ascii_case("CONNECT") {
        let Some((host, port)) = split_host(&head.target, 443) else {
            http_error(&mut tcp, "400 Bad Request", t!("Ziel fehlt", "target missing"));
            return Ok(());
        };
        match socks_connect(up, &host, port) {
            Ok(mut s) => {
                tcp.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")?;
                if !early.is_empty() {
                    s.write_all(&early)?;
                }
                pipe(Box::new(tcp), s)
            }
            Err(e) => {
                http_error(&mut tcp, "502 Bad Gateway", &e);
                Ok(())
            }
        }
    } else {
        // Einfaches http://host/pfad: Anfrage umschreiben, eine Anfrage pro Verbindung.
        let Some(rest) = head.target.strip_prefix("http://") else {
            http_error(&mut tcp, "400 Bad Request", t!("nur http:// oder CONNECT (HTTPS)", "only http:// or CONNECT (HTTPS)"));
            return Ok(());
        };
        let (authority, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        let Some((host, port)) = split_host(authority, 80) else {
            http_error(&mut tcp, "400 Bad Request", t!("Ziel fehlt", "target missing"));
            return Ok(());
        };
        let mut s = match socks_connect(up, &host, port) {
            Ok(s) => s,
            Err(e) => {
                http_error(&mut tcp, "502 Bad Gateway", &e);
                return Ok(());
            }
        };
        let mut req = format!("{} {path} {}\r\n", head.method, head.version);
        for h in &head.headers {
            let name = h.split(':').next().unwrap_or("").trim().to_ascii_lowercase();
            if name == "proxy-connection" || name == "connection" || name == "keep-alive" {
                continue;
            }
            req.push_str(h);
            req.push_str("\r\n");
        }
        req.push_str("Connection: close\r\n\r\n");
        s.write_all(req.as_bytes())?;
        s.write_all(&early)?;
        pipe(Box::new(tcp), s)
    }
}

// Die Tests brauchen Unix-Sockets.
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kaskade-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn free_port() -> u16 {
        TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
    }

    #[test]
    fn forwards_both_ways_and_frees_port() {
        let dir = temp("fwd");
        let sock = dir.join("echo.sock");
        let server = UnixListener::bind(&sock).unwrap();
        thread::spawn(move || {
            for c in server.incoming().flatten() {
                let mut c = c;
                let mut buf = [0u8; 64];
                let n = c.read(&mut buf).unwrap();
                c.write_all(&[b"echo:".as_slice(), &buf[..n]].concat()).unwrap();
            }
        });
        let port = free_port();
        let fwd = Forward::unix(port, sock.clone()).unwrap();
        for _ in 0..3 {
            let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
            c.write_all(b"hallo").unwrap();
            c.shutdown(Shutdown::Write).unwrap();
            let mut got = String::new();
            c.read_to_string(&mut got).unwrap();
            assert_eq!(got, "echo:hallo");
        }
        drop(fwd);
        // Startet ein anderer Test gerade ein Programm, erbt es den Port für den Moment bis zu exec().
        let free = || TcpListener::bind(("127.0.0.1", port)).is_ok();
        assert!((0..100).any(|_| free() || { thread::sleep(std::time::Duration::from_millis(10)); false }), "Port nach Drop frei");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Mini-SOCKS5 auf einem Unix-Socket: merkt sich das Ziel und antwortet als „Server“.
    fn fake_socks(sock: PathBuf) -> std::sync::mpsc::Receiver<String> {
        let (tx, rx) = std::sync::mpsc::channel();
        let server = UnixListener::bind(&sock).unwrap();
        thread::spawn(move || {
            for c in server.incoming().flatten() {
                let tx = tx.clone();
                thread::spawn(move || {
                    let mut c = c;
                    let mut b = [0u8; 3];
                    c.read_exact(&mut b).unwrap();
                    c.write_all(&[5, 0]).unwrap();
                    let mut h = [0u8; 5];
                    c.read_exact(&mut h).unwrap();
                    assert_eq!(&h[..4], &[5, 1, 0, 3], "Ziel als Hostname");
                    let mut name = vec![0u8; h[4] as usize + 2];
                    c.read_exact(&mut name).unwrap();
                    let port = u16::from_be_bytes([name[name.len() - 2], name[name.len() - 1]]);
                    let host = String::from_utf8(name[..name.len() - 2].to_vec()).unwrap();
                    if host == "kaputt.example" {
                        c.write_all(&[5, 4, 0, 1, 0, 0, 0, 0, 0, 0]).unwrap();
                        return;
                    }
                    c.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 80]).unwrap();
                    // Alles, was kommt, mit Ziel davor zurückschicken.
                    let mut got = Vec::new();
                    let mut buf = [0u8; 4096];
                    loop {
                        let n = c.read(&mut buf).unwrap();
                        if n == 0 {
                            break;
                        }
                        got.extend_from_slice(&buf[..n]);
                        if got.ends_with(b"\r\n\r\n") || got.ends_with(b"ENDE") {
                            break;
                        }
                    }
                    let text = String::from_utf8_lossy(&got).to_string();
                    tx.send(format!("{host}:{port}\n{text}")).unwrap();
                    c.write_all(format!("ANTWORT von {host}").as_bytes()).unwrap();
                });
            }
        });
        rx
    }

    fn ask(port: u16, req: &str) -> String {
        let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
        c.write_all(req.as_bytes()).unwrap();
        let mut got = String::new();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let _ = c.read_to_string(&mut got);
        got
    }

    #[test]
    fn http_proxy_speaks_connect_and_plain_http() {
        let dir = temp("http");
        let sock = dir.join("socks.sock");
        let seen = fake_socks(sock.clone());
        let port = free_port();
        let _p = Forward::http(port, Upstream::Unix(sock)).unwrap();

        // CONNECT: 200, danach Tunnel.
        let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
        c.write_all(b"CONNECT example.org:443 HTTP/1.1\r\nHost: example.org:443\r\n\r\n").unwrap();
        let mut buf = [0u8; 39];
        c.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"HTTP/1.1 200 Connection established\r\n\r\n");
        c.write_all(b"TLS-DATEN ENDE").unwrap();
        let mut rest = String::new();
        c.read_to_string(&mut rest).unwrap();
        assert_eq!(rest, "ANTWORT von example.org");
        assert_eq!(seen.recv().unwrap(), "example.org:443\nTLS-DATEN ENDE");

        // Einfaches HTTP: Anfrage wird auf den Pfad umgeschrieben, Proxy-Kopfzeilen fallen weg.
        let got = ask(port, "GET http://[2001:db8::1]:8080/a?b=1 HTTP/1.1\r\nHost: x\r\nProxy-Connection: keep-alive\r\n\r\n");
        assert_eq!(got, "ANTWORT von 2001:db8::1");
        assert_eq!(seen.recv().unwrap(), "2001:db8::1:8080\nGET /a?b=1 HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");

        // Fehler von Tor → 502 mit Grund.
        let got = ask(port, "CONNECT kaputt.example:443 HTTP/1.1\r\n\r\n");
        assert!(got.starts_with("HTTP/1.1 502") && got.contains("Ziel nicht erreichbar"), "{got}");
        let got = ask(port, "GET ftp://x/ HTTP/1.1\r\n\r\n");
        assert!(got.starts_with("HTTP/1.1 400"), "{got}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn host_parsing() {
        assert_eq!(split_host("example.org:443", 1), Some(("example.org".into(), 443)));
        assert_eq!(split_host("example.org", 80), Some(("example.org".into(), 80)));
        assert_eq!(split_host("[::1]:8080", 80), Some(("::1".into(), 8080)));
        assert_eq!(split_host("[::1]", 80), Some(("::1".into(), 80)));
        assert_eq!(split_host("x:notaport", 80), None);
        assert_eq!(split_host(":443", 80), None);
    }
}
