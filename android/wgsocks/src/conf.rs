//! WireGuard-Config im Format von wg-quick (`[Interface]`, `[Peer]`), wie sie Proton, Mullvad und
//! andere Anbieter zum Herunterladen anbieten. Gelesen wird nur, was ein einzelner Client-Tunnel
//! braucht; AllowedIPs, PostUp & Co. haben hier keine Bedeutung.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};

use base64::Engine;

#[derive(Debug, Clone, PartialEq)]
pub struct Conf {
    pub private_key: [u8; 32],
    /// Adressen im Tunnel mit Präfixlänge (`Address = 10.2.0.2/32, fd00::2/128`).
    pub addresses: Vec<(IpAddr, u8)>,
    pub mtu: u16,
    /// Nameserver aus `DNS`; die Suchdomains, die dort auch stehen dürfen, zählen nicht.
    pub dns: Vec<IpAddr>,
    pub peer_public: [u8; 32],
    pub preshared: Option<[u8; 32]>,
    /// Host (Name oder IP) und Port des Servers.
    pub endpoint: (String, u16),
    pub keepalive: Option<u16>,
}

/// Standard von wg-quick: passt auch hinter IPv6 und PPPoE.
const DEFAULT_MTU: u16 = 1420;

/// Nameserver für Configs ohne eigenen (Cloudflare und Quad9). Auch sie werden nur durch den
/// Tunnel gefragt, und nur nach den Servern von Bridges.
const PUBLIC_DNS: &[IpAddr] = &[
    IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)),
    IpAddr::V4(Ipv4Addr::new(9, 9, 9, 9)),
    IpAddr::V6(Ipv6Addr::new(0x2606, 0x4700, 0x4700, 0, 0, 0, 0, 0x1111)),
    IpAddr::V6(Ipv6Addr::new(0x2620, 0xfe, 0, 0, 0, 0, 0, 0xfe)),
];

/// Schlüssel nur von AmneziaWG: Mit ihnen spricht der Server ein verändertes Protokoll.
const AMNEZIA_KEYS: &[&str] = &["jc", "jmin", "jmax", "s1", "s2", "s3", "s4", "h1", "h2", "h3", "h4", "i1", "i2", "i3", "i4", "i5"];

fn key(v: &str, what: &str) -> Result<[u8; 32], String> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(v.trim()).map_err(|_| format!("{what} is not base64"))?;
    bytes.try_into().map_err(|_| format!("{what} must be 32 bytes"))
}

fn address(v: &str) -> Result<(IpAddr, u8), String> {
    let (ip, prefix) = match v.split_once('/') {
        Some((ip, p)) => (ip, Some(p)),
        None => (v, None),
    };
    let ip: IpAddr = ip.trim().parse().map_err(|_| format!("bad Address: {v}"))?;
    let max = if ip.is_ipv4() { 32 } else { 128 };
    let prefix = match prefix {
        Some(p) => p.trim().parse::<u8>().ok().filter(|p| *p <= max).ok_or(format!("bad Address: {v}"))?,
        None => max,
    };
    Ok((ip, prefix))
}

fn endpoint(v: &str) -> Result<(String, u16), String> {
    let bad = || format!("bad Endpoint: {v}");
    let (host, port) = v.rsplit_once(':').ok_or_else(bad)?;
    let host = host.trim().trim_start_matches('[').trim_end_matches(']');
    let port: u16 = port.trim().parse().ok().filter(|p| *p != 0).ok_or_else(bad)?;
    if host.is_empty() || host.contains(char::is_whitespace) {
        return Err(bad());
    }
    Ok((host.to_string(), port))
}

