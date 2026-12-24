//! Zustand der TUI und Eingabeverarbeitung (Tastatur + Maus).

use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant, SystemTime};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};
use ratatui::symbols::Marker;

use crate::bridges::BridgeMode;
use crate::countries::{self, FALLBACK_RELAY_COUNTRIES};
use crate::i18n::{self, decimal};
use crate::insight::Insight;
use crate::relays::{self, Counts, RelayStats};
use crate::spread::Spread;
use crate::notify::{Kind, Notifier};
use crate::selection::{Role, Selection, PRESETS};
use crate::theme::Theme;
use crate::store::{self, LayoutPrefs, Profile, Settings, VpnChoice, ROTATE_STEPS};
use crate::tor::Hop;
use crate::vpn::VpnConfig;
use crate::worker::{Cmd, Event, ExitCheck, Level, Speed};

/// Zeichenstil der Karte. Standard ist Braille (feine, durchgehende Linien).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerStyle {
    HalfBlock,
    Braille,
    Dot,
}

impl MarkerStyle {
    pub fn next(self) -> Self {
        match self {
            Self::Braille => Self::HalfBlock,
            Self::HalfBlock => Self::Dot,
            Self::Dot => Self::Braille,
        }
    }
    /// Name in ui.toml / CLI.
    pub fn key(self) -> &'static str {
        match self {
            Self::HalfBlock => "halfblock",
            Self::Braille => "braille",
            Self::Dot => "dot",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::HalfBlock => "HalfBlock",
            Self::Braille => "Braille",
            Self::Dot => "Dot",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "halfblock" | "half" | "block" => Some(Self::HalfBlock),
            "braille" => Some(Self::Braille),
            "dot" => Some(Self::Dot),
            _ => None,
        }
    }
    pub fn marker(self) -> Marker {
        match self {
            Self::HalfBlock => Marker::HalfBlock,
            Self::Braille => Marker::Braille,
            Self::Dot => Marker::Dot,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Connect,
    Disconnect,
    /// Ein Knopf für beides, wie bei einer VPN-App.
    ToggleConnect,
    OpenProfiles,
    OpenSaveProfile,
    LoadProfile(usize),
    OpenSearch,
    /// Zeile im offenen Dialog (Profil- oder Suchliste).
    DialogPick(usize),
    DialogClose,
    /// ✕ in der Profilliste: erst nachfragen, beim zweiten Mal löschen.
    DeleteProfile(usize),
    /// Land zeigen und sein Rollen-Menü öffnen (Liste im Land-Kasten).
    ShowCountry(&'static str),
    NewRoute,
    CheckIp,
    Quit,
    Help,
    ToggleLog,
    ToggleVpn,
    NextProvider,
    SelectVpn(Option<usize>),
    RemoveChip(Role, &'static str),
    /// Land wieder zulassen (Chip in der Zeile „Nie“).
    Unexclude(&'static str),
    /// Alle gesperrten Länder wieder zulassen (Chip einer Vorlage wie „Five Eyes“).
    ClearExclude,
    OpenExtras,
    TorBrowser,
    OpenLaunchApp,
    SpeedTest,
    /// Dialog „Verbindungen“: Circuits, Ziele, Relays, Verlauf.
    OpenCircuits,
    /// Reiter im Dialog „Verbindungen“: false = jetzt, true = Verlauf.
    CircuitsTab(bool),
}

/// Zeilen im Extras-Dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extra {
    TorBrowser,
    LaunchApp,
    SpeedTest,
    Exclude,
    Bridges,
    AutoReconnect,
    Notify,
    Rotate,
    HttpProxy,
    Colors,
    Language,
}

impl Extra {
    pub const ALL: [Extra; 11] = [
        Extra::TorBrowser,
        Extra::LaunchApp,
        Extra::SpeedTest,
        Extra::Exclude,
        Extra::Bridges,
        Extra::AutoReconnect,
        Extra::Notify,
        Extra::Rotate,
        Extra::HttpProxy,
        Extra::Colors,
        Extra::Language,
    ];

    /// Einstellung (‹ Wert ›) oder Knopf, der etwas startet.
    pub fn is_setting(self) -> bool {
        !matches!(self, Extra::TorBrowser | Extra::LaunchApp | Extra::SpeedTest)
    }
}

/// Eine Zeile im Extras-Dialog, fertig zum Zeichnen.
#[derive(Clone, Debug)]
pub struct ExtraRow {
    pub item: Extra,
    pub label: String,
    /// Wert einer Einstellung, oder die Taste eines Knopfs.
    pub value: String,
    /// Einstellung ist eingeschaltet (Wert grün statt grau).
    pub on: bool,
    /// Kurze Erklärung unter der Liste, wenn die Zeile gewählt ist.
    pub note: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuItem {
    Role(Role),
    /// Land nie verwenden (ExcludeNodes).
    Exclude,
    Remove,
    Cancel,
}

#[derive(Clone, Debug)]
pub struct MenuEntry {
    pub item: MenuItem,
    pub label: String,
    /// Rechts: Anzahl passender Relays oder der Grund fürs Ausgrauen.
    pub detail: String,
    pub enabled: bool,
    pub checked: bool,
}

pub struct Popup {
    pub cc: &'static str,
    /// Klickposition (Spalte, Zeile); das Popup erscheint direkt daneben.
    pub anchor: (u16, u16),
    pub cursor: usize,
}

pub const POPUP_W: u16 = 40;

// ---------- Ziehbare Ränder ----------

/// Log-Höhe eingeklappt / Standard beim Aufklappen (mit Rahmen).
pub const LOG_SMALL: u16 = 5;
pub const LOG_BIG: u16 = 14;
pub const LOG_MIN: u16 = 3;
/// Mindesthöhe von Karte + Seitenpanel.
pub const MAIN_MIN: u16 = 10;
pub const SIDE_MIN: u16 = 28;
pub const MAP_MIN: u16 = 30;
/// Tor-Rollen: Rahmen + Entry, Middle, Exit (+ „Nie“ und Spielraum, falls etwas gewählt ist).
pub const ROLES_MIN: u16 = 5;
/// Kleinster Kasten: Rahmen + eine Zeile.
pub const PANE_MIN: u16 = 3;
/// VPN-Kasten zugeklappt (eine Zeile).
pub const VPN_SMALL: u16 = 3;

/// Bereiche im Seitenpanel, von oben nach unten.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Profiles,
    /// Nimmt den Platz, der übrig bleibt.
    Roles,
    Land,
    Vpn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Splitter {
    /// Senkrechte Grenze Karte | Seitenpanel.
    Side,
    /// Oberkante des Logs.
    Log,
    /// Grenze zwischen zwei Bereichen im Seitenpanel (oben, unten).
    Panes(Pane, Pane),
}

/// Ein Rand, wie ihn der Renderer gezeichnet hat: Fläche zum Anfassen und die Größen beider Seiten.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitHit {
    pub rect: Rect,
    pub split: Splitter,
    /// Links bzw. oben.
    pub a: u16,
    /// Rechts bzw. unten.
    pub b: u16,
    /// Seitenpanel: was Tor-Rollen über sein Minimum hinaus abgeben kann.
    pub spare: u16,
}

#[derive(Clone, Copy, Debug)]
pub struct Resize {
    pub hit: SplitHit,
    start: (u16, u16),
    moved: bool,
}

fn clamp_i(v: i32, lo: u16, hi: i32) -> u16 {
    v.min(hi).max(lo as i32) as u16
}


/// Zentrale Dialoge über der Karte. Immer nur einer offen; er bekommt alle Tasten.
#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    /// Profile verwalten. `confirm`: Entf wurde einmal gedrückt, ein zweites Mal löscht.
    Profiles { cursor: usize, confirm: bool },
    SaveProfile { name: String },
    Search { query: String, cursor: usize },
    /// Extras: Tor Browser, Programm über Tor, Speedtest, Länder sperren, Bridges, …
    Extras { cursor: usize },
    /// Befehl für „Programm über Tor starten“.
    LaunchApp { cmd: String },
    /// Verbindungen: `history` = Reiter Verlauf, `cursor` = gewählter Circuit bzw. Route.
    Circuits { history: bool, cursor: usize },
}

/// Eine Route aus dem Verlauf: so sah der neueste Circuit von `since` bis `until` aus.
#[derive(Clone, Debug, PartialEq)]
pub struct RouteEntry {
    pub hops: Vec<Hop>,
    /// Wanduhr statt Instant: „vor 10 Min.“ soll auch die Zeit im Standby mitzählen.
    pub since: SystemTime,
    /// None: die aktuelle Route.
    pub until: Option<SystemTime>,
}

/// So viele Routen merkt sich der Verlauf (nur im Speicher).
pub const ROUTE_LOG_MAX: usize = 50;
/// So oft fragt der offene Dialog „Verbindungen“ Tor nach dem Stand.
const INSIGHT_EVERY: Duration = Duration::from_secs(2);

/// Datenmenge laut Tor (seit dem Tor-Start) und geglättete Rate.
#[derive(Clone, Copy, Debug, Default)]
pub struct Traffic {
    pub read: u64,
    pub written: u64,
    /// Bytes pro Sekunde.
    pub down: f64,
    pub up: f64,
    at: Option<Instant>,
}

impl Traffic {
    pub fn update(&mut self, read: u64, written: u64) {
        if let Some(at) = self.at {
            let dt = at.elapsed().as_secs_f64().max(0.2);
            let down = read.saturating_sub(self.read) as f64 / dt;
            let up = written.saturating_sub(self.written) as f64 / dt;
            self.down = 0.5 * self.down + 0.5 * down;
            self.up = 0.5 * self.up + 0.5 * up;
        }
        self.read = read;
        self.written = written;
        self.at = Some(Instant::now());
    }
}

/// Meldung, wenn „Programm über Tor“ ohne sudo gewählt wird (TUI und Worker).
pub fn need_sudo_for_apps() -> &'static str {
    t!(
        "„Programm über Tor“ braucht einen eigenen Netz-Namespace: kaskade mit sudo starten.",
        "“Run a program over Tor” needs its own network namespace: start kaskade with sudo."
    )
}

/// „12,4 MB“ (deutsch) bzw. „12.4 MB“ (englisch), Zehnerpotenzen.
pub fn human_bytes(b: f64) -> String {
    let (v, unit) = match b {
        b if b < 1e3 => return format!("{b:.0} B"),
        b if b < 1e6 => (b / 1e3, "kB"),
        b if b < 1e9 => (b / 1e6, "MB"),
        b => (b / 1e9, "GB"),
    };
    let s = decimal(v, if v < 10.0 { 1 } else { 0 });
    format!("{s} {unit}")
}

/// „12,3 Mbit/s“ / „12.3 Mbit/s“
pub fn mbit(x: f64) -> String {
    format!("{} Mbit/s", decimal(x, 1))
}

/// Anteil als „12 %“ (deutsch) bzw. „12%“, kleine Werte als „<1 %“.
pub fn percent(x: f64) -> String {
    let sp = i18n::percent_space();
    if x > 0.0 && x < 0.01 {
        format!("<1{sp}%")
    } else {
        format!("{:.0}{sp}%", x * 100.0)
    }
}

/// „0:12:34“
pub fn human_duration(secs: u64) -> String {
    format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}

/// Für die Suche: klein, ohne Umlaute/Akzente („Österreich“ findet man mit „oster“).
pub fn fold(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        match c {
            'ä' | 'á' | 'à' | 'â' | 'å' => out.push('a'),
            'ö' | 'ó' | 'ò' | 'ô' => out.push('o'),
            'ü' | 'ú' | 'ù' | 'û' => out.push('u'),
            'é' | 'è' | 'ê' | 'ë' => out.push('e'),
            'í' | 'ì' | 'î' | 'ï' => out.push('i'),
            'ç' => out.push('c'),
            'ñ' => out.push('n'),
            'ß' => out.push_str("ss"),
            c => out.push(c),
        }
    }
    out
}

/// Lage des Popups: rechts unter dem Klick, an den Rändern gespiegelt, nie außerhalb des Frames.
pub fn popup_rect(anchor: (u16, u16), items: usize, frame: Rect) -> Rect {
    let w = POPUP_W.min(frame.width);
    let h = (items as u16 + 3).min(frame.height);
    let mut x = anchor.0.saturating_add(1);
    if x + w > frame.right() {
        x = anchor.0.saturating_sub(w);
    }
    let mut y = anchor.1.saturating_add(1);
    if y + h > frame.bottom() {
        y = anchor.1.saturating_sub(h);
    }
    let x = x.clamp(frame.x, frame.right().saturating_sub(w));
    let y = y.clamp(frame.y, frame.bottom().saturating_sub(h));
    Rect::new(x, y, w, h)
}

/// Zelle → Index des Popup-Eintrags. Aufbau: Rahmen, Kopfzeile, Einträge, Rahmen.
pub fn popup_hit(rect: Rect, items: usize, col: u16, row: u16) -> Option<usize> {
    if col <= rect.x || col + 1 >= rect.right() || row < rect.y + 2 || row + 1 >= rect.bottom() {
        return None;
    }
    let i = (row - rect.y - 2) as usize;
    (i < items).then_some(i)
}

/// Zellen sind etwa doppelt so hoch wie breit.
const CELL_ASPECT: f64 = 2.0;
/// Breitengrade wirken in mittleren Breiten gestaucht (cos 45° ≈ 0.7).
const LAT_SCALE: f64 = 0.7;

/// Sichtbarer Kartenausschnitt. Das Seitenverhältnis folgt dem Kartenbereich,
/// damit Länder nicht verzerrt aussehen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub lon: f64,
    pub lat: f64,
    pub zoom: f64,
}

impl View {
    pub const FULL_H: f64 = 145.0; // -60 … 85, Antarktis abgeschnitten
    pub const MAX_ZOOM: f64 = 24.0;

    pub fn world() -> Self {
        View { lon: 10.0, lat: 12.5, zoom: 1.0 }
    }

    /// Europa so groß wie möglich: etwa -11…35° Länge und 35…67° Breite.
    pub fn europe(area: Rect) -> Self {
        let k = Self::k(area);
        let zoom_lon: f64 = 360.0 / 46.0;
        let zoom_lat = 360.0 * k / 32.0;
        let mut v = View { lon: 12.0, lat: 51.0, zoom: zoom_lon.min(zoom_lat) };
        v.clamp(area);
        v
    }

    fn k(area: Rect) -> f64 {
        area.height.max(1) as f64 * CELL_ASPECT / area.width.max(1) as f64 * LAT_SCALE
    }

    /// (Längen-Spanne, Breiten-Spanne) in Grad.
    pub fn spans(&self, area: Rect) -> (f64, f64) {
        let lon = 360.0 / self.zoom;
        (lon, (lon * Self::k(area)).min(Self::FULL_H))
    }

    pub fn bounds(&self, area: Rect) -> ([f64; 2], [f64; 2]) {
        let (w, h) = self.spans(area);
        ([self.lon - w / 2.0, self.lon + w / 2.0], [self.lat - h / 2.0, self.lat + h / 2.0])
    }

    pub fn clamp(&mut self, area: Rect) {
        self.zoom = self.zoom.clamp(1.0, Self::MAX_ZOOM);
        let (w, h) = self.spans(area);
        self.lon = self.lon.clamp(-180.0 + w / 2.0, 180.0 - w / 2.0);
        self.lat = if h >= Self::FULL_H { 12.5 } else { self.lat.clamp(-60.0 + h / 2.0, 85.0 - h / 2.0) };
    }
}

pub struct App {
    pub tx: Sender<Cmd>,

    // VPN
    pub providers: Vec<String>,
    pub provider_idx: usize,
    pub configs: Vec<VpnConfig>,
    pub vpn_sel: Option<usize>, // Index in `configs`, None = kein VPN
    pub is_root: bool,
    pub vpn_expanded: bool,

