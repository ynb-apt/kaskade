//! Bilder fürs README: rendert Beispiel-Zustände (erfundene Daten, Relay-Zahlen aus
//! `tools/demo-relays.tsv`) als HTML nach `target/screenshots/<sprache>/`. Daraus macht
//! `tools/screenshots.sh` PNGs für `docs/` (englisch) und `docs/screenshots/de/` (deutsch).
//!
//! Dazu kommt das Demo-GIF: eine kurze Bedienung (suchen, Exit wählen, verbinden, Five Eyes sperren),
//! Bild für Bild als HTML nach `target/screenshots/<sprache>/gif/`, mit Anzeigedauer in `frames.txt`.
//!
//! ```text
//! cargo test screenshots -- --ignored
//! ```

use std::fmt::Write as _;
use std::path::Path;
use std::time::{Duration, Instant};

use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};
use ratatui::Terminal;

use crate::app::{App, Dialog, Extra, Traffic};
use crate::i18n::{self, Lang};
use crate::relays::RelayStats;
use crate::selection::{Selection, PRESETS};
use crate::store::{Profile, VpnChoice};
use crate::theme::Theme;
use crate::tor::Hop;
use crate::vpn::{VpnConfig, VpnKind};
use crate::worker::{ExitCheck, Level, Speed};

const W: u16 = 140;
const H: u16 = 42;

/// Hintergrund, Schrift und Titelleiste des Terminals.
struct Look {
    bg: &'static str,
    fg: &'static str,
    bar: &'static str,
    bar_fg: &'static str,
}

const DARK: Look = Look { bg: "#1b1e29", fg: "#d5d9e3", bar: "#262a37", bar_fg: "#9aa1b5" };
/// Für das helle Farbschema: ein Terminal mit hellem Hintergrund.
const LIGHT: Look = Look { bg: "#f7f8fb", fg: "#1b1e29", bar: "#e3e6ee", bar_fg: "#5d6477" };

