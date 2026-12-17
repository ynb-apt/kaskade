//! Hintergrund-Thread: schaltet VPN/Tor, pollt Status, damit die TUI nie blockiert.

use std::io::Read;
use std::path::PathBuf;
use std::process::Child;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use crate::bridges::{self, BridgeMode};
use crate::insight::Insight;
use crate::relays::{self, RelayStats};
use crate::selection::{Role, Selection};
use crate::store::Settings;
use crate::tor::{self, Hop, RelayIndex, StartOpts, TorInstance, TorSettings};
use crate::vpn::{self, VpnConfig};
use crate::notify::Kind;
use crate::{appnet, browser};

pub enum Cmd {
    /// `direct`: Tor darf ohne VPN starten, weil der User das in dieser Sitzung so gewählt hat
    /// (VPN-Server „aus“, Profil ohne VPN). Ein alter Zustand aus ui.toml zählt nicht.
    Connect { vpn: Option<VpnConfig>, sel: Selection, direct: bool },
    Disconnect,
    SetNodes(Selection),
    NewIdentity,
    CheckIp,
    /// Extras geändert (Bridges, Auto-Neuverbinden, Routen-Timer, HTTP-Proxy).
    Settings(Settings),
    SpeedTest,
    TorBrowser,
    /// Programm im eigenen Namespace starten, nur über Tor.
    LaunchApp(String),
    /// Circuits, Verbindungen und Relay-Details für den Dialog „Verbindungen“ holen.
    Insight,
    Quit,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Level {
    Info,
    Ok,
    Warn,
    Err,
}

pub enum Event {
    Log(Level, String),
    Busy(bool),
    Vpn(Option<VpnConfig>),
    Tor(Option<u8>),
    Circuit(Vec<Hop>),
    Relays(RelayStats),
    /// Öffentliche IP ohne Tor (nur auf Knopfdruck).
    Ip { text: String, ok: bool },
    /// Exit-Prüfung über Tor gestartet.
    ExitChecking,
    ExitCheck(ExitCheck),
    /// Gesamt gelesene/geschriebene Bytes von Tor.
    Traffic(u64, u64),
    /// Automatische Neuverbindung geplant für diesen Zeitpunkt (None: keine mehr).
    Reconnect(Option<Instant>),
    Speed(Result<Speed, String>),
    /// Programme, die gerade über Tor laufen.
    Apps(Vec<String>),
    /// Desktop-Benachrichtigung (die TUI sendet sie, wenn eingeschaltet).
    Notify(Kind, String),
    /// Antwort auf [`Cmd::Insight`]; None: Tor läuft nicht.
    Insight(Option<Insight>),
}

/// Ergebnis des Geschwindigkeitstests.
#[derive(Clone, Debug, PartialEq)]
pub struct Speed {
    pub mbit: f64,
    /// Zeit bis zum ersten Byte (Verbindungsaufbau über drei Relays + Anfrage).
    pub ttfb_ms: u64,
    pub bytes: u64,
}

/// Ergebnis der Prüfung über check.torproject.org + Tors GeoIP.
#[derive(Clone, Debug, PartialEq)]
pub struct ExitCheck {
    /// Auswahl, die beim Start der Prüfung galt (ältere Ergebnisse verwirft die TUI).
    pub sel: Selection,
    pub ip: Option<String>,
    pub is_tor: bool,
    pub cc: Option<&'static str>,
    pub error: Option<String>,
}

fn need_root() -> String {
    t!(
        "Für das VPN kaskade mit sudo starten – ohne VPN: kaskade --allow-tor-without-vpn",
        "For the VPN, start kaskade with sudo – without VPN: kaskade --allow-tor-without-vpn"
    )
    .into()
}

/// Wie lange die Relay-Daten gelten, bevor sie neu geholt werden (Konsens ändert sich stündlich).
const RELAY_REFRESH: Duration = Duration::from_secs(60 * 60);

pub struct Worker {
    pub tor: TorSettings,
    pub run_dir: PathBuf,
    pub is_root: bool,
    /// Es gibt VPN-Configs: dann gilt „erst VPN, dann Tor“, außer mit `--allow-tor-without-vpn`.
    pub has_configs: bool,
    pub allow_tor_without_vpn: bool,
    /// Datei für den Relay-Cache + Besitzer (bei sudo), damit der nächste Start sofort Länder hat.
    pub relay_cache: Option<(PathBuf, Option<(u32, u32)>)>,
    /// Extras beim Start (aus ui.toml).
    pub settings: Settings,
    pub http_port: u16,
    /// Home des Users und – unter sudo – seine UID/GID: Programme starten als er, nie als root.
    pub home: PathBuf,
    pub user: Option<(u32, u32)>,
    pub bridges_file: PathBuf,
    /// `--tor-browser`
    pub tor_browser: Option<PathBuf>,
}

struct State {
    tor: Option<TorInstance>,
    vpn: Option<VpnConfig>,
    sel: Selection,
    last_circuit: Instant,
    relays_at: Option<Instant>,
    index: RelayIndex,
    /// Wann die nächste Exit-Prüfung laufen soll.
    verify_at: Option<Instant>,
    verified: bool,
    vpn_checked: Instant,
    vpn_stale: bool,
    settings: Settings,
    /// Womit Tor gerade läuft (Bridges, HTTP-Port).
    tor_opts: StartOpts,
    /// Letzter Verbindungswunsch (VPN, ohne VPN erlaubt), für Auto-Neuverbinden. None nach „Trennen“.
    /// Die Länder kommen beim Neuverbinden aus `sel`, die können sich live geändert haben.
    want: Option<(Option<VpnConfig>, bool)>,
    reconnect_at: Option<Instant>,
    attempts: usize,
    rotate_at: Option<Instant>,
    /// Tor-Version schon gegen den Konsens geprüft (einmal pro Tor-Start).
    version_checked: bool,
    /// Verbindung ist ungewollt abgebrochen: Steht sie wieder, gibt es eine Benachrichtigung.
    lost: bool,
    /// App-Netz steht (veth + Regeln + TransPort).
    app_net: bool,
    apps: Vec<(String, Child)>,
}

/// Wartezeiten zwischen automatischen Verbindungsversuchen.
const RECONNECT_STEPS: [u64; 5] = [5, 10, 20, 40, 60];

impl Worker {
    pub fn run(self, rx: Receiver<Cmd>, tx: Sender<Event>) {
        let mut st = State {
            tor: None,
            vpn: None,
            sel: Selection::default(),
            last_circuit: Instant::now(),
            relays_at: None,
            index: RelayIndex::new(),
            verify_at: None,
            verified: false,
            vpn_checked: Instant::now(),
            vpn_stale: false,
            settings: self.settings.clone(),
            tor_opts: StartOpts::default(),
            want: None,
            reconnect_at: None,
            attempts: 0,
            rotate_at: None,
            version_checked: false,
            lost: false,
            app_net: false,
            apps: Vec::new(),
        };
        let log = |l, m: String| {
            let _ = tx.send(Event::Log(l, m));
        };
        let notify = |k, m: &str| {
            let _ = tx.send(Event::Notify(k, m.to_string()));
        };
        // Reste eines abgestürzten Laufs (Namespace mit kas0) entfernen.
        if self.is_root && std::path::Path::new("/run/netns").join(vpn::NETNS).exists() {
            vpn::down(&self.run_dir);
            log(Level::Info, t!("Reste eines früheren VPN-Laufs aufgeräumt.", "Cleaned up leftovers of an earlier VPN run.").into());
        }
        if self.is_root && appnet::exists() {
            appnet::down(None);
            log(Level::Info, t!("Reste eines früheren Programm-Netzes aufgeräumt.", "Cleaned up leftovers of an earlier program network.").into());
        }
        loop {
            match rx.recv_timeout(Duration::from_millis(1000)) {
                Ok(Cmd::Quit) | Err(RecvTimeoutError::Disconnected) => {
                    self.teardown(&mut st, &tx);
                    // Nur als root: Ohne root wäre ein vorhandenes Programm-Netz das einer anderen kaskade.
                    if self.is_root && (st.app_net || appnet::exists()) {
                        appnet::down(None);
                        if !st.apps.is_empty() {
                            log(
                                Level::Info,
                                t!(
                                    "Programm-Netz entfernt – noch laufende Programme haben kein Netz mehr.",
                                    "Program network removed – programs still running have no network anymore."
                                )
                                .into(),
                            );
                        }
                    }
                    return;
                }
                // Läuft alle paar Sekunden, solange der Dialog offen ist: ohne Busy-Anzeige.
                Ok(Cmd::Insight) => {
                    let data = st.tor.as_mut().and_then(|t| t.insight(&st.index).ok());
                    let _ = tx.send(Event::Insight(data));
                }
                Ok(cmd) => {
                    let _ = tx.send(Event::Busy(true));
                    self.handle(cmd, &mut st, &tx);
                    let _ = tx.send(Event::Busy(false));
                }
                Err(RecvTimeoutError::Timeout) => {}
            }

            // Kill Switch: Tor sitzt im VPN-Namespace, ohne kas0 hat er dort keine Route mehr und
            // kommt gar nicht ins Netz. kaskade räumt dann auf und sagt Bescheid.
            if st.vpn.is_some() && !vpn::is_up() {
                log(
                    Level::Err,
                    t!(
                        "VPN-Interface verschwunden – Tor war sofort vom Netz getrennt und wird gestoppt.",
                        "VPN interface gone – Tor was cut off at once and is being stopped."
                    )
                    .into(),
                );
                notify(Kind::Alarm, t!("VPN weg – Tor wurde sofort getrennt (Kill Switch).", "VPN gone – Tor was cut off at once (kill switch)."));
                st.lost = true;
                st.vpn = None;
                let _ = tx.send(Event::Vpn(None));
                if let Some(t) = st.tor.take() {
                    t.stop();
                    let _ = tx.send(Event::Tor(None));
                    let _ = tx.send(Event::Circuit(vec![]));
                }
                vpn::down(&self.run_dir);
                self.schedule_reconnect(&mut st, &tx);
            }
            // Antwortet der Server noch? Mit Keepalive erneuert WireGuard den Handshake alle 2 min.
            if st.vpn.is_some() && st.vpn_checked.elapsed() > VPN_CHECK {
                st.vpn_checked = Instant::now();
                let stale = st.vpn.as_ref().and_then(vpn::handshake_age).is_none_or(|age| age > VPN_STALE.as_secs());
                if stale && !st.vpn_stale {
                    log(
                        Level::Warn,
                        t!(
                            "VPN-Server antwortet nicht mehr – Tor ist blockiert, bis er wieder antwortet. \
                             Anderen Server: v, s, dann c.",
                            "VPN server stopped answering – Tor is blocked until it answers again. \
                             Other server: v, s, then c."
                        )
                        .into(),
                    );
                    notify(Kind::Problem, t!("VPN-Server antwortet nicht mehr – Tor ist blockiert.", "VPN server stopped answering – Tor is blocked."));
                    st.lost = true;
                } else if !stale && st.vpn_stale {
                    log(Level::Ok, t!("VPN-Server antwortet wieder.", "VPN server answers again.").into());
                }
                st.vpn_stale = stale;
                // Mit Auto-Neuverbinden: VPN und Tor neu aufbauen (hilft z. B. nach Standby/WLAN-Wechsel).
                if stale && st.settings.auto_reconnect && st.want.is_some() {
                    log(Level::Info, t!("Baue VPN und Tor neu auf …", "Rebuilding VPN and Tor …").into());
                    self.stop_tor(&mut st, &tx);
                    st.vpn = None;
                    vpn::down(&self.run_dir);
                    let _ = tx.send(Event::Vpn(None));
                    st.vpn_stale = false;
                    self.schedule_reconnect(&mut st, &tx);
                }
            }

            // Automatisch neu verbinden, wenn es so weit ist.
            if st.reconnect_at.is_some_and(|at| Instant::now() >= at) {
                st.reconnect_at = None;
                let _ = tx.send(Event::Reconnect(None));
                if let Some((vpn, direct)) = st.want.clone() {
                    let sel = st.sel.clone();
                    let n = st.attempts;
                    log(Level::Info, tf!("Automatisch neu verbinden (Versuch {n}) …", "Reconnecting automatically (attempt {n}) …"));
                    let _ = tx.send(Event::Busy(true));
                    self.handle(Cmd::Connect { vpn, sel, direct }, &mut st, &tx);
                    let _ = tx.send(Event::Busy(false));
                    if st.tor.is_none() {
                        self.schedule_reconnect(&mut st, &tx);
                    }
                }
            }
            self.reap_apps(&mut st, &tx);

            if let Some(t) = st.tor.as_mut() {
                match t.bootstrap() {
                    Ok(p) => {
                        let _ = tx.send(Event::Tor(Some(p)));
                        if p == 100 {
                            st.attempts = 0;
                            if st.lost && !st.vpn_stale {
                                st.lost = false;
                                notify(Kind::Ok, t!("Wieder verbunden.", "Connected again."));
                            }
                            if st.settings.rotate_min > 0 {
                                let every = Duration::from_secs(u64::from(st.settings.rotate_min) * 60);
                                match st.rotate_at {
                                    None => st.rotate_at = Some(Instant::now() + every),
                                    Some(at) if Instant::now() >= at => {
                                        st.rotate_at = Some(Instant::now() + every);
                                        if t.new_identity().is_ok() {
                                            let m = st.settings.rotate_min;
                                            log(Level::Ok, tf!("Neue Route (Timer, alle {m} Min.)", "New route (timer, every {m} min)"));
                                            st.verify_at = Some(Instant::now() + VERIFY_DELAY);
                                        }
                                    }
                                    Some(_) => {}
                                }
                            }
                            if !st.version_checked {
                                st.version_checked = true;
                                if let Some(w) = t.version_status().ok().and_then(|(v, s)| tor::version_warning(&v, &s)) {
                                    log(Level::Warn, w);
                                }
                            }
                            if st.relays_at.is_none_or(|at| at.elapsed() > RELAY_REFRESH) {
                                st.relays_at = Some(Instant::now());
                                self.load_relays(t, &mut st.index, &tx);
                            }
                            if !st.verified {
                                st.verified = true;
                                st.verify_at = Some(Instant::now());
                            }
                            if st.verify_at.is_some_and(|at| Instant::now() >= at) {
                                st.verify_at = None;
                                self.spawn_verify(st.sel.clone(), &tx);
                            }
                            if let Ok((r, w)) = t.traffic() {
                                let _ = tx.send(Event::Traffic(r, w));
                            }
                            if st.last_circuit.elapsed() > Duration::from_secs(3) {
                                st.last_circuit = Instant::now();
                                if let Ok(c) = t.current_circuit(&st.index) {
                                    let _ = tx.send(Event::Circuit(c));
                                }
                            }
                        }
                    }
                    Err(e) => {
                        log(Level::Err, tf!("Tor reagiert nicht mehr: {e}", "Tor stopped responding: {e}"));
                        notify(Kind::Problem, t!("Tor-Verbindung abgebrochen.", "Tor connection lost."));
                        st.lost = true;
                        self.stop_tor(&mut st, &tx);
                        self.schedule_reconnect(&mut st, &tx);
                    }
                }
            }
        }
    }

