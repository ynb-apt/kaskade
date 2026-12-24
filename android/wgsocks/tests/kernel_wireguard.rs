//! Ende zu Ende gegen WireGuard im Linux-Kernel, in einem eigenen User- und Netz-Namespace, also
//! ohne root und ohne das echte Netz anzufassen:
//!
//!   cargo test --test kernel_wireguard -- --ignored --nocapture
//!
//! Braucht das Kernel-Modul wireguard, `ip`, `wg` (wireguard-tools) und `unshare`. Ist
//! WGSOCKS_TEST_IN_NAMESPACE schon gesetzt, läuft er gleich hier: Die CI startet ihn so als root
//! mit `sudo env WGSOCKS_TEST_IN_NAMESPACE=1 unshare -n`, weil ihm im User-Namespace der
//! Ubuntu-Runner die Rechte für /home/runner fehlen.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const INSIDE: &str = "WGSOCKS_TEST_IN_NAMESPACE";

fn sh(cmd: &str) -> String {
    let out = Command::new("sh").args(["-c", cmd]).output().expect("sh");
    assert!(out.status.success(), "{cmd}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// Ein TCP-Dienst, der alles zurückschickt.
fn echo(on: &str) {
    let listener = TcpListener::bind(on).unwrap();
    std::thread::spawn(move || {
        for s in listener.incoming() {
            let mut s = s.unwrap();
            std::thread::spawn(move || {
                let mut r = s.try_clone().unwrap();
                let _ = std::io::copy(&mut r, &mut s);
                let _ = s.shutdown(Shutdown::Write);
            });
        }
    });
}

/// Ein Nameserver mit erfundenen Einträgen. Zurück kommen die gefragten Namen mit dem Typ.
fn nameserver(on: &str) -> std::sync::mpsc::Receiver<(String, u16)> {
    let socket = UdpSocket::bind(on).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = [0u8; 512];
        while let Ok((n, from)) = socket.recv_from(&mut buf) {
            let (mut pos, mut name) = (12, String::new());
            while buf[pos] != 0 {
                let len = buf[pos] as usize;
                name += &format!("{}{}", if name.is_empty() { "" } else { "." }, String::from_utf8_lossy(&buf[pos + 1..pos + 1 + len]));
                pos += 1 + len;
            }
            let kind = u16::from_be_bytes([buf[pos + 1], buf[pos + 2]]);
            let question = &buf[12..pos + 5];
            assert_eq!(n, pos + 5, "nur eine Frage");
            // Antworten: Name als Verweis auf die Frage (c0 0c), Klasse IN, 60 s gültig.
            let record = |owner: &[u8], kind: u8, data: &[u8]| [owner, &[0, kind, 0, 1, 0, 0, 0, 60, 0, data.len() as u8], data].concat();
            let answers: Vec<Vec<u8>> = match (name.as_str(), kind) {
                ("bridge.example.org", 1) => vec![record(&[0xc0, 12], 1, &[10, 77, 0, 1])],
                // Über einen CNAME, wie bei CDNs üblich.
                ("front.example.org", 1) => {
                    let alias = b"\x03cdn\x07example\x03org\x00";
                    vec![record(&[0xc0, 12], 5, alias), record(alias, 1, &[10, 77, 0, 1])]
                }
                ("nur-ipv6.example.org", 28) => {
                    let ip: std::net::Ipv6Addr = "fd77::1".parse().unwrap();
                    vec![record(&[0xc0, 12], 28, &ip.octets())]
                }
                _ => vec![],
            };
            // Rcode 3 (NXDOMAIN) nur für den Namen, den es gar nicht gibt.
            let rcode = if name.starts_with("gibts-nicht") { 3 } else { 0 };
            let head = [buf[0], buf[1], 0x81, 0x80 | rcode, 0, 1, 0, answers.len() as u8, 0, 0, 0, 0];
            socket.send_to(&[&head[..], question, &answers.concat()].concat(), from).unwrap();
            let _ = tx.send((name, kind));
        }
    });
    rx
}