fn css(c: Color, default: &str) -> String {
    let named = |s: &str| s.to_string();
    match c {
        Color::Reset => default.to_string(),
        Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        Color::Black => named("#11131a"),
        Color::Red => named("#e06c6c"),
        Color::Green => named("#7fd18b"),
        Color::Yellow => named("#e8c66a"),
        Color::Blue => named("#6ea8ff"),
        Color::Magenta => named("#d68bf0"),
        Color::Cyan => named("#6fd3e0"),
        Color::Gray => named("#a9afbf"),
        Color::DarkGray => named("#6b7183"),
        Color::LightRed => named("#ff8f8f"),
        Color::LightGreen => named("#a6e9b0"),
        Color::LightYellow => named("#f5dc9a"),
        Color::LightBlue => named("#9cc4ff"),
        Color::LightMagenta => named("#e7b3f7"),
        Color::LightCyan => named("#a3e7f0"),
        Color::White => named("#f4f6fa"),
        Color::Indexed(_) => default.to_string(),
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Terminal-Inhalt als HTML: jede Zelle ein fester Kasten, damit Ersatzschriften nichts verschieben.
/// `framed`: runde Ecken, Schatten und Rand (PNG mit Transparenz); sonst bündig (GIF).
fn html(buf: &Buffer, title: &str, framed: bool, look: &Look) -> String {
    let (bg, fg, bar, bar_fg) = (look.bg, look.fg, look.bar, look.bar_fg);
    let mut rows = String::new();
    for y in 0..buf.area.height {
        rows.push_str("<div class=r>");
        for x in 0..buf.area.width {
            let c = &buf[(x, y)];
            let mut style = format!("color:{};background:{}", css(c.fg, fg), css(c.bg, bg));
            if c.modifier.contains(Modifier::REVERSED) {
                style = format!("color:{};background:{}", css(c.bg, bg), css(c.fg, fg));
            }
            if c.modifier.contains(Modifier::BOLD) {
                style.push_str(";font-weight:bold");
            }
            if c.modifier.contains(Modifier::DIM) {
                style.push_str(";opacity:.55");
            }
            let sym = if c.symbol().is_empty() { " " } else { c.symbol() };
            rows.push_str(&format!("<i style=\"{style}\">{}</i>", esc(sym)));
        }
        rows.push_str("</div>\n");
    }
    let frame = if framed {
        "margin:22px;border-radius:10px;box-shadow:0 10px 30px rgba(0,0,0,.35),0 0 0 1px rgba(255,255,255,.06)"
    } else {
        "margin:0"
    };
    format!(
        "<!DOCTYPE html><html><head><meta charset=utf-8><style>\
         body{{margin:0;background:transparent}}\
         .w{{display:inline-block;overflow:hidden;background:{bg};{frame}}}\
         .b{{height:30px;background:{bar};display:flex;align-items:center;padding:0 14px;gap:8px;\
         font:13px sans-serif;color:{bar_fg}}}\
         .b span{{width:12px;height:12px;border-radius:50%;display:inline-block}}\
         .b em{{font-style:normal;margin-left:10px}}\
         .t{{padding:10px 12px 12px;font:15px/18px 'DejaVu Sans Mono',monospace}}\
         .r{{display:flex;height:18px}}\
         .r i{{display:inline-block;width:9px;height:18px;font-style:normal;white-space:pre;text-align:center}}\
         </style></head><body><div class=w><div class=b>\
         <span style=background:#ff5f57></span><span style=background:#febc2e></span>\
         <span style=background:#28c840></span><em>{}</em></div><div class=t>\n{rows}</div></div></body></html>",
        esc(title)
    )
}

const TITLE: &str = "sudo kaskade";

/// `target/screenshots/<sprache>/<sub>` für die gerade eingestellte Sprache.
fn out_dir(sub: &str) -> std::path::PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/screenshots").join(i18n::get().key()).join(sub);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn render(app: &mut App) -> Buffer {
    let mut t = Terminal::new(TestBackend::new(W, H)).unwrap();
    t.draw(|f| crate::ui::draw(f, app)).unwrap();
    t.backend().buffer().clone()
}

fn shoot(app: &mut App, name: &str) {
    let buf = render(app);
    let dir = out_dir("");
    let look = if app.theme() == Theme::Light { &LIGHT } else { &DARK };
    std::fs::write(dir.join(format!("{name}.html")), html(&buf, TITLE, true, look)).unwrap();
    // Fenstergröße für den Browser: Zellen + Innenrand, Titelleiste, Abstand für den Schatten.
    let (pw, ph) = (W as u32 * 9 + 24 + 44, H as u32 * 18 + 22 + 30 + 44);
    std::fs::write(dir.join(format!("{name}.size")), format!("{pw},{ph}")).unwrap();
}

/// Sammelt die Bilder des GIFs samt Anzeigedauer.
struct Gif {
    frames: Vec<(String, u32)>,
}

impl Gif {
    fn frame(&mut self, app: &mut App, ms: u32) {
        let buf = render(app);
        let name = format!("{:02}", self.frames.len() + 1);
        std::fs::write(out_dir("gif").join(format!("{name}.html")), html(&buf, TITLE, false, &DARK)).unwrap();
        self.frames.push((name, ms));
    }

    fn finish(self) {
        let dir = out_dir("gif");
        let mut list = String::new();
        for (n, ms) in &self.frames {
            let _ = writeln!(list, "{n} {ms}");
        }
        std::fs::write(dir.join("frames.txt"), list).unwrap();
        std::fs::write(dir.join("size"), format!("{},{}", W as u32 * 9 + 24, H as u32 * 18 + 22 + 30)).unwrap();
    }
}

fn key(app: &mut App, code: KeyCode) {
    app.on_key(KeyEvent::new(code, KeyModifiers::NONE));
}

/// Getrennt, VPN-Server gewählt, Relay-Zahlen da, nichts ausgewählt.
fn base() -> App {
    let (tx, rx) = std::sync::mpsc::channel();
    std::mem::forget(rx);
    let vpn = VpnConfig { provider: "proton".into(), name: "NL-FREE-12".into(), country: Some("nl"), path: "/x/nl.conf".into(), kind: VpnKind::WireGuard };
    let mut app = App::new(tx, vec!["proton".into()], vec![vpn.clone()]);
    app.is_root = true;
    let mut stats = RelayStats::from_tsv(include_str!("../tools/demo-relays.tsv")).expect("demo-relays.tsv");
    stats.from_cache = false;
    app.stats = Some(stats);

    let five = PRESETS[0].1.to_vec();
    let main = Selection { exit: vec!["ch", "at"], exclude: five, ..Default::default() };
    app.profiles = vec![
        Profile {
            name: t!("Alpen ohne 5 Eyes", "Alps, no 5 Eyes").into(),
            sel: main,
            vpn: VpnChoice::Server("proton/NL-FREE-12".into()),
            ..Profile::default()
        },
        Profile { name: "Streaming DE".into(), sel: Selection { exit: vec!["de"], ..Default::default() }, ..Profile::default() },
        Profile {
            name: t!("Nordisch", "Nordic").into(),
            sel: Selection { exit: vec!["is", "fi"], ..Default::default() },
            vpn: VpnChoice::Off,
            bridges: Some(crate::bridges::BridgeMode::Snowflake),
            ..Profile::default()
        },
    ];
    app.vpn_sel = Some(0);
    app.layout.log = Some(9);
    app.layout.land = Some(12);
    app.log(Level::Info, t!("VPN-Configs aus ~/.config/kaskade: 1", "VPN configs from ~/.config/kaskade: 1"));
    app.log(Level::Info, t!("Relay-Länder aus dem Cache; frische Daten nach dem Tor-Start.", "Relay countries from the cache; fresh data once Tor has started."));
    app.log(
        Level::Info,
        t!(
            "Profile mit 1–9 laden · Land anklicken oder / zum Suchen · ? zeigt alle Tasten.",
            "Load profiles with 1–9 · click a country or / to search · ? shows all keys."
        ),
    );
    app
}

/// Verbunden: VPN steht, Tor ist fertig, Route und Prüfung sind da.
fn go_live(app: &mut App, circuit: [(&str, &str, &str); 3]) {
    app.vpn_live = app.configs.first().cloned();
    app.tor_live = Some(100);
    app.connected_at = Some(Instant::now());
    let mut tr = Traffic::default();
    tr.down = 1_240_000.0;
    tr.up = 46_000.0;
    app.traffic = Some(tr);
    // Adressen aus den Dokumentations-Netzen (RFC 5737), keine echten Relays.
    app.circuit = circuit
        .iter()
        .map(|(nick, cc, ip)| Hop { nick: nick.to_string(), country: Some(cc.to_string()), ip: Some(ip.to_string()) })
        .collect();
    let exit = circuit[2];
    let cc = crate::countries::by_code(exit.1).map(|c| c.code);
    app.exit_check = Some(ExitCheck { sel: app.sel.clone(), ip: Some(exit.2.into()), is_tor: true, cc, error: None });
}

const ROUTE: [(&str, &str, &str); 3] = [("Wiesel", "de", "192.0.2.17"), ("nordlicht", "se", "198.51.100.4"), ("alpenexit", "ch", "203.0.113.47")];

/// Der Zustand für die Standbilder: Profil „Alpen ohne 5 Eyes“ verbunden, nach einer Weile.
fn demo() -> App {
    let mut app = base();
    app.sel = app.profiles[0].sel.clone();
    go_live(&mut app, ROUTE);
    app.connected_at = Instant::now().checked_sub(Duration::from_secs(12 * 60 + 34));
    app.speed = Some(Ok(Speed { mbit: 18.7, ttfb_ms: 780, bytes: 23_400_000 }));
    app.focus = Some("ch");
    app.logs.clear();
    let s = crate::worker::summary(&app.sel);
    for (l, m) in [
        (Level::Info, vpn_connecting().to_string()),
        (Level::Info, t!("Handshake mit dem VPN-Server nach 0,4 s", "Handshake with the VPN server after 0.4 s").into()),
        (Level::Ok, vpn_up().into()),
        (Level::Info, tf!("Tor startet ({s}) …", "Starting Tor ({s}) …"; s)),
        (Level::Ok, tor_up().into()),
        (Level::Ok, t!("Relay-Daten: 9939 Relays in 74 Ländern (395 ms)", "Relay data: 9939 relays in 74 countries (395 ms)").into()),
        (Level::Ok, check_ok().into()),
        (Level::Ok, t!("Geschwindigkeit: 18,7 Mbit/s, erstes Byte nach 780 ms (23 MB geladen)", "Speed: 18.7 Mbit/s, first byte after 780 ms (23 MB loaded)").into()),
    ] {
        app.log(l, m);
    }
    app
}

// Log-Zeilen, die in Standbild und GIF vorkommen (wie sie der Worker schreibt).
fn vpn_connecting() -> &'static str {
    t!("VPN: verbinde proton / NL-FREE-12 …", "VPN: connecting proton / NL-FREE-12 …")
}
fn vpn_up() -> &'static str {
    t!("VPN steht (kas0, nur für Tor).", "VPN is up (kas0, for Tor only).")
}
fn tor_up() -> &'static str {
    t!(
        "Tor läuft im VPN-Namespace, SOCKS5 auf 127.0.0.1:9250, HTTP-Proxy auf 127.0.0.1:9252",
        "Tor is running in the VPN namespace, SOCKS5 on 127.0.0.1:9250, HTTP proxy on 127.0.0.1:9252"
    )
}
fn check_ok() -> &'static str {
    t!(
        "Prüfung: über Tor, Exit 203.0.113.47 (Schweiz) passt zur Auswahl",
        "Check: over Tor, exit 203.0.113.47 (Switzerland) matches the selection"
    )
}

