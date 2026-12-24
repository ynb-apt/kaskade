//! UDP für Programme hinter dem Proxy (SOCKS5 UDP ASSOCIATE): Snowflake schickt darüber WebRTC und
//! STUN. Jede Zuordnung hat einen lokalen Socket für das Programm und einen im Stack des Tunnels.
//! Sie endet mit der TCP-Verbindung, über die sie bestellt wurde.

use std::io;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use smoltcp::iface::{SocketHandle, SocketSet};
use smoltcp::socket::udp;
use smoltcp::wire::IpAddress;

use crate::socks;

/// So lange darf eine Zuordnung still sein. Snowflake schließt zwar seinen UDP-Socket, die
/// TCP-Verbindung dazu aber erst irgendwann; WebRTC meldet sich dagegen alle paar Sekunden.
pub const IDLE: Duration = Duration::from_secs(120);
/// So viele gibt es höchstens gleichzeitig, danach weicht die, die am längsten still ist.
pub const MAX: usize = 64;
/// Puffer je Richtung im Stack. Sie müssen nur überbrücken, bis die Schleife wieder dran ist.
const PACKETS: usize = 64;
const BYTES: usize = 64 * 1024;

pub struct Association {
    pub local: UdpSocket,
    /// Adresse des Programms; Datagramme von anderswo zählen nicht.
    client: IpAddr,
    /// Wer das erste gültige Datagramm geschickt hat. Danach darf nur noch er.
    peer: Option<SocketAddr>,
    pub handle: SocketHandle,
    /// Port im Tunnel.
    pub port: u16,
    pub last: Instant,
}

impl Association {
    /// `on` ist die Adresse, unter der das Programm wgsocks erreicht hat, `client` seine eigene.
    pub fn open(sockets: &mut SocketSet<'_>, on: IpAddr, client: IpAddr, port: u16, now: Instant) -> io::Result<Self> {
        let local = UdpSocket::bind((on, 0))?;
        local.set_nonblocking(true)?;
        let buffer = || udp::PacketBuffer::new(vec![udp::PacketMetadata::EMPTY; PACKETS], vec![0; BYTES]);
        let mut socket = udp::Socket::new(buffer(), buffer());
        socket.bind(port).map_err(|e| io::Error::other(e.to_string()))?;
        Ok(Association { local, client, peer: None, handle: sockets.add(socket), port, last: now })
    }

    /// Programm → Tunnel. `ipv4`, `ipv6`: welche Ziele der Tunnel erreicht.
    pub fn read(&mut self, sockets: &mut SocketSet<'_>, (ipv4, ipv6): (bool, bool), now: Instant, buf: &mut [u8]) {
        let socket = sockets.get_mut::<udp::Socket>(self.handle);
        while socket.can_send() {
            let (n, from) = match self.local.recv_from(buf) {
                Ok(got) => got,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => return,
            };
            if from.ip() != self.client || self.peer.is_some_and(|p| p != from) {
                continue;
            }
            let Some((to, data)) = socks::datagram(&buf[..n]) else { continue };
            self.peer = Some(from);
            self.last = now;
            // Was nicht geht (kein Weg, Puffer voll, Ziel 0.0.0.0), fällt weg, wie bei UDP üblich.
            if if to.is_ipv4() { ipv4 } else { ipv6 } {
                let _ = socket.send_slice(data, (IpAddress::from(to.ip()), to.port()));
            }
        }
    }

    /// Tunnel → Programm.
    pub fn write(&mut self, sockets: &mut SocketSet<'_>, now: Instant) {
        let socket = sockets.get_mut::<udp::Socket>(self.handle);
        while let Ok((data, meta)) = socket.recv() {
            let Some(peer) = self.peer else { continue };
            let from = SocketAddr::new(meta.endpoint.addr.into(), meta.endpoint.port);
            self.last = now;
            let _ = self.local.send_to(&socks::wrap_datagram(from, data), peer);
        }
    }
}