    fn load_relays(&self, t: &mut TorInstance, index: &mut RelayIndex, tx: &Sender<Event>) {
        let started = Instant::now();
        match t.fetch_relays() {
            Ok(rel) => {
                let stats = relays::aggregate(&rel);
                *index = relays::index(&rel);
                let _ = tx.send(Event::Log(
                    Level::Ok,
                    tf!(
                        "Relay-Daten: {} Relays in {} Ländern ({} ms)",
                        "Relay data: {} relays in {} countries ({} ms)",
                        stats.total,
                        stats.by_cc.len(),
                        started.elapsed().as_millis()
                    ),
                ));
                if let Some((path, owner)) = &self.relay_cache {
                    if let Err(e) = crate::write_user_file(path, &stats.to_tsv(), *owner) {
                        let _ = tx.send(Event::Log(Level::Warn, tf!("Relay-Cache: {e}", "Relay cache: {e}")));
                    }
                }
                let _ = tx.send(Event::Relays(stats));
            }
            Err(e) => {
                let _ = tx.send(Event::Log(Level::Warn, tf!("Relay-Daten nicht lesbar: {e}", "Cannot read relay data: {e}")));
            }
        }
    }

    /// Muss ein VPN laufen, bevor Tor starten darf?
    fn vpn_required(&self) -> bool {
        self.has_configs && !self.allow_tor_without_vpn
    }

