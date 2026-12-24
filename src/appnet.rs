//! „Programm über Tor starten“: ein eigener Netz-Namespace, dessen einziger Weg nach draußen Tor ist.
//!
//! ```text
//! Programm (Namespace kaskade-app, 10.201.0.2) ── kasapp1 ═ kasapp0 (10.201.0.1) ── Tor
//!                                                        TCP  → TransPort 9040
//!                                                        DNS  → DNSPort 9053
//!                                                        Rest → verworfen
//! ```
//!
//! Tors Seite ist der Host oder, mit VPN, der VPN-Namespace `kaskade`. Dort leitet eine eigene
//! nftables-Tabelle alles TCP aus `kasapp0` auf Tors TransPort und DNS auf den DNSPort; alles
//! andere aus der App-Verbindung wird verworfen (auch kein Weiterleiten ins Netz). Im App-Namespace
//! selbst lässt ein zweiter Filter nur TCP und DNS zu Tor hinaus. Ohne Tor gibt es dort kein Netz.
//!
//! `ip netns exec` legt `/etc/netns/kaskade-app/*` über `/etc`: ein eigenes `resolv.conf` (DNS an
//! Tor) und ein `nsswitch.conf` ohne systemd-resolved/mDNS, die sonst am Tunnel vorbei auflösen.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use crate::tor::{DNS_PORT, TRANS_PORT};
use crate::vpn::sys;

pub const APP_NETNS: &str = "kaskade-app";
pub const TOR_IF: &str = "kasapp0";
pub const APP_IF: &str = "kasapp1";
pub const TOR_IP: &str = "10.201.0.1";
pub const APP_IP: &str = "10.201.0.2";
const TABLE: &str = "kaskadeapp";

/// Ort der Dateien, die `ip netns exec` über /etc legt.
pub fn etc_dir() -> PathBuf {
    Path::new("/etc/netns").join(APP_NETNS)
}

pub fn exists() -> bool {
    Path::new("/run/netns").join(APP_NETNS).exists()
}

/// Befehl auf Tors Seite: im Host oder im VPN-Namespace.
fn on_tor_side(tor_ns: Option<&str>, program: &str) -> Command {
    match tor_ns {
        Some(ns) => {
            let mut c = sys("ip");
            c.args(["netns", "exec", ns, program]);
            c
        }
        None => sys(program),
    }
}

fn run(mut c: Command, input: Option<&str>) -> Result<(), String> {
    let what = std::iter::once(c.get_program()).chain(c.get_args()).map(|a| a.to_string_lossy()).collect::<Vec<_>>().join(" ");
    c.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::null()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| format!("{what}: {e}"))?;
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        stdin.write_all(text.as_bytes()).map_err(|e| format!("{what}: {e}"))?;
    }
    let out = child.wait_with_output().map_err(|e| format!("{what}: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        // nft schreibt erst die Fehlerzeile, dann die Stelle mit ^^^ darunter.
        let err = String::from_utf8_lossy(&out.stderr);
        let line = err.lines().find(|l| l.contains("Error:")).or_else(|| err.lines().rfind(|l| !l.trim().is_empty()));
        Err(format!("{what}: {}", line.unwrap_or(t!("Fehler", "error")).trim()))
    }
}

fn ip(args: &[&str]) -> Result<(), String> {
    let mut c = sys("ip");
    c.args(args);
    run(c, None)
}

/// Regeln auf Tors Seite: TCP und DNS aus der App-Verbindung zu Tor, sonst nichts.
pub fn tor_side_rules() -> String {
    format!(
        "table ip {TABLE}\n\
         delete table ip {TABLE}\n\
         table ip {TABLE} {{\n\
         \tchain prerouting {{\n\
         \t\ttype nat hook prerouting priority dstnat; policy accept;\n\
         \t\tiifname \"{TOR_IF}\" udp dport 53 redirect to :{DNS_PORT}\n\
         \t\tiifname \"{TOR_IF}\" ip protocol tcp redirect to :{TRANS_PORT}\n\
         \t}}\n\
         \tchain input {{\n\
         \t\ttype filter hook input priority filter; policy accept;\n\
         \t\tiifname \"{TOR_IF}\" tcp dport {TRANS_PORT} accept\n\
         \t\tiifname \"{TOR_IF}\" udp dport {DNS_PORT} accept\n\
         \t\tiifname \"{TOR_IF}\" drop\n\
         \t}}\n\
         \tchain forward {{\n\
         \t\ttype filter hook forward priority filter; policy accept;\n\
         \t\tiifname \"{TOR_IF}\" drop\n\
         \t\toifname \"{TOR_IF}\" drop\n\
         \t}}\n\
         }}\n"
    )
}