    // Tor-Rollen
    pub sel: Selection,
    pub stats: Option<RelayStats>,
    pub middle_supported: bool,
    pub popup: Option<Popup>,
    pub focus: Option<&'static str>,
    pub hover: Option<&'static str>,

    // Profile und Dialoge
    pub profiles: Vec<Profile>,
    /// profiles.conf + Besitzer (bei sudo); None = nicht speichern.
    pub profiles_file: Option<(PathBuf, Option<(u32, u32)>)>,
    pub dialog: Option<Dialog>,
    /// Klickflächen des offenen Dialogs und seine Lage, vom Renderer gesetzt.
    pub dialog_buttons: Vec<(Rect, Action)>,
    pub dialog_rect: Rect,

    // Ansicht
    pub view: View,
    pub view_pending: bool,
    pub marker: MarkerStyle,
    pub show_help: bool,
    /// Gezogene Größen (in ui.toml gemerkt).
    pub layout: LayoutPrefs,
    /// Letzte aufgeklappte Log-Höhe, für `l`.
    log_big: u16,
    /// Vom Renderer gesetzt: Ränder, die sich ziehen lassen.
    pub splitters: Vec<SplitHit>,
    pub resize: Option<Resize>,
    pub hover_split: Option<Splitter>,
    last_split_click: Option<(Splitter, Instant)>,
    /// ui.toml + Besitzer (bei sudo); None = nicht speichern.
    pub ui_config: Option<(PathBuf, Option<(u32, u32)>)>,

    // Live-Status aus dem Worker
    pub vpn_live: Option<VpnConfig>,
    pub tor_live: Option<u8>,
    pub circuit: Vec<Hop>,
    /// Routenverlauf dieser Sitzung, älteste zuerst.
    pub routes: Vec<RouteEntry>,
    /// Letzter Stand für den Dialog „Verbindungen“.
    pub insight: Option<Insight>,
    insight_asked: Option<Instant>,
    pub ip_net: Option<(String, bool)>,
    pub exit_check: Option<ExitCheck>,
    pub exit_checking: bool,
    pub busy: bool,
    /// Seit wann Tor fertig verbunden ist (für die Dauer in der Statuszeile).
    pub connected_at: Option<Instant>,
    pub traffic: Option<Traffic>,
    /// Tor darf ohne VPN starten (Flag oder in dieser Sitzung bewusst gewählt).
    pub direct_ok: bool,
    pub logs: Vec<(Level, String)>,
    pub quit: bool,
    pub socks_port: u16,
    pub http_port: u16,
    pub settings: Settings,
    /// Automatische Neuverbindung geplant.
    pub reconnect_at: Option<Instant>,
    pub speed: Option<Result<Speed, String>>,
    pub speed_running: bool,
    /// Programme, die gerade über Tor laufen.
    pub apps: Vec<String>,
    /// Desktop-Benachrichtigungen (wenn in den Extras an).
    pub notifier: Notifier,
    /// Farbschema ohne eigene Wahl (aus NO_COLOR).
    pub env_theme: Theme,

    // Klickflächen, vom Renderer jedes Frame gesetzt
    pub frame: Rect,
    pub map_area: Rect,
    pub buttons: Vec<(Rect, Action)>,
    drag: Option<(u16, u16, bool)>,
    entry_warned: bool,
}

impl App {
    pub fn new(tx: Sender<Cmd>, providers: Vec<String>, configs: Vec<VpnConfig>) -> Self {
        let mut app = Self {
            tx,
            providers,
            provider_idx: 0,
            configs,
            vpn_sel: None,
            is_root: false,
            vpn_expanded: false,
            sel: Selection::default(),
            stats: None,
            middle_supported: true,
            popup: None,
            focus: None,
            hover: None,
            profiles: vec![],
            profiles_file: None,
            dialog: None,
            dialog_buttons: vec![],
            dialog_rect: Rect::default(),
            view: View::world(),
            view_pending: true,
            marker: MarkerStyle::Braille,
            show_help: false,
            layout: LayoutPrefs::default(),
            log_big: LOG_BIG,
            splitters: Vec::new(),
            resize: None,
            hover_split: None,
            last_split_click: None,
            ui_config: None,
            vpn_live: None,
            tor_live: None,
            circuit: vec![],
            routes: vec![],
            insight: None,
            insight_asked: None,
            ip_net: None,
            exit_check: None,
            exit_checking: false,
            busy: false,
            connected_at: None,
            traffic: None,
            direct_ok: false,
            logs: vec![],
            quit: false,
            socks_port: 9250,
            http_port: 9252,
            settings: Settings::default(),
            reconnect_at: None,
            speed: None,
            speed_running: false,
            apps: vec![],
            notifier: Notifier::new(None, None, PathBuf::new()),
            env_theme: Theme::Dark,
            frame: Rect::default(),
            map_area: Rect::default(),
            buttons: vec![],
            drag: None,
            entry_warned: false,
        };
        app.vpn_sel = app.provider_configs().first().copied();
        app
    }

    /// Farbschema, das gerade gilt.
    pub fn theme(&self) -> Theme {
        self.settings.theme.unwrap_or(self.env_theme)
    }

    /// Desktop-Benachrichtigung, wenn eingeschaltet.
    pub fn notify(&mut self, kind: Kind, text: &str) {
        if self.settings.notify {
            self.notifier.send(kind, text);
        }
    }

    pub fn log(&mut self, l: Level, m: impl Into<String>) {
        self.logs.push((l, m.into()));
        if self.logs.len() > 300 {
            self.logs.remove(0);
        }
    }

    // ---------- VPN ----------

    pub fn provider(&self) -> Option<&str> {
        self.providers.get(self.provider_idx).map(String::as_str)
    }

    /// Indizes der Configs des aktuellen Anbieters.
    pub fn provider_configs(&self) -> Vec<usize> {
        let p = self.provider();
        (0..self.configs.len()).filter(|&i| Some(self.configs[i].provider.as_str()) == p).collect()
    }

    pub fn selected_vpn(&self) -> Option<&VpnConfig> {
        self.vpn_sel.map(|i| &self.configs[i])
    }

    /// VPN überhaupt nutzbar? (Configs da und root)
    /// Tor läuft, aber ein anderer VPN-Server (oder „ohne VPN“) ist gewählt: c übernimmt das.
    pub fn vpn_switch_pending(&self) -> bool {
        self.tor_live.is_some()
            && self.vpn_usable()
            && self.selected_vpn().map(|v| &v.path) != self.vpn_live.as_ref().map(|v| &v.path)
    }

    pub fn vpn_usable(&self) -> bool {
        !self.configs.is_empty() && self.is_root
    }

    fn cycle_vpn(&mut self) {
        if !self.vpn_usable() {
            return;
        }
        // Reihenfolge: kein VPN, dann alle Server aller Anbieter.
        let opts: Vec<Option<usize>> = std::iter::once(None).chain((0..self.configs.len()).map(Some)).collect();
        let pos = opts.iter().position(|o| *o == self.vpn_sel).unwrap_or(0);
        self.select_vpn(opts[(pos + 1) % opts.len()]);
    }

    /// VPN-Server wählen (None = kein VPN); der Anbieter in der Liste folgt mit.
    fn select_vpn(&mut self, i: Option<usize>) {
        self.vpn_sel = i;
        // Bewusst „ohne VPN“ gewählt: dann darf Tor auch direkt starten.
        self.direct_ok |= i.is_none();
        if let Some(j) = i {
            if let Some(k) = self.providers.iter().position(|p| *p == self.configs[j].provider) {
                self.provider_idx = k;
            }
        }
        self.vpn_hint();
        self.save_state();
    }

    /// Die VPN-Wahl, wie sie in Profilen und ui.toml steht.
    pub fn vpn_choice(&self) -> VpnChoice {
        if self.configs.is_empty() {
            return VpnChoice::Keep;
        }
        match self.selected_vpn() {
            Some(v) => VpnChoice::Server(format!("{}/{}", v.provider, v.name)),
            None => VpnChoice::Off,
        }
    }

    /// Übernimmt eine gespeicherte VPN-Wahl (Start, Profil). Gibt false zurück, wenn der Server fehlt.
    pub fn apply_vpn_choice(&mut self, c: &VpnChoice) -> bool {
        match c {
            VpnChoice::Keep => true,
            VpnChoice::Off => {
                if !self.configs.is_empty() {
                    self.vpn_sel = None;
                }
                true
            }
            VpnChoice::Server(s) => match self.configs.iter().position(|c| format!("{}/{}", c.provider, c.name) == *s) {
                Some(j) => {
                    self.vpn_sel = Some(j);
                    if let Some(k) = self.providers.iter().position(|p| *p == self.configs[j].provider) {
                        self.provider_idx = k;
                    }
                    true
                }
                None => false,
            },
        }
    }

    /// Merkt sich Kartenstil, Länder und VPN-Wahl für den nächsten Start.
    pub fn save_state(&mut self) {
        if let Some((path, owner)) = &self.ui_config {
            // Die VPN-Höhe nur merken, solange die Liste offen ist.
            let layout = LayoutPrefs { vpn: self.layout.vpn.filter(|_| self.vpn_expanded), ..self.layout };
            let txt = store::write_state(self.marker.key(), &self.sel, &self.vpn_choice(), &layout, &self.settings);
            if let Err(e) = crate::write_user_file(path, &txt, *owner) {
                self.log(Level::Warn, format!("ui.toml: {e}"));
            }
        }
    }

    // ---------- Ziehbare Ränder ----------

    /// Mindesthöhe von Tor-Rollen: je eine Zeile mehr, damit „Nie“ und der Spielraum sichtbar bleiben.
    pub fn roles_min(&self) -> u16 {
        ROLES_MIN + u16::from(!self.sel.exclude.is_empty()) + u16::from(self.spread().is_some())
    }

    pub fn log_height(&self) -> u16 {
        self.layout.log.unwrap_or(LOG_SMALL)
    }

    pub fn log_expanded(&self) -> bool {
        self.log_height() > LOG_SMALL
    }

    /// Größe eines Bereichs setzen (beim Ziehen). VPN: bis 3 Zeilen zugeklappt, darüber die Liste.
    fn set_pane(&mut self, p: Pane, h: u16) {
        match p {
            Pane::Profiles => self.layout.profiles = Some(h),
            Pane::Land => self.layout.land = Some(h),
            Pane::Vpn => {
                self.vpn_expanded = h > VPN_SMALL;
                if self.vpn_expanded {
                    self.layout.vpn = Some(h);
                }
            }
            Pane::Roles => {}
        }
    }

    /// Neue Größen aus der Mausposition während des Ziehens.
    fn apply_resize(&mut self, r: Resize, x: u16, y: u16) {
        let roles_min = self.roles_min();
        let pane_min = |p: Pane| if p == Pane::Roles { roles_min } else { PANE_MIN };
        let (a0, b0) = (r.hit.a as i32, r.hit.b as i32);
        let dx = x as i32 - r.start.0 as i32;
        let dy = y as i32 - r.start.1 as i32;
        match r.hit.split {
            Splitter::Side => self.layout.side = Some(clamp_i(b0 - dx, SIDE_MIN, a0 + b0 - MAP_MIN as i32)),
            Splitter::Log => self.layout.log = Some(clamp_i(b0 - dy, LOG_MIN, a0 + b0 - MAIN_MIN as i32)),
            // Tor-Rollen nimmt den Rest: dann ändert sich nur der andere Bereich.
            Splitter::Panes(Pane::Roles, b) => {
                let h = clamp_i(b0 - dy, pane_min(b), a0 + b0 - roles_min as i32);
                self.set_pane(b, h);
            }
            Splitter::Panes(a, Pane::Roles) => {
                let h = clamp_i(a0 + dy, pane_min(a), a0 + b0 - roles_min as i32);
                self.set_pane(a, h);
            }
            // Zwei feste Kästen (Land | VPN): der untere wächst erst auf Kosten von Tor-Rollen,
            // dann des oberen; schrumpft er, bekommt Tor-Rollen den Platz.
            Splitter::Panes(a, b) => {
                let spare = r.hit.spare as i32;
                let grow = (-dy).clamp(pane_min(b) as i32 - b0, spare + a0 - pane_min(a) as i32);
                self.set_pane(b, (b0 + grow) as u16);
                if grow > spare {
                    self.set_pane(a, (a0 - (grow - spare)) as u16);
                }
            }
        }
    }

    /// Doppelklick auf einen Rand: zurück auf die Standardgröße.
    fn reset_split(&mut self, s: Splitter) {
        match s {
            Splitter::Side => self.layout.side = None,
            Splitter::Log => self.layout.log = None,
            Splitter::Panes(a, b) => {
                for p in [a, b] {
                    match p {
                        Pane::Profiles => self.layout.profiles = None,
                        Pane::Land => self.layout.land = None,
                        Pane::Vpn => self.layout.vpn = None,
                        Pane::Roles => {}
                    }
                }
            }
        }
        self.log(Level::Info, t!("Größe zurückgesetzt.", "Size reset."));
        self.save_state();
    }

    fn splitter_at(&self, pos: Position) -> Option<SplitHit> {
        self.splitters.iter().find(|h| h.rect.contains(pos)).copied()
    }

    // ---------- Profile ----------

    /// Profil, das genau der aktuellen Auswahl entspricht.
    pub fn active_profile(&self) -> Option<usize> {
        let vc = self.vpn_choice();
        let set = &self.settings;
        self.profiles.iter().position(|p| {
            p.sel == self.sel
                && (p.vpn == VpnChoice::Keep || p.vpn == vc)
                && p.bridges.is_none_or(|b| b == set.bridges)
                && p.rotate_min.is_none_or(|m| m == set.rotate_min)
        })
    }

    /// Die aktuelle Auswahl als Profil: Länder, VPN-Server, Routen-Timer und – nur wenn an – Bridges.
    pub fn snapshot(&self, name: String) -> Profile {
        let b = self.settings.bridges;
        Profile {
            name,
            sel: self.sel.clone(),
            vpn: self.vpn_choice(),
            bridges: (b != BridgeMode::Off).then_some(b),
            rotate_min: Some(self.settings.rotate_min),
        }
    }

    /// Vorschlag für den Namen eines neuen Profils.
    pub fn profile_suggestion(&self) -> String {
        if self.sel.is_empty() {
            return t!("Automatisch", "Automatic").into();
        }
        store::clean_name(&crate::worker::summary(&self.sel))
    }

    /// Lädt ein Profil und verbindet damit (läuft Tor schon, wird es live umgestellt).
    pub fn apply_profile(&mut self, i: usize) {
        if self.load_profile(i) {
            self.act(Action::Connect);
        }
    }

    /// Übernimmt ein Profil (Länder, VPN, Bridges, Routen-Timer), ohne zu verbinden.
    /// false: Dieses Profil gibt es nicht.
    pub fn load_profile(&mut self, i: usize) -> bool {
        let Some(p) = self.profiles.get(i).cloned() else {
            let n = i + 1;
            self.log(Level::Info, tf!("Kein Profil {n} – mit p anlegen.", "No profile {n} – create one with p."; n));
            return false;
        };
        self.direct_ok |= p.vpn == VpnChoice::Off;
        if !self.apply_vpn_choice(&p.vpn) {
            let (n, v) = (&p.name, p.vpn.label());
            self.log(Level::Warn, tf!("Profil „{n}“: {v} nicht gefunden – VPN bleibt, wie es ist.", "Profile “{n}”: {v} not found – VPN stays as it is."; n, v));
        }
        let mut extra = String::new();
        for part in [p.vpn.label(), p.extras_label()].iter().filter(|s| !s.is_empty()) {
            extra.push_str(" · ");
            extra.push_str(part);
        }
        let (n, s) = (&p.name, crate::worker::summary(&p.sel));
        self.log(Level::Info, tf!("Profil „{n}“: {s}{extra}", "Profile “{n}”: {s}{extra}"; n, s, extra));
        // Bridges und Timer vor dem Verbinden: Der Worker startet Tor dann gleich richtig (neu).
        let mut set = self.settings.clone();
        set.bridges = p.bridges.unwrap_or(set.bridges);
        set.rotate_min = p.rotate_min.unwrap_or(set.rotate_min);
        if set != self.settings {
            self.settings = set;
            self.settings_changed();
        }
        self.take_sel(p.sel);
        if self.tor_live.is_some() {
            self.exit_check = None;
            self.exit_checking = true;
        }
        true
    }