    fn handle(&self, cmd: Cmd, st: &mut State, tx: &Sender<Event>) {
        let log = |l, m: String| {
            let _ = tx.send(Event::Log(l, m));
        };
        match cmd {
            Cmd::Connect { vpn: want_vpn, sel, direct } => {
                st.want = Some((want_vpn.clone(), direct));
                if st.reconnect_at.take().is_some() {
                    let _ = tx.send(Event::Reconnect(None));
                }
                let vpn_changed = want_vpn.as_ref().map(|v| &v.path) != st.vpn.as_ref().map(|v| &v.path);

                if vpn_changed {
                    // Reihenfolge: erst Tor runter, dann VPN wechseln, dann Tor wieder hoch.
                    if let Some(t) = st.tor.take() {
                        log(Level::Info, t!("Tor wird für den VPN-Wechsel gestoppt …", "Stopping Tor to switch the VPN …").into());
                        t.stop();
                        let _ = tx.send(Event::Tor(None));
                        let _ = tx.send(Event::Circuit(vec![]));
                    }
                    match &want_vpn {
                        Some(cfg) => {
                            if !self.is_root {
                                log(Level::Err, need_root());
                                return;
                            }
                            let (p, n) = (&cfg.provider, &cfg.name);
                            log(Level::Info, tf!("VPN: verbinde {p} / {n} …", "VPN: connecting {p} / {n} …"));
                            match vpn::up(cfg, &self.run_dir) {
                                Ok(notes) => {
                                    for n in notes {
                                        log(Level::Info, n);
                                    }
                                }
                                Err(e) => {
                                    log(Level::Err, e);
                                    st.vpn = None;
                                    let _ = tx.send(Event::Vpn(None));
                                    return;
                                }
                            }
                            st.vpn = Some(cfg.clone());
                            st.vpn_checked = Instant::now();
                            st.vpn_stale = false;
                            let _ = tx.send(Event::Vpn(st.vpn.clone()));
                            let i = vpn::IFACE;
                            log(Level::Ok, tf!("VPN steht ({i}, nur für Tor).", "VPN is up ({i}, for Tor only)."));
                        }
                        None => {
                            if st.vpn.take().is_some() {
                                vpn::down(&self.run_dir);
                                let _ = tx.send(Event::Vpn(None));
                            }
                        }
                    }
                }

                if st.vpn.is_none() && self.vpn_required() && !direct {
                    let why = if self.is_root {
                        t!(
                            "Kein VPN gewählt – mit s einen Server oder „ohne VPN“ wählen.",
                            "No VPN chosen – use s to pick a server or “no VPN”."
                        )
                        .into()
                    } else {
                        need_root()
                    };
                    log(Level::Warn, why);
                    return;
                }

                match st.tor.as_mut() {
                    Some(t) => {
                        if st.sel != sel && Self::apply_nodes(t, &sel, tx) {
                            st.verify_at = Some(Instant::now() + VERIFY_DELAY);
                        }
                    }
                    None => {
                        if st.vpn.is_none() && st.settings.bridges == BridgeMode::Off {
                            log(
                                Level::Warn,
                                t!(
                                    "Ohne VPN: Tor verbindet direkt. Dein ISP sieht, dass du Tor nutzt.",
                                    "No VPN: Tor connects directly. Your ISP sees that you use Tor."
                                )
                                .into(),
                            );
                        }
                        self.start_tor(st, &sel, tx);
                    }
                }
                st.sel = sel;
            }
            Cmd::Settings(new) => {
                let old = std::mem::replace(&mut st.settings, new);
                if old.rotate_min != st.settings.rotate_min {
                    st.rotate_at = None;
                    match st.settings.rotate_min {
                        0 => log(Level::Info, t!("Routen-Timer aus.", "Route timer off.").into()),
                        n => log(Level::Info, tf!("Neue Route alle {n} Min.", "New route every {n} min.")),
                    }
                }
                if old.auto_reconnect != st.settings.auto_reconnect {
                    if !st.settings.auto_reconnect && st.reconnect_at.take().is_some() {
                        let _ = tx.send(Event::Reconnect(None));
                    }
                    let msg = match st.settings.auto_reconnect {
                        true => t!("Auto-Neuverbinden an.", "Auto-reconnect on."),
                        false => t!("Auto-Neuverbinden aus.", "Auto-reconnect off."),
                    };
                    log(Level::Info, msg.into());
                }
                // Bridges und HTTP-Proxy brauchen einen Neustart von Tor.
                if st.tor.is_some() && (old.bridges != st.settings.bridges || old.http_proxy != st.settings.http_proxy) {
                    match self.start_opts(&st.settings) {
                        Ok(o) if o == st.tor_opts => {}
                        Ok(_) => {
                            log(Level::Info, t!("Tor startet mit den neuen Einstellungen neu …", "Restarting Tor with the new settings …").into());
                            self.stop_tor(st, tx);
                            let sel = st.sel.clone();
                            self.start_tor(st, &sel, tx);
                        }
                        Err(e) => log(Level::Err, e),
                    }
                }
            }
            Cmd::SpeedTest => match st.tor.as_mut().map(|t| t.bootstrap()) {
                Some(Ok(100)) => {
                    log(Level::Info, t!("Geschwindigkeitstest über die aktuelle Route (ca. 10 s) …", "Speed test over the current route (about 10 s) …").into());
                    let tx = tx.clone();
                    let socks = self.tor.socks_port;
                    std::thread::spawn(move || {
                        let _ = tx.send(Event::Speed(speed_test(socks)));
                    });
                }
                _ => {
                    let _ = tx.send(Event::Speed(Err(t!("Tor ist noch nicht verbunden.", "Tor is not connected yet.").into())));
                }
            },
            Cmd::TorBrowser => self.tor_browser(st, tx),
            Cmd::LaunchApp(cmdline) => self.launch_app(st, &cmdline, tx),
            Cmd::SetNodes(sel) => {
                if let Some(t) = st.tor.as_mut() {
                    if st.sel != sel && Self::apply_nodes(t, &sel, tx) {
                        st.verify_at = Some(Instant::now() + VERIFY_DELAY);
                    }
                }
                st.sel = sel;
            }
            Cmd::Disconnect => {
                st.want = None;
                st.attempts = 0;
                st.lost = false;
                if st.reconnect_at.take().is_some() {
                    let _ = tx.send(Event::Reconnect(None));
                    log(Level::Info, t!("Automatisches Neuverbinden abgebrochen.", "Automatic reconnect cancelled.").into());
                }
                self.teardown(st, tx)
            }
            Cmd::NewIdentity => match st.tor.as_mut() {
                Some(t) => match t.new_identity() {
                    Ok(_) => {
                        log(Level::Ok, t!("Neue Tor-Route angefordert.", "New Tor route requested.").into());
                        st.verify_at = Some(Instant::now() + VERIFY_DELAY);
                        st.rotate_at = None;
                    }
                    Err(e) => log(Level::Err, e),
                },
                None => log(Level::Warn, t!("Tor läuft nicht.", "Tor is not running.").into()),
            },
            Cmd::CheckIp => {
                self.spawn_net_ip(tx);
                if st.tor.is_some() {
                    st.verify_at = Some(Instant::now());
                }
            }
            Cmd::Quit | Cmd::Insight => {}
        }
    }