/// CONNECT zu einem Namen.
fn by_name(name: &str, port: u16) -> Vec<u8> {
    [&[5, 1, 0, 3, name.len() as u8][..], name.as_bytes(), &port.to_be_bytes()].concat()
}

/// SOCKS5 mit Anmeldung bis zur Antwort; liefert den Antwortcode.
fn socks(port: u16, pass: &str, request: &[u8]) -> (TcpStream, u8) {
    let (s, reply) = socks_reply(port, pass, request);
    (s, reply[1])
}

fn socks_reply(port: u16, pass: &str, request: &[u8]) -> (TcpStream, [u8; 10]) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(40))).unwrap();
    s.write_all(&[5, 2, 0, 2]).unwrap();
    let mut b = [0u8; 2];
    s.read_exact(&mut b).unwrap();
    assert_eq!(b, [5, 2], "Anmeldung verlangt");
    s.write_all(&[&[1, 7][..], b"kaskade", &[pass.len() as u8], pass.as_bytes()].concat()).unwrap();
    s.read_exact(&mut b).unwrap();
    if b != [1, 0] {
        return (s, [0xff; 10]);
    }
    s.write_all(request).unwrap();
    let mut r = [0u8; 10];
    s.read_exact(&mut r).unwrap();
    (s, r)
}

/// Datagramm mit SOCKS5-Kopf an eine IPv4-Adresse.
fn wrapped(to: &str, data: &[u8]) -> Vec<u8> {
    let SocketAddr::V4(to) = to.parse().unwrap() else { panic!("IPv4") };
    [&[0, 0, 0, 1][..], &to.ip().octets(), &to.port().to_be_bytes(), data].concat()
}

