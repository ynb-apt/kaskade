//! Die Ereignisschleife: UDP zum WireGuard-Server (boringtun ver- und entschlüsselt), ein
//! TCP/IP-Stack im Programm (smoltcp) und die SOCKS-Clients (Tor und die Transporte für Bridges).
//! Alles in einem Thread, gewartet wird mit poll(2) auf alle Sockets.

use std::collections::{HashSet, VecDeque};
use std::io::{self, Read, Write};
use std::net::{IpAddr, Shutdown, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::os::fd::AsRawFd;
use std::time::{Duration, Instant};

use boringtun::noise::{Tunn, TunnResult};
use boringtun::x25519::{PublicKey, StaticSecret};
use smoltcp::iface::{Config, Interface, SocketHandle, SocketSet};
use smoltcp::phy::{Device, DeviceCapabilities, Medium, RxToken, TxToken};
use smoltcp::socket::{dns, tcp};
use smoltcp::time::Instant as SmolInstant;
use smoltcp::wire::{DnsQueryType, HardwareAddress, IpAddress, IpCidr};

use crate::associate::{self, Association};
use crate::conf::Conf;
use crate::socks::{self, Parsed, Request, Target};

/// Puffer je Verbindung im Stack (Empfangsfenster und Sendepuffer).
const TCP_BUF: usize = 256 * 1024;
/// Höchstens so viel liest wgsocks von Tor, bevor der Stack es abnimmt, und umgekehrt.
const CLIENT_BUF: usize = 256 * 1024;
/// SOCKS-Begrüßung bis zur Anfrage.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
/// TCP-Verbindungsaufbau durch den Tunnel (Tor wartet selbst kürzer und versucht ein anderes Relay).
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// Antwort der Nameserver. Nach gut 15 s ohne Antwort fragt smoltcp den nächsten.
const RESOLVE_TIMEOUT: Duration = Duration::from_secs(30);
/// Eine Verbindung im Tunnel, von der so lange nichts kommt (nicht einmal die Antwort auf ein
/// Keepalive), ist tot: Sie wird abgebrochen, statt mit ihren Puffern ewig liegen zu bleiben.
const TCP_TIMEOUT: smoltcp::time::Duration = smoltcp::time::Duration::from_secs(180);
const TCP_KEEPALIVE: smoltcp::time::Duration = smoltcp::time::Duration::from_secs(60);
/// So oft bekommt boringtun seine Timer (Handshake-Wiederholung alle 5 s, Keepalive, Rekey).
/// Genauer muss es nicht sein, und seltener aufwachen schont den Akku.
const TIMER_TICK: Duration = Duration::from_secs(1);

/// Der UDP-Socket zum Server, absichtlich nicht verbunden: Android markiert einen Socket beim
/// connect() mit dem gerade aktiven Netz, nach einem Wechsel zwischen WLAN und Mobilfunk hinge er
/// am alten. Unverbunden geht jedes Paket über das Netz, das gerade aktiv ist, und der Server
/// lernt die neue Adresse aus dem nächsten Paket (Roaming gehört zu WireGuard).
struct Udp {
    socket: UdpSocket,
    endpoint: SocketAddr,
}

impl Udp {
    /// Die erste Adresse des Servers, zu der es eine Route gibt (geprüft mit einem Wegwerf-Socket).
    fn open(endpoints: &[SocketAddr]) -> Option<Udp> {
        let any = |ep: &SocketAddr| -> SocketAddr { if ep.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" }.parse().expect("Adresse") };
        let endpoint = *endpoints.iter().find(|ep| UdpSocket::bind(any(ep)).and_then(|s| s.connect(ep)).is_ok())?;
        let socket = UdpSocket::bind(any(&endpoint)).ok()?;
        socket.set_nonblocking(true).ok()?;
        Some(Udp { socket, endpoint })
    }

    /// Ohne Netz (Flugmodus, gerade beim Wechsel) geht nichts raus; boringtun versucht es wieder.
    fn send(&self, packet: &[u8]) {
        let _ = self.socket.send_to(packet, self.endpoint);
    }
}

/// Die Netzwerkschnittstelle für smoltcp: zwei Warteschlangen mit IP-Paketen.
struct Queues {
    rx: VecDeque<Vec<u8>>,
    tx: VecDeque<Vec<u8>>,
    mtu: usize,
}

struct Rx(Vec<u8>);
struct Tx<'a>(&'a mut VecDeque<Vec<u8>>);

impl RxToken for Rx {
    fn consume<R, F: FnOnce(&[u8]) -> R>(self, f: F) -> R {
        f(&self.0)
    }
}

impl TxToken for Tx<'_> {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, len: usize, f: F) -> R {
        let mut packet = vec![0; len];
        let r = f(&mut packet);
        self.0.push_back(packet);
        r
    }
}