    /// Was zur Länderwahl in die Tor-Config kommt: Bridges und HTTP-Proxy.
    fn start_opts(&self, set: &Settings) -> Result<StartOpts, String> {
        let custom = std::fs::read_to_string(&self.bridges_file).ok();
        // Transport-Programme: erst die Systemordner und PATH, dann der Tor Browser (bringt lyrebird mit).
        let mut dirs: Vec<String> = bridges::BIN_DIRS.iter().map(|d| d.to_string()).collect();
        dirs.extend(bridges::path_dirs());
        if set.bridges != BridgeMode::Off {
            let tb = browser::find(&self.home, self.tor_browser.as_deref()).and_then(|s| bridges::tor_browser_dir(&s));
            dirs.extend(tb.map(|d| d.display().to_string()));
        }
        let dirs: Vec<&str> = dirs.iter().map(String::as_str).collect();
        let bridges = bridges::torrc(set.bridges, custom.as_deref(), &dirs)?;
        Ok(StartOpts { bridges, http_port: set.http_proxy.then_some(self.http_port) })
    }

    fn start_tor(&self, st: &mut State, sel: &Selection, tx: &Sender<Event>) -> bool {
        let log = |l, m: String| {
            let _ = tx.send(Event::Log(l, m));
        };
        let opts = match self.start_opts(&st.settings) {
            Ok(o) => o,
            Err(e) => {
                log(Level::Err, e);
                return false;
            }
        };
        let via = match st.settings.bridges {
            BridgeMode::Off => String::new(),
            b => tf!(", Bridges: {}", ", bridges: {}", b.label()),
        };
        let s = summary(sel);
        log(Level::Info, tf!("Tor startet ({s}{via}) …", "Starting Tor ({s}{via}) …"));
        if opts.bridges.is_some() && !sel.entry.is_empty() {
            log(
                Level::Warn,
                t!(
                    "Mit Bridges ist die Bridge der Einstieg – die Entry-Länder gelten nicht.",
                    "With bridges, the bridge is the entry – the entry countries do not apply."
                )
                .into(),
            );
        }
        let netns = st.vpn.as_ref().map(|_| vpn::NETNS);
        match TorInstance::start(&self.tor, sel, netns, &opts) {
            Ok(t) => {
                let wo = if netns.is_some() { t!(" im VPN-Namespace", " in the VPN namespace") } else { "" };
                let http = match (&t.http_error, opts.http_port) {
                    (None, Some(p)) => tf!(", HTTP-Proxy auf 127.0.0.1:{p}", ", HTTP proxy on 127.0.0.1:{p}"),
                    _ => String::new(),
                };
                let port = self.tor.socks_port;
                log(Level::Ok, tf!("Tor läuft{wo}, SOCKS5 auf 127.0.0.1:{port}{http}", "Tor is running{wo}, SOCKS5 on 127.0.0.1:{port}{http}"));
                if let Some(e) = &t.http_error {
                    log(Level::Warn, e.clone());
                }
                st.tor = Some(t);
                st.tor_opts = opts;
                st.relays_at = None;
                st.verified = false;
                st.rotate_at = None;
                st.version_checked = false;
                if st.app_net {
                    st.app_net = false;
                    if let Err(e) = self.attach_apps(st) {
                        log(Level::Err, tf!("Programm-Netz: {e}", "Program network: {e}"));
                    }
                }
                true
            }
            Err(e) => {
                log(Level::Err, e);
                false
            }
        }
    }

