//! wgsocks: WireGuard im Userspace mit einem SOCKS5-Proxy davor, für Tor in kaskades Android-App.
//!
//! Android erlaubt nur ein VPN gleichzeitig, und das ist schon kaskades eigenes. Damit Tor trotzdem
//! hinter einem WireGuard-VPN laufen kann, bekommt es `Socks5Proxy 127.0.0.1:<port>`: Alle
//! Verbindungen zu Relays gehen dann an wgsocks, das sie über einen eigenen TCP/IP-Stack
//! (smoltcp) durch den WireGuard-Tunnel (boringtun) schickt. Ohne root, ohne Tun-Schnittstelle.
//! Mit Bridges benutzen die Transporte (obfs4, WebTunnel, meek, Snowflake) denselben Proxy; für
//! sie löst wgsocks Namen im Tunnel auf und reicht UDP durch.
//!
//! Aufruf: `libwgsocks.so --config <wg.conf> [--listen 127.0.0.1:0] [--exit-with-stdin]`
//! Zugangsdaten für den Proxy in `WGSOCKS_AUTH=<name>:<passwort>`, nicht in der Befehlszeile.
//! Meldungen zeilenweise auf stdout: `LISTEN <port>`, `HANDSHAKE`, `EXPIRED`, `ERROR <text>`.
//! Mit `--exit-with-stdin` endet wgsocks, sobald stdin zugeht, also wenn die App beendet wird.

mod associate;
mod conf;
mod socks;
mod tunnel;

use std::net::SocketAddr;

fn main() {
    if let Err(e) = start(std::env::args().skip(1).collect(), std::env::var("WGSOCKS_AUTH").ok()) {
        println!("ERROR {e}");
        std::process::exit(1);
    }
}

#[derive(Debug, PartialEq)]
struct Args {
    config: String,
    listen: SocketAddr,
    watch_stdin: bool,
}

fn parse_args(args: Vec<String>) -> Result<Args, String> {
    let mut it = args.into_iter();
    let (mut config, mut listen, mut watch_stdin) = (None, "127.0.0.1:0".parse().expect("Adresse"), false);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--config" => config = it.next(),
            "--listen" => {
                listen = it.next().and_then(|v| v.parse().ok()).ok_or("--listen needs <ip:port>")?;
            }
            "--exit-with-stdin" => watch_stdin = true,
            "--version" => return Err(format!("wgsocks {}", env!("CARGO_PKG_VERSION"))),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    let config = config.ok_or("usage: wgsocks --config <wg.conf> [--listen 127.0.0.1:0] [--exit-with-stdin]")?;
    Ok(Args { config, listen, watch_stdin })
}

fn parse_login(v: Option<String>) -> Result<Option<(String, String)>, String> {
    let Some(v) = v.filter(|v| !v.is_empty()) else { return Ok(None) };
    let (user, pass) = v.split_once(':').ok_or("WGSOCKS_AUTH must be <name>:<password>")?;
    if user.is_empty() || user.len() > 255 || pass.is_empty() || pass.len() > 255 {
        return Err("WGSOCKS_AUTH: name and password need 1 to 255 bytes".into());
    }
    Ok(Some((user.to_string(), pass.to_string())))
}

fn start(args: Vec<String>, auth: Option<String>) -> Result<(), String> {
    let args = parse_args(args)?;
    let login = parse_login(auth)?;
    let text = std::fs::read_to_string(&args.config).map_err(|e| format!("{}: {e}", args.config))?;
    let conf = conf::parse(&text)?;
    tunnel::run(&conf, args.listen, login, args.watch_stdin)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn arguments() {
        let a = parse_args(args("--config /x/wg.conf --exit-with-stdin")).unwrap();
        assert_eq!(a, Args { config: "/x/wg.conf".into(), listen: "127.0.0.1:0".parse().unwrap(), watch_stdin: true });
        assert_eq!(parse_args(args("--config c --listen 127.0.0.1:9999")).unwrap().listen.port(), 9999);
        assert!(parse_args(args("--listen 127.0.0.1:1")).is_err(), "ohne Config");
        assert!(parse_args(args("--config c --listen x")).is_err());
        assert!(parse_args(args("--config c --gibts-nicht")).is_err());
    }

    #[test]
    fn login() {
        assert_eq!(parse_login(None), Ok(None));
        assert_eq!(parse_login(Some("kaskade:abc:def".into())), Ok(Some(("kaskade".into(), "abc:def".into()))));
        assert!(parse_login(Some("ohne-doppelpunkt".into())).is_err());
        assert!(parse_login(Some(":pw".into())).is_err());
    }
}