impl Device for Queues {
    type RxToken<'a> = Rx;
    type TxToken<'a> = Tx<'a>;

    fn receive(&mut self, _: SmolInstant) -> Option<(Rx, Tx<'_>)> {
        let packet = self.rx.pop_front()?;
        Some((Rx(packet), Tx(&mut self.tx)))
    }

    fn transmit(&mut self, _: SmolInstant) -> Option<Tx<'_>> {
        Some(Tx(&mut self.tx))
    }

    fn capabilities(&self) -> DeviceCapabilities {
        let mut caps = DeviceCapabilities::default();
        caps.medium = Medium::Ip;
        caps.max_transmission_unit = self.mtu;
        caps
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Greeting,
    Auth,
    Request,
    /// Ein Nameserver im Tunnel ist gefragt.
    Resolving(Instant),
    Connecting(Instant),
    Relay,
    /// UDP ASSOCIATE: Die TCP-Verbindung hält nur noch die Zuordnung offen.
    Associated,
    /// Fertig: nur noch ausstehende Antworten schreiben, dann schließen.
    Done,
}

/// Ein Name, den ein Client erreichen will: zuerst als IPv4 gesucht, dann als IPv6.
struct Lookup {
    name: String,
    port: u16,
    query: dns::QueryHandle,
    ipv6: bool,
}

/// Eine Verbindung von Tor oder einem Transport.
struct Client {
    stream: TcpStream,
    phase: Phase,
    since: Instant,
    /// Von Tor gelesen, noch nicht im Stack.
    inbuf: Vec<u8>,
    /// Für Tor bestimmt (SOCKS-Antworten, Daten vom Ziel), noch nicht geschrieben.
    outbuf: Vec<u8>,
    socket: Option<(SocketHandle, u16)>,
    lookup: Option<Lookup>,
    udp: Option<Association>,
    /// Tor hat seine Senderichtung geschlossen.
    client_eof: bool,
    fin_sent: bool,
    /// Das Ziel hat seine Senderichtung geschlossen (oder die Verbindung ist weg).
    remote_eof: bool,
    shut_write: bool,
    /// Tor hat aufgelegt (POLLHUP): nichts mehr schreiben, den Socket nicht mehr abfragen.
    hup: bool,
}

impl Client {
    fn new(stream: TcpStream, now: Instant) -> Self {
        Client {
            stream,
            phase: Phase::Greeting,
            since: now,
            inbuf: Vec::new(),
            outbuf: Vec::new(),
            socket: None,
            lookup: None,
            udp: None,
            client_eof: false,
            fin_sent: false,
            remote_eof: false,
            shut_write: false,
            hup: false,
        }
    }

    fn wants_read(&self) -> bool {
        !self.client_eof && self.phase != Phase::Done && self.inbuf.len() < CLIENT_BUF
    }

    fn read(&mut self) {
        let mut tmp = [0u8; 16 * 1024];
        while self.wants_read() {
            match self.stream.read(&mut tmp) {
                Ok(0) => self.client_eof = true,
                Ok(n) => self.inbuf.extend_from_slice(&tmp[..n]),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(_) => self.broken(),
            }
        }
    }