    fn stop_tor(&self, st: &mut State, tx: &Sender<Event>) {
        if let Some(t) = st.tor.take() {
            t.stop();
        }
        let _ = tx.send(Event::Tor(None));
        let _ = tx.send(Event::Circuit(vec![]));
    }

    /// Plant den nächsten automatischen Verbindungsversuch (5 s, 10 s, 20 s … bis 60 s).
    fn schedule_reconnect(&self, st: &mut State, tx: &Sender<Event>) {
        if !st.settings.auto_reconnect || st.want.is_none() {
            return;
        }
        let wait = RECONNECT_STEPS[st.attempts.min(RECONNECT_STEPS.len() - 1)];
        st.attempts += 1;
        let at = Instant::now() + Duration::from_secs(wait);
        st.reconnect_at = Some(at);
        let _ = tx.send(Event::Reconnect(Some(at)));
        let _ = tx.send(Event::Log(
            Level::Info,
            tf!("Verbinde in {wait} s neu (Auto-Neuverbinden; d bricht ab).", "Reconnecting in {wait} s (auto-reconnect; d cancels)."),
        ));
    }

    /// Verbindet den App-Namespace mit Tor und öffnet TransPort/DNSPort.
    fn attach_apps(&self, st: &mut State) -> Result<(), String> {
        let Some(t) = st.tor.as_mut() else { return Err(t!("Tor läuft nicht.", "Tor is not running.").into()) };
        let tor_ns = st.vpn.as_ref().map(|_| vpn::NETNS);
        appnet::attach(tor_ns)?;
        t.set_trans(Some(appnet::TOR_IP))?;
        st.app_net = true;
        Ok(())
    }