/// Kurze Bedienung fürs GIF, mit echten Tastendrücken.
fn demo_gif() {
    let mut app = base();
    let mut gif = Gif { frames: Vec::new() };
    render(&mut app); // Karte passt sich beim ersten Bild an Europa an
    gif.frame(&mut app, 1800);

    key(&mut app, KeyCode::Char('/'));
    gif.frame(&mut app, 500);
    // Ganz tippen: „schw“ fände auch Schweden.
    let query = t!("schweiz", "switz");
    for (i, c) in query.chars().enumerate() {
        key(&mut app, KeyCode::Char(c));
        gif.frame(&mut app, if i + 1 == query.len() { 1000 } else { 160 });
    }
    key(&mut app, KeyCode::Enter); // Rollen-Menü an der Schweiz, Exit vorgewählt
    gif.frame(&mut app, 1400);
    key(&mut app, KeyCode::Enter);
    gif.frame(&mut app, 1300);

    key(&mut app, KeyCode::Char('c'));
    app.busy = true;
    app.log(Level::Info, vpn_connecting());
    gif.frame(&mut app, 600);
    app.busy = false;
    app.log(Level::Ok, vpn_up());
    app.log(Level::Info, t!("Tor startet (Exit CH) …", "Starting Tor (Exit CH) …"));
    for (p, ms) in [(10, 450), (45, 450), (85, 450)] {
        app.tor_live = Some(p);
        gif.frame(&mut app, ms);
    }
    go_live(&mut app, ROUTE);
    app.connected_at = Instant::now().checked_sub(Duration::from_secs(3));
    app.log(Level::Ok, tor_up());
    app.log(Level::Ok, check_ok());
    gif.frame(&mut app, 2600);

    // Extras: Five Eyes sperren, live ohne Neustart.
    key(&mut app, KeyCode::Char('o'));
    let i = Extra::ALL.iter().position(|e| *e == Extra::Exclude).unwrap();
    for _ in 0..i {
        key(&mut app, KeyCode::Down);
    }
    gif.frame(&mut app, 1200);
    key(&mut app, KeyCode::Right);
    gif.frame(&mut app, 1300);
    key(&mut app, KeyCode::Esc);
    go_live(&mut app, [("bergfalke", "at", "192.0.2.88"), ("nordlicht", "se", "198.51.100.4"), ("alpenexit", "ch", "203.0.113.47")]);
    app.connected_at = Instant::now().checked_sub(Duration::from_secs(11));
    let s = crate::worker::summary(&app.sel);
    app.log(Level::Ok, tf!("Tor-Rollen → {s} (4 alte Circuits geschlossen)", "Tor roles → {s} (4 old circuits closed)"; s));
    app.log(Level::Ok, check_ok());
    gif.frame(&mut app, 3500);
    gif.finish();
}

#[test]
#[ignore = "erzeugt Bilder fürs README: tools/screenshots.sh"]
fn screenshots() {
    for lang in [Lang::En, Lang::De] {
        i18n::set(lang);
        stills_and_gif();
    }
    i18n::set(Lang::De);
}

fn stills_and_gif() {
    let mut app = demo();
    shoot(&mut app, "main");

    // Rollen-Menü an Deutschland, wie nach einem Klick auf die Karte.
    app.focus = None;
    let de = crate::countries::by_code("de").unwrap();
    let anchor = app.cell_of(de.lon, de.lat).expect("DE im Bild");
    app.open_popup("de", anchor);
    shoot(&mut app, "menu");

    app.popup = None;
    app.focus = Some("ch");
    let i = Extra::ALL.iter().position(|e| *e == Extra::Exclude).unwrap();
    app.dialog = Some(Dialog::Extras { cursor: i });
    shoot(&mut app, "extras");

    // Helles Farbschema (Extras → Farben), für Terminals mit hellem Hintergrund.
    app.dialog = None;
    app.focus = Some("ch");
    app.settings.theme = Some(Theme::Light);
    shoot(&mut app, "light");
    app.settings.theme = None;

    demo_gif();
}