    fn write(&mut self) {
        if self.hup {
            self.outbuf.clear();
            return;
        }
        while !self.outbuf.is_empty() {
            match self.stream.write(&self.outbuf) {
                Ok(0) => return self.broken(),
                Ok(n) => {
                    self.outbuf.drain(..n);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return,
                Err(_) => return self.broken(),
            }
        }
        if self.remote_eof && self.phase == Phase::Relay && !self.shut_write {
            let _ = self.stream.shutdown(Shutdown::Write);
            self.shut_write = true;
        }
    }

    /// Tor ist weg oder die Verbindung kaputt: nichts mehr schreiben.
    fn broken(&mut self) {
        self.phase = Phase::Done;
        self.outbuf.clear();
        self.client_eof = true;
    }

    fn fail(&mut self, code: u8) {
        self.outbuf.extend_from_slice(&socks::reply(code));
        self.phase = Phase::Done;
    }

    /// SOCKS-Begrüßung, Anmeldung und Anfrage; liefert die Anfrage, sobald sie da ist.
    fn handshake(&mut self, login: Option<&(String, String)>, now: Instant) -> Option<Request> {
        if matches!(self.phase, Phase::Greeting | Phase::Auth | Phase::Request) && now - self.since > HANDSHAKE_TIMEOUT {
            self.phase = Phase::Done;
            return None;
        }
        loop {
            match self.phase {
                Phase::Greeting => match socks::greeting(&self.inbuf) {
                    Parsed::Need => return None,
                    Parsed::Bad => self.broken(),
                    Parsed::Ok(methods, n) => {
                        self.inbuf.drain(..n);
                        let want = if login.is_some() { socks::METHOD_USERPASS } else { socks::METHOD_NONE };
                        if methods.contains(&want) {
                            self.outbuf.extend_from_slice(&[5, want]);
                            self.phase = if login.is_some() { Phase::Auth } else { Phase::Request };
                        } else {
                            self.outbuf.extend_from_slice(&[5, socks::NO_ACCEPTABLE]);
                            self.phase = Phase::Done;
                        }
                    }
                },
                Phase::Auth => match socks::auth(&self.inbuf) {
                    Parsed::Need => return None,
                    Parsed::Bad => self.broken(),
                    Parsed::Ok((user, pass), n) => {
                        self.inbuf.drain(..n);
                        let ok = socks::login_ok(&user, &pass, login.expect("Anmeldung nur mit Zugangsdaten"));
                        self.outbuf.extend_from_slice(&[1, if ok { 0 } else { 1 }]);
                        self.phase = if ok { Phase::Request } else { Phase::Done };
                    }
                },
                Phase::Request => match socks::request(&self.inbuf) {
                    Parsed::Need => return None,
                    Parsed::Bad => self.broken(),
                    Parsed::Ok(request, n) => {
                        self.inbuf.drain(..n);
                        match request {
                            Ok(r) => return Some(r),
                            Err(code) => self.fail(code),
                        }
                    }
                },
                _ => return None,
            }
        }
    }

    /// Eine UDP-Zuordnung: Datagramme an das Programm, und Schluss, wenn es weg oder lange still ist.
    fn associated(&mut self, sockets: &mut SocketSet<'_>, now: Instant) {
        self.inbuf.clear();
        let Some(udp) = &mut self.udp else { return };
        udp.write(sockets, now);
        if self.client_eof || self.hup || now - udp.last > associate::IDLE {
            self.phase = Phase::Done;
        }
    }

    /// Verbindungsaufbau verfolgen und Daten zwischen Tor und dem Stack schieben.
    fn pump(&mut self, sockets: &mut SocketSet<'_>, now: Instant) {
        if self.phase == Phase::Associated {
            return self.associated(sockets, now);
        }
        let Some((handle, _)) = self.socket else { return };
        let s = sockets.get_mut::<tcp::Socket>(handle);
        match self.phase {
            Phase::Connecting(started) => match s.state() {
                tcp::State::Established | tcp::State::CloseWait => {
                    self.outbuf.extend_from_slice(&socks::reply(socks::REP_OK));
                    self.phase = Phase::Relay;
                }
                tcp::State::Closed => return self.fail(socks::REP_REFUSED),
                _ if now - started > CONNECT_TIMEOUT => {
                    s.abort();
                    return self.fail(socks::REP_HOST_UNREACHABLE);
                }
                _ => return,
            },
            Phase::Relay => {}
            _ => {
                s.abort();
                return;
            }
        }
        // Tor → Ziel
        if !self.inbuf.is_empty() && s.can_send() {
            if let Ok(n) = s.send_slice(&self.inbuf) {
                self.inbuf.drain(..n);
            }
        }
        if self.client_eof && self.inbuf.is_empty() && !self.fin_sent {
            s.close();
            self.fin_sent = true;
        }
        // Ziel → Tor
        while self.outbuf.len() < CLIENT_BUF && s.can_recv() {
            let room = CLIENT_BUF - self.outbuf.len();
            let out = &mut self.outbuf;
            let got = s.recv(|data| {
                let n = data.len().min(room);
                out.extend_from_slice(&data[..n]);
                (n, n)
            });
            if !matches!(got, Ok(n) if n > 0) {
                break;
            }
        }
        if !s.may_recv() && !s.can_recv() {
            self.remote_eof = true;
        }
    }

    /// Fertig, wenn alles geschrieben ist und keine Seite mehr etwas schicken kann.
    fn finished(&self, sockets: &mut SocketSet<'_>) -> bool {
        let state = self.socket.map(|(h, _)| sockets.get_mut::<tcp::Socket>(h).state());
        match self.phase {
            Phase::Done => self.outbuf.is_empty(),
            Phase::Relay => {
                self.outbuf.is_empty()
                    && self.remote_eof
                    && (matches!(state, Some(tcp::State::Closed | tcp::State::TimeWait)) || self.client_eof && self.fin_sent)
            }
            _ => false,
        }
    }
}

/// Der TCP/IP-Stack im Tunnel mit allem, was die Clients darin belegen.
struct Stack {
    iface: Interface,
    dev: Queues,
    sockets: SocketSet<'static>,
    dns: SocketHandle,
    tcp_ports: Ports,
    udp_ports: Ports,
    ipv4: bool,
    ipv6: bool,
}

impl Stack {
    fn new(conf: &Conf) -> Self {
        let mut dev = Queues { rx: VecDeque::new(), tx: VecDeque::new(), mtu: conf.mtu as usize };
        let mut config = Config::new(HardwareAddress::Ip);
        config.random_seed = random_u64();
        let mut iface = Interface::new(config, &mut dev, SmolInstant::now());
        iface.update_ip_addrs(|addrs| {
            for (ip, prefix) in &conf.addresses {
                let _ = addrs.push(IpCidr::new(IpAddress::from(*ip), *prefix));
            }
        });
        // Alles geht durch den Tunnel. Als „Gateway“ dient die eigene Adresse: Auf einer reinen
        // IP-Schnittstelle gibt es keine Nachbarn, die smoltcp auflösen müsste.
        for (ip, _) in &conf.addresses {
            let _ = match ip {
                IpAddr::V4(a) => iface.routes_mut().add_default_ipv4_route(*a).map(|_| ()),
                IpAddr::V6(a) => iface.routes_mut().add_default_ipv6_route(*a).map(|_| ()),
            };
        }
        let mut sockets = SocketSet::new(vec![]);
        let servers: Vec<IpAddress> = conf.nameservers().into_iter().map(IpAddress::from).collect();
        let dns = sockets.add(dns::Socket::new(&servers, vec![]));
        let (ipv4, ipv6) = (conf.has_family(true), conf.has_family(false));
        Stack { iface, dev, sockets, dns, tcp_ports: Ports::new(), udp_ports: Ports::new(), ipv4, ipv6 }
    }