    /// Speichert die aktuelle Auswahl unter diesem Namen (gleicher Name: überschreiben).
    pub fn save_profile(&mut self, name: &str) {
        let name = store::clean_name(name);
        if name.is_empty() {
            self.log(Level::Warn, t!("Ein Profil braucht einen Namen.", "A profile needs a name."));
            return;
        }
        let p = self.snapshot(name.clone());
        let i = match self.profiles.iter().position(|q| q.name.eq_ignore_ascii_case(&name)) {
            Some(i) => {
                self.profiles[i] = p;
                i
            }
            None => {
                self.profiles.push(p);
                self.profiles.len() - 1
            }
        };
        self.write_profiles();
        let n = i + 1;
        let key = if i < 9 { tf!(" – Taste {n}", " – key {n}"; n) } else { String::new() };
        self.log(Level::Ok, tf!("Profil „{name}“ gespeichert{key}.", "Profile “{name}” saved{key}."; name, key));
    }

    pub fn delete_profile(&mut self, i: usize) {
        if i < self.profiles.len() {
            let p = self.profiles.remove(i);
            self.write_profiles();
            let n = &p.name;
            self.log(Level::Info, tf!("Profil „{n}“ gelöscht.", "Profile “{n}” deleted."; n));
        }
    }

    fn write_profiles(&mut self) {
        if let Some((path, owner)) = &self.profiles_file {
            if let Err(e) = crate::write_user_file(path, &store::write_profiles(&self.profiles), *owner) {
                self.log(Level::Warn, format!("profiles.conf: {e}"));
            }
        }
    }

    // ---------- Suche ----------