pub fn parse(text: &str) -> Result<Conf, String> {
    let mut section = String::new();
    let (mut private_key, mut peer_public, mut preshared, mut ep, mut keepalive) = (None, None, None, None, None);
    let (mut addresses, mut dns, mut mtu, mut peers, mut amnezia) = (Vec::new(), Vec::new(), DEFAULT_MTU, 0, false);
    // Unter Windows gespeicherte Configs beginnen manchmal mit einer BOM.
    for (i, raw) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name.trim().to_ascii_lowercase();
            if section == "peer" {
                peers += 1;
            }
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            // Nur die Nummer: In der Zeile kann ein Stück eines Schlüssels stehen.
            return Err(format!("line {} has no '='", i + 1));
        };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
        match (section.as_str(), k.as_str()) {
            ("interface", "privatekey") => private_key = Some(key(v, "PrivateKey")?),
            ("interface", "address") => {
                for part in v.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                    addresses.push(address(part)?);
                }
            }
            ("interface", "dns") => dns.extend(v.split(',').filter_map(|p| p.trim().parse::<IpAddr>().ok())),
            ("interface", "mtu") => mtu = v.parse().ok().filter(|m| (576..=9000).contains(m)).ok_or(format!("bad MTU: {v}"))?,
            ("interface", k) if AMNEZIA_KEYS.contains(&k) => amnezia = true,
            ("peer", "publickey") => peer_public = Some(key(v, "PublicKey")?),
            ("peer", "presharedkey") => preshared = Some(key(v, "PresharedKey")?),
            ("peer", "endpoint") => ep = Some(endpoint(v)?),
            ("peer", "persistentkeepalive") => {
                let s: u16 = if v.eq_ignore_ascii_case("off") { 0 } else { v.parse().map_err(|_| format!("bad PersistentKeepalive: {v}"))? };
                keepalive = (s > 0).then_some(s);
            }
            _ => {}
        }
    }
    if amnezia {
        return Err("AmneziaWG configs are not supported, only plain WireGuard".into());
    }
    if peers != 1 {
        return Err(format!("need exactly one [Peer], found {peers}"));
    }
    if addresses.is_empty() {
        return Err("Address missing".into());
    }
    Ok(Conf {
        private_key: private_key.ok_or("PrivateKey missing")?,
        addresses,
        mtu,
        dns,
        peer_public: peer_public.ok_or("PublicKey missing")?,
        preshared,
        endpoint: ep.ok_or("Endpoint missing")?,
        keepalive,
    })
}

impl Conf {
    /// Hat der Tunnel eine Adresse dieser Art?
    pub fn has_family(&self, ipv4: bool) -> bool {
        self.addresses.iter().any(|(ip, _)| ip.is_ipv4() == ipv4)
    }

    /// Nameserver, die durch den Tunnel erreichbar sind; ohne eigene die öffentlichen.
    pub fn nameservers(&self) -> Vec<IpAddr> {
        let usable = |list: &[IpAddr]| -> Vec<IpAddr> { list.iter().copied().filter(|ip| self.has_family(ip.is_ipv4())).collect() };
        let own = usable(&self.dns);
        if own.is_empty() { usable(PUBLIC_DNS) } else { own }
    }