    fn poll(&mut self) {
        self.iface.poll(SmolInstant::now(), &mut self.dev, &mut self.sockets);
    }

    fn serve(&mut self, c: &mut Client, request: Request, now: Instant) {
        match request {
            Request::Connect(Target::Addr(addr)) => self.connect(c, addr, now),
            Request::Connect(Target::Name(name, port)) => self.resolve(c, name, port, !self.ipv4, now),
            Request::Associate => self.associate(c, now),
        }
    }

    /// Hat der Tunnel eine Adresse, von der aus `to` erreichbar ist? smoltcp nähme sonst ::1.
    fn reaches(&self, to: IpAddr) -> bool {
        if to.is_ipv4() { self.ipv4 } else { self.ipv6 }
    }

    fn connect(&mut self, c: &mut Client, to: SocketAddr, now: Instant) {
        if !self.reaches(to.ip()) {
            return c.fail(socks::REP_NET_UNREACHABLE);
        }
        let mut s = tcp::Socket::new(tcp::SocketBuffer::new(vec![0; TCP_BUF]), tcp::SocketBuffer::new(vec![0; TCP_BUF]));
        // Tor schickt Zellen von 514 Bytes: nicht auf mehr warten.
        s.set_nagle_enabled(false);
        s.set_timeout(Some(TCP_TIMEOUT));
        s.set_keep_alive(Some(TCP_KEEPALIVE));
        let port = self.tcp_ports.take();
        match s.connect(self.iface.context(), (IpAddress::from(to.ip()), to.port()), port) {
            Ok(()) => {
                c.socket = Some((self.sockets.add(s), port));
                c.phase = Phase::Connecting(now);
            }
            Err(_) => {
                self.tcp_ports.used.remove(&port);
                c.fail(socks::REP_NET_UNREACHABLE);
            }
        }
    }