    /// Länder zur Eingabe: Code, Namensanfang, Wortanfang, irgendwo im Namen; dann nach Relays.
    /// Ohne Eingabe: die Länder mit den meisten Relays.
    pub fn search(&self, query: &str) -> Vec<&'static str> {
        const MAX: usize = 8;
        let q = fold(query.trim());
        if q.is_empty() {
            return self.markers().into_iter().take(MAX).collect();
        }
        let relays = |cc: &str| self.counts(cc).map(|c| c.relays).unwrap_or(0);
        let mut hits: Vec<(u8, u32, &'static str)> = countries::COUNTRIES
            .iter()
            .filter_map(|c| {
                if c.code == q || countries::normalize(&q) == Some(c.code) {
                    return Some((0, relays(c.code), c.code));
                }
                let names = [c.name, c.name_en, t!(c.name, c.name_en)]
                    .into_iter()
                    .chain(countries::ALIASES.iter().filter(|(cc, _)| *cc == c.code).map(|(_, n)| *n));
                let score = names
                    .filter_map(|n| {
                        let n = fold(n);
                        if n.starts_with(&q) {
                            Some(1)
                        } else if n.split([' ', '-', '(']).any(|w| w.starts_with(&q)) {
                            Some(2)
                        } else if n.contains(&q) {
                            Some(3)
                        } else {
                            None
                        }
                    })
                    .min()?;
                Some((score, relays(c.code), c.code))
            })
            .collect();
        hits.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)).then(a.2.cmp(b.2)));
        hits.into_iter().map(|h| h.2).take(MAX).collect()
    }

    /// Land aus der Suche: auf der Karte zeigen und das Rollen-Menü öffnen.
    fn pick_country(&mut self, cc: &'static str) {
        self.dialog = None;
        self.focus = Some(cc);
        if let Some(c) = countries::by_code(cc) {
            if self.cell_of(c.lon, c.lat).is_none() {
                self.view.lon = c.lon;
                self.view.lat = c.lat;
                self.view.clamp(self.map_area);
            }
        }
        self.popup_for_focus();
    }

    // ---------- Dialoge ----------

    fn dialog_pick(&mut self, i: usize) {
        match self.dialog.clone() {
            Some(Dialog::Profiles { .. }) => {
                if i < self.profiles.len() {
                    self.dialog = None;
                    self.apply_profile(i);
                } else {
                    self.dialog = Some(Dialog::SaveProfile { name: self.profile_suggestion() });
                }
            }
            Some(Dialog::Search { query, .. }) => {
                if let Some(&cc) = self.search(&query).get(i) {
                    self.pick_country(cc);
                }
            }
            Some(Dialog::SaveProfile { name }) => {
                self.dialog = None;
                self.save_profile(&name);
            }
            Some(Dialog::Extras { .. }) => {
                if let Some(&item) = Extra::ALL.get(i) {
                    self.dialog = Some(Dialog::Extras { cursor: i });
                    self.extra(item, true);
                }
            }
            Some(Dialog::LaunchApp { cmd }) => {
                self.dialog = None;
                self.launch_app(&cmd);
            }
            Some(Dialog::Circuits { history, .. }) => self.dialog = Some(Dialog::Circuits { history, cursor: i }),
            None => {}
        }
    }

    // ---------- Extras ----------

    /// Inhalt des Extras-Dialogs.
    pub fn extra_rows(&self) -> Vec<ExtraRow> {
        let set = &self.settings;
        let row = |item, label: &str, value: String, on: bool, note: &str| ExtraRow {
            item,
            label: label.into(),
            value,
            on,
            note: note.into(),
        };
        let on_off = |b: bool| if b { t!("an", "on") } else { t!("aus", "off") }.to_string();
        Extra::ALL
            .iter()
            .map(|&item| match item {
                Extra::TorBrowser => row(
                    item,
                    t!("Tor Browser starten", "Start Tor Browser"),
                    "b".into(),
                    true,
                    t!(
                        "Nutzt kaskades Tor (Länder, VPN). Den Tor Browser selbst installieren: torbrowser-launcher.",
                        "Uses kaskade's Tor (countries, VPN). Install Tor Browser itself with torbrowser-launcher."
                    ),
                ),
                Extra::LaunchApp => row(
                    item,
                    t!("Programm über Tor starten …", "Run a program over Tor …"),
                    "r".into(),
                    true,
                    match self.is_root {
                        true => t!(
                            "Eigener Netz-Namespace: nur TCP und DNS über Tor, alles andere gesperrt.",
                            "Own network namespace: only TCP and DNS over Tor, everything else blocked."
                        ),
                        false => t!("Braucht sudo (eigener Netz-Namespace).", "Needs sudo (own network namespace)."),
                    },
                ),
                Extra::SpeedTest => {
                    let v = match (&self.speed, self.speed_running) {
                        (_, true) => t!("läuft …", "running …").into(),
                        (Some(Ok(sp)), _) => mbit(sp.mbit),
                        _ => "t".into(),
                    };
                    let note = t!(
                        "Lädt 10 s über die aktuelle Route (Cloudflare bzw. Hetzner).",
                        "Downloads for 10 s over the current route (Cloudflare or Hetzner)."
                    );
                    row(item, t!("Geschwindigkeit testen", "Test speed"), v, true, note)
                }
                Extra::Exclude => {
                    let n = self.sel.exclude.len();
                    let v = match self.sel.preset_name() {
                        Some(name) => name.into(),
                        None if n == 0 => on_off(false),
                        None => tf!("eigene ({n})", "custom ({n})"; n),
                    };
                    let note = t!(
                        "ExcludeNodes: Tor nutzt dort keine Relays. Einzelne Länder: anklicken → Nie verwenden.",
                        "ExcludeNodes: Tor uses no relays there. Single countries: click → Never use."
                    );
                    row(item, t!("Länder sperren", "Block countries"), v, n > 0, note)
                }
                Extra::Bridges => row(
                    item,
                    t!("Bridges", "Bridges"),
                    set.bridges.label().into(),
                    set.bridges != BridgeMode::Off,
                    match set.bridges {
                        BridgeMode::Off => t!(
                            "Gegen Tor-Sperren und damit dein Netz Tor nicht erkennt.",
                            "Against Tor blocking, and so your network does not see Tor."
                        ),
                        // Ohne Linux gibt es kein apt: Die Programme kommen mit Tor Expert Bundle oder Tor Browser.
                        BridgeMode::Obfs4 if !cfg!(target_os = "linux") => t!(
                            "Braucht lyrebird (im Tor Expert Bundle und im Tor Browser).",
                            "Needs lyrebird (in the Tor Expert Bundle and in Tor Browser)."
                        ),
                        BridgeMode::Snowflake if !cfg!(target_os = "linux") => t!(
                            "Braucht snowflake-client (im Tor Expert Bundle und im Tor Browser).",
                            "Needs snowflake-client (in the Tor Expert Bundle and in Tor Browser)."
                        ),
                        BridgeMode::Obfs4 => t!(
                            "Braucht obfs4proxy (sudo apt install obfs4proxy).",
                            "Needs obfs4proxy (sudo apt install obfs4proxy)."
                        ),
                        BridgeMode::Snowflake => t!(
                            "Braucht snowflake-client (sudo apt install snowflake-client).",
                            "Needs snowflake-client (sudo apt install snowflake-client)."
                        ),
                        BridgeMode::Meek => t!(
                            "Letzter Ausweg, wenn obfs4 und Snowflake gesperrt sind: über ein CDN, langsam. Braucht obfs4proxy.",
                            "Last resort when obfs4 and Snowflake are blocked: via a CDN, slow. Needs obfs4proxy."
                        ),
                        BridgeMode::Custom => t!(
                            "Eine Bridge pro Zeile in ~/.config/kaskade/bridges.txt, auch WebTunnel (bridges.torproject.org).",
                            "One bridge per line in ~/.config/kaskade/bridges.txt, WebTunnel too (bridges.torproject.org)."
                        ),
                    },
                ),
                Extra::AutoReconnect => row(
                    item,
                    t!("Auto-Neuverbinden", "Auto-reconnect"),
                    on_off(set.auto_reconnect),
                    set.auto_reconnect,
                    t!(
                        "Bricht Tor oder das VPN ab, verbindet kaskade selbst neu.",
                        "If Tor or the VPN drops, kaskade reconnects by itself."
                    ),
                ),
                Extra::Notify => row(
                    item,
                    t!("Benachrichtigungen", "Notifications"),
                    on_off(set.notify),
                    set.notify,
                    match self.notifier.tool {
                        Some(_) => t!(
                            "Desktop-Meldung bei Abbruch, VPN-Ausfall, falschem Exit und wenn die Verbindung wieder steht.",
                            "Desktop message on drops, VPN failure, a wrong exit and when the connection is back."
                        ),
                        None => crate::notify::missing_hint(),
                    },
                ),
                Extra::Rotate => {
                    let m = set.rotate_min;
                    row(
                        item,
                        t!("Neue Route alle", "New route every"),
                        if m == 0 { on_off(false) } else { tf!("{m} Min.", "{m} min"; m) },
                        m > 0,
                        t!(
                            "Fordert regelmäßig eine neue Route an (wie n). Laufende Verbindungen bleiben.",
                            "Requests a new route regularly (like n). Open connections stay."
                        ),
                    )
                }
                Extra::HttpProxy => row(
                    item,
                    &tf!("HTTP-Proxy 127.0.0.1:{}", "HTTP proxy 127.0.0.1:{}", self.http_port),
                    on_off(set.http_proxy),
                    set.http_proxy,
                    t!(
                        "Für Programme ohne SOCKS: http_proxy=http://127.0.0.1:… (gilt ab dem nächsten Tor-Start).",
                        "For programs without SOCKS: http_proxy=http://127.0.0.1:… (applies from the next Tor start)."
                    ),
                ),
                Extra::Colors => row(
                    item,
                    t!("Farben", "Colors"),
                    self.theme().label().into(),
                    true,
                    t!(
                        "dunkel, hell (für Terminals mit hellem Hintergrund) oder ohne Farben. Ohne Wahl gilt NO_COLOR.",
                        "dark, light (for terminals with a light background) or no colors. Without a choice NO_COLOR applies."
                    ),
                ),
                // Beide Wörter im Titel, damit man die Zeile in jeder Sprache findet.
                Extra::Language => row(
                    item,
                    t!("Sprache · Language", "Language · Sprache"),
                    i18n::get().label().into(),
                    true,
                    t!(
                        "Oberfläche und Meldungen. Ohne Wahl gilt die Systemsprache (LANG), --lang für eine Sitzung.",
                        "Interface and messages. Without a choice the system language (LANG) applies, --lang for one session."
                    ),
                ),
            })
            .collect()
    }

    /// Extras-Zeile ausführen bzw. Wert weiterschalten (`forward`: vor, sonst zurück).
    fn extra(&mut self, item: Extra, forward: bool) {
        let step = |i: usize, n: usize| if forward { (i + 1) % n } else { (i + n - 1) % n };
        match item {
            Extra::TorBrowser => {
                self.dialog = None;
                self.act(Action::TorBrowser);
            }
            Extra::LaunchApp => self.act(Action::OpenLaunchApp),
            Extra::SpeedTest => self.act(Action::SpeedTest),
            Extra::Exclude => {
                // aus → Five → Nine → Fourteen Eyes → aus; eigene Listen springen auf „aus“ bzw. Five Eyes.
                let names: Vec<Option<&str>> = std::iter::once(None).chain(PRESETS.iter().map(|p| Some(p.0))).collect();
                let cur = match self.sel.preset_name() {
                    Some(n) => names.iter().position(|x| *x == Some(n)).unwrap_or(0),
                    None if self.sel.exclude.is_empty() => 0,
                    None => names.len() - 1,
                };
                let next = step(cur, names.len());
                let mut sel = self.sel.clone();
                match names[next].and_then(|n| PRESETS.iter().find(|p| p.0 == n)) {
                    Some((name, ccs)) => {
                        let dropped = sel.apply_preset(ccs);
                        let list = ccs.iter().map(|c| c.to_uppercase()).collect::<Vec<_>>().join(", ");
                        self.log(Level::Info, tf!("Gesperrt: {name} ({list}).", "Blocked: {name} ({list})."; name, list));
                        if !dropped.is_empty() {
                            let l = dropped.iter().map(|c| countries::name(c)).collect::<Vec<_>>().join(", ");
                            self.log(Level::Warn, tf!("Aus der Auswahl genommen: {l}.", "Removed from the selection: {l}."; l));
                        }
                    }
                    None => {
                        sel.exclude.clear();
                        self.log(Level::Info, t!("Keine Länder mehr gesperrt.", "No countries blocked anymore."));
                    }
                }
                self.set_sel(sel);
            }
            Extra::Bridges => {
                let all = BridgeMode::ALL;
                let i = all.iter().position(|m| *m == self.settings.bridges).unwrap_or(0);
                self.settings.bridges = all[step(i, all.len())];
                self.settings_changed();
                if self.tor_live.is_none() {
                    let b = self.settings.bridges.label();
                    self.log(Level::Info, tf!("Bridges: {b} (gilt beim Verbinden).", "Bridges: {b} (applies when connecting)."; b));
                }
            }
            Extra::AutoReconnect => {
                self.settings.auto_reconnect = !self.settings.auto_reconnect;
                if !self.settings.auto_reconnect {
                    self.reconnect_at = None;
                }
                self.settings_changed();
            }
            Extra::Notify => {
                self.settings.notify = !self.settings.notify;
                self.settings_changed();
                if !self.settings.notify {
                    self.log(Level::Info, t!("Benachrichtigungen aus.", "Notifications off."));
                } else if self.notifier.tool.is_none() {
                    self.log(
                        Level::Warn,
                        tf!("Benachrichtigungen an, aber: {}", "Notifications on, but: {}", crate::notify::missing_hint()),
                    );
                } else {
                    // Probemeldung, damit man sieht, dass es klappt.
                    self.notifier.send(Kind::Ok, t!("Benachrichtigungen sind an.", "Notifications are on."));
                    self.log(Level::Info, t!("Benachrichtigungen an (Probemeldung gesendet).", "Notifications on (test message sent)."));
                }
            }
            Extra::Rotate => {
                let i = ROTATE_STEPS.iter().position(|m| *m == self.settings.rotate_min).unwrap_or(0);
                self.settings.rotate_min = ROTATE_STEPS[step(i, ROTATE_STEPS.len())];
                self.settings_changed();
            }
            Extra::HttpProxy => {
                self.settings.http_proxy = !self.settings.http_proxy;
                self.settings_changed();
            }
            Extra::Colors => {
                let all = Theme::ALL;
                let i = all.iter().position(|t| *t == self.theme()).unwrap_or(0);
                let t = all[step(i, all.len())];
                self.settings.theme = Some(t);
                self.save_state();
                self.log(Level::Info, tf!("Farben: {}.", "Colors: {}.", t.label()));
            }
            Extra::Language => {
                let all = i18n::Lang::ALL;
                let l = all[step(i18n::get() as usize, all.len())];
                i18n::set(l);
                self.settings.lang = Some(l);
                self.save_state();
                self.log(Level::Info, tf!("Sprache: {}.", "Language: {}.", l.label()));
            }
        }
    }

    fn settings_changed(&mut self) {
        let _ = self.tx.send(Cmd::Settings(self.settings.clone()));
        self.save_state();
    }

    fn launch_app(&mut self, cmd: &str) {
        let cmd = cmd.trim();
        if cmd.is_empty() {
            return;
        }
        self.settings.app_cmd = cmd.to_string();
        self.save_state();
        let _ = self.tx.send(Cmd::LaunchApp(cmd.to_string()));
    }

    fn dialog_key(&mut self, k: KeyEvent) {
        let Some(d) = self.dialog.clone() else { return };
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        match d {
            Dialog::Search { mut query, mut cursor } => {
                let n = self.search(&query).len();
                match k.code {
                    KeyCode::Esc => self.dialog = None,
                    KeyCode::Enter => return self.dialog_pick(cursor),
                    KeyCode::Up | KeyCode::BackTab => cursor = cursor.saturating_sub(1),
                    KeyCode::Down | KeyCode::Tab => cursor = (cursor + 1).min(n.saturating_sub(1)),
                    KeyCode::Backspace => {
                        query.pop();
                        cursor = 0;
                    }
                    KeyCode::Char(c) if !ctrl && query.chars().count() < 30 => {
                        query.push(c);
                        cursor = 0;
                    }
                    _ => {}
                }
                if self.dialog.is_some() {
                    self.dialog = Some(Dialog::Search { query, cursor });
                }
            }
            Dialog::SaveProfile { mut name } => {
                match k.code {
                    KeyCode::Esc => return self.dialog = None,
                    KeyCode::Enter => return self.dialog_pick(0),
                    KeyCode::Backspace => {
                        name.pop();
                    }
                    KeyCode::Char('u') if ctrl => name.clear(),
                    KeyCode::Char(c) if !ctrl && name.chars().count() < store::MAX_NAME => name.push(c),
                    _ => {}
                }
                self.dialog = Some(Dialog::SaveProfile { name });
            }
            Dialog::Extras { mut cursor } => {
                let n = Extra::ALL.len();
                let item = Extra::ALL[cursor.min(n - 1)];
                match k.code {
                    KeyCode::Esc | KeyCode::Char('o') | KeyCode::Char('q') => return self.dialog = None,
                    KeyCode::Up | KeyCode::Char('k') | KeyCode::BackTab => cursor = (cursor + n - 1) % n,
                    KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => cursor = (cursor + 1) % n,
                    KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Right | KeyCode::Char('l') => return self.extra(item, true),
                    KeyCode::Left | KeyCode::Char('h') if item.is_setting() => return self.extra(item, false),
                    KeyCode::Char('b') => return self.extra(Extra::TorBrowser, true),
                    KeyCode::Char('r') => return self.extra(Extra::LaunchApp, true),
                    KeyCode::Char('t') => return self.extra(Extra::SpeedTest, true),
                    _ => {}
                }
                self.dialog = Some(Dialog::Extras { cursor });
            }
            Dialog::LaunchApp { mut cmd } => {
                match k.code {
                    KeyCode::Esc => return self.dialog = None,
                    KeyCode::Enter => return self.dialog_pick(0),
                    KeyCode::Backspace => {
                        cmd.pop();
                    }
                    KeyCode::Char('u') if ctrl => cmd.clear(),
                    KeyCode::Char(c) if !ctrl && cmd.chars().count() < 200 => cmd.push(c),
                    _ => {}
                }
                self.dialog = Some(Dialog::LaunchApp { cmd });
            }
            Dialog::Profiles { mut cursor, confirm } => {
                let n = self.profiles.len() + 1; // + Zeile „speichern“
                let mut confirm_next = false;
                match k.code {
                    KeyCode::Esc | KeyCode::Char('p') | KeyCode::Char('q') => return self.dialog = None,
                    KeyCode::Up | KeyCode::Char('k') | KeyCode::BackTab => cursor = (cursor + n - 1) % n,
                    KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => cursor = (cursor + 1) % n,
                    KeyCode::Enter | KeyCode::Char(' ') => return self.dialog_pick(cursor),
                    KeyCode::Char(c @ '1'..='9') => return self.dialog_pick(c as usize - '1' as usize),
                    KeyCode::Char('s') | KeyCode::Char('+') | KeyCode::Char('n') => {
                        return self.dialog = Some(Dialog::SaveProfile { name: self.profile_suggestion() });
                    }
                    KeyCode::Delete | KeyCode::Backspace | KeyCode::Char('x') if cursor < self.profiles.len() => {
                        if confirm {
                            self.delete_profile(cursor);
                            cursor = cursor.min(self.profiles.len());
                        } else {
                            confirm_next = true;
                        }
                    }
                    _ => {}
                }
                self.dialog = Some(Dialog::Profiles { cursor, confirm: confirm_next });
            }
            Dialog::Circuits { mut history, mut cursor } => {
                let n = self.circuits_rows(history);
                match k.code {
                    KeyCode::Esc | KeyCode::Char('h') | KeyCode::Char('q') => return self.dialog = None,
                    KeyCode::Tab | KeyCode::BackTab | KeyCode::Left | KeyCode::Right => {
                        history = !history;
                        cursor = 0;
                    }
                    KeyCode::Up | KeyCode::Char('k') => cursor = cursor.saturating_sub(1),
                    KeyCode::Down | KeyCode::Char('j') => cursor = (cursor + 1).min(n.saturating_sub(1)),
                    KeyCode::Home => cursor = 0,
                    KeyCode::End => cursor = n.saturating_sub(1),
                    KeyCode::Char('n') => self.act(Action::NewRoute),
                    _ => {}
                }
                self.dialog = Some(Dialog::Circuits { history, cursor });
            }
        }
    }

    /// Zeilen im Dialog „Verbindungen“: Circuits bzw. Routen im Verlauf.
    pub fn circuits_rows(&self, history: bool) -> usize {
        if history {
            self.routes.len()
        } else {
            self.insight.as_ref().map_or(0, |d| d.circuits.len())
        }
    }

    /// Einmal pro Durchlauf der Hauptschleife: offene Ansichten mit frischen Daten versorgen.
    pub fn tick(&mut self) {
        let open = matches!(self.dialog, Some(Dialog::Circuits { .. }));
        if open && self.tor_live.is_some() && self.insight_asked.is_none_or(|t| t.elapsed() >= INSIGHT_EVERY) {
            self.insight_asked = Some(Instant::now());
            let _ = self.tx.send(Cmd::Insight);
        }
    }

    /// Neue Route im Verlauf vermerken, wenn sich der neueste Circuit geändert hat.
    fn note_route(&mut self, hops: &[Hop]) {
        let same = |a: &[Hop]| a.len() == hops.len() && a.iter().zip(hops).all(|(x, y)| x.nick == y.nick && x.ip == y.ip);
        let now = SystemTime::now();
        if let Some(last) = self.routes.last_mut().filter(|r| r.until.is_none()) {
            if same(&last.hops) {
                return;
            }
            last.until = Some(now);
        }
        if hops.len() >= 3 {
            self.routes.push(RouteEntry { hops: hops.to_vec(), since: now, until: None });
            if self.routes.len() > ROUTE_LOG_MAX {
                self.routes.remove(0);
            }
        }
    }

    fn dialog_mouse(&mut self, m: MouseEvent) {
        let pos = Position::new(m.column, m.row);
        let hit = self.dialog_buttons.iter().find(|(r, _)| r.contains(pos)).map(|(_, a)| *a);
        match m.kind {
            MouseEventKind::Down(MouseButton::Left) => match hit {
                Some(a) => self.act(a),
                // Klick neben den Dialog schließt ihn.
                None if !self.dialog_rect.contains(pos) => self.dialog = None,
                None => {}
            },
            MouseEventKind::Moved => {
                if let Some(Action::DialogPick(i)) = hit {
                    match &mut self.dialog {
                        Some(Dialog::Profiles { cursor, confirm }) => {
                            if *cursor != i {
                                *confirm = false;
                            }
                            *cursor = i;
                        }
                        Some(Dialog::Search { cursor, .. }) | Some(Dialog::Extras { cursor }) | Some(Dialog::Circuits { cursor, .. }) => {
                            *cursor = i
                        }
                        _ => {}
                    }
                }
            }
            MouseEventKind::ScrollDown | MouseEventKind::ScrollUp => {
                if let Some(Dialog::Circuits { history, cursor }) = self.dialog.clone() {
                    let n = self.circuits_rows(history);
                    let cursor = if m.kind == MouseEventKind::ScrollDown { (cursor + 1).min(n.saturating_sub(1)) } else { cursor.saturating_sub(1) };
                    self.dialog = Some(Dialog::Circuits { history, cursor });
                }
            }
            _ => {}
        }
    }

    fn vpn_hint(&mut self) {
        if self.vpn_live.as_ref().map(|v| &v.path) != self.selected_vpn().map(|v| &v.path) {
            let name = self.selected_vpn().map(|v| v.name.clone()).unwrap_or(t!("kein VPN", "no VPN").into());
            self.log(Level::Info, tf!("VPN-Auswahl: {name} – [c] zum Anwenden.", "VPN choice: {name} – [c] to apply."; name));
        }
    }

    // ---------- Länder & Rollen ----------

    pub fn counts(&self, cc: &str) -> Option<Counts> {
        self.stats.as_ref().map(|s| s.get(cc))
    }

    /// Länder mit Tor-Relays (nach Anzahl absteigend) plus alle gewählten Länder.
    pub fn markers(&self) -> Vec<&'static str> {
        let mut v: Vec<&'static str> = match &self.stats {
            Some(s) => s.ranked(),
            None => FALLBACK_RELAY_COUNTRIES.to_vec(),
        };
        for r in Role::ALL {
            for cc in self.sel.get(r) {
                if !v.contains(cc) {
                    v.push(cc);
                }
            }
        }
        for cc in &self.sel.exclude {
            if !v.contains(cc) {
                v.push(cc);
            }
        }
        v
    }

    /// Einträge des Rollen-Menüs für ein Land.
    pub fn menu(&self, cc: &str) -> Vec<MenuEntry> {
        let c = self.counts(cc);
        let mut v = Vec::new();
        for r in Role::ALL {
            let (label, n, what) = match r {
                Role::Entry => (t!("Als Entry (Guard)", "As entry (guard)"), c.map(|c| c.guards), t!("Guards", "guards")),
                Role::Middle => (t!("Als Middle", "As middle"), c.map(|c| c.relays), t!("Relays", "relays")),
                Role::Exit => (t!("Als Exit", "As exit"), c.map(|c| c.exits), t!("Exits", "exits")),
            };
            let checked = self.sel.has(r, cc);
            let (enabled, detail) = if r == Role::Middle && !self.middle_supported {
                (false, t!("Tor zu alt", "Tor too old").to_string())
            } else if r == Role::Entry && self.settings.bridges != BridgeMode::Off && !checked {
                (false, t!("Bridges aktiv", "bridges on").to_string())
            } else {
                match n {
                    Some(0) if !checked => (false, tf!("keine {what}", "no {what}"; what)),
                    Some(n) => (true, format!("{n} {what}")),
                    None => (true, t!("Daten fehlen", "no data").to_string()),
                }
            };
            v.push(MenuEntry { item: MenuItem::Role(r), label: label.into(), detail, enabled, checked });
        }
        let excluded = self.sel.is_excluded(cc);
        let share = self.stats.as_ref().and_then(|s| s.exit_share(cc));
        v.push(MenuEntry {
            item: MenuItem::Exclude,
            label: t!("Nie verwenden", "Never use").into(),
            detail: match share {
                _ if excluded => t!("gesperrt", "blocked").into(),
                Some(x) if x > 0.0 => tf!("{} Exit-Kap.", "{} exit cap.", percent(x)),
                _ => String::new(),
            },
            enabled: true,
            checked: excluded,
        });
        let chosen = !self.sel.roles_of(cc).is_empty() || excluded;
        v.push(MenuEntry {
            item: MenuItem::Remove,
            label: t!("Entfernen", "Remove").into(),
            detail: if chosen { String::new() } else { t!("nicht gewählt", "not chosen").into() },
            enabled: chosen,
            checked: false,
        });
        v.push(MenuEntry {
            item: MenuItem::Cancel,
            label: t!("Abbrechen", "Cancel").into(),
            detail: "Esc".into(),
            enabled: true,
            checked: false,
        });
        v
    }

    pub fn open_popup(&mut self, cc: &'static str, anchor: (u16, u16)) {
        // Meist will man ein Exit-Land (wie bei einer VPN-App); sonst der erste mögliche Eintrag.
        let menu = self.menu(cc);
        let cursor = menu
            .iter()
            .position(|e| e.enabled && e.item == MenuItem::Role(Role::Exit))
            .or_else(|| menu.iter().position(|e| e.enabled))
            .unwrap_or(0);
        self.focus = Some(cc);
        self.popup = Some(Popup { cc, anchor, cursor });
    }

    pub fn popup_rect(&self) -> Option<Rect> {
        let p = self.popup.as_ref()?;
        Some(popup_rect(p.anchor, self.menu(p.cc).len(), self.frame))
    }

    fn popup_move(&mut self, down: bool) {
        let Some(p) = &self.popup else { return };
        let menu = self.menu(p.cc);
        let n = menu.len();
        let mut i = p.cursor;
        for _ in 0..n {
            i = if down { (i + 1) % n } else { (i + n - 1) % n };
            if menu[i].enabled {
                break;
            }
        }
        if let Some(p) = &mut self.popup {
            p.cursor = i;
        }
    }

    /// Führt einen Menüeintrag aus (falls aktiv) und schließt das Popup.
    pub fn choose(&mut self, idx: usize) {
        let Some(p) = &self.popup else { return };
        let cc = p.cc;
        let menu = self.menu(cc);
        let Some(e) = menu.get(idx) else { return };
        if !e.enabled {
            let why = e.detail.clone();
            self.log(Level::Warn, format!("{} {}: {why}", e.label, countries::name(cc)));
            return;
        }
        self.popup = None;
        let mut sel = self.sel.clone();
        match e.item {
            MenuItem::Role(r) => sel.toggle(r, cc),
            MenuItem::Exclude => {
                sel.toggle_exclude(cc);
                if sel.is_excluded(cc) {
                    let n = countries::name(cc);
                    self.log(Level::Info, tf!("{n} wird nie verwendet (Entfernen hebt das auf).", "{n} is never used (Remove undoes this)."; n));
                }
            }
            MenuItem::Remove => sel.remove(cc),
            MenuItem::Cancel => return,
        }
        self.set_sel(sel);
    }

    fn choose_item(&mut self, item: MenuItem) {
        if let Some(p) = &self.popup {
            if let Some(i) = self.menu(p.cc).iter().position(|e| e.item == item) {
                self.choose(i);
            }
        }
    }

    /// Übernimmt eine Auswahl (mit Hinweis bei festen Entry-Ländern) und merkt sie sich.
    pub fn take_sel(&mut self, sel: Selection) {
        if !sel.entry.is_empty() && !self.entry_warned {
            self.entry_warned = true;
            self.log(
                Level::Warn,
                t!(
                    "Feste Entry-Länder ersetzen deine Guards: schlechter für die Anonymität, leichter zu fingerprinten.",
                    "Fixed entry countries replace your guards: worse for anonymity, easier to fingerprint."
                ),
            );
        }
        self.sel = sel;
        self.save_state();
    }

    /// Neue Auswahl übernehmen; läuft Tor, sofort live anwenden.
    pub fn set_sel(&mut self, sel: Selection) {
        if sel == self.sel {
            return;
        }
        self.take_sel(sel);
        if self.tor_live.is_some() {
            self.exit_check = None;
            self.exit_checking = true;
            let _ = self.tx.send(Cmd::SetNodes(self.sel.clone()));
        } else {
            let s = crate::worker::summary(&self.sel);
            self.log(Level::Info, tf!("Auswahl: {s} (gilt beim Verbinden)", "Selection: {s} (applies when connecting)"; s));
        }
    }

    /// Wie viel von Tors Netz die Auswahl übrig lässt; None ohne Auswahl oder ohne Relay-Daten.
    pub fn spread(&self) -> Option<Spread> {
        let st = self.stats.as_ref().filter(|_| !self.sel.is_empty())?;
        Some(Spread::new(&self.sel, st, self.settings.bridges != BridgeMode::Off, self.middle_supported))
    }

    /// Hinweise zur Auswahl und zur Live-Route.
    pub fn warnings(&self) -> Vec<String> {
        let mut w = self.sel.warnings(self.spread().as_ref(), self.settings.bridges != BridgeMode::Off);
        if let (Some(g), Some(e)) = (self.circuit.first(), self.circuit.last()) {
            if self.circuit.len() >= 3 {
                let net = |h: &Hop| h.ip.as_deref().and_then(relays::slash16).map(str::to_string);
                if net(g).is_some() && net(g) == net(e) {
                    let n = net(g).unwrap_or_default();
                    w.push(tf!("Guard und Exit in derselben /16 ({n}.x.x)", "Guard and exit in the same /16 ({n}.x.x)"; n));
                } else if g.country.is_some() && g.country == e.country {
                    w.push(t!("Guard und Exit der Route im selben Land", "Guard and exit of the route in the same country").into());
                }
            }
        }
        w
    }

    /// Ergebnis der Exit-Prüfung als Text + Stufe (None, solange Tor nicht läuft).
    pub fn exit_verdict(&self) -> Option<(String, Level)> {
        self.tor_live?;
        let Some(c) = &self.exit_check else {
            let t = t!("prüfe Exit über check.torproject.org …", "checking exit via check.torproject.org …");
            return self.exit_checking.then(|| (t.to_string(), Level::Info));
        };
        if let Some(e) = &c.error {
            return Some((tf!("Exit-Prüfung fehlgeschlagen: {e}", "Exit check failed: {e}"; e), Level::Warn));
        }
        if !c.is_tor {
            return Some((t!("✗ Verkehr läuft NICHT über Tor!", "✗ Traffic does NOT go over Tor!").into(), Level::Err));
        }
        let ip = c.ip.clone().unwrap_or("?".into());
        let land = c.cc.map(countries::name).unwrap_or(t!("Land unbekannt", "country unknown").into());
        match c.cc {
            Some(cc) if !c.sel.exit.is_empty() && !c.sel.exit.contains(&cc) => {
                let want = crate::worker::summary(&Selection { exit: c.sel.exit.clone(), ..Default::default() });
                Some((
                    tf!("✗ Exit {ip} ({land}) passt nicht zur Exit-Auswahl {want}", "✗ Exit {ip} ({land}) does not match the exit choice {want}"; ip, land, want),
                    Level::Err,
                ))
            }
            Some(_) if !c.sel.exit.is_empty() => {
                Some((tf!("✓ über Tor, Exit {ip} ({land}) passt zur Auswahl", "✓ over Tor, exit {ip} ({land}) matches the selection"; ip, land), Level::Ok))
            }
            _ => Some((tf!("✓ über Tor, Exit {ip} ({land})", "✓ over Tor, exit {ip} ({land})"; ip, land), Level::Ok)),
        }
    }

    /// Passt die angezeigte Route zur Auswahl? None ohne fertige Route oder ohne Auswahl.
    pub fn route_verdict(&self) -> Option<(String, Level)> {
        if self.circuit.len() < 3 || self.sel.is_empty() {
            return None;
        }
        let banned: Vec<String> = self
            .circuit
            .iter()
            .filter_map(|h| h.country.as_deref())
            .filter(|cc| self.sel.is_excluded(cc))
            .map(str::to_uppercase)
            .collect();
        if !banned.is_empty() {
            let b = banned.join(", ");
            return Some((tf!("⧗ Route noch über gesperrte Länder ({b}), Tor baut neu", "⧗ Route still via blocked countries ({b}), Tor is rebuilding"; b), Level::Warn));
        }
        let hops = [(Role::Entry, 0), (Role::Middle, 1), (Role::Exit, self.circuit.len() - 1)];
        let bridges = self.settings.bridges != BridgeMode::Off;
        let off: Vec<&str> = hops
            .iter()
            .filter(|(r, i)| {
                let want = self.sel.get(*r);
                let checked = !want.is_empty()
                    && (*r != Role::Middle || self.middle_supported)
                    && !(*r == Role::Entry && bridges);
                let ok = self.circuit[*i].country.as_deref().is_some_and(|cc| want.contains(&cc));
                checked && !ok
            })
            .map(|(r, _)| r.label())
            .collect();
        Some(if off.is_empty() {
            (t!("✓ Route passt zur Auswahl", "✓ Route matches the selection").into(), Level::Ok)
        } else {
            let o = off.join(", ");
            (tf!("⧗ Route noch alt: {o} (Tor baut neu)", "⧗ Route still old: {o} (Tor is rebuilding)"; o), Level::Warn)
        })
    }

    /// Land, das im Info-Bereich gezeigt wird.
    pub fn info_country(&self) -> Option<&'static str> {
        self.hover.or(self.popup.as_ref().map(|p| p.cc)).or(self.focus)
    }

    fn focus_step(&mut self, forward: bool) {
        let list = self.markers();
        if list.is_empty() {
            return;
        }
        let i = match self.focus.and_then(|f| list.iter().position(|c| *c == f)) {
            Some(i) if forward => (i + 1) % list.len(),
            Some(i) => (i + list.len() - 1) % list.len(),
            None if forward => 0,
            None => list.len() - 1,
        };
        let cc = list[i];
        self.focus = Some(cc);
        // Land ins Bild holen, falls es außerhalb liegt.
        if let Some(c) = countries::by_code(cc) {
            if self.cell_of(c.lon, c.lat).is_none() {
                self.view.lon = c.lon;
                self.view.lat = c.lat;
                self.view.clamp(self.map_area);
            }
        }
    }

    fn popup_for_focus(&mut self) {
        let Some(cc) = self.focus else {
            self.focus_step(true);
            return;
        };
        let anchor = countries::by_code(cc)
            .and_then(|c| self.cell_of(c.lon, c.lat))
            .unwrap_or((self.map_area.x + self.map_area.width / 2, self.map_area.y + self.map_area.height / 2));
        self.open_popup(cc, anchor);
    }

    fn set_marker(&mut self, m: MarkerStyle) {
        self.marker = m;
        self.save_state();
    }

    // ---------- Ereignisse ----------

    pub fn on_event(&mut self, ev: Event) {
        match ev {
            Event::Log(l, m) => self.log(l, m),
            Event::Busy(b) => self.busy = b,
            Event::Vpn(v) => {
                if v.is_none() {
                    self.ip_net = None;
                }
                self.vpn_live = v;
            }
            Event::Tor(t) => {
                if t.is_none() {
                    self.exit_check = None;
                    self.exit_checking = false;
                    self.connected_at = None;
                    self.traffic = None;
                    self.speed = None;
                    self.insight = None;
                } else if t == Some(100) && self.connected_at.is_none() {
                    self.connected_at = Some(Instant::now());
                }
                self.tor_live = t;
            }
            Event::Traffic(read, written) => self.traffic.get_or_insert_with(Traffic::default).update(read, written),
            Event::Circuit(c) => {
                self.note_route(&c);
                self.circuit = c;
            }
            Event::Insight(d) => self.insight = d,
            Event::Relays(s) => self.stats = Some(s),
            Event::Ip { text, ok } => {
                let lvl = if ok { Level::Ok } else { Level::Warn };
                self.log(lvl, tf!("IP ohne Tor: {text}", "IP without Tor: {text}"; text));
                self.ip_net = Some((text, ok));
            }
            Event::ExitChecking => self.exit_checking = true,
            Event::Reconnect(at) => self.reconnect_at = at,
            Event::Speed(r) => {
                self.speed_running = false;
                match &r {
                    Ok(sp) => {
                        let (m, ms, b) = (mbit(sp.mbit), sp.ttfb_ms, human_bytes(sp.bytes as f64));
                        self.log(Level::Ok, tf!("Geschwindigkeit: {m}, erstes Byte nach {ms} ms ({b} geladen)", "Speed: {m}, first byte after {ms} ms ({b} loaded)"; m, ms, b))
                    }
                    Err(e) => self.log(Level::Warn, tf!("Geschwindigkeitstest: {e}", "Speed test: {e}"; e)),
                }
                self.speed = Some(r);
            }
            Event::Apps(list) => self.apps = list,
            Event::Notify(kind, text) => self.notify(kind, &text),
            Event::ExitCheck(c) => {
                // Ergebnis zu einer älteren Auswahl: verwerfen, die nächste Prüfung läuft schon.
                if c.sel != self.sel || self.tor_live.is_none() {
                    return;
                }
                self.exit_checking = false;
                self.exit_check = Some(c);
                if let Some((text, lvl)) = self.exit_verdict() {
                    // Das Log hat ein eigenes Symbol vorne.
                    let text = text.trim_start_matches(['✓', '✗', ' ']).to_string();
                    if lvl == Level::Err {
                        self.notify(Kind::Problem, &text);
                    }
                    self.log(lvl, tf!("Prüfung: {text}", "Check: {text}"; text));
                }
            }
        }
    }

    pub fn act(&mut self, a: Action) {
        match a {
            Action::Connect => {
                let vpn = if self.vpn_usable() { self.selected_vpn().cloned() } else { None };
                let _ = self.tx.send(Cmd::Connect { vpn, sel: self.sel.clone(), direct: self.direct_ok });
            }
            Action::Disconnect => {
                let _ = self.tx.send(Cmd::Disconnect);
            }
            Action::ToggleConnect => {
                let a = if self.tor_live.is_some() || self.vpn_live.is_some() { Action::Disconnect } else { Action::Connect };
                self.act(a);
            }
            Action::OpenProfiles => {
                self.popup = None;
                let cursor = self.active_profile().unwrap_or(0);
                self.dialog = Some(Dialog::Profiles { cursor, confirm: false });
            }
            Action::OpenSaveProfile => {
                self.popup = None;
                self.dialog = Some(Dialog::SaveProfile { name: self.profile_suggestion() });
            }
            Action::LoadProfile(i) => {
                self.dialog = None;
                self.apply_profile(i);
            }
            Action::OpenSearch => {
                self.popup = None;
                self.dialog = Some(Dialog::Search { query: String::new(), cursor: 0 });
            }
            Action::DialogPick(i) => self.dialog_pick(i),
            Action::DialogClose => self.dialog = None,
            Action::DeleteProfile(i) => {
                if let Some(Dialog::Profiles { cursor, confirm }) = self.dialog.clone() {
                    if cursor == i && confirm {
                        self.delete_profile(i);
                        self.dialog = Some(Dialog::Profiles { cursor: i.min(self.profiles.len()), confirm: false });
                    } else {
                        self.dialog = Some(Dialog::Profiles { cursor: i, confirm: true });
                    }
                }
            }
            Action::NewRoute => {
                let _ = self.tx.send(Cmd::NewIdentity);
            }
            Action::CheckIp => {
                let _ = self.tx.send(Cmd::CheckIp);
            }
            Action::Quit => self.quit = true,
            Action::Help => self.show_help = !self.show_help,
            Action::ToggleLog => {
                if self.log_expanded() {
                    self.log_big = self.log_height();
                    self.layout.log = None;
                } else {
                    self.layout.log = Some(self.log_big);
                }
                self.save_state();
            }
            Action::ShowCountry(cc) => self.pick_country(cc),
            Action::ToggleVpn => {
                if self.vpn_usable() {
                    self.vpn_expanded = !self.vpn_expanded;
                }
            }
            Action::NextProvider => {
                if self.vpn_usable() && self.providers.len() > 1 {
                    self.provider_idx = (self.provider_idx + 1) % self.providers.len();
                    let first = self.provider_configs().first().copied();
                    self.select_vpn(first);
                }
            }
            Action::SelectVpn(i) => {
                if self.vpn_usable() {
                    self.select_vpn(i);
                }
            }
            Action::RemoveChip(r, cc) => {
                let mut sel = self.sel.clone();
                sel.remove_from(r, cc);
                self.set_sel(sel);
            }
            Action::Unexclude(cc) => {
                let mut sel = self.sel.clone();
                sel.exclude.retain(|c| *c != cc);
                self.set_sel(sel);
            }
            Action::ClearExclude => {
                let mut sel = self.sel.clone();
                sel.exclude.clear();
                self.set_sel(sel);
            }
            Action::OpenExtras => {
                self.popup = None;
                self.dialog = Some(Dialog::Extras { cursor: 0 });
            }
            Action::TorBrowser => {
                let _ = self.tx.send(Cmd::TorBrowser);
            }
            Action::OpenLaunchApp => {
                self.popup = None;
                if !cfg!(target_os = "linux") {
                    self.log(
                        Level::Warn,
                        t!("„Programm über Tor“ braucht Netz-Namespaces und geht nur unter Linux.", "“Run a program over Tor” needs network namespaces and is Linux only."),
                    );
                    return;
                }
                if !self.is_root {
                    self.log(Level::Warn, need_sudo_for_apps());
                    return;
                }
                self.dialog = Some(Dialog::LaunchApp { cmd: self.settings.app_cmd.clone() });
            }
            Action::OpenCircuits => {
                self.popup = None;
                self.insight_asked = None;
                self.dialog = Some(Dialog::Circuits { history: false, cursor: 0 });
            }
            Action::CircuitsTab(history) => {
                if let Some(Dialog::Circuits { history: was, cursor }) = self.dialog.clone() {
                    let cursor = if was == history { cursor } else { 0 };
                    self.dialog = Some(Dialog::Circuits { history, cursor });
                }
            }
            Action::SpeedTest => {
                if self.tor_live != Some(100) {
                    self.log(Level::Warn, t!("Geschwindigkeitstest: erst verbinden (c).", "Speed test: connect first (c)."));
                } else if !self.speed_running {
                    self.speed_running = true;
                    let _ = self.tx.send(Cmd::SpeedTest);
                }
            }
        }
    }

    pub fn on_key(&mut self, k: KeyEvent) {
        if k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL) {
            self.quit = true;
            return;
        }
        if self.show_help {
            // Jede Taste schließt die Hilfe.
            self.show_help = false;
            return;
        }
        if self.dialog.is_some() {
            return self.dialog_key(k);
        }
        if self.popup.is_some() {
            match k.code {
                KeyCode::Esc | KeyCode::Char('q') => self.popup = None,
                KeyCode::Up | KeyCode::Char('k') | KeyCode::BackTab => self.popup_move(false),
                KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => self.popup_move(true),
                KeyCode::Enter | KeyCode::Char(' ') => {
                    let i = self.popup.as_ref().map(|p| p.cursor).unwrap_or(0);
                    self.choose(i);
                }
                KeyCode::Char('e') | KeyCode::Char('g') => self.choose_item(MenuItem::Role(Role::Entry)),
                KeyCode::Char('m') => self.choose_item(MenuItem::Role(Role::Middle)),
                KeyCode::Char('x') => self.choose_item(MenuItem::Role(Role::Exit)),
                KeyCode::Char('n') => self.choose_item(MenuItem::Exclude),
                KeyCode::Char('r') | KeyCode::Delete | KeyCode::Backspace => self.choose_item(MenuItem::Remove),
                _ => {}
            }
            return;
        }
        let pan = |app: &mut App, dx: f64, dy: f64| {
            let (w, h) = app.view.spans(app.map_area);
            app.view.lon += dx * w / 8.0;
            app.view.lat += dy * h / 8.0;
            app.view.clamp(app.map_area);
        };
        match k.code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Esc => self.focus = None,
            KeyCode::Char('?') | KeyCode::F(1) => self.show_help = true,
            KeyCode::Tab => self.focus_step(true),
            KeyCode::BackTab => self.focus_step(false),
            KeyCode::Enter | KeyCode::Char(' ') => self.popup_for_focus(),
            KeyCode::Delete | KeyCode::Backspace => {
                if let Some(cc) = self.focus {
                    let mut sel = self.sel.clone();
                    sel.remove(cc);
                    self.set_sel(sel);
                }
            }
            KeyCode::Char('a') => {
                self.set_sel(Selection::default());
            }
            KeyCode::Left => pan(self, -1.0, 0.0),
            KeyCode::Right => pan(self, 1.0, 0.0),
            KeyCode::Up => pan(self, 0.0, 1.0),
            KeyCode::Down => pan(self, 0.0, -1.0),
            KeyCode::Char('+') => self.zoom_at(None, 1.5),
            KeyCode::Char('-') => self.zoom_at(None, 1.0 / 1.5),
            KeyCode::Char('0') | KeyCode::Char('e') => self.view = View::europe(self.map_area),
            KeyCode::Char('w') => self.view = View::world(),
            KeyCode::Char('m') => self.set_marker(self.marker.next()),
            KeyCode::Char('l') => self.act(Action::ToggleLog),
            KeyCode::Char('v') => self.act(Action::ToggleVpn),
            KeyCode::Char('s') => self.cycle_vpn(),
            KeyCode::Char('p') => self.act(Action::OpenProfiles),
            KeyCode::Char('/') | KeyCode::Char('f') => self.act(Action::OpenSearch),
            KeyCode::Char(c @ '1'..='9') => self.apply_profile(c as usize - '1' as usize),
            KeyCode::Char('c') => self.act(Action::Connect),
            KeyCode::Char('d') => self.act(Action::Disconnect),
            KeyCode::Char('n') => self.act(Action::NewRoute),
            KeyCode::Char('i') => self.act(Action::CheckIp),
            KeyCode::Char('o') => self.act(Action::OpenExtras),
            KeyCode::Char('b') => self.act(Action::TorBrowser),
            KeyCode::Char('r') => self.act(Action::OpenLaunchApp),
            KeyCode::Char('t') => self.act(Action::SpeedTest),
            KeyCode::Char('h') => self.act(Action::OpenCircuits),
            _ => {}
        }
    }

    pub fn on_mouse(&mut self, m: MouseEvent) {
        let pos = Position::new(m.column, m.row);
        if self.dialog.is_some() && !self.show_help {
            return self.dialog_mouse(m);
        }
        match m.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if self.show_help {
                    self.show_help = false;
                    return;
                }
                if let (Some(p), Some(r)) = (&self.popup, self.popup_rect()) {
                    if r.contains(pos) {
                        let n = self.menu(p.cc).len();
                        if let Some(i) = popup_hit(r, n, m.column, m.row) {
                            self.choose(i);
                        }
                        return;
                    }
                    // Klick daneben schließt das Popup und wirkt dann normal.
                    self.popup = None;
                }
                // Ränder: Ziehen ändert die Größe. Ein Klick ohne Bewegung wirkt beim Loslassen
                // wie immer (Titel sind oft Knöpfe), ein Doppelklick auf den Rand setzt zurück.
                if let Some(hit) = self.splitter_at(pos) {
                    let on_button = self.buttons.iter().any(|(r, _)| r.contains(pos));
                    if let Some((s, t)) = self.last_split_click.take() {
                        if s == hit.split && !on_button && t.elapsed() < std::time::Duration::from_millis(450) {
                            return self.reset_split(s);
                        }
                    }
                    self.resize = Some(Resize { hit, start: (m.column, m.row), moved: false });
                    return;
                }
                if let Some(&(_, a)) = self.buttons.iter().find(|(r, _)| r.contains(pos)) {
                    self.act(a);
                } else if self.map_area.contains(pos) {
                    self.drag = Some((m.column, m.row, false));
                }
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                if let Some(mut r) = self.resize {
                    r.moved |= (m.column, m.row) != r.start;
                    self.resize = Some(r);
                    return self.apply_resize(r, m.column, m.row);
                }
                if let Some((x, y, _)) = self.drag {
                    let (dx, dy) = (m.column as f64 - x as f64, m.row as f64 - y as f64);
                    if dx != 0.0 || dy != 0.0 {
                        let (w, h) = self.deg_per_cell();
                        self.view.lon -= dx * w;
                        self.view.lat += dy * h;
                        self.view.clamp(self.map_area);
                        self.drag = Some((m.column, m.row, true));
                    }
                }
            }
            MouseEventKind::Up(MouseButton::Left) => {
                if let Some(r) = self.resize.take() {
                    if r.moved {
                        self.save_state();
                    } else if let Some(&(_, a)) = self.buttons.iter().find(|(b, _)| b.contains(pos)) {
                        // Doch nur ein Klick auf einen Titel-Knopf.
                        self.act(a);
                    } else {
                        self.last_split_click = Some((r.hit.split, Instant::now()));
                    }
                    return;
                }
                if let Some((_, _, moved)) = self.drag.take() {
                    if !moved {
                        if let Some(cc) = self.marker_at(m.column, m.row) {
                            self.open_popup(cc, (m.column, m.row));
                        }
                    }
                }
            }
            MouseEventKind::Moved => {
                if let (Some(p), Some(r)) = (&self.popup, self.popup_rect()) {
                    let menu = self.menu(p.cc);
                    if let Some(i) = popup_hit(r, menu.len(), m.column, m.row) {
                        if menu[i].enabled {
                            if let Some(p) = &mut self.popup {
                                p.cursor = i;
                            }
                        }
                    }
                    if r.contains(pos) {
                        return;
                    }
                }
                self.hover = if self.map_area.contains(pos) { self.marker_at(m.column, m.row) } else { None };
                self.hover_split = self.splitter_at(pos).map(|h| h.split);
            }
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                if self.map_area.contains(pos) && self.popup.is_none() {
                    let up = m.kind == MouseEventKind::ScrollUp;
                    self.zoom_at(Some((m.column, m.row)), if up { 1.4 } else { 1.0 / 1.4 });
                }
            }
            _ => {}
        }
    }

    // ---------- Geometrie ----------

    fn deg_per_cell(&self) -> (f64, f64) {
        let a = self.map_area;
        let (w, h) = self.view.spans(a);
        (w / (a.width.max(2) - 1) as f64, h / (a.height.max(2) - 1) as f64)
    }

    /// Bildschirmzelle eines Geo-Punkts (gleiche Formel wie ratatui-Canvas-Labels).
    pub fn cell_of(&self, lon: f64, lat: f64) -> Option<(u16, u16)> {
        let a = self.map_area;
        if a.width < 2 || a.height < 2 {
            return None;
        }
        let (xb, yb) = self.view.bounds(a);
        if lon < xb[0] || lon > xb[1] || lat < yb[0] || lat > yb[1] {
            return None;
        }
        let (w, h) = self.deg_per_cell();
        Some((a.x + ((lon - xb[0]) / w) as u16, a.y + ((yb[1] - lat) / h) as u16))
    }

    fn zoom_at(&mut self, cell: Option<(u16, u16)>, factor: f64) {
        if let Some((cx, cy)) = cell {
            // Punkt unter der Maus bleibt beim Zoomen an seiner Stelle.
            let (w, h) = self.deg_per_cell();
            let (xb, yb) = self.view.bounds(self.map_area);
            let lon = xb[0] + (cx - self.map_area.x) as f64 * w;
            let lat = yb[1] - (cy - self.map_area.y) as f64 * h;
            let (old_lon, old_lat, old_zoom) = (self.view.lon, self.view.lat, self.view.zoom);
            self.view.zoom = (old_zoom * factor).clamp(1.0, View::MAX_ZOOM);
            let z = self.view.zoom / old_zoom;
            self.view.lon = lon + (old_lon - lon) / z;
            self.view.lat = lat + (old_lat - lat) / z;
        } else {
            self.view.zoom *= factor;
        }
        self.view.clamp(self.map_area);
    }

    /// Nächster Marker im Umkreis von ~3 Zellen.
    pub fn marker_at(&self, col: u16, row: u16) -> Option<&'static str> {
        self.markers()
            .into_iter()
            .filter_map(|cc| {
                let c = countries::by_code(cc)?;
                let (x, y) = self.cell_of(c.lon, c.lat)?;
                let dx = x as f64 - col as f64;
                let dy = (y as f64 - row as f64) * 2.0; // Zellen sind ~2x so hoch wie breit
                Some((cc, dx * dx + dy * dy))
            })
            .filter(|(_, d)| *d <= 9.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(cc, _)| cc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::relays::Counts;
    use std::sync::mpsc::{self, Receiver};

    fn app() -> (App, Receiver<Cmd>) {
        let (tx, rx) = mpsc::channel();
        let mut a = App::new(tx, vec![], vec![]);
        let mut st = RelayStats::default();
        st.by_cc.insert("de", Counts { relays: 1700, guards: 900, exits: 380, ..Default::default() });
        st.by_cc.insert("nl", Counts { relays: 1200, guards: 500, exits: 660, ..Default::default() });
        st.by_cc.insert("lv", Counts { relays: 23, guards: 11, exits: 0, ..Default::default() });
        a.stats = Some(st);
        a.frame = Rect::new(0, 0, 140, 45);
        a.map_area = Rect::new(1, 2, 100, 32);
        a.view = View::europe(a.map_area);
        (a, rx)
    }

    fn key(c: KeyCode) -> KeyEvent {
        KeyEvent::new(c, KeyModifiers::NONE)
    }

    fn click(a: &mut App, x: u16, y: u16) {
        let me = |k| MouseEvent { kind: k, column: x, row: y, modifiers: KeyModifiers::NONE };
        a.on_mouse(me(MouseEventKind::Down(MouseButton::Left)));
        a.on_mouse(me(MouseEventKind::Up(MouseButton::Left)));
    }

    #[test]
    fn route_history() {
        let (mut a, _rx) = app();
        let hop = |n: &str| Hop { nick: n.into(), country: Some("de".into()), ip: Some(format!("10.0.0.{}", n.len())) };
        let route = |exit: &str| vec![hop("g"), hop("mm"), hop(exit)];
        a.on_event(Event::Circuit(route("exit1")));
        a.on_event(Event::Circuit(route("exit1")));
        assert_eq!(a.routes.len(), 1, "gleiche Route zählt nur einmal");
        assert!(a.routes[0].until.is_none());
        a.on_event(Event::Circuit(route("exit22")));
        assert_eq!(a.routes.len(), 2);
        assert!(a.routes[0].until.is_some() && a.routes[1].until.is_none());
        // Tor weg: die letzte Route endet, eine leere kommt nicht dazu.
        a.on_event(Event::Circuit(vec![]));
        a.on_event(Event::Circuit(vec![]));
        assert_eq!(a.routes.len(), 2);
        assert!(a.routes[1].until.is_some());
        // Wieder dieselbe Route wie zuletzt: neuer Eintrag, die alte ist ja beendet.
        a.on_event(Event::Circuit(route("exit22")));
        assert_eq!(a.routes.len(), 3);
        for i in 0..ROUTE_LOG_MAX + 5 {
            a.on_event(Event::Circuit(route(&"x".repeat(i + 1))));
        }
        assert_eq!(a.routes.len(), ROUTE_LOG_MAX);
        assert_eq!(a.routes.iter().filter(|r| r.until.is_none()).count(), 1);
    }

    #[test]
    fn connections_dialog_keys_and_polling() {
        let (mut a, rx) = app();
        a.tor_live = Some(100);
        a.tick();
        assert!(rx.try_recv().is_err(), "ohne Dialog keine Abfrage");
        a.on_key(key(KeyCode::Char('h')));
        assert_eq!(a.dialog, Some(Dialog::Circuits { history: false, cursor: 0 }));
        a.tick();
        a.tick();
        let asked = rx.try_iter().filter(|c| matches!(c, Cmd::Insight)).count();
        assert_eq!(asked, 1, "höchstens alle 2 s");
        a.on_event(Event::Insight(Some(crate::ui::tests::insight_demo())));
        a.on_key(key(KeyCode::Down));
        a.on_key(key(KeyCode::Down));
        assert_eq!(a.dialog, Some(Dialog::Circuits { history: false, cursor: 1 }), "nicht über das Ende hinaus");
        let me = |k| MouseEvent { kind: k, column: 0, row: 0, modifiers: KeyModifiers::NONE };
        a.on_mouse(me(MouseEventKind::ScrollUp));
        assert_eq!(a.dialog, Some(Dialog::Circuits { history: false, cursor: 0 }));
        a.on_key(key(KeyCode::Tab));
        assert_eq!(a.dialog, Some(Dialog::Circuits { history: true, cursor: 0 }));
        a.act(Action::CircuitsTab(false));
        assert_eq!(a.dialog, Some(Dialog::Circuits { history: false, cursor: 0 }));
        a.on_key(key(KeyCode::Char('n')));
        assert!(rx.try_iter().any(|c| matches!(c, Cmd::NewIdentity)), "n: neue Route auch im Dialog");
        a.on_key(key(KeyCode::Esc));
        assert_eq!(a.dialog, None);
        // Tor weg: alte Daten verschwinden.
        a.on_event(Event::Tor(None));
        assert!(a.insight.is_none());
    }

    #[test]
    fn popup_geometry() {
        let f = Rect::new(0, 0, 100, 30);
        // Mitte: rechts unterhalb des Klicks
        let r = popup_rect((50, 10), 5, f);
        assert_eq!((r.x, r.y, r.width, r.height), (51, 11, POPUP_W, 8));
        // Rechter unterer Rand: gespiegelt, bleibt im Frame
        for anchor in [(99, 29), (0, 0), (99, 0), (0, 29), (60, 25)] {
            let r = popup_rect(anchor, 5, f);
            assert!(r.right() <= f.right() && r.bottom() <= f.bottom(), "{anchor:?} → {r:?}");
            assert!(!r.contains(Position::new(anchor.0, anchor.1)) || anchor == (0, 0), "verdeckt Klickpunkt {anchor:?}");
        }
        // Winziger Frame: nie größer als der Frame
        let tiny = Rect::new(0, 0, 20, 5);
        let r = popup_rect((10, 2), 5, tiny);
        assert!(r.width <= 20 && r.height <= 5);
    }

    #[test]
    fn popup_hit_test() {
        let r = Rect::new(10, 5, POPUP_W, 8);
        assert_eq!(popup_hit(r, 5, 12, 5), None, "Rahmen oben");
        assert_eq!(popup_hit(r, 5, 12, 6), None, "Kopfzeile");
        assert_eq!(popup_hit(r, 5, 12, 7), Some(0));
        assert_eq!(popup_hit(r, 5, 12, 11), Some(4));
        assert_eq!(popup_hit(r, 5, 12, 12), None, "Rahmen unten");
        assert_eq!(popup_hit(r, 5, 10, 8), None, "Rahmen links");
        assert_eq!(popup_hit(r, 5, 10 + POPUP_W - 1, 8), None, "Rahmen rechts");
        assert_eq!(popup_hit(r, 5, 10 + POPUP_W - 2, 8), Some(1));
    }

    #[test]
    fn menu_disables_roles_without_relays() {
        let (mut a, _rx) = app();
        let m = a.menu("lv");
        assert!(m[0].enabled && m[1].enabled);
        assert!(!m[2].enabled && m[2].detail == "keine Exits");
        assert!(m[3].enabled && m[3].item == MenuItem::Exclude, "Nie verwenden geht immer");
        assert!(!m[4].enabled, "Entfernen ohne Auswahl aus");
        a.middle_supported = false;
        assert!(!a.menu("de")[1].enabled);
        assert_eq!(a.menu("de")[1].detail, "Tor zu alt");
        // Mit Bridges ist die Bridge der Einstieg.
        a.settings.bridges = BridgeMode::Obfs4;
        assert!(!a.menu("de")[0].enabled && a.menu("de")[0].detail == "Bridges aktiv");
    }

    #[test]
    fn click_country_opens_popup_and_chooses() {
        let (mut a, rx) = app();
        a.tor_live = Some(100);
        let de = countries::by_code("de").unwrap();
        let (x, y) = a.cell_of(de.lon, de.lat).unwrap();
        click(&mut a, x, y);
        let p = a.popup.as_ref().expect("Popup offen");
        assert_eq!(p.cc, "de");
        assert_eq!(p.anchor, (x, y));

        // Klick auf "Als Exit" (dritter Eintrag)
        let r = a.popup_rect().unwrap();
        click(&mut a, r.x + 3, r.y + 2 + 2);
        assert!(a.popup.is_none());
        assert_eq!(a.sel.exit, vec!["de"]);
        match rx.try_recv() {
            Ok(Cmd::SetNodes(s)) => assert_eq!(s.exit, vec!["de"]),
            _ => panic!("SetNodes erwartet"),
        }

        // Tastatur: Popup erneut, "e" für Entry, dann Entf entfernt alles
        a.on_key(key(KeyCode::Enter));
        assert!(a.popup.is_some());
        a.on_key(key(KeyCode::Char('e')));
        assert_eq!(a.sel.entry, vec!["de"]);
        assert!(a.warnings().iter().any(|w| w.contains("selben Land")));
        a.on_key(key(KeyCode::Delete));
        assert!(a.sel.is_empty());
    }

    #[test]
    fn keyboard_popup_skips_disabled() {
        let (mut a, _rx) = app();
        a.open_popup("lv", (20, 10));
        assert_eq!(a.popup.as_ref().unwrap().cursor, 0);
        a.on_key(key(KeyCode::Down)); // Middle
        a.on_key(key(KeyCode::Down)); // Exit (aus) → Nie verwenden
        assert_eq!(a.popup.as_ref().unwrap().cursor, 3);
        a.on_key(key(KeyCode::Down)); // Entfernen (aus) → Abbrechen
        assert_eq!(a.popup.as_ref().unwrap().cursor, 5);
        a.on_key(key(KeyCode::Enter));
        assert!(a.popup.is_none() && a.sel.is_empty());
        // Disabled per Tastenkürzel: Popup bleibt offen, Log erklärt warum.
        a.open_popup("lv", (20, 10));
        a.on_key(key(KeyCode::Char('x')));
        assert!(a.popup.is_some());
        assert!(a.logs.last().unwrap().1.contains("keine Exits"));
        a.on_key(key(KeyCode::Esc));
        assert!(a.popup.is_none());
    }

    #[test]
    fn focus_cycles_by_relay_count() {
        let (mut a, _rx) = app();
        a.on_key(key(KeyCode::Tab));
        assert_eq!(a.focus, Some("de"));
        a.on_key(key(KeyCode::Tab));
        assert_eq!(a.focus, Some("nl"));
        a.on_key(key(KeyCode::BackTab));
        assert_eq!(a.focus, Some("de"));
    }

    #[test]
    fn exit_check_verdicts() {
        let (mut a, _rx) = app();
        a.tor_live = Some(100);
        assert_eq!(a.exit_verdict(), None, "noch keine Prüfung");
        a.set_sel(Selection { exit: vec!["de"], ..Default::default() });
        assert!(a.exit_verdict().unwrap().0.contains("prüfe Exit"));

        let check = |cc: Option<&'static str>, is_tor: bool, sel: &Selection| ExitCheck {
            sel: sel.clone(),
            ip: Some("1.2.3.4".into()),
            is_tor,
            cc,
            error: None,
        };
        // Ergebnis zu einer älteren Auswahl wird verworfen.
        a.on_event(Event::ExitCheck(check(Some("us"), true, &Selection::default())));
        assert!(a.exit_check.is_none());

        let sel = a.sel.clone();
        a.on_event(Event::ExitCheck(check(Some("de"), true, &sel)));
        let (t, l) = a.exit_verdict().unwrap();
        assert_eq!(l, Level::Ok);
        assert!(t.contains("Deutschland") && t.contains("passt zur Auswahl"), "{t}");

        a.on_event(Event::ExitCheck(check(Some("us"), true, &sel)));
        let (t, l) = a.exit_verdict().unwrap();
        assert_eq!(l, Level::Err);
        assert!(t.contains("passt nicht"), "{t}");

        a.on_event(Event::ExitCheck(check(Some("de"), false, &sel)));
        assert_eq!(a.exit_verdict().unwrap().1, Level::Err);

        // Route: Exit-Hop in den USA passt nicht zur Auswahl DE.
        let hop = |cc: &str| Hop { nick: "x".into(), country: Some(cc.into()), ip: None };
        a.circuit = vec![hop("fr"), hop("se"), hop("us")];
        let (t, l) = a.route_verdict().unwrap();
        assert_eq!(l, Level::Warn);
        assert!(t.contains("Exit"), "{t}");
        a.circuit[2] = hop("de");
        assert_eq!(a.route_verdict().unwrap().1, Level::Ok);

        // Tor aus: keine Prüfung mehr anzeigen.
        a.on_event(Event::Tor(None));
        assert_eq!(a.exit_verdict(), None);
    }

    #[test]
    fn notifications() {
        use crate::notify::Tool;
        let (mut a, _rx) = app();
        a.notifier = Notifier::new(Some(Tool::NotifySend("/usr/bin/notify-send".into())), None, PathBuf::new());
        // Vom Worker gemeldet: geht raus, solange eingeschaltet (Standard).
        assert!(a.settings.notify);
        a.on_event(Event::Notify(Kind::Problem, "Tor-Verbindung abgebrochen.".into()));
        assert_eq!(a.notifier.sent, [(Kind::Problem, "Tor-Verbindung abgebrochen.".to_string())]);

        // Falscher Exit: Meldung mit dem Prüfergebnis.
        a.tor_live = Some(100);
        a.set_sel(Selection { exit: vec!["de"], ..Default::default() });
        let sel = a.sel.clone();
        let check = |cc: &'static str| ExitCheck { sel: sel.clone(), ip: Some("1.2.3.4".into()), is_tor: true, cc: Some(cc), error: None };
        a.on_event(Event::ExitCheck(check("de")));
        assert_eq!(a.notifier.sent.len(), 1, "passender Exit: keine Meldung");
        a.on_event(Event::ExitCheck(check("us")));
        let (k, t) = a.notifier.sent.last().unwrap();
        assert_eq!(*k, Kind::Problem);
        assert!(t.starts_with("Exit 1.2.3.4") && t.contains("passt nicht"), "{t}");

        // Abschalten in den Extras: nichts mehr; Einschalten schickt eine Probemeldung.
        a.extra(Extra::Notify, true);
        assert!(!a.settings.notify);
        a.on_event(Event::Notify(Kind::Alarm, "VPN weg".into()));
        assert_eq!(a.notifier.sent.len(), 2);
        a.extra(Extra::Notify, true);
        assert_eq!(a.notifier.sent.last().unwrap(), &(Kind::Ok, "Benachrichtigungen sind an.".to_string()));
        let row = a.extra_rows().into_iter().find(|r| r.item == Extra::Notify).unwrap();
        assert!(row.on && row.value == "an" && row.note.contains("VPN-Ausfall"), "{row:?}");

        // Ohne notify-send und gdbus: Hinweis zum Installieren (unter Linux; sonst: gibt es nicht).
        a.notifier.tool = None;
        let hint = if cfg!(target_os = "linux") { "libnotify-bin" } else { "nur unter Linux" };
        let row = a.extra_rows().into_iter().find(|r| r.item == Extra::Notify).unwrap();
        assert!(row.note.contains(hint), "{row:?}");
        a.extra(Extra::Notify, true);
        a.extra(Extra::Notify, true);
        assert!(a.logs.last().unwrap().1.contains(hint));
    }

    #[test]
    fn colors_follow_no_color_until_chosen() {
        let (mut a, _rx) = app();
        let dir = temp_dir("colors");
        a.ui_config = Some((dir.join("ui.toml"), None));
        a.env_theme = Theme::Mono; // NO_COLOR gesetzt
        let row = |a: &App| a.extra_rows().into_iter().find(|r| r.item == Extra::Colors).unwrap();
        assert_eq!(row(&a).value, "ohne Farben");
        // Weiterschalten: ohne → dunkel → hell; die Wahl gilt dann statt NO_COLOR und bleibt gemerkt.
        a.extra(Extra::Colors, true);
        assert_eq!(a.theme(), Theme::Dark);
        a.extra(Extra::Colors, true);
        assert_eq!((a.theme(), row(&a).value.as_str()), (Theme::Light, "hell"));
        assert!(std::fs::read_to_string(dir.join("ui.toml")).unwrap().contains("farben = \"hell\""));
        a.extra(Extra::Colors, false);
        assert_eq!(a.theme(), Theme::Dark);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn view_fits_europe() {
        let area = Rect::new(0, 0, 100, 32);
        let v = View::europe(area);
        let (xb, yb) = v.bounds(area);
        assert!(xb[0] <= -10.0 && xb[1] >= 30.0, "{xb:?}");
        assert!(yb[0] <= 37.0 && yb[1] >= 65.0, "{yb:?}");
        let mut w = View::world();
        w.clamp(area);
        let (xb, _) = w.bounds(area);
        assert_eq!(xb, [-180.0, 180.0]);
    }

    fn sel_exit(cc: &[&'static str]) -> Selection {
        Selection { exit: cc.to_vec(), ..Selection::default() }
    }

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("kaskade-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn typed(a: &mut App, text: &str) {
        for c in text.chars() {
            a.on_key(key(KeyCode::Char(c)));
        }
    }

    #[test]
    fn profiles_save_load_delete() {
        let (mut a, rx) = app();
        let dir = temp_dir("profiles");
        let file = dir.join("profiles.conf");
        a.profiles_file = Some((file.clone(), None));
        a.ui_config = Some((dir.join("ui.toml"), None));

        // Auswahl treffen, mit p → s speichern; Name ist vorgeschlagen und wird ersetzt.
        a.set_sel(sel_exit(&["de", "nl"]));
        a.on_key(key(KeyCode::Char('p')));
        a.on_key(key(KeyCode::Char('s')));
        assert_eq!(a.dialog, Some(Dialog::SaveProfile { name: "Exit DE,NL".into() }));
        a.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
        typed(&mut a, "Heimweg");
        a.on_key(key(KeyCode::Enter));
        assert!(a.dialog.is_none());
        assert_eq!(a.profiles.len(), 1);
        assert_eq!(a.active_profile(), Some(0));
        let saved = std::fs::read_to_string(&file).unwrap();
        assert!(saved.contains("[Heimweg]\nentry = \nmiddle = \nexit = de, nl\n"), "{saved}");

        // Zweites Profil direkt über den Dialog-Eintrag „speichern“.
        a.set_sel(sel_exit(&["ch"]));
        a.act(Action::OpenSaveProfile);
        a.on_key(key(KeyCode::Enter));
        assert_eq!(a.profiles[1].name, "Exit CH");

        // Gleicher Name (andere Schreibweise) überschreibt statt zu verdoppeln.
        a.set_sel(sel_exit(&["se"]));
        a.save_profile("exit ch");
        assert_eq!(a.profiles.len(), 2);
        assert_eq!(a.profiles[1].sel, sel_exit(&["se"]));

        // Taste 1 lädt Profil 1 und verbindet.
        while rx.try_recv().is_ok() {}
        a.on_key(key(KeyCode::Char('1')));
        assert_eq!(a.sel, sel_exit(&["de", "nl"]));
        assert!(matches!(rx.try_recv(), Ok(Cmd::Connect { .. })));
        // Unbekannte Nummer: nur ein Hinweis.
        a.on_key(key(KeyCode::Char('7')));
        assert_eq!(a.sel, sel_exit(&["de", "nl"]));

        // Löschen braucht zwei Mal Entf; jede andere Taste bricht ab.
        a.act(Action::OpenProfiles);
        assert_eq!(a.dialog, Some(Dialog::Profiles { cursor: 0, confirm: false }), "Cursor steht auf dem aktiven Profil");
        a.on_key(key(KeyCode::Down));
        a.on_key(key(KeyCode::Delete));
        assert_eq!(a.dialog, Some(Dialog::Profiles { cursor: 1, confirm: true }));
        a.on_key(key(KeyCode::Up));
        a.on_key(key(KeyCode::Down));
        a.on_key(key(KeyCode::Delete));
        a.on_key(key(KeyCode::Delete));
        assert_eq!(a.profiles.len(), 1);
        assert_eq!(a.profiles[0].name, "Heimweg");
        // Maus: ✕ zweimal.
        a.act(Action::DeleteProfile(0));
        assert_eq!(a.profiles.len(), 1);
        a.act(Action::DeleteProfile(0));
        assert!(a.profiles.is_empty());
        assert!(!std::fs::read_to_string(&file).unwrap().contains("Heimweg"));
        a.on_key(key(KeyCode::Esc));
        assert!(a.dialog.is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn profiles_keep_bridges_and_timer() {
        let (mut a, rx) = app();
        let dir = temp_dir("profile-extras");
        a.profiles_file = Some((dir.join("profiles.conf"), None));
        a.ui_config = Some((dir.join("ui.toml"), None));

        // Mit Snowflake und Timer gespeichert …
        a.set_sel(sel_exit(&["ch"]));
        a.settings.bridges = BridgeMode::Snowflake;
        a.settings.rotate_min = 10;
        a.save_profile("Zensiert");
        // … und ohne Bridges: dann merkt sich das Profil die Bridges gar nicht.
        a.settings.bridges = BridgeMode::Off;
        a.settings.rotate_min = 0;
        a.save_profile("Frei");
        assert_eq!(a.profiles[0].bridges, Some(BridgeMode::Snowflake));
        assert_eq!(a.profiles[0].rotate_min, Some(10));
        assert_eq!(a.profiles[1].bridges, None, "Bridges aus werden nicht gespeichert");
        assert_eq!(a.profiles[1].rotate_min, Some(0));
        assert_eq!(a.active_profile(), Some(1), "gleiche Länder, aber nur „Frei“ passt zu Bridges/Timer");
        let text = std::fs::read_to_string(dir.join("profiles.conf")).unwrap();
        assert!(text.contains("[Zensiert]\nentry = \nmiddle = \nexit = ch\nbridges = snowflake\nneue_route_min = 10\n"), "{text}");

        // Laden setzt erst die Extras (Worker startet Tor mit Snowflake), dann wird verbunden.
        while rx.try_recv().is_ok() {}
        a.apply_profile(0);
        assert_eq!((a.settings.bridges, a.settings.rotate_min), (BridgeMode::Snowflake, 10));
        assert!(matches!(rx.try_recv(), Ok(Cmd::Settings(s)) if s.bridges == BridgeMode::Snowflake && s.rotate_min == 10));
        assert!(matches!(rx.try_recv(), Ok(Cmd::Connect { .. })));
        assert_eq!(a.active_profile(), Some(0));
        assert!(a.logs.iter().any(|(_, m)| m.contains("Bridges snowflake · neue Route alle 10 Min.")), "{:?}", a.logs);
        let ui = std::fs::read_to_string(dir.join("ui.toml")).unwrap();
        assert!(ui.contains("bridges = \"snowflake\""), "Extras sind auch gemerkt: {ui}");

        // „Frei“ schaltet den Timer ab, lässt die Bridges aber an.
        while rx.try_recv().is_ok() {}
        a.apply_profile(1);
        assert_eq!((a.settings.bridges, a.settings.rotate_min), (BridgeMode::Snowflake, 0));
        assert!(matches!(rx.try_recv(), Ok(Cmd::Settings(_))));
        // Gleiche Extras: kein überflüssiges Settings-Kommando.
        while rx.try_recv().is_ok() {}
        a.apply_profile(1);
        assert!(matches!(rx.try_recv(), Ok(Cmd::Connect { .. })));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn selection_and_vpn_are_remembered() {
        let (tx, _rx) = mpsc::channel();
        let cfg = |p: &str, n: &str| VpnConfig { provider: p.into(), name: n.into(), country: None, path: format!("{p}/{n}").into(), kind: crate::vpn::VpnKind::WireGuard };
        let mut a = App::new(tx, vec!["mullvad".into(), "proton".into()], vec![cfg("mullvad", "de-1"), cfg("proton", "NL-FREE-12")]);
        a.is_root = true;
        let dir = temp_dir("state");
        let ui = dir.join("ui.toml");
        a.ui_config = Some((ui.clone(), None));
        a.set_sel(sel_exit(&["ch"]));
        // s geht über alle Anbieter: mullvad/de-1 → proton/NL-FREE-12 → ohne VPN.
        assert_eq!(a.selected_vpn().unwrap().name, "de-1");
        assert!(!a.direct_ok);
        a.on_key(key(KeyCode::Char('s')));
        assert_eq!(a.selected_vpn().unwrap().name, "NL-FREE-12");
        assert_eq!(a.provider(), Some("proton"));
        let st = crate::store::parse_state(&std::fs::read_to_string(&ui).unwrap());
        assert_eq!(st.sel, sel_exit(&["ch"]));
        assert_eq!(st.vpn, VpnChoice::Server("proton/NL-FREE-12".into()));
        a.on_key(key(KeyCode::Char('s')));
        assert!(a.vpn_sel.is_none());
        assert!(a.direct_ok, "bewusst ohne VPN gewählt");
        // Wiederherstellen.
        let (tx, _rx) = mpsc::channel();
        let mut b = App::new(tx, vec!["mullvad".into(), "proton".into()], vec![cfg("mullvad", "de-1"), cfg("proton", "NL-FREE-12")]);
        assert!(b.apply_vpn_choice(&VpnChoice::Server("proton/NL-FREE-12".into())));
        assert_eq!(b.provider(), Some("proton"));
        assert!(!b.apply_vpn_choice(&VpnChoice::Server("proton/weg".into())));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn search_finds_names_codes_and_umlauts() {
        let (mut a, _rx) = app();
        assert_eq!(a.search("ch").first(), Some(&"ch"), "Code zuerst");
        assert_eq!(a.search("uk").first(), Some(&"gb"));
        assert_eq!(a.search("schwei").first(), Some(&"ch"));
        assert_eq!(a.search("Öster").first(), Some(&"at"));
        assert_eq!(a.search("oster").first(), Some(&"at"));
        assert!(a.search("staaten").contains(&"us"), "Wortanfang mitten im Namen");
        assert_eq!(a.search("holland").first(), Some(&"nl"), "Alias");
        assert_eq!(a.search("germ").first(), Some(&"de"), "englischer Name");
        assert!(a.search("qqq").is_empty());
        assert_eq!(a.search("").first(), Some(&"de"), "leer: Länder mit den meisten Relays");
        assert!(a.search("n").len() <= 8);
        // Ablauf: / tippen, Enter öffnet das Rollen-Menü mit dem Cursor auf Exit.
        a.on_key(key(KeyCode::Char('/')));
        typed(&mut a, "nieder");
        a.on_key(key(KeyCode::Enter));
        assert!(a.dialog.is_none());
        assert_eq!(a.focus, Some("nl"));
        let p = a.popup.as_ref().expect("Rollen-Menü offen");
        assert_eq!(a.menu("nl")[p.cursor].item, MenuItem::Role(Role::Exit));
        a.on_key(key(KeyCode::Enter));
        assert_eq!(a.sel.exit, vec!["nl"]);
        // Backspace und Esc.
        a.act(Action::OpenSearch);
        typed(&mut a, "xy");
        a.on_key(key(KeyCode::Backspace));
        assert_eq!(a.dialog, Some(Dialog::Search { query: "x".into(), cursor: 0 }));
        a.on_key(key(KeyCode::Esc));
        assert!(a.dialog.is_none());
    }

    #[test]
    fn one_button_connects_and_disconnects() {
        let (mut a, rx) = app();
        a.act(Action::ToggleConnect);
        assert!(matches!(rx.try_recv(), Ok(Cmd::Connect { direct: false, .. })));
        a.on_event(Event::Tor(Some(40)));
        a.act(Action::ToggleConnect);
        assert!(matches!(rx.try_recv(), Ok(Cmd::Disconnect)));
        // Verbindungsdauer und Datenrate.
        assert!(a.connected_at.is_none());
        a.on_event(Event::Tor(Some(100)));
        assert!(a.connected_at.is_some());
        a.on_event(Event::Traffic(1000, 500));
        a.on_event(Event::Traffic(5000, 900));
        let t = a.traffic.as_ref().unwrap();
        assert!(t.down > 0.0 && t.up > 0.0);
        a.on_event(Event::Tor(None));
        assert!(a.connected_at.is_none() && a.traffic.is_none());
    }

    #[test]
    fn formatting_helpers() {
        assert_eq!(human_bytes(512.0), "512 B");
        assert_eq!(human_bytes(12_400_000.0), "12 MB");
        assert_eq!(human_bytes(1_260.0), "1,3 kB");
        assert_eq!(human_duration(3725), "1:02:05");
        assert_eq!(fold("Österreich Straße"), "osterreich strasse");
    }

    #[test]
    fn exclude_and_extras() {
        let (mut a, rx) = app();
        // Land per Popup sperren: n. Es fällt dabei aus seinen Rollen.
        a.set_sel(sel_exit(&["us"]));
        a.open_popup("us", (20, 10));
        a.on_key(key(KeyCode::Char('n')));
        assert!(a.sel.is_excluded("us") && a.sel.exit.is_empty());
        assert!(a.menu("us")[3].checked);
        // Chip „US ×“ in der Zeile Nie hebt es wieder auf.
        a.act(Action::Unexclude("us"));
        assert!(a.sel.exclude.is_empty());

        // Extras: Vorlagen weiterschalten, eigene Wahl fällt raus.
        a.set_sel(sel_exit(&["de", "ch"]));
        a.act(Action::OpenExtras);
        let ex = Extra::ALL.iter().position(|e| *e == Extra::Exclude).unwrap();
        a.dialog = Some(Dialog::Extras { cursor: ex });
        a.on_key(key(KeyCode::Enter));
        assert_eq!(a.sel.preset_name(), Some("Five Eyes"));
        a.on_key(key(KeyCode::Right));
        assert_eq!(a.sel.preset_name(), Some("Nine Eyes"));
        a.on_key(key(KeyCode::Enter));
        assert_eq!(a.sel.preset_name(), Some("Fourteen Eyes"));
        assert_eq!(a.sel.exit, vec!["ch"], "DE ist bei Fourteen Eyes dabei und fällt aus der Auswahl");
        assert!(a.logs.iter().any(|(_, m)| m.contains("Aus der Auswahl genommen: Deutschland")));
        a.on_key(key(KeyCode::Enter));
        assert!(a.sel.exclude.is_empty(), "nach Fourteen Eyes: aus");
        a.on_key(key(KeyCode::Left));
        assert_eq!(a.sel.preset_name(), Some("Fourteen Eyes"), "← geht zurück");
        a.act(Action::ClearExclude);
        assert!(a.sel.exclude.is_empty());

        // Einstellungen gehen an den Worker und landen in ui.toml.
        while rx.try_recv().is_ok() {}
        let dir = temp_dir("extras");
        a.ui_config = Some((dir.join("ui.toml"), None));
        for (item, presses) in [(Extra::Bridges, 2), (Extra::AutoReconnect, 1), (Extra::Rotate, 2), (Extra::HttpProxy, 1)] {
            let i = Extra::ALL.iter().position(|e| *e == item).unwrap();
            a.dialog = Some(Dialog::Extras { cursor: i });
            for _ in 0..presses {
                a.on_key(key(KeyCode::Enter));
            }
        }
        assert_eq!(a.settings.bridges, BridgeMode::Snowflake);
        assert!(!a.settings.auto_reconnect && !a.settings.http_proxy);
        assert_eq!(a.settings.rotate_min, 30);
        let mut last = None;
        while let Ok(c) = rx.try_recv() {
            if let Cmd::Settings(s) = c {
                last = Some(s);
            }
        }
        assert_eq!(last.as_ref(), Some(&a.settings));
        let st = store::parse_state(&std::fs::read_to_string(dir.join("ui.toml")).unwrap());
        assert_eq!(st.settings, a.settings);
        assert!(!a.warnings().iter().any(|w| w.contains("Bridges")), "ohne Entry-Land kein Hinweis");
        a.set_sel(Selection { entry: vec!["de"], ..Default::default() });
        assert!(a.warnings().iter().any(|w| w.contains("Bridges aktiv")));

        // Programm über Tor: ohne sudo gar nicht erst der Dialog; mit sudo merkt er sich den Befehl.
        // Ohne Linux (keine Namespaces) gibt es das gar nicht.
        a.dialog = None;
        a.on_key(key(KeyCode::Char('r')));
        let why = if cfg!(target_os = "linux") { "sudo" } else { "Linux" };
        assert!(a.dialog.is_none() && a.logs.last().unwrap().1.contains(why));
        if cfg!(target_os = "linux") {
            a.is_root = true;
            a.on_key(key(KeyCode::Char('r')));
            assert_eq!(a.dialog, Some(Dialog::LaunchApp { cmd: String::new() }));
            typed(&mut a, "firefox -P tor");
            a.on_key(key(KeyCode::Enter));
            assert!(a.dialog.is_none());
            assert_eq!(a.settings.app_cmd, "firefox -P tor");
            assert!(matches!(rx.try_recv(), Ok(Cmd::LaunchApp(c)) if c == "firefox -P tor"));
            a.on_key(key(KeyCode::Char('r')));
            assert_eq!(a.dialog, Some(Dialog::LaunchApp { cmd: "firefox -P tor".into() }), "letzter Befehl vorausgefüllt");
        }

        // Speedtest nur verbunden; Ergebnis landet in Log und Route.
        a.dialog = None;
        a.on_key(key(KeyCode::Char('t')));
        assert!(!a.speed_running);
        a.tor_live = Some(100);
        a.on_key(key(KeyCode::Char('t')));
        assert!(a.speed_running && matches!(rx.try_recv(), Ok(Cmd::SpeedTest)));
        a.on_key(key(KeyCode::Char('t')));
        assert!(rx.try_recv().is_err(), "kein zweiter Test, solange einer läuft");
        a.on_event(Event::Speed(Ok(Speed { mbit: 12.34, ttfb_ms: 800, bytes: 15_000_000 })));
        assert!(!a.speed_running);
        assert!(a.logs.last().unwrap().1.contains("12,3 Mbit/s"), "{:?}", a.logs.last());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn english_texts() {
        i18n::set(i18n::Lang::En);
        assert_eq!(human_bytes(1_260.0), "1.3 kB");
        assert_eq!(mbit(12.34), "12.3 Mbit/s");
        assert_eq!(percent(0.123), "12%");
        assert_eq!(percent(0.001), "<1%");
        let (mut a, _rx) = app();
        let m = a.menu("lv");
        assert_eq!(m[0].label, "As entry (guard)");
        assert_eq!(m[2].detail, "no exits");
        assert_eq!(crate::worker::summary(&a.sel), "all automatic");
        assert_eq!(a.profile_suggestion(), "Automatic");
        // Suche: englische und deutsche Namen, gezeigt wird der englische.
        assert_eq!(a.search("switzerland").first(), Some(&"ch"));
        assert_eq!(a.search("schweiz").first(), Some(&"ch"));
        assert_eq!(a.search("germ").first(), Some(&"de"));
        assert_eq!(countries::name("ch"), "Switzerland");
        a.tor_live = Some(100);
        a.exit_check = Some(ExitCheck { sel: a.sel.clone(), ip: Some("192.0.2.1".into()), is_tor: true, cc: Some("de"), error: None });
        assert_eq!(a.exit_verdict().unwrap().0, "✓ over Tor, exit 192.0.2.1 (Germany)");

        // Sprache in den Extras umschalten: sofort aktiv und gemerkt.
        let dir = std::env::temp_dir().join(format!("kaskade-lang-{}", std::process::id()));
        let path = dir.join("ui.toml");
        a.ui_config = Some((path.clone(), None));
        let i = Extra::ALL.iter().position(|e| *e == Extra::Language).unwrap();
        assert_eq!(a.extra_rows()[i].value, "English");
        a.extra(Extra::Language, false);
        assert_eq!(i18n::get(), i18n::Lang::De);
        assert_eq!(a.settings.lang, Some(i18n::Lang::De));
        assert_eq!(a.logs.last().unwrap().1, "Sprache: Deutsch.");
        assert!(std::fs::read_to_string(&path).unwrap().contains("sprache = \"de\"\n"));
        a.extra(Extra::Language, true);
        assert_eq!(i18n::get(), i18n::Lang::En);
        assert_eq!(store::parse_state(&std::fs::read_to_string(&path).unwrap()).settings.lang, Some(i18n::Lang::En));
        std::fs::remove_dir_all(&dir).ok();
        // Die übrigen Sprachen kommen reihum dran; ihre Ländernamen findet die Suche auch.
        a.extra(Extra::Language, true);
        assert_eq!([a.extra_rows()[i].value.as_str(), &countries::name("ch")], ["Español", "Suiza"]);
        assert_eq!(a.search("alema").first(), Some(&"de"));
        assert_eq!(a.search("schweiz").first(), Some(&"ch"));
        a.extra(Extra::Language, true);
        assert_eq!([a.extra_rows()[i].value.as_str(), &countries::name("de")], ["Français", "Allemagne"]);
        assert_eq!(a.search("royaume").first(), Some(&"gb"));
        a.extra(Extra::Language, true);
        assert_eq!(i18n::get(), i18n::Lang::De);
    }
}