/// Regeln im App-Namespace: nur loopback, TCP und DNS zu Tor; IPv6 und übriges UDP nicht.
pub fn app_side_rules() -> String {
    format!(
        "table inet {TABLE} {{\n\
         \tchain output {{\n\
         \t\ttype filter hook output priority filter; policy drop;\n\
         \t\toifname \"lo\" accept\n\
         \t\tmeta nfproto ipv4 meta l4proto tcp accept\n\
         \t\tip daddr {TOR_IP} udp dport 53 accept\n\
         \t}}\n\
         }}\n"
    )
}

/// nsswitch.conf des Hosts, aber Namen nur über Dateien und DNS (also Tor).
pub fn nsswitch(host: &str) -> String {
    let mut out: String = host
        .lines()
        .map(|l| if l.trim_start().starts_with("hosts:") { "hosts:          files dns".to_string() } else { l.to_string() })
        .collect::<Vec<_>>()
        .join("\n");
    if !out.lines().any(|l| l.starts_with("hosts:")) {
        out.push_str("\nhosts:          files dns");
    }
    out.push('\n');
    out
}

/// Legt den App-Namespace an (falls nötig) und verbindet ihn mit Tors Seite.
/// Mehrfach aufrufbar, z. B. nachdem das VPN (und damit Tors Namespace) neu aufgebaut wurde.
pub fn attach(tor_ns: Option<&str>) -> Result<(), String> {
    if !exists() {
        ip(&["netns", "add", APP_NETNS])?;
        ip(&["-n", APP_NETNS, "link", "set", "lo", "up"])?;
        let mut c = sys("ip");
        c.args(["netns", "exec", APP_NETNS, "nft", "-f", "-"]);
        run(c, Some(&app_side_rules())).map_err(|e| tf!("{e} (nftables installiert?)", "{e} (nftables installed?)"; e))?;
    }
    // Dateien für /etc im Namespace (jedes Mal, falls sie fehlen).
    let etc = etc_dir();
    fs::create_dir_all(&etc).map_err(|e| format!("{}: {e}", etc.display()))?;
    fs::write(etc.join("resolv.conf"), format!("# kaskade: DNS über Tor\nnameserver {TOR_IP}\n"))
        .map_err(|e| format!("{}: {e}", etc.display()))?;
    let host_ns = fs::read_to_string("/etc/nsswitch.conf").unwrap_or_default();
    fs::write(etc.join("nsswitch.conf"), nsswitch(&host_ns)).map_err(|e| format!("{}: {e}", etc.display()))?;

    // Alte Verbindung weg (z. B. in einem inzwischen gelöschten VPN-Namespace), neue anlegen.
    detach(tor_ns);
    ip(&["link", "add", TOR_IF, "type", "veth", "peer", "name", APP_IF])?;
    ip(&["link", "set", APP_IF, "netns", APP_NETNS])?;
    if let Some(ns) = tor_ns {
        ip(&["link", "set", TOR_IF, "netns", ns])?;
    }
    let n: Vec<&str> = tor_ns.map(|ns| vec!["-n", ns]).unwrap_or_default();
    ip(&[n.as_slice(), &["addr", "add", &format!("{TOR_IP}/30"), "dev", TOR_IF]].concat())?;
    ip(&[n.as_slice(), &["link", "set", TOR_IF, "up"]].concat())?;
    ip(&["-n", APP_NETNS, "addr", "add", &format!("{APP_IP}/30"), "dev", APP_IF])?;
    ip(&["-n", APP_NETNS, "link", "set", APP_IF, "up"])?;
    ip(&["-n", APP_NETNS, "route", "add", "default", "via", TOR_IP])?;
    let mut c = on_tor_side(tor_ns, "nft");
    c.args(["-f", "-"]);
    run(c, Some(&tor_side_rules())).map_err(|e| tf!("{e} (nftables installiert?)", "{e} (nftables installed?)"; e))?;
    Ok(())
}