    /// Einen Nameserver im Tunnel fragen. Außerhalb wird nie gefragt: Das würde dem Netz, in dem
    /// das Handy hängt, die Bridge verraten.
    fn resolve(&mut self, c: &mut Client, name: String, port: u16, ipv6: bool, since: Instant) {
        let kind = if ipv6 { DnsQueryType::Aaaa } else { DnsQueryType::A };
        match self.sockets.get_mut::<dns::Socket>(self.dns).start_query(self.iface.context(), &name, kind) {
            Ok(query) => {
                c.lookup = Some(Lookup { name, port, query, ipv6 });
                c.phase = Phase::Resolving(since);
            }
            Err(_) => c.fail(socks::REP_HOST_UNREACHABLE),
        }
    }

    /// Die Antwort des Nameservers abholen; mit ihr beginnt der Verbindungsaufbau.
    fn resolved(&mut self, c: &mut Client, now: Instant) {
        let Phase::Resolving(since) = c.phase else { return };
        let Some(l) = c.lookup.take() else { return };
        let dns = self.sockets.get_mut::<dns::Socket>(self.dns);
        match dns.get_query_result(l.query) {
            Ok(ips) if !ips.is_empty() => self.connect(c, SocketAddr::new(ips[0].into(), l.port), now),
            Err(dns::GetQueryResultError::Pending) if now - since <= RESOLVE_TIMEOUT => c.lookup = Some(l),
            Err(dns::GetQueryResultError::Pending) => {
                dns.cancel_query(l.query);
                c.fail(socks::REP_HOST_UNREACHABLE);
            }
            _ if !l.ipv6 && self.ipv6 => self.resolve(c, l.name, l.port, true, since),
            _ => c.fail(socks::REP_HOST_UNREACHABLE),
        }
    }

    fn associate(&mut self, c: &mut Client, now: Instant) {
        let port = self.udp_ports.take();
        let opened = c.stream.local_addr().and_then(|on| Ok((on.ip(), c.stream.peer_addr()?.ip()))).and_then(|(on, client)| {
            let udp = Association::open(&mut self.sockets, on, client, port, now)?;
            Ok((udp.local.local_addr()?, udp))
        });
        match opened {
            Ok((addr, udp)) => {
                c.outbuf.extend_from_slice(&socks::reply_bound(addr));
                c.udp = Some(udp);
                c.phase = Phase::Associated;
            }
            Err(_) => {
                self.udp_ports.used.remove(&port);
                c.fail(socks::REP_FAILURE);
            }
        }
    }

