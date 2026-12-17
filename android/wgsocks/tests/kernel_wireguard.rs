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
use std::net::{Shutdown, TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const INSIDE: &str = "WGSOCKS_TEST_IN_NAMESPACE";

fn sh(cmd: &str) -> String {
    let out = Command::new("sh").args(["-c", cmd]).output().expect("sh");
    assert!(out.status.success(), "{cmd}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// SOCKS5 mit Anmeldung bis zur Antwort auf CONNECT; liefert den Antwortcode.
fn socks(port: u16, pass: &str, request: &[u8]) -> (TcpStream, u8) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(40))).unwrap();
    s.write_all(&[5, 2, 0, 2]).unwrap();
    let mut b = [0u8; 2];
    s.read_exact(&mut b).unwrap();
    assert_eq!(b, [5, 2], "Anmeldung verlangt");
    s.write_all(&[&[1, 7][..], b"kaskade", &[pass.len() as u8], pass.as_bytes()].concat()).unwrap();
    s.read_exact(&mut b).unwrap();
    if b != [1, 0] {
        return (s, 0xff);
    }
    s.write_all(request).unwrap();
    let mut r = [0u8; 10];
    s.read_exact(&mut r).unwrap();
    (s, r[1])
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

    // Der „Server“: WireGuard im Kernel, dahinter ein Echo-Dienst auf 10.77.0.1:7777.
    sh("ip link set lo up && ip link add wg0 type wireguard");
    // Den Schlüssel über stdin statt als Datei: So liegt er nirgends auf der Platte.
    sh(&format!(
        "echo {server_key} | wg set wg0 listen-port 51820 private-key /dev/stdin peer {client_pub} allowed-ips 10.77.0.2/32"
    ));
    sh("ip addr add 10.77.0.1/24 dev wg0 && ip link set wg0 up");
    let echo = TcpListener::bind("10.77.0.1:7777").unwrap();
    std::thread::spawn(move || {
        for s in echo.incoming() {
            let mut s = s.unwrap();
            std::thread::spawn(move || {
                let mut r = s.try_clone().unwrap();
                let _ = std::io::copy(&mut r, &mut s);
                let _ = s.shutdown(Shutdown::Write);
            });
        }
    });

    let conf = dir.join("wg.conf");
    std::fs::write(
        &conf,
        format!(
            "[Interface]\nPrivateKey = {client_key}\nAddress = 10.77.0.2/32\nDNS = 10.77.0.1\n\n\
             [Peer]\nPublicKey = {server_pub}\nAllowedIPs = 0.0.0.0/0\nEndpoint = 127.0.0.1:51820\nPersistentKeepalive = 25\n"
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

    // Abgelehnt: falsches Passwort, geschlossener Port (RST vom Kernel), Namen statt IP.
    assert_eq!(socks(port, "falsch", &[]).1, 0xff);
    assert_eq!(socks(port, "geheim", &[5, 1, 0, 1, 10, 77, 0, 1, 0x1e, 0x62]).1, 5, "Port zu");
    assert_eq!(socks(port, "geheim", &[&[5, 1, 0, 3, 11][..], b"example.org", &[0, 80]].concat()).1, 8);

    // App weg (stdin zu): wgsocks endet.
    drop(child.stdin.take());
    let t0 = Instant::now();
    while child.try_wait().unwrap().is_none() {
        assert!(t0.elapsed() < Duration::from_secs(3), "wgsocks läuft weiter");
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = std::fs::remove_dir_all(&dir);
}