    /// Adressen des Servers; mit einer IPv4-Adresse im Tunnel zuerst IPv4 (das hat jedes Netz).
    pub fn resolve_endpoint(&self) -> Result<Vec<SocketAddr>, String> {
        let (host, port) = &self.endpoint;
        let mut addrs: Vec<SocketAddr> =
            (host.as_str(), *port).to_socket_addrs().map_err(|e| format!("cannot resolve {host}: {e}"))?.collect();
        addrs.sort_by_key(|a| !a.is_ipv4());
        if addrs.is_empty() {
            return Err(format!("cannot resolve {host}"));
        }
        Ok(addrs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Erfundene Schlüssel: 32 Bytes 0x01, 0x02, 0x03.
    pub const K1: &str = "AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=";
    pub const K2: &str = "AgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgI=";
    pub const K3: &str = "AwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwM=";

    fn proton() -> String {
        format!(
            "[Interface]\n# Key for kaskade\n# Bouncing = 7\nPrivateKey = {K1}\nAddress = 10.2.0.2/32\nDNS = 10.2.0.1\n\n\
             [Peer]\n# DE#123\nPublicKey = {K2}\nAllowedIPs = 0.0.0.0/0, ::/0\nEndpoint = 203.0.113.7:51820\n"
        )
    }

    #[test]
    fn reads_a_provider_config() {
        let c = parse(&proton()).unwrap();
        assert_eq!(c.private_key, [1; 32]);
        assert_eq!(c.peer_public, [2; 32]);
        assert_eq!(c.addresses, vec![("10.2.0.2".parse().unwrap(), 32)]);
        assert_eq!(c.endpoint, ("203.0.113.7".into(), 51820));
        assert_eq!((c.mtu, c.preshared, c.keepalive), (1420, None, None));
    }

    #[test]
    fn optional_fields_and_spelling() {
        let text = format!(
            "[interface]\nprivatekey={K1}\naddress = 10.64.1.2/32,fc00:bbbb::2/128\nMTU = 1280\n\
             [PEER]\nPublicKey = {K2}\nPresharedKey = {K3}\nEndpoint = [2001:db8::1]:443\nPersistentKeepalive = 25\n"
        );
        let c = parse(&text).unwrap();
        assert_eq!(c.addresses.len(), 2);
        assert_eq!(c.addresses[1], ("fc00:bbbb::2".parse().unwrap(), 128));
        assert_eq!((c.mtu, c.preshared, c.keepalive), (1280, Some([3; 32]), Some(25)));
        assert_eq!(c.endpoint, ("2001:db8::1".into(), 443));
        let c = parse(&text.replace("Endpoint = [2001:db8::1]:443", "Endpoint = de.example.net:51820")).unwrap();
        assert_eq!(c.endpoint, ("de.example.net".into(), 51820));
        assert_eq!(parse(&proton().replace("/32", "")).unwrap().addresses[0].1, 32);
        // Windows: BOM und CRLF.
        assert_eq!(parse(&format!("\u{feff}{}", proton().replace('\n', "\r\n"))).unwrap(), parse(&proton()).unwrap());
    }

    #[test]
    fn nameservers() {
        let dns = |line: &str| parse(&proton().replace("DNS = 10.2.0.1", line)).unwrap().nameservers();
        let ips = |s: &str| s.split(' ').map(|ip| ip.parse().unwrap()).collect::<Vec<IpAddr>>();
        assert_eq!(dns("DNS = 10.2.0.1"), ips("10.2.0.1"));
        assert_eq!(dns("DNS = 10.64.0.1,fc00::1, firma.example\nDNS=10.64.0.2"), ips("10.64.0.1 10.64.0.2"), "Tunnel ohne IPv6");
        assert_eq!(dns(""), ips("1.1.1.1 9.9.9.9"));
        assert_eq!(dns("DNS = firma.example"), ips("1.1.1.1 9.9.9.9"));
        let v6 = proton().replace("10.2.0.2/32", "fd00::2/128");
        assert_eq!(parse(&v6).unwrap().nameservers(), ips("2606:4700:4700::1111 2620:fe::fe"), "Tunnel nur mit IPv6");
        let both = parse(&proton().replace("10.2.0.2/32", "10.2.0.2/32, fd00::2/128")).unwrap();
        assert!(both.has_family(true) && both.has_family(false));
        assert_eq!(both.nameservers(), ips("10.2.0.1"));
    }

    #[test]
    fn says_what_is_wrong() {
        let err = |t: String| parse(&t).unwrap_err();
        assert!(err(proton().replace(&format!("PrivateKey = {K1}\n"), "")).contains("PrivateKey"));
        assert!(err(proton().replace(K2, "kein-base64")).contains("base64"));
        assert!(err(proton().replace(K2, "AQID")).contains("32 bytes"));
        assert!(err(proton().replace("Endpoint = 203.0.113.7:51820\n", "")).contains("Endpoint"));
        assert!(err(proton().replace(":51820", "")).contains("Endpoint"));
        assert!(err(proton().replace("Address = 10.2.0.2/32\n", "")).contains("Address"));
        assert!(err(proton().replace("10.2.0.2/32", "10.2.0.2/40")).contains("Address"));
        assert!(err(format!("{}[Peer]\nPublicKey = {K3}\n", proton())).contains("one [Peer]"));
        assert!(err(proton().replace("DNS = 10.2.0.1", "Jc = 4\nH1 = 123")).contains("AmneziaWG"));
        assert!(err(proton().replace("DNS = 10.2.0.1", "MTU = 70000")).contains("MTU"));
        assert_eq!(err(format!("[Interface]\n\n{}\n", K1.trim_end_matches('='))), "line 3 has no '='", "ohne den Inhalt");
    }

    #[test]
    fn resolves_ip_endpoints_without_dns() {
        let c = parse(&proton()).unwrap();
        assert_eq!(c.resolve_endpoint().unwrap(), vec!["203.0.113.7:51820".parse().unwrap()]);
    }
}