    /// Alles freigeben, was ein fertiger Client noch belegt.
    fn release(&mut self, c: &mut Client) {
        if let Some((handle, port)) = c.socket.take() {
            self.sockets.remove(handle);
            self.tcp_ports.used.remove(&port);
        }
        if let Some(l) = c.lookup.take() {
            self.sockets.get_mut::<dns::Socket>(self.dns).cancel_query(l.query);
        }
        if let Some(udp) = c.udp.take() {
            self.sockets.remove(udp.handle);
            self.udp_ports.used.remove(&udp.port);
        }
    }
}

/// Mehr UDP-Zuordnungen als erlaubt: Die am längsten stillen weichen.
fn limit_associations(clients: &mut [Client]) {
    let mut open: Vec<&mut Client> = clients.iter_mut().filter(|c| c.phase == Phase::Associated).collect();
    if open.len() > associate::MAX {
        open.sort_by_key(|c| c.udp.as_ref().map(|u| u.last));
        let extra = open.len() - associate::MAX;
        open.into_iter().take(extra).for_each(Client::broken);
    }
}

/// Zufall ohne eigene Abhängigkeit: RandomState hat Schlüssel vom Betriebssystem.
fn random_u64() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(Instant::now().elapsed().as_nanos());
    h.finish()
}

/// Ein Datagramm vom Server entschlüsseln; Pakete für den Stack landen in `rx`.
fn decapsulate(tunn: &mut Tunn, udp: &Udp, from: IpAddr, dgram: &[u8], buf: &mut [u8], rx: &mut VecDeque<Vec<u8>>) {
    let mut first = true;
    loop {
        let res = if first { tunn.decapsulate(Some(from), dgram, buf) } else { tunn.decapsulate(None, &[], buf) };
        first = false;
        match res {
            // Handshake-Antworten, Cookies und wartende Pakete: raus, dann weiter fragen.
            TunnResult::WriteToNetwork(p) => udp.send(p),
            TunnResult::WriteToTunnelV4(p, _) | TunnResult::WriteToTunnelV6(p, _) => {
                if !p.is_empty() {
                    rx.push_back(p.to_vec());
                }
                return;
            }
            TunnResult::Done | TunnResult::Err(_) => return,
        }
    }
}

/// Lokale Ports für Verbindungen im Tunnel: reihum, nie einer, der gerade benutzt wird.
struct Ports {
    next: u16,
    used: HashSet<u16>,
}

impl Ports {
    const FIRST: u16 = 40_000;
    const COUNT: u16 = 20_000;

    fn new() -> Self {
        Ports { next: (random_u64() % Self::COUNT as u64) as u16, used: HashSet::new() }
    }

    fn take(&mut self) -> u16 {
        loop {
            let p = Self::FIRST + self.next % Self::COUNT;
            self.next = self.next.wrapping_add(1) % Self::COUNT;
            if self.used.insert(p) {
                return p;
            }
        }
    }
}