/// Trennt die App-Verbindung von Tors Seite. Programme im Namespace haben dann kein Netz mehr.
pub fn detach(tor_ns: Option<&str>) {
    let quiet = |mut c: Command| {
        let _ = c.stdout(Stdio::null()).stderr(Stdio::null()).status();
    };
    let mut c = on_tor_side(tor_ns, "nft");
    c.args(["delete", "table", "ip", TABLE]);
    quiet(c);
    let mut c = sys("ip");
    match tor_ns {
        Some(ns) => c.args(["-n", ns, "link", "del", TOR_IF]),
        None => c.args(["link", "del", TOR_IF]),
    };
    quiet(c);
}

/// Alles weg: Verbindung, Namespace, Dateien. Laufende Programme bleiben, aber ohne Netz.
pub fn down(tor_ns: Option<&str>) {
    detach(tor_ns);
    if tor_ns.is_some() {
        detach(None);
    }
    let _ = sys("ip").args(["netns", "del", APP_NETNS]).stderr(Stdio::null()).status();
    let _ = fs::remove_dir_all(etc_dir());
    // /etc/netns nur entfernen, wenn es jetzt leer ist.
    let _ = fs::remove_dir(Path::new("/etc/netns"));
}

/// Befehlszeile in Wörter, mit "…" und '…' für Leerzeichen.
pub fn split_command(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut any = false;
    for c in s.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                any = true;
            }
            (None, c) if c.is_whitespace() => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            (None, c) => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Startet ein Programm im App-Namespace als der User. Ausgaben landen in `log`.
pub fn launch(cmdline: &str, run_as: Option<(u32, u32)>, home: &Path, log: &Path) -> Result<Child, String> {
    let args = split_command(cmdline);
    let Some(program) = args.first() else {
        return Err(t!("Kein Programm angegeben.", "No program given.").into());
    };
    let Some((uid, gid)) = run_as else {
        return Err(t!(
            "Programme nie als root starten: kaskade mit sudo (nicht als root-Shell) starten.",
            "Never start programs as root: start kaskade with sudo (not from a root shell)."
        )
        .into());
    };
    let mut c = sys("ip");
    c.args(["netns", "exec", APP_NETNS, "setpriv", &format!("--reuid={uid}"), &format!("--regid={gid}"), "--init-groups", "--"]);
    c.arg(program).args(&args[1..]);
    c.env_clear();
    c.envs(crate::browser::desktop_env(uid, home, crate::browser::user_name(uid).as_deref()));
    // Firefox würde sonst eine schon offene (nicht getunnelte) Instanz übernehmen lassen.
    c.env("MOZ_NO_REMOTE", "1");
    c.current_dir(home);
    let out = fs::OpenOptions::new().create(true).append(true).open(log).map_err(|e| format!("{}: {e}", log.display()))?;
    let err = out.try_clone().map_err(|e| e.to_string())?;
    c.stdin(Stdio::null()).stdout(out).stderr(err);
    c.spawn().map_err(|e| format!("{program}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_split_like_a_shell() {
        assert_eq!(split_command("thunderbird"), vec!["thunderbird"]);
        assert_eq!(split_command("  firefox  -P  \"Mein Profil\" "), vec!["firefox", "-P", "Mein Profil"]);
        assert_eq!(split_command("sh -c 'curl -s x; echo ok'"), vec!["sh", "-c", "curl -s x; echo ok"]);
        assert_eq!(split_command("a '' b"), vec!["a", "", "b"]);
        assert!(split_command("   ").is_empty());
    }

    #[test]
    fn nsswitch_drops_resolver_modules() {
        let host = "passwd: files systemd\nhosts:          files myhostname mdns4_minimal [NOTFOUND=return] resolve dns\nnetworks: files\n";
        let n = nsswitch(host);
        assert!(n.contains("hosts:          files dns\n") && !n.contains("resolve") && !n.contains("mdns"), "{n}");
        assert!(n.starts_with("passwd: files systemd\n") && n.contains("networks: files"));
        assert!(nsswitch("").contains("hosts:          files dns"));
    }

    #[test]
    fn rules_send_only_tcp_and_dns_to_tor() {
        let t = tor_side_rules();
        assert!(t.contains("iifname \"kasapp0\" udp dport 53 redirect to :9053"));
        assert!(t.contains("iifname \"kasapp0\" ip protocol tcp redirect to :9040"));
        assert!(t.contains("chain forward") && t.contains("oifname \"kasapp0\" drop"));
        let a = app_side_rules();
        assert!(a.contains("policy drop;") && a.contains("ip daddr 10.201.0.1 udp dport 53 accept"));
    }
}
