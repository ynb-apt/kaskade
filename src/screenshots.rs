//! Bilder fürs README: rendert Beispiel-Zustände (erfundene Daten, Relay-Zahlen aus
//! `tools/demo-relays.tsv`) als HTML nach `target/screenshots/`. Daraus macht
//! `tools/screenshots.sh` PNGs für `docs/`.
//!
//! ```text
//! cargo test screenshots -- --ignored
//! ```

use std::path::Path;
use std::time::{Duration, Instant};

use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};
use ratatui::Terminal;

use crate::app::{App, Dialog, Extra, Traffic};
use crate::relays::RelayStats;
use crate::selection::{Selection, PRESETS};
use crate::store::{Profile, VpnChoice};
use crate::tor::Hop;
use crate::vpn::VpnConfig;
use crate::worker::{ExitCheck, Level, Speed};

const W: u16 = 140;
const H: u16 = 42;

/// Hintergrund und Schrift eines dunklen Terminals.
const BG: &str = "#1b1e29";
const FG: &str = "#d5d9e3";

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
fn html(buf: &Buffer, title: &str) -> String {
    let mut rows = String::new();
    for y in 0..buf.area.height {
        rows.push_str("<div class=r>");
        for x in 0..buf.area.width {
            let c = &buf[(x, y)];
            let mut style = format!("color:{};background:{}", css(c.fg, FG), css(c.bg, BG));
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
    format!(
        "<!DOCTYPE html><html><head><meta charset=utf-8><style>\
         body{{margin:0;background:transparent}}\
         .w{{display:inline-block;margin:22px;border-radius:10px;overflow:hidden;background:{BG};\
         box-shadow:0 10px 30px rgba(0,0,0,.35),0 0 0 1px rgba(255,255,255,.06)}}\
         .b{{height:30px;background:#262a37;display:flex;align-items:center;padding:0 14px;gap:8px;\
         font:13px sans-serif;color:#9aa1b5}}\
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

fn shoot(app: &mut App, name: &str, title: &str) -> Buffer {
    let mut t = Terminal::new(TestBackend::new(W, H)).unwrap();
    t.draw(|f| crate::ui::draw(f, app)).unwrap();
    let buf = t.backend().buffer().clone();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/screenshots");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{name}.html")), html(&buf, title)).unwrap();
    // Fenstergröße für den Browser: Zellen + Rand, Titelleiste, Abstand.
    let (pw, ph) = (W as u32 * 9 + 24 + 44, H as u32 * 18 + 22 + 30 + 44);
    std::fs::write(dir.join(format!("{name}.size")), format!("{pw},{ph}")).unwrap();
    buf
}

fn demo() -> App {
    let (tx, rx) = std::sync::mpsc::channel();
    std::mem::forget(rx);
    let vpn = VpnConfig { provider: "proton".into(), name: "NL-FREE-12".into(), country: Some("nl"), path: "/x/nl.conf".into() };
    let mut app = App::new(tx, vec!["proton".into()], vec![vpn.clone()]);
    app.is_root = true;
    let mut stats = RelayStats::from_tsv(include_str!("../tools/demo-relays.tsv")).expect("demo-relays.tsv");
    stats.from_cache = false;
    app.stats = Some(stats);

    let five = PRESETS[0].1.to_vec();
    let main = Selection { entry: vec![], middle: vec!["se"], exit: vec!["ch"], exclude: five.clone() };
    app.profiles = vec![
        Profile { name: "Schweiz ohne 5 Eyes".into(), sel: main.clone(), vpn: VpnChoice::Server("proton/NL-FREE-12".into()) },
        Profile { name: "Streaming DE".into(), sel: Selection { exit: vec!["de"], ..Default::default() }, vpn: VpnChoice::Keep },
        Profile { name: "Nordisch".into(), sel: Selection { exit: vec!["is", "fi"], ..Default::default() }, vpn: VpnChoice::Off },
    ];
    app.sel = main.clone();
    app.vpn_live = Some(vpn);
    app.tor_live = Some(100);
    app.connected_at = Instant::now().checked_sub(Duration::from_secs(12 * 60 + 34));
    let mut tr = Traffic::default();
    tr.down = 1_240_000.0;
    tr.up = 46_000.0;
    app.traffic = Some(tr);
    // Adressen aus den Dokumentations-Netzen (RFC 5737), keine echten Relays.
    app.circuit = vec![
        Hop { nick: "Wiesel".into(), country: Some("de".into()), ip: Some("192.0.2.17".into()) },
        Hop { nick: "nordlicht".into(), country: Some("se".into()), ip: Some("198.51.100.4".into()) },
        Hop { nick: "alpenexit".into(), country: Some("ch".into()), ip: Some("203.0.113.47".into()) },
    ];
    app.exit_check = Some(ExitCheck { sel: main, ip: Some("203.0.113.47".into()), is_tor: true, cc: Some("ch"), error: None });
    app.speed = Some(Ok(Speed { mbit: 18.7, ttfb_ms: 780, bytes: 23_400_000 }));
    app.focus = Some("ch");
    app.layout.log = Some(9);
    app.layout.land = Some(12);
    for (l, m) in [
        (Level::Info, "VPN: verbinde proton / NL-FREE-12 …"),
        (Level::Info, "Handshake mit dem VPN-Server nach 0,4 s"),
        (Level::Ok, "VPN steht (kas0, nur für Tor)."),
        (Level::Info, "Tor startet (Middle SE · Exit CH · ohne Five Eyes) …"),
        (Level::Ok, "Tor läuft im VPN-Namespace, SOCKS5 auf 127.0.0.1:9250, HTTP-Proxy auf 127.0.0.1:9252"),
        (Level::Ok, "Relay-Daten: 9923 Relays in 74 Ländern (395 ms)"),
        (Level::Ok, "Prüfung: über Tor, Exit 203.0.113.47 (Schweiz) passt zur Auswahl"),
        (Level::Ok, "Geschwindigkeit: 18,7 Mbit/s, erstes Byte nach 780 ms (23 MB geladen)"),
    ] {
        app.log(l, m);
    }
    app
}

#[test]
#[ignore = "erzeugt Bilder fürs README: tools/screenshots.sh"]
fn screenshots() {
    let mut app = demo();
    shoot(&mut app, "main", "sudo kaskade");

    // Rollen-Menü an Deutschland, wie nach einem Klick auf die Karte.
    app.focus = None;
    let de = crate::countries::by_code("de").unwrap();
    let anchor = app.cell_of(de.lon, de.lat).expect("DE im Bild");
    app.open_popup("de", anchor);
    shoot(&mut app, "menu", "sudo kaskade");

    app.popup = None;
    app.focus = Some("ch");
    let i = Extra::ALL.iter().position(|e| *e == Extra::Exclude).unwrap();
    app.dialog = Some(Dialog::Extras { cursor: i });
    shoot(&mut app, "extras", "sudo kaskade");
}