fn say(line: &str) {
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

fn pollfd(fd: i32, events: i16) -> libc::pollfd {
    libc::pollfd { fd, events, revents: 0 }
}

pub fn run(conf: &Conf, listen: SocketAddr, login: Option<(String, String)>, watch_stdin: bool) -> Result<(), String> {
    let endpoints = conf.resolve_endpoint()?;
    let udp = Udp::open(&endpoints).ok_or_else(|| format!("no route to {}:{}", conf.endpoint.0, conf.endpoint.1))?;
    let listener = TcpListener::bind(listen).map_err(|e| format!("listen {listen}: {e}"))?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    say(&format!("LISTEN {}", listener.local_addr().map_err(|e| e.to_string())?.port()));

    let index = (random_u64() as u32) & 0x00ff_ffff;
    let mut tunn = Tunn::new(
        StaticSecret::from(conf.private_key),
        PublicKey::from(conf.peer_public),
        conf.preshared,
        conf.keepalive,
        index,
        None,
    );
    let mut stack = Stack::new(conf);
    let mut clients: Vec<Client> = Vec::new();
    let mut buf = vec![0u8; 65_536 + 64];
    let mut dgram = vec![0u8; 65_536];
    let mut up = false;
    let mut next_tick = Instant::now();

    // Handshake gleich anstoßen: Die App will wissen, ob der Server antwortet, bevor Tor startet.
    if let TunnResult::WriteToNetwork(p) = tunn.format_handshake_initiation(&mut buf, false) {
        udp.send(p);
    }

    loop {
        let now = Instant::now();
        loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    let _ = stream.set_nonblocking(true);
                    let _ = stream.set_nodelay(true);
                    clients.push(Client::new(stream, now));
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        loop {
            match udp.socket.recv_from(&mut dgram) {
                Ok((n, from)) => decapsulate(&mut tunn, &udp, from.ip(), &dgram[..n], &mut buf, &mut stack.dev.rx),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                // WouldBlock oder eine gemeldete ICMP-Fehlermeldung: später wieder.
                Err(_) => break,
            }
        }
        for c in clients.iter_mut() {
            c.read();
            if let Some(request) = c.handshake(login.as_ref(), now) {
                stack.serve(c, request, now);
            }
            if let Some(udp) = &mut c.udp {
                let reaches = (stack.ipv4, stack.ipv6);
                udp.read(&mut stack.sockets, reaches, now, &mut dgram);
            }
        }
        limit_associations(&mut clients);
        stack.poll();
        for c in clients.iter_mut() {
            stack.resolved(c, now);
            c.pump(&mut stack.sockets, now);
            c.write();
        }
        clients.retain_mut(|c| {
            let finished = c.finished(&mut stack.sockets);
            if finished {
                stack.release(c);
            }
            !finished
        });
        stack.poll();
        while let Some(packet) = stack.dev.tx.pop_front() {
            if let TunnResult::WriteToNetwork(p) = tunn.encapsulate(&packet, &mut buf) {
                udp.send(p);
            }
        }
        if now >= next_tick {
            next_tick = now + TIMER_TICK;
            if let TunnResult::WriteToNetwork(p) = tunn.update_timers(&mut buf) {
                udp.send(p);
            }
        }
        let handshake = tunn.time_since_last_handshake().is_some();
        if handshake != up {
            up = handshake;
            say(if up { "HANDSHAKE" } else { "EXPIRED" });
        }

        // Warten, bis ein Socket etwas hat oder ein Timer abläuft.
        let mut wait = next_tick.saturating_duration_since(Instant::now());
        if let Some(d) = stack.iface.poll_delay(SmolInstant::now(), &stack.sockets) {
            wait = wait.min(Duration::from_micros(d.total_micros()));
        }
        let mut fds = vec![pollfd(udp.socket.as_raw_fd(), libc::POLLIN), pollfd(listener.as_raw_fd(), libc::POLLIN)];
        if watch_stdin {
            fds.push(pollfd(0, libc::POLLIN));
        }
        for c in &clients {
            let mut events = 0;
            if c.wants_read() {
                events |= libc::POLLIN;
            }
            if !c.outbuf.is_empty() {
                events |= libc::POLLOUT;
            }
            // Negative fds überspringt poll(2): Ein aufgelegter Socket meldet sonst ständig POLLHUP.
            fds.push(pollfd(if c.hup { -1 } else { c.stream.as_raw_fd() }, events));
        }
        fds.extend(clients.iter().filter_map(|c| c.udp.as_ref()).map(|u| pollfd(u.local.as_raw_fd(), libc::POLLIN)));
        // Aufrunden: Unter 1 ms würde sonst zu 0 und poll kehrte sofort zurück (Leerlauf).
        let ms = wait.as_micros().div_ceil(1000).min(1000) as i32;
        // SAFETY: fds ist ein gültiges, zusammenhängendes Feld von pollfd mit passender Länge.
        let ready = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, ms) };
        let first = if watch_stdin { 3 } else { 2 };
        if ready > 0 {
            for (c, f) in clients.iter_mut().zip(&fds[first..]) {
                if f.revents & (libc::POLLERR | libc::POLLNVAL) != 0 {
                    c.broken();
                } else if f.revents & libc::POLLHUP != 0 {
                    // Was noch zu lesen ist, holt read(); danach ist client_eof gesetzt.
                    c.hup = true;
                }
            }
        }
        if ready > 0 && watch_stdin && fds[2].revents != 0 {
            // Die App schreibt nie etwas; lesbar heißt: Sie ist weg (Pipe zu).
            let mut b = [0u8; 64];
            if matches!(io::stdin().read(&mut b), Ok(0) | Err(_)) {
                return Ok(());
            }
        }
    }
}