    fn launch_app(&self, st: &mut State, cmdline: &str, tx: &Sender<Event>) {
        let log = |l, m: String| {
            let _ = tx.send(Event::Log(l, m));
        };
        if !self.is_root {
            log(Level::Err, crate::app::need_sudo_for_apps().into());
            return;
        }
        if st.tor.is_none() {
            log(Level::Warn, t!("Erst verbinden (c), dann das Programm starten.", "Connect first (c), then start the program.").into());
            return;
        }
        if !st.app_net {
            if let Err(e) = self.attach_apps(st) {
                log(Level::Err, tf!("Programm-Netz: {e}", "Program network: {e}"));
                return;
            }
            log(
                Level::Ok,
                t!(
                    "Programm-Netz steht: TCP und DNS nur über Tor, alles andere gesperrt.",
                    "Program network is up: TCP and DNS only over Tor, everything else blocked."
                )
                .into(),
            );
        }
        let out = self.run_dir.join("apps.log");
        match appnet::launch(cmdline, self.user, &self.home, &out) {
            Ok(child) => {
                let name = appnet::split_command(cmdline)
                    .first()
                    .map(|p| p.rsplit('/').next().unwrap_or(p).to_string())
                    .unwrap_or_default();
                let (pid, path) = (child.id(), out.display());
                log(Level::Ok, tf!("„{name}“ läuft über Tor (PID {pid}). Ausgaben: {path}", "“{name}” runs over Tor (PID {pid}). Output: {path}"));
                log(
                    Level::Info,
                    t!(
                        "Läuft das Programm schon außerhalb, kann es sich dort öffnen – ohne Tor. Vorher schließen \
                         oder ein eigenes Profil nehmen (firefox -P tor).",
                        "If the program is already running outside, it may open there – without Tor. Close it \
                         first or use a separate profile (firefox -P tor)."
                    )
                    .into(),
                );
                st.apps.push((name, child));
                let _ = tx.send(Event::Apps(st.apps.iter().map(|a| a.0.clone()).collect()));
            }
            Err(e) => log(Level::Err, e),
        }
    }