#[test]
#[ignore]
fn through_kernel_wireguard() {
    if std::env::var_os(INSIDE).is_none() {
        // Sich selbst in einem neuen Namespace noch einmal starten.
        let status = Command::new("unshare")
            .args(["-Urn", "--"])
            .arg(std::env::current_exe().unwrap())
            .args(["through_kernel_wireguard", "--exact", "--ignored", "--nocapture"])
            .env(INSIDE, "1")
            .status()
            .expect("unshare");
        assert!(status.success());
        return;
    }
    let dir = std::env::temp_dir().join(format!("wgsocks-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (server_key, client_key) = (sh("wg genkey"), sh("wg genkey"));
    let server_pub = sh(&format!("echo {server_key} | wg pubkey"));
    let client_pub = sh(&format!("echo {client_key} | wg pubkey"));

    // Der „Server“: WireGuard im Kernel, dahinter Echo-Dienste und ein Nameserver.
    sh("ip link set lo up && ip link add wg0 type wireguard");
    // Den Schlüssel über stdin statt als Datei: So liegt er nirgends auf der Platte.
    sh(&format!(
        "echo {server_key} | wg set wg0 listen-port 51820 private-key /dev/stdin peer {client_pub} allowed-ips 10.77.0.2/32,fd77::2/128"
    ));
    sh("ip addr add 10.77.0.1/24 dev wg0 && ip addr add fd77::1/64 dev wg0 nodad && ip link set wg0 up");
    echo("10.77.0.1:7777");
    echo("[fd77::1]:7777");
    let asked = nameserver("10.77.0.1:53");
    let udp_echo = UdpSocket::bind("10.77.0.1:7778").unwrap();
    std::thread::spawn(move || {
        let mut buf = [0u8; 2048];
        while let Ok((n, from)) = udp_echo.recv_from(&mut buf) {
            udp_echo.send_to(&buf[..n], from).unwrap();
        }
    });

    let conf = dir.join("wg.conf");
    std::fs::write(
        &conf,
        format!(
            "[Interface]\nPrivateKey = {client_key}\nAddress = 10.77.0.2/32, fd77::2/128\nDNS = 10.77.0.1\n\n\
             [Peer]\nPublicKey = {server_pub}\nAllowedIPs = 0.0.0.0/0, ::/0\nEndpoint = 127.0.0.1:51820\nPersistentKeepalive = 25\n"
        ),
    )
    .unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_wgsocks"))
        .args(["--config", conf.to_str().unwrap(), "--exit-with-stdin"])
        .env("WGSOCKS_AUTH", "kaskade:geheim")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let first = lines.next().unwrap().unwrap();
    let port: u16 = first.strip_prefix("LISTEN ").unwrap_or_else(|| panic!("{first}")).parse().unwrap();
    let t0 = Instant::now();
    assert_eq!(lines.next().unwrap().unwrap(), "HANDSHAKE");
    println!("Handshake nach {:?}", t0.elapsed());
    assert!(sh("wg show wg0 latest-handshakes").split_whitespace().nth(1).is_some_and(|t| t != "0"));

    // Daten hin und zurück: 8 MiB durch den Tunnel zum Echo-Dienst.
    let (mut s, code) = socks(port, "geheim", &[5, 1, 0, 1, 10, 77, 0, 1, 0x1e, 0x61]);
    assert_eq!(code, 0, "CONNECT");
    let data: Vec<u8> = (0..8 * 1024 * 1024u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
    let mut w = s.try_clone().unwrap();
    let sent = data.clone();
    let t0 = Instant::now();
    let writer = std::thread::spawn(move || {
        w.write_all(&sent).unwrap();
        w.shutdown(Shutdown::Write).unwrap();
    });
    let mut back = Vec::new();
    s.read_to_end(&mut back).unwrap();
    writer.join().unwrap();
    let secs = t0.elapsed().as_secs_f64();
    assert!(back == data, "Echo verfälscht: {} statt {} Bytes", back.len(), data.len());
    println!("8 MiB hin und zurück in {secs:.2} s ({:.0} Mbit/s je Richtung)", 8.0 * 8.0 / secs);

    // Mehrere Verbindungen gleichzeitig.
    let threads: Vec<_> = (0..8u8)
        .map(|i| {
            std::thread::spawn(move || {
                let (mut s, code) = socks(port, "geheim", &[5, 1, 0, 1, 10, 77, 0, 1, 0x1e, 0x61]);
                assert_eq!(code, 0);
                let msg = vec![i; 100_000];
                s.write_all(&msg).unwrap();
                s.shutdown(Shutdown::Write).unwrap();
                let mut back = Vec::new();
                s.read_to_end(&mut back).unwrap();
                assert_eq!(back, msg);
            })
        })
        .collect();
    threads.into_iter().for_each(|t| t.join().unwrap());

    // Namen: gefragt wird der Nameserver im Tunnel, zuerst nach IPv4, sonst nach IPv6.
    let talk = |name: &str| {
        let (mut s, code) = socks(port, "geheim", &by_name(name, 7777));
        if code == 0 {
            let mut back = [0u8; 5];
            s.write_all(b"hallo").unwrap();
            s.read_exact(&mut back).unwrap();
            assert_eq!(&back, b"hallo");
        }
        (code, asked.try_iter().collect::<Vec<_>>())
    };
    let query = |name: &str, kind| (name.to_string(), kind);
    assert_eq!(talk("bridge.example.org"), (0, vec![query("bridge.example.org", 1)]));
    assert_eq!(talk("front.example.org"), (0, vec![query("front.example.org", 1)]), "CNAME");
    let both = vec![query("nur-ipv6.example.org", 1), query("nur-ipv6.example.org", 28)];
    assert_eq!(talk("nur-ipv6.example.org"), (0, both));
    assert_eq!(talk("gibts-nicht.example.org").0, 4);
    assert_eq!(talk("10.77.0.1"), (0, vec![]), "eine Adresse fragt niemand ab");

    // UDP: Datagramme hin und zurück, der Absender steht im Kopf.
    let (control, reply) = socks_reply(port, "geheim", &[5, 3, 0, 1, 0, 0, 0, 0, 0, 0]);
    assert_eq!(reply[..8], [5, 0, 0, 1, 127, 0, 0, 1], "UDP ASSOCIATE");
    let relay = ("127.0.0.1", u16::from_be_bytes([reply[8], reply[9]]));
    let client = UdpSocket::bind("127.0.0.1:0").unwrap();
    client.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut buf = [0u8; 2048];
    for i in 0..20u8 {
        let msg = wrapped("10.77.0.1:7778", &vec![i; 1200]);
        client.send_to(&msg, relay).unwrap();
        let n = client.recv(&mut buf).unwrap();
        assert_eq!(buf[..n], msg, "Datagramm {i}");
    }
    // Ein Schwall auf einmal: Der Stack schickt je Runde nur eines, es darf keines liegen bleiben.
    (0..40u8).for_each(|i| assert!(client.send_to(&wrapped("10.77.0.1:7778", &[i; 100]), relay).is_ok()));
    let mut got: Vec<u8> = (0..40).map(|_| client.recv(&mut buf).map(|n| buf[n - 1]).unwrap()).collect();
    got.sort();
    assert_eq!(got, (0..40).collect::<Vec<u8>>());
    // Wer die Zuordnung nicht bestellt hat, kommt nicht hinein.
    let stranger = UdpSocket::bind("127.0.0.1:0").unwrap();
    stranger.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
    stranger.send_to(&wrapped("10.77.0.1:7778", b"fremd"), relay).unwrap();
    assert!(stranger.recv(&mut buf).is_err());
    // Mit der TCP-Verbindung endet auch die Zuordnung.
    drop(control);
    std::thread::sleep(Duration::from_millis(100));
    client.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
    let _ = client.send_to(&wrapped("10.77.0.1:7778", b"zu spaet"), relay);
    assert!(client.recv(&mut buf).is_err());

    // Mehr Zuordnungen als erlaubt: Die stillste weicht, die benutzte bleibt.
    let open = || {
        let (s, r) = socks_reply(port, "geheim", &[5, 3, 0, 1, 0, 0, 0, 0, 0, 0]);
        assert_eq!(r[1], 0);
        let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
        udp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        udp.connect(("127.0.0.1", u16::from_be_bytes([r[8], r[9]]))).unwrap();
        (s, udp)
    };
    let mut all: Vec<_> = (0..64).map(|_| open()).collect();
    all[0].1.send(&wrapped("10.77.0.1:7778", b"noch da")).unwrap();
    assert!(all[0].1.recv(&mut buf).is_ok());
    all.push(open());
    let mut eof = [0u8; 1];
    assert_eq!(all[1].0.read(&mut eof).unwrap(), 0, "die am längsten stille ist zu");
    all[0].1.send(&wrapped("10.77.0.1:7778", b"immer noch")).unwrap();
    assert!(all[0].1.recv(&mut buf).is_ok());
    drop(all);

    // Abgelehnt: falsches Passwort, geschlossener Port (RST vom Kernel), BIND.
    assert_eq!(socks(port, "falsch", &[]).1, 0xff);
    assert_eq!(socks(port, "geheim", &[5, 1, 0, 1, 10, 77, 0, 1, 0x1e, 0x62]).1, 5, "Port zu");
    assert_eq!(socks(port, "geheim", &[5, 2, 0, 1, 10, 77, 0, 1, 0x1e, 0x61]).1, 7);

    // App weg (stdin zu): wgsocks endet.
    drop(child.stdin.take());
    let t0 = Instant::now();
    while child.try_wait().unwrap().is_none() {
        assert!(t0.elapsed() < Duration::from_secs(3), "wgsocks läuft weiter");
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = std::fs::remove_dir_all(&dir);
}