    /// Beendete Programme einsammeln und melden.
    fn reap_apps(&self, st: &mut State, tx: &Sender<Event>) {
        let before = st.apps.len();
        st.apps.retain_mut(|(name, child)| match child.try_wait() {
            Ok(Some(status)) => {
                let how = match status.code() {
                    Some(0) => String::new(),
                    Some(c) => tf!(" (Code {c})", " (code {c})"),
                    None => t!(" (Signal)", " (signal)").into(),
                };
                let _ = tx.send(Event::Log(Level::Info, tf!("„{name}“ beendet{how}.", "“{name}” exited{how}.")));
                false
            }
            Ok(None) => true,
            Err(_) => false,
        });
        if st.apps.len() != before {
            let _ = tx.send(Event::Apps(st.apps.iter().map(|a| a.0.clone()).collect()));
        }
    }

    fn tor_browser(&self, st: &mut State, tx: &Sender<Event>) {
        let log = |l, m: String| {
            let _ = tx.send(Event::Log(l, m));
        };
        if st.tor.is_none() {
            log(Level::Warn, t!("Erst verbinden (c), dann den Tor Browser starten.", "Connect first (c), then start Tor Browser.").into());
            return;
        }
        let Some(script) = browser::find(&self.home, self.tor_browser.as_deref()) else {
            log(
                Level::Warn,
                if cfg!(target_os = "linux") {
                    t!(
                        "Tor Browser nicht gefunden. Einrichten: sudo apt install torbrowser-launcher, einmal \
                         torbrowser-launcher starten – oder den Ordner mit --tor-browser angeben.",
                        "Tor Browser not found. Set it up: sudo apt install torbrowser-launcher, run \
                         torbrowser-launcher once – or give the folder with --tor-browser."
                    )
                } else {
                    t!(
                        "Tor Browser nicht gefunden – den Ordner (oder Tor Browser.app) mit --tor-browser angeben.",
                        "Tor Browser not found – give its folder (or Tor Browser.app) with --tor-browser."
                    )
                }
                .into(),
            );
            return;
        };
        let cookie = TorInstance::cookie_path(&self.tor);
        let l = browser::Launch {
            script: &script,
            socks_port: self.tor.socks_port,
            control_port: self.tor.control_port,
            cookie: &cookie,
            run_as: if self.is_root { self.user } else { None },
            home: &self.home,
        };
        match browser::launch(&l) {
            Ok(()) => {
                let p = script.display();
                log(Level::Ok, tf!("Tor Browser startet über kaskades Tor ({p}).", "Tor Browser is starting over kaskade's Tor ({p})."))
            }
            Err(e) => log(Level::Err, e),
        }
    }

    fn apply_nodes(t: &mut TorInstance, sel: &Selection, tx: &Sender<Event>) -> bool {
        match t.set_nodes(sel) {
            Ok(closed) => {
                let _ = tx.send(Event::Log(
                    Level::Ok,
                    tf!("Tor-Rollen → {} ({closed} alte Circuits geschlossen)", "Tor roles → {} ({closed} old circuits closed)", summary(sel)),
                ));
                let _ = tx.send(Event::Circuit(vec![]));
                true
            }
            Err(e) => {
                let _ = tx.send(Event::Log(Level::Err, e));
                false
            }
        }
    }

    /// Prüft im Hintergrund, ob Verkehr über Tor läuft und aus welchem Land der Exit kommt.
    fn spawn_verify(&self, sel: Selection, tx: &Sender<Event>) {
        let _ = tx.send(Event::ExitChecking);
        let tx = tx.clone();
        let socks = self.tor.socks_port;
        let ctl_port = self.tor.control_port;
        let cookie = TorInstance::cookie_path(&self.tor);
        std::thread::spawn(move || {
            let _ = tx.send(Event::ExitCheck(verify_exit(socks, ctl_port, &cookie, sel)));
        });
    }

    /// Öffentliche IP ohne Tor (über VPN bzw. ISP), im Hintergrund.
    fn spawn_net_ip(&self, tx: &Sender<Event>) {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let res = ureq::AgentBuilder::new()
                .timeout(Duration::from_secs(20))
                .build()
                .get("https://am.i.mullvad.net/json")
                .call()
                .map_err(|e| e.to_string())
                .and_then(|r| r.into_json::<serde_json::Value>().map_err(|e| e.to_string()));
            let ev = match res {
                Ok(j) => {
                    let ip = j["ip"].as_str().unwrap_or("?");
                    let country = j["country"].as_str().unwrap_or("?");
                    let mv = j["mullvad_exit_ip"].as_bool().unwrap_or(false);
                    let extra = if mv { " · Mullvad" } else { "" };
                    Event::Ip { text: format!("{ip} ({country}{extra})"), ok: true }
                }
                Err(e) => Event::Ip { text: tf!("Fehler: {e}", "Error: {e}"), ok: false },
            };
            let _ = tx.send(ev);
        });
    }

    fn teardown(&self, st: &mut State, tx: &Sender<Event>) {
        if let Some(t) = st.tor.take() {
            t.stop();
            let _ = tx.send(Event::Log(Level::Info, t!("Tor gestoppt.", "Tor stopped.").into()));
        }
        if st.vpn.take().is_some() {
            vpn::down(&self.run_dir);
            let _ = tx.send(Event::Log(Level::Info, t!("VPN getrennt.", "VPN disconnected.").into()));
        }
        let _ = tx.send(Event::Tor(None));
        let _ = tx.send(Event::Vpn(None));
        let _ = tx.send(Event::Circuit(vec![]));
    }
}

/// Wie oft und ab welchem Handshake-Alter das VPN als „antwortet nicht“ gilt.
const VPN_CHECK: Duration = Duration::from_secs(15);
const VPN_STALE: Duration = Duration::from_secs(180);

/// Wartezeit nach einem Rollenwechsel, bis Tor neue Circuits gebaut hat.
const VERIFY_DELAY: Duration = Duration::from_millis(1500);

/// check.torproject.org über den SOCKS-Port fragen, dann das Land der Exit-IP per Tor-GeoIP.
pub fn verify_exit(socks: u16, ctl_port: u16, cookie: &std::path::Path, sel: Selection) -> ExitCheck {
    let mut out = ExitCheck { sel, ip: None, is_tor: false, cc: None, error: None };
    let res = ureq::Proxy::new(format!("socks5://127.0.0.1:{socks}"))
        .map_err(|e| e.to_string())
        .and_then(|p| {
            ureq::AgentBuilder::new()
                .timeout(Duration::from_secs(30))
                .proxy(p)
                .build()
                .get("https://check.torproject.org/api/ip")
                .call()
                .map_err(|e| e.to_string())
        })
        .and_then(|r| r.into_json::<serde_json::Value>().map_err(|e| e.to_string()));
    match res {
        Ok(j) => {
            out.is_tor = j["IsTor"].as_bool().unwrap_or(false);
            if let Some(ip) = j["IP"].as_str() {
                out.cc = crate::tor::geoip_lookup(ctl_port, cookie, ip).ok().flatten();
                out.ip = Some(ip.to_string());
            }
        }
        Err(e) => out.error = Some(e),
    }
    out
}

/// Testdateien für den Geschwindigkeitstest, die zweite als Ersatz.
const SPEED_URLS: [&str; 2] =
    ["https://speed.cloudflare.com/__down?bytes=50000000", "https://fsn1-speed.hetzner.com/100MB.bin"];
const SPEED_TIME: Duration = Duration::from_secs(10);

/// Lädt höchstens 10 s lang über Tor und misst Zeit bis zum ersten Byte und Durchsatz.
pub fn speed_test(socks: u16) -> Result<Speed, String> {
    let proxy = ureq::Proxy::new(format!("socks5://127.0.0.1:{socks}")).map_err(|e| e.to_string())?;
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(30))
        .timeout_read(Duration::from_secs(15))
        .proxy(proxy)
        .build();
    let mut last = String::new();
    for url in SPEED_URLS {
        let start = Instant::now();
        let resp = match agent.get(url).call() {
            Ok(r) => r,
            Err(e) => {
                last = e.to_string();
                continue;
            }
        };
        let ttfb = start.elapsed();
        let mut body = resp.into_reader();
        let mut buf = vec![0u8; 64 * 1024];
        let mut bytes = 0u64;
        let t0 = Instant::now();
        while t0.elapsed() < SPEED_TIME {
            match body.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => bytes += n as u64,
                Err(e) if bytes == 0 => return Err(e.to_string()),
                Err(_) => break,
            }
        }
        let secs = t0.elapsed().as_secs_f64().max(0.001);
        if bytes < 64 * 1024 {
            last = t!("zu wenig Daten erhalten", "received too little data").into();
            continue;
        }
        return Ok(Speed { mbit: bytes as f64 * 8.0 / secs / 1e6, ttfb_ms: ttfb.as_millis() as u64, bytes });
    }
    Err(last)
}

/// Kurzform für das Log: "Entry DE · Exit DE,NL" bzw. "alles automatisch" / "all automatic".
pub fn summary(sel: &Selection) -> String {
    let parts: Vec<String> = Role::ALL
        .into_iter()
        .filter(|r| !sel.get(*r).is_empty())
        .map(|r| format!("{} {}", r.label(), sel.get(r).iter().map(|c| c.to_uppercase()).collect::<Vec<_>>().join(",")))
        .collect();
    let mut parts = parts;
    if !sel.exclude.is_empty() {
        let list = sel.exclude.iter().map(|c| c.to_uppercase()).collect::<Vec<_>>().join(",");
        parts.push(match sel.preset_name() {
            Some(name) => tf!("ohne {name}", "no {name}"),
            None => tf!("nie {list}", "never {list}"),
        });
    }
    if parts.is_empty() {
        t!("alles automatisch", "all automatic").into()
    } else {
        parts.join(" · ")
    }
}
