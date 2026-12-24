//! Rendering: Statuszeile, große Karte, schmales Seitenpanel, Route, Buttons, Log, Popup, Hilfe.

use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::canvas::{Canvas, Line as GeoLine};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph, Wrap};
use ratatui::Frame;

use crate::app::{
    human_bytes, human_duration, mbit, percent, Action, App, Dialog, Extra, Pane, SplitHit, Splitter, LOG_MIN, MAIN_MIN,
    MAP_MIN, PANE_MIN, SIDE_MIN, VPN_SMALL,
};
use crate::bridges::BridgeMode;
use crate::countries;
use crate::i18n::Text;
use crate::selection::{Role, Selection};
use crate::spread::Spread;
use crate::store::{self, VpnChoice};
use crate::worker::{self, Level};

pub const ENTRY_C: Color = Color::Rgb(90, 200, 255);
pub const MIDDLE_C: Color = Color::Rgb(255, 200, 80);
pub const EXIT_C: Color = Color::Rgb(230, 110, 255);
const VPN_C: Color = Color::Rgb(80, 220, 120);
const DIM: Color = Color::Rgb(110, 115, 135);
const FAINT: Color = Color::Rgb(150, 160, 180);
const COAST: Color = Color::Rgb(95, 140, 185);
const BORDER: Color = Color::Rgb(72, 82, 104);
const WARN: Color = Color::Rgb(255, 190, 70);
const HILITE: Color = Color::Rgb(255, 255, 255);
const RED: Color = Color::Rgb(240, 100, 100);
const ROW_BG: Color = Color::Rgb(55, 60, 85);
/// Rand unter der Maus bzw. beim Ziehen.
const GRAB_C: Color = Color::Rgb(255, 200, 80);
/// Kleinstes Fenster, in dem kaskade zeichnet.
const MIN_W: u16 = 40;
const MIN_H: u16 = 12;

pub fn role_color(r: Role) -> Color {
    match r {
        Role::Entry => ENTRY_C,
        Role::Middle => MIDDLE_C,
        Role::Exit => EXIT_C,
    }
}

pub fn draw(f: &mut Frame, app: &mut App) {
    app.buttons.clear();
    app.dialog_buttons.clear();
    app.splitters.clear();
    let area = f.area();
    app.frame = area;
    // Darunter passt nichts Sinnvolles mehr hin (und manche Fläche hätte keine Zeile).
    if area.width < MIN_W || area.height < MIN_H {
        let text = tf!("Fenster zu klein – mindestens {MIN_W}×{MIN_H}", "Window too small – at least {MIN_W}×{MIN_H}"; MIN_W, MIN_H);
        f.render_widget(Paragraph::new(Line::styled(text, Style::new().fg(WARN))).wrap(Wrap { trim: true }), area);
        return;
    }
    // Gezogene Größen, passend gemacht fürs aktuelle Fenster.
    let log_h = app.log_height().min(area.height.saturating_sub(1 + MAIN_MIN + 4 + 1)).max(LOG_MIN);
    let [status, main, route, bar, log] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(MAIN_MIN),
        Constraint::Length(4),
        Constraint::Length(1),
        Constraint::Length(log_h),
    ])
    .areas(area);
    let default_w = if area.width >= 120 { 38 } else { 34 };
    let side_w = app.layout.side.unwrap_or(default_w).min(main.width.saturating_sub(MAP_MIN)).max(SIDE_MIN.min(main.width));
    let [map, side] = Layout::horizontal([Constraint::Min(MAP_MIN), Constraint::Length(side_w)]).areas(main);
    app.splitters.push(SplitHit {
        rect: Rect::new(side.x.saturating_sub(1), main.y, 2, main.height),
        split: Splitter::Side,
        a: map.width,
        b: side.width,
        spare: 0,
    });
    app.splitters.push(SplitHit {
        rect: Rect::new(log.x, log.y, log.width, 1),
        split: Splitter::Log,
        a: main.height,
        b: log.height,
        spare: 0,
    });

    draw_status(f, app, status);
    draw_map(f, app, map);
    draw_side(f, app, side);
    draw_route(f, app, route);
    draw_buttons(f, app, bar);
    draw_log(f, app, log);
    // Rand unter der Maus (oder beim Ziehen) hervorheben.
    let active = app.resize.map(|r| r.hit.split).or(app.hover_split);
    if let Some(h) = app.splitters.iter().find(|h| Some(h.split) == active) {
        f.buffer_mut().set_style(h.rect, Style::new().fg(GRAB_C));
    }
    if app.popup.is_some() {
        draw_popup(f, app);
    }
    if app.dialog.is_some() {
        draw_dialog(f, app);
    }
    if app.show_help {
        draw_help(f, app.socks_port, app.settings.http_proxy.then_some(app.http_port));
    }
    // Zuletzt: ins gewählte Farbschema umfärben (hell, ohne Farben).
    crate::theme::apply(f.buffer_mut(), app.theme());
}

fn block(title: &str) -> Block<'_> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(DIM))
        .title(Span::styled(format!(" {title} "), Style::new().fg(Color::White).bold()))
}

/// Legt Segmente in einer Zeile ab und merkt sich die Klickflächen. Was nicht passt, fällt weg.
fn segments(f: &mut Frame, app: &mut App, area: Rect, segs: Vec<(String, Style, Option<Action>)>) {
    // In sehr kleinen Fenstern bekommt eine Zeile keinen Platz: dann nichts schreiben.
    if area.height == 0 || area.width == 0 {
        return;
    }
    let mut x = area.x;
    for (text, style, action) in segs {
        let w = Span::raw(text.as_str()).width() as u16;
        if x + w > area.right() {
            break;
        }
        if let Some(a) = action {
            app.buttons.push((Rect::new(x, area.y, w, 1), a));
        }
        f.buffer_mut().set_span(x, area.y, &Span::styled(text, style), w);
        x += w;
    }
}

// ---------------------------------------------------------------- Statuszeile

fn draw_status(f: &mut Frame, app: &mut App, area: Rect) {
    let dim = Style::new().fg(DIM);
    let white = Style::new().fg(Color::White);
    let gap = || ("  ".to_string(), Style::new(), None);
    // Der große Schalter wie bei einer VPN-App; Klick verbindet oder trennt.
    let (chip, chip_s) = match app.tor_live {
        Some(100) => (t!(" ● Verbunden ", " ● Connected ").to_string(), Style::new().fg(Color::Black).bg(VPN_C).bold()),
        Some(p) => (tf!(" ◐ Verbinde {p} % ", " ◐ Connecting {p}% "; p), Style::new().fg(Color::Black).bg(WARN).bold()),
        None if app.busy => (t!(" ⧗ Moment … ", " ⧗ Wait … ").to_string(), Style::new().fg(Color::Black).bg(WARN).bold()),
        None if app.reconnect_at.is_some() => {
            let secs = app.reconnect_at.map(|at| at.saturating_duration_since(std::time::Instant::now()).as_secs() + 1).unwrap_or(0);
            (tf!(" ⟳ Neu in {secs} s ", " ⟳ Retry in {secs} s "; secs), Style::new().fg(Color::Black).bg(WARN).bold())
        }
        None => (t!(" ○ Getrennt ", " ○ Disconnected ").to_string(), Style::new().fg(Color::White).bg(Color::Rgb(60, 66, 88)).bold()),
    };
    let mut segs: Vec<(String, Style, Option<Action>)> = vec![
        (" kaskade ".into(), Style::new().fg(Color::Black).bg(EXIT_C).bold(), None),
        (" ".into(), Style::new(), None),
        (chip, chip_s, Some(Action::ToggleConnect)),
        gap(),
    ];
    // Wo der Verkehr rauskommt: das echte Exit-Land, solange noch keins da ist die Auswahl.
    let exit_cc = app.circuit.get(2).and_then(|h| h.country.clone());
    match (app.tor_live, exit_cc) {
        (Some(100), Some(cc)) => {
            segs.push(("Exit ".into(), dim, None));
            segs.push((countries::name(&cc), Style::new().fg(EXIT_C).bold(), None));
        }
        _ => segs.push((worker::summary(&app.sel), dim, None)),
    }
    segs.push(gap());
    match &app.vpn_live {
        Some(v) => segs.push((
            format!("VPN ● {} ({})", v.country.unwrap_or("??").to_uppercase(), v.provider),
            Style::new().fg(VPN_C).bold(),
            None,
        )),
        None if app.tor_live.is_some() => segs.push((t!("⚠ ohne VPN", "⚠ no VPN").into(), Style::new().fg(WARN), None)),
        None if app.configs.is_empty() => segs.push((t!("kein VPN", "no VPN").into(), dim, None)),
        None if !app.is_root => segs.push((t!("VPN braucht sudo", "VPN needs sudo").into(), dim, None)),
        None => {
            let t = app.selected_vpn().map(|v| format!("VPN ○ {}", v.name)).unwrap_or(t!("ohne VPN", "no VPN").into());
            segs.push((t, dim, None));
        }
    }
    segs.push(gap());
    let socks_s = if app.tor_live == Some(100) { white } else { dim };
    segs.push((format!("SOCKS 127.0.0.1:{}", app.socks_port), socks_s, None));
    if app.settings.http_proxy && app.tor_live == Some(100) {
        segs.push((format!(" · HTTP :{}", app.http_port), socks_s, None));
    }
    if app.settings.bridges != BridgeMode::Off {
        segs.push(gap());
        segs.push((tf!("Bridge {}", "Bridge {}", app.settings.bridges.short()), Style::new().fg(ENTRY_C), None));
    }
    if let Some(at) = app.connected_at {
        segs.push(gap());
        segs.push((human_duration(at.elapsed().as_secs()), white, None));
    }
    if let (Some(t), Some(100)) = (&app.traffic, app.tor_live) {
        segs.push(gap());
        segs.push((format!("↓ {}/s ↑ {}/s", human_bytes(t.down), human_bytes(t.up)), dim, None));
    }
    // Über einem Rand: erklären, was geht. Sonst der Hilfe-Knopf.
    let grab = app.resize.map(|r| r.hit.split).or(app.hover_split);
    let (help, help_s) = match grab {
        Some(Splitter::Side) => {
            (t!(" ↔ ziehen: Breite ändern · Doppelklick: Standard ", " ↔ drag: change width · double-click: default ").to_string(), Style::new().fg(GRAB_C))
        }
        Some(_) => (t!(" ↕ ziehen: Höhe ändern · Doppelklick: Standard ", " ↕ drag: change height · double-click: default ").to_string(), Style::new().fg(GRAB_C)),
        None => (t!(" ? Hilfe ", " ? Help ").to_string(), dim),
    };
    let w = Span::raw(help.as_str()).width() as u16;
    let room = if area.width > 70 + w { area.width - w } else { area.width };
    segments(f, app, Rect { width: room, ..area }, segs);
    if room < area.width {
        let r = Rect::new(area.right() - w, area.y, w, 1);
        f.buffer_mut().set_span(r.x, r.y, &Span::styled(help, help_s), w);
        if grab.is_none() {
            app.buttons.push((r, Action::Help));
        }
    }
}

// ---------------------------------------------------------------- Karte

/// Platziert Beschriftungen ohne Überlappung.
struct Placer {
    bounds: Rect,
    taken: Vec<Rect>,
}

impl Placer {
    fn free(&self, r: Rect) -> bool {
        r.x >= self.bounds.x
            && r.y >= self.bounds.y
            && r.right() <= self.bounds.right()
            && r.bottom() <= self.bounds.bottom()
            && !self.taken.iter().any(|t| t.intersects(r))
    }

    /// Sucht neben (x, y) einen freien Platz für Text der Breite w.
    fn place(&mut self, x: u16, y: u16, w: u16) -> Option<(u16, u16)> {
        let (x, y, w) = (x as i32, y as i32, w as i32);
        let cands = [(1, 0), (-w - 1, 0), (1, -1), (1, 1), (-w - 1, -1), (-w - 1, 1), (1, -2), (1, 2), (-w / 2, -1), (-w / 2, 1)];
        for (dx, dy) in cands {
            let (cx, cy) = (x + dx, y + dy);
            if cx < 0 || cy < 0 {
                continue;
            }
            let r = Rect::new(cx as u16, cy as u16, w as u16, 1);
            if self.free(r) {
                self.taken.push(r);
                return Some((r.x, r.y));
            }
        }
        None
    }
}

/// Ein Abschnitt der Route als quadratischer Bogen in „visuellen“ Einheiten
/// (x = Zellen, y = halbe Zellen nach unten, damit Winkel auf dem Schirm stimmen).
#[derive(Clone, Debug)]
pub struct RouteArc {
    a: (f64, f64),
    b: (f64, f64),
    c: (f64, f64),
    pub color: Color,
}

/// Abbildung zwischen Grad und visuellen Einheiten für einen Kartenausschnitt.
#[derive(Clone, Copy)]
struct Proj {
    xb: [f64; 2],
    yb: [f64; 2],
    w: f64,
    h: f64,
}

impl Proj {
    fn new(xb: [f64; 2], yb: [f64; 2], area: Rect) -> Self {
        let w = (xb[1] - xb[0]) / (area.width.max(2) - 1) as f64;
        let h = (yb[1] - yb[0]) / (area.height.max(2) - 1) as f64;
        Proj { xb, yb, w, h }
    }
    fn to_v(self, lon: f64, lat: f64) -> (f64, f64) {
        ((lon - self.xb[0]) / self.w, (self.yb[1] - lat) / self.h * 2.0)
    }
    fn to_geo(self, v: (f64, f64)) -> (f64, f64) {
        (self.xb[0] + v.0 * self.w, self.yb[1] - v.1 / 2.0 * self.h)
    }
}

impl RouteArc {
    pub fn point(&self, t: f64) -> (f64, f64) {
        let u = 1.0 - t;
        (
            u * u * self.a.0 + 2.0 * u * t * self.c.0 + t * t * self.b.0,
            u * u * self.a.1 + 2.0 * u * t * self.c.1 + t * t * self.b.1,
        )
    }
    pub fn tangent(&self, t: f64) -> (f64, f64) {
        let u = 1.0 - t;
        (
            2.0 * u * (self.c.0 - self.a.0) + 2.0 * t * (self.b.0 - self.c.0),
            2.0 * u * (self.c.1 - self.a.1) + 2.0 * t * (self.b.1 - self.c.1),
        )
    }
    pub fn len(&self) -> f64 {
        ((self.b.0 - self.a.0).powi(2) + (self.b.1 - self.a.1).powi(2)).sqrt()
    }
    /// Stellen (0…1) für Richtungspfeile: einer in der Mitte, bei langen Bögen mehr.
    pub fn arrow_ts(&self) -> Vec<f64> {
        let n = ((self.len() / 28.0).floor() as usize).clamp(1, 3);
        (1..=n).map(|i| i as f64 / (n + 1) as f64).collect()
    }
}

/// Bögen für die Route. Jeder Bogen weicht nach links (in Fahrtrichtung) aus,
/// so liegen Hin- und Rückweg zwischen zwei Ländern auf verschiedenen Seiten.
pub fn route_arcs(route: &[(f64, f64, Color)], xb: [f64; 2], yb: [f64; 2], area: Rect) -> Vec<RouteArc> {
    let p = Proj::new(xb, yb, area);
    route
        .windows(2)
        .filter_map(|w| {
            let a = p.to_v(w[0].0, w[0].1);
            let b = p.to_v(w[1].0, w[1].1);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = (dx * dx + dy * dy).sqrt();
            if len < 1.0 {
                return None; // gleiches Land
            }
            // Links der Fahrtrichtung (y zeigt nach unten): (dy, -dx)
            let bend = 0.22 * len;
            let c = ((a.0 + b.0) / 2.0 + dy / len * bend, (a.1 + b.1) / 2.0 - dx / len * bend);
            Some(RouteArc { a, b, c, color: w[1].2 })
        })
        .collect()
}

/// Pfeil-Zeichen für eine Richtung in visuellen Einheiten (y nach unten).
pub fn arrow_glyph(dx: f64, dy: f64) -> &'static str {
    const G: [&str; 8] = ["→", "↗", "↑", "↖", "←", "↙", "↓", "↘"];
    let a = (-dy).atan2(dx);
    G[((a / std::f64::consts::FRAC_PI_4).round() as i32).rem_euclid(8) as usize]
}

fn draw_map(f: &mut Frame, app: &mut App, area: Rect) {
    let legend = Line::from(vec![
        Span::raw(" "),
        Span::styled("● Entry ", Style::new().fg(ENTRY_C)),
        Span::styled("● Middle ", Style::new().fg(MIDDLE_C)),
        Span::styled("● Exit ", Style::new().fg(EXIT_C)),
        Span::styled(t!("• Relays ", "• Relays "), Style::new().fg(FAINT)),
        Span::styled(t!("◆ Route ", "◆ Route "), Style::new().fg(Color::White)),
    ]);
    let legend_w = legend.width();
    let style_hint = tf!(" {} (m) · w Welt · 0 Europa ", " {} (m) · w world · 0 Europe ", app.marker.label());
    let mut b = block(t!("Karte", "Map")).title_bottom(legend);
    if area.width as usize >= legend_w + 14 + style_hint.chars().count() {
        b = b.title_bottom(Line::from(style_hint).fg(DIM).right_aligned());
    }
    let inner = b.inner(area);
    app.map_area = inner;
    if app.view_pending && inner.width > 2 {
        app.view = crate::app::View::europe(inner);
        app.view_pending = false;
    }
    app.view.clamp(inner);
    let app = &*app;
    let (xb, yb) = app.view.bounds(inner);

    // Route: VPN-Land → Guard → Middle → Exit
    let mut route: Vec<(f64, f64, Color)> = Vec::new();
    if let Some(c) = app.vpn_live.as_ref().and_then(|v| v.country).and_then(countries::by_code) {
        route.push((c.lon, c.lat, VPN_C));
    }
    let hop_roles = [Role::Entry, Role::Middle, Role::Exit];
    for (i, h) in app.circuit.iter().enumerate() {
        if let Some(c) = h.country.as_deref().and_then(countries::by_code) {
            let col = role_color(hop_roles[i.min(2)]);
            route.push((c.lon, c.lat, col));
        }
    }
    // Ein Pixel des Canvas-Rasters in Grad (hängt vom Zeichenstil ab).
    let (rx, ry) = match app.marker {
        crate::app::MarkerStyle::Braille => (2.0, 4.0),
        crate::app::MarkerStyle::HalfBlock => (1.0, 2.0),
        crate::app::MarkerStyle::Dot => (1.0, 1.0),
    };
    let px = (
        (xb[1] - xb[0]) / (inner.width.max(2) as f64 * rx - 1.0),
        (yb[1] - yb[0]) / (inner.height.max(2) as f64 * ry - 1.0),
    );
    let world = crate::geo::WorldMap { x_bounds: xb, y_bounds: yb, px, coast: COAST, border: BORDER };
    let arcs = route_arcs(&route, xb, yb, inner);
    let proj = Proj::new(xb, yb, inner);
    let arc_lines: Vec<(Vec<(f64, f64)>, Color)> = arcs
        .iter()
        .map(|a| {
            let n = (a.len() / 1.5).clamp(8.0, 80.0) as usize;
            ((0..=n).map(|i| proj.to_geo(a.point(i as f64 / n as f64))).collect(), a.color)
        })
        .collect();

    let canvas = Canvas::default()
        .block(b)
        .marker(app.marker.marker())
        .x_bounds(xb)
        .y_bounds(yb)
        .paint(move |ctx| {
            ctx.draw(&world);
            ctx.layer();
            // Route als Bögen, dick (2×2 Pixel) und auf den Ausschnitt zugeschnitten, damit auch
            // Hops außerhalb des Bildes eine Linie zum Rand bekommen.
            let (cxb, cyb) = ([xb[0], xb[1] - px.0 * 1.01], [yb[0], yb[1] - px.1 * 1.01]);
            for (pts, color) in &arc_lines {
                for w in pts.windows(2) {
                    let Some((a, b)) = crate::geo::clip(w[0], w[1], cxb, cyb) else { continue };
                    for (ox, oy) in [(0.0, 0.0), (px.0, 0.0), (0.0, px.1), (px.0, px.1)] {
                        ctx.draw(&GeoLine { x1: a.0 + ox, y1: a.1 + oy, x2: b.0 + ox, y2: b.1 + oy, color: *color });
                    }
                }
            }
        });
    f.render_widget(canvas, area);

    // Overlays direkt in den Puffer: so passen Hit-Test und Darstellung exakt zusammen.
    let buf = f.buffer_mut();
    let mut placer = Placer { bounds: inner, taken: Vec::new() };
    let hl = app.info_country();
    let cell = |cc: &str| countries::by_code(cc).and_then(|c| app.cell_of(c.lon, c.lat));

    // 1. Alle Relay-Länder als dezente Punkte, gewählte farbig.
    for cc in app.markers() {
        let Some((x, y)) = cell(cc) else { continue };
        let roles = app.sel.roles_of(cc);
        let (sym, style) = match roles.first() {
            Some(r) => ("●", Style::new().fg(role_color(*r)).bold()),
            None if app.sel.is_excluded(cc) => ("×", Style::new().fg(RED).bold()),
            None => ("•", Style::new().fg(FAINT)),
        };
        let style = if hl == Some(cc) { style.bg(Color::Rgb(60, 60, 80)) } else { style };
        buf.set_string(x, y, sym, style);
        if !roles.is_empty() || hl == Some(cc) || app.sel.is_excluded(cc) {
            placer.taken.push(Rect::new(x, y, 1, 1));
        }
    }

    // 2. Hop-Tags der Live-Route; gleiche Länder werden zusammengefasst ("G·M").
    let mut tags: Vec<(&str, Vec<&str>, Color)> = Vec::new();
    if let Some(cc) = app.vpn_live.as_ref().and_then(|v| v.country) {
        tags.push((cc, vec!["VPN"], VPN_C));
    }
    for (i, h) in app.circuit.iter().enumerate() {
        let Some(cc) = h.country.as_deref() else { continue };
        let t = ["G", "M", "E"].get(i).copied().unwrap_or("·");
        match tags.iter_mut().find(|(c, _, _)| *c == cc) {
            Some(e) => e.1.push(t),
            None => tags.push((cc, vec![t], role_color(hop_roles[i.min(2)]))),
        }
    }
    let mut offscreen: Vec<(String, f64, f64, Color)> = Vec::new();
    for (cc, parts, col) in &tags {
        let Some((x, y)) = cell(cc) else {
            if let Some(c) = countries::by_code(cc) {
                offscreen.push((format!("{} {}", parts.join("·"), cc.to_uppercase()), c.lon, c.lat, *col));
            }
            continue;
        };
        placer.taken.push(Rect::new(x, y, 1, 1));
        buf.set_string(x, y, "◆", Style::new().fg(*col).bold());
        let text = format!(" {} ", parts.join("·"));
        if let Some((lx, ly)) = placer.place(x, y, text.chars().count() as u16) {
            buf.set_string(lx, ly, &text, Style::new().fg(Color::Black).bg(*col).bold());
        }
    }
    // Hops außerhalb des Ausschnitts: Pfeil-Tag am Rand in ihrer Richtung.
    for (label, lon, lat, col) in offscreen {
        let cx = lon.clamp(xb[0], xb[1]);
        let cy = lat.clamp(yb[0], yb[1]);
        let fx = (cx - xb[0]) / (xb[1] - xb[0]);
        let fy = (yb[1] - cy) / (yb[1] - yb[0]);
        let arrow = match (lon < xb[0], lon > xb[1], lat > yb[1], lat < yb[0]) {
            (true, _, _, _) => "◀",
            (_, true, _, _) => "▶",
            (_, _, true, _) => "▲",
            _ => "▼",
        };
        let text = if arrow == "▶" { format!(" {label} {arrow}") } else { format!("{arrow} {label} ") };
        let w = text.chars().count() as u16;
        let x = inner.x + ((inner.width.saturating_sub(w)) as f64 * fx) as u16;
        let y = inner.y + ((inner.height.saturating_sub(1)) as f64 * fy) as u16;
        for dy in [0i32, -1, 1, -2, 2] {
            let yy = y as i32 + dy;
            if yy < inner.y as i32 || yy >= inner.bottom() as i32 {
                continue;
            }
            let r = Rect::new(x, yy as u16, w, 1);
            if placer.free(r) {
                placer.taken.push(r);
                buf.set_string(r.x, r.y, &text, Style::new().fg(Color::Black).bg(col).bold());
                break;
            }
        }
    }

    // 3. Ländercodes der gewählten Länder.
    for r in Role::ALL {
        for cc in app.sel.get(r) {
            if tags.iter().any(|t| t.0 == *cc) || app.sel.roles_of(cc).first() != Some(&r) {
                continue;
            }
            let Some((x, y)) = cell(cc) else { continue };
            let text = cc.to_uppercase();
            if let Some((lx, ly)) = placer.place(x, y, 2) {
                buf.set_string(lx, ly, &text, Style::new().fg(role_color(r)).bold());
            }
        }
    }

    // 4. Richtungspfeile auf den Bögen (nach den Hop-Tags, damit diese Vorrang haben).
    for arc in &arcs {
        for t in arc.arrow_ts() {
            for dt in [0.0, 0.06, -0.06, 0.12, -0.12] {
                let (vx, vy) = arc.point(t + dt);
                if vx < 0.0 || vy < 0.0 {
                    continue;
                }
                let r = Rect::new(inner.x + vx as u16, inner.y + (vy / 2.0) as u16, 1, 1);
                if placer.free(r) {
                    placer.taken.push(r);
                    let (dx, dy) = arc.tangent(t + dt);
                    buf.set_string(r.x, r.y, arrow_glyph(dx, dy), Style::new().fg(Color::Black).bg(arc.color).bold());
                    break;
                }
            }
        }
    }

    // 5. Voller Name nur für das Land unter dem Mauszeiger.
    if let Some(cc) = app.hover {
        if let Some((x, y)) = cell(cc) {
            let text = format!(" {} ", countries::name(cc));
            if let Some((lx, ly)) = placer.place(x, y, text.chars().count() as u16) {
                buf.set_string(lx, ly, &text, Style::new().fg(Color::Black).bg(HILITE).bold());
            }
        }
    }

    // 6. Ab Europa-Zoom: dezente Ländercodes neben allen Relay-Ländern, nur wo Platz ist.
    if (xb[1] - xb[0]) / inner.width.max(1) as f64 <= 0.8 {
        let markers = app.markers();
        let dots: Vec<(String, u16, u16)> =
            markers.iter().filter_map(|cc| cell(cc).map(|(x, y)| (cc.to_uppercase(), x, y))).collect();
        for (_, x, y) in &dots {
            placer.taken.push(Rect::new(*x, *y, 1, 1));
        }
        for (code, x, y) in dots {
            let r = Rect::new(x + 1, y, 2, 1);
            if placer.free(r) {
                placer.taken.push(r);
                buf.set_string(r.x, r.y, &code, Style::new().fg(FAINT));
            }
        }
    }
}

// ---------------------------------------------------------------- Seitenpanel

fn vpn_height(app: &App) -> u16 {
    if !app.vpn_usable() {
        1
    } else if app.vpn_expanded {
        app.layout.vpn.unwrap_or((app.provider_configs().len() as u16 + 4).min(12)).max(VPN_SMALL + 1)
    } else {
        VPN_SMALL
    }
}

/// Höhen im Seitenpanel: Profile, Tor-Rollen, Land, VPN. Tor-Rollen bekommt den Rest.
/// Reicht der Platz nicht, werden erst Land, dann Profile gekürzt und unter 3 Zeilen ausgeblendet.
fn side_heights(app: &App, height: u16) -> [u16; 4] {
    let mut left = height.saturating_sub(app.roles_min());
    let vpn_min = if app.vpn_usable() { VPN_SMALL } else { 1 };
    let vpn = vpn_height(app).min(left).max(vpn_min.min(left));
    left -= vpn;
    let want_prof = app.layout.profiles.unwrap_or(app.profiles.len().min(9) as u16 + 3);
    let prof = Some(want_prof.min(left)).filter(|h| *h >= PANE_MIN).unwrap_or(0);
    left -= prof;
    let land = Some(app.layout.land.unwrap_or(5).min(left)).filter(|h| *h >= PANE_MIN).unwrap_or(0);
    [prof, height.saturating_sub(prof + land + vpn), land, vpn]
}

fn draw_side(f: &mut Frame, app: &mut App, area: Rect) {
    let hs = side_heights(app, area.height);
    let areas: [Rect; 4] = Layout::vertical(hs.map(Constraint::Length)).areas(area);
    let panes = [Pane::Profiles, Pane::Roles, Pane::Land, Pane::Vpn];
    // Ränder zwischen benachbarten sichtbaren Kästen (die VPN-Zeile ohne sudo hat keinen Rahmen).
    let visible: Vec<usize> = (0..4).filter(|&i| hs[i] > 0).collect();
    for w in visible.windows(2) {
        let (i, j) = (w[0], w[1]);
        if panes[j] == Pane::Vpn && !app.vpn_usable() {
            continue;
        }
        app.splitters.push(SplitHit {
            rect: Rect::new(area.x + 1, areas[j].y - 1, area.width.saturating_sub(1), 2),
            split: Splitter::Panes(panes[i], panes[j]),
            a: hs[i],
            b: hs[j],
            spare: hs[1].saturating_sub(app.roles_min()),
        });
    }
    if hs[0] > 0 {
        draw_profiles(f, app, areas[0]);
    }
    draw_selection(f, app, areas[1]);
    if hs[2] > 0 {
        draw_info(f, app, areas[2]);
    }
    draw_vpn(f, app, areas[3]);
}

/// Knopf über den Titeltext eines Kastens (der Rest der Rahmenzeile bleibt zum Ziehen frei).
fn title_button(app: &mut App, area: Rect, title: &str, a: Action) {
    let w = (Span::raw(title).width() as u16 + 3).min(area.width);
    app.buttons.push((Rect::new(area.x, area.y, w, 1), a));
}

/// Länder eines Profils, in den Farben der Rollen: kurz genug für eine Zeile im Panel.
fn sel_spans(sel: &Selection, max_w: usize) -> Vec<Span<'static>> {
    if sel.is_empty() {
        return vec![Span::styled(t!("automatisch", "automatic"), Style::new().fg(DIM))];
    }
    let mut out = Vec::new();
    let mut w = 0;
    for r in Role::ALL {
        for cc in sel.get(r) {
            let t = if w == 0 { cc.to_uppercase() } else { format!(" {}", cc.to_uppercase()) };
            if w + t.len() > max_w {
                out.push(Span::styled("…", Style::new().fg(DIM)));
                return out;
            }
            w += t.len();
            out.push(Span::styled(t, Style::new().fg(role_color(r)).bold()));
        }
    }
    out
}

fn spans_width(spans: &[Span]) -> u16 {
    spans.iter().map(|s| s.width() as u16).sum()
}

fn draw_profiles(f: &mut Frame, app: &mut App, area: Rect) {
    let title = t!("Profile", "Profiles");
    let b = block(title).title(Line::from(" p ").fg(DIM).right_aligned());
    let inner = b.inner(area);
    f.render_widget(b, area);
    title_button(app, area, title, Action::OpenProfiles);
    app.buttons.push((Rect::new(area.right().saturating_sub(4), area.y, 3, 1), Action::OpenProfiles));
    if inner.height == 0 {
        return;
    }
    let active = app.active_profile();
    let rows = inner.height as usize;
    let n = app.profiles.len();
    // Letzte Zeile: „speichern“, oder „… weitere“, wenn nicht alle passen.
    let shown = if n < rows { n } else { rows - 1 };
    for i in 0..shown {
        let p = &app.profiles[i];
        let r = Rect::new(inner.x, inner.y + i as u16, inner.width, 1);
        let is_active = active == Some(i);
        let key = if i < 9 { (i + 1).to_string() } else { " ".into() };
        let right = sel_spans(&p.sel, 14);
        let rw = spans_width(&right);
        let name_w = r.width.saturating_sub(rw + 5) as usize;
        let name: String = p.name.chars().take(name_w).collect();
        let name_s = if is_active { Style::new().fg(VPN_C).bold() } else { Style::new().fg(Color::White) };
        let mut l = vec![
            Span::styled(format!("{key} "), Style::new().fg(MIDDLE_C).bold()),
            Span::styled(if is_active { "● " } else { "  " }, Style::new().fg(VPN_C)),
            Span::styled(name, name_s),
        ];
        let pad = r.width.saturating_sub(spans_width(&l) + rw);
        l.push(Span::raw(" ".repeat(pad as usize)));
        l.extend(right);
        f.render_widget(Paragraph::new(Line::from(l)), r);
        app.buttons.push((r, Action::LoadProfile(i)));
    }
    let r = Rect::new(inner.x, inner.y + shown as u16, inner.width, 1);
    let (t, a) = if shown < n {
        (tf!("… {} weitere  (p)", "… {} more  (p)", n - shown), Action::OpenProfiles)
    } else if n == 0 {
        (t!("+ Auswahl als Profil speichern", "+ Save selection as profile").to_string(), Action::OpenSaveProfile)
    } else {
        (t!("+ Auswahl speichern", "+ Save selection").to_string(), Action::OpenSaveProfile)
    };
    f.render_widget(Paragraph::new(Line::styled(t, Style::new().fg(DIM))), r);
    app.buttons.push((r, a));
}

fn draw_selection(f: &mut Frame, app: &mut App, area: Rect) {
    let b = block(t!("Tor-Rollen", "Tor roles")).title(Line::from(" a: auto ").fg(DIM).right_aligned());
    let inner = b.inner(area);
    f.render_widget(b, area);
    if inner.height == 0 {
        return;
    }
    let label_w = 1 + [t!("Nie", "Never"), t!("Auswahl", "Choice")].map(|l| l.chars().count()).into_iter().fold(7, usize::max) as u16;
    // Die letzten Zeilen bleiben frei: für „Nie“ (gesperrte Länder) und den Spielraum der Auswahl.
    let nie = !app.sel.exclude.is_empty();
    let spread = app.spread();
    let extra = (inner.height.saturating_sub(Role::ALL.len() as u16)).min(u16::from(nie) + u16::from(spread.is_some()));
    let bottom = inner.bottom().saturating_sub(extra);
    let mut y = inner.y;
    for r in Role::ALL {
        if y >= bottom {
            break;
        }
        f.buffer_mut().set_string(inner.x, y, r.label(), Style::new().fg(role_color(r)).bold());
        let mut x = inner.x + label_w;
        let ccs = app.sel.get(r).to_vec();
        if r == Role::Middle && !app.middle_supported {
            f.buffer_mut().set_string(x, y, t!("nicht unterstützt", "not supported"), Style::new().fg(DIM));
        } else if ccs.is_empty() {
            f.buffer_mut().set_string(x, y, t!("automatisch", "automatic"), Style::new().fg(DIM));
        }
        for (i, &cc) in ccs.iter().enumerate() {
            let chip = format!(" {} × ", cc.to_uppercase());
            let w = chip.chars().count() as u16;
            if x + w > inner.right() {
                if y + 1 >= bottom {
                    // Keine Zeile mehr frei: der Rest als „+n“.
                    let more = format!("+{}", ccs.len() - i);
                    if x + more.len() as u16 <= inner.right() {
                        f.buffer_mut().set_string(x, y, &more, Style::new().fg(role_color(r)).bold());
                    }
                    break;
                }
                y += 1;
                x = inner.x + label_w;
            }
            f.buffer_mut().set_string(x, y, &chip, Style::new().fg(Color::Black).bg(role_color(r)).bold());
            app.buttons.push((Rect::new(x, y, w, 1), Action::RemoveChip(r, cc)));
            x += w + 1;
        }
        if r == Role::Entry && app.settings.bridges != BridgeMode::Off && x < inner.right() {
            let t = if app.sel.entry.is_empty() { t!("Bridge", "Bridge") } else { t!(" (Bridge)", " (Bridge)") };
            let x = if app.sel.entry.is_empty() { inner.x + label_w } else { x };
            f.buffer_mut().set_stringn(x, y, t, (inner.right() - x) as usize, Style::new().fg(ENTRY_C));
        } else if let Some(rs) = spread.and_then(|s| s.get(r)).filter(|rs| rs.share < 1.0) {
            // Rechts, was übrig bleibt: passende Relays und ihr Anteil an Tors Kapazität.
            let used = if ccs.is_empty() { x + t!("automatisch", "automatic").chars().count() as u16 } else { x };
            let share = crate::spread::share(rs.share);
            let texts = [format!("{} · {share}", rs.relays), share];
            if let Some(t) = texts.iter().find(|t| used + 1 + t.chars().count() as u16 <= inner.right()) {
                f.buffer_mut().set_string(inner.right() - t.chars().count() as u16, y, t, Style::new().fg(FAINT));
            }
        }
        y += 1;
    }
    // Gesperrte Länder: eine Vorlage als ein Chip, sonst jedes Land. Die Zeile danach gehört dem Spielraum.
    let bottom = inner.bottom().saturating_sub(u16::from(spread.is_some() && y + 1 < inner.bottom()));
    if nie && y < bottom {
        f.buffer_mut().set_string(inner.x, y, t!("Nie", "Never"), Style::new().fg(RED).bold());
        let mut x = inner.x + label_w;
        let chips: Vec<(String, Action)> = match app.sel.preset_name() {
            Some(name) => vec![(format!(" {name} × "), Action::ClearExclude)],
            None => app.sel.exclude.iter().map(|cc| (format!(" {} × ", cc.to_uppercase()), Action::Unexclude(cc))).collect(),
        };
        let total = chips.len();
        for (i, (chip, a)) in chips.into_iter().enumerate() {
            let w = chip.chars().count() as u16;
            if x + w > inner.right() {
                if y + 1 >= bottom {
                    let more = format!("+{}", total - i);
                    if x + more.len() as u16 <= inner.right() {
                        f.buffer_mut().set_string(x, y, &more, Style::new().fg(RED).bold());
                    }
                    break;
                }
                y += 1;
                x = inner.x + label_w;
            }
            f.buffer_mut().set_string(x, y, &chip, Style::new().fg(Color::Black).bg(RED).bold());
            app.buttons.push((Rect::new(x, y, w, 1), a));
            x += w + 1;
        }
        y += 1;
    }
    if let Some(s) = spread.filter(|_| y < inner.bottom()) {
        draw_spread(f, &s, Rect::new(inner.x, y, inner.width, 1), label_w);
        y += 1;
    }
    let warns = app.warnings();
    let mut lines: Vec<Line> = warns
        .iter()
        .map(|w| Line::from(vec![Span::styled("⚠ ", Style::new().fg(WARN).bold()), Span::styled(w.clone(), Style::new().fg(WARN))]))
        .collect();
    if warns.is_empty() && !app.sel.is_empty() && app.vpn_live.is_none() && app.tor_live.is_some() {
        lines.push(Line::from(t!("Tor läuft ohne VPN direkt über deinen ISP.", "Tor runs without a VPN, directly via your ISP.")).fg(DIM));
    }
    if lines.is_empty() {
        lines.push(Line::from(t!("Land anklicken oder / suchen", "Click a country or / to search")).fg(DIM));
    }
    if y < inner.bottom() {
        let rest = Rect::new(inner.x, y, inner.width, inner.bottom() - y);
        f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), rest);
    }
}

/// „Auswahl ●●○○○ eng · 1 von 110 Wegen“: wie viele der normalen Tor-Wege zur Auswahl passen.
fn draw_spread(f: &mut Frame, s: &Spread, area: Rect, label_w: u16) {
    let level = usize::from(s.level());
    let c = match level {
        4.. => VPN_C,
        3 => FAINT,
        2 => WARN,
        _ => RED,
    };
    let mut l = vec![
        Span::styled(format!("{:<w$}", t!("Auswahl", "Choice"), w = label_w as usize), Style::new().fg(FAINT).bold()),
        Span::styled("●".repeat(level), Style::new().fg(c)),
        Span::styled("○".repeat(5 - level), Style::new().fg(DIM)),
    ];
    let label = Span::styled(format!(" {}", s.label()), Style::new().fg(c).bold());
    let odds = |sep: &str| Span::styled(format!("{sep}{}", s.odds()), Style::new().fg(FAINT));
    // Passt nicht beides, bleibt die Zahl: Wie eng es ist, sagen schon die Punkte.
    let free = area.width.saturating_sub(spans_width(&l));
    let texts = [vec![label.clone(), odds(" · ")], vec![odds(" ")], vec![label]];
    l.extend(texts.into_iter().find(|t| spans_width(t) <= free).unwrap_or_default());
    f.render_widget(Paragraph::new(Line::from(l)), area);
}

fn draw_info(f: &mut Frame, app: &mut App, area: Rect) {
    let b = block(t!("Land", "Country"));
    let dim = Style::new().fg(DIM);
    let lines: Vec<Line> = match app.info_country() {
        None => vec![
            Line::styled(t!("Land anklicken oder Tab", "Click a country or Tab"), dim),
            Line::styled(
                match &app.stats {
                    Some(s) => tf!("{} Relays in {} Ländern", "{} relays in {} countries", s.total, s.by_cc.len()),
                    None => no_relay_data().into(),
                },
                dim,
            ),
        ],
        Some(cc) => {
            let mut l1 = vec![Span::styled(format!("{} ({})", countries::name(cc), cc.to_uppercase()), Style::new().bold())];
            for r in app.sel.roles_of(cc) {
                l1.push(Span::styled(format!(" {}", r.label()), Style::new().fg(role_color(r)).bold()));
            }
            match app.counts(cc) {
                Some(c) => {
                    let cache = if app.stats.as_ref().is_some_and(|s| s.from_cache) { t!("  (Cache)", "  (cache)") } else { "" };
                    vec![
                        Line::from(l1),
                        Line::from(vec![
                            Span::styled(t!("Relays ", "Relays "), dim),
                            Span::raw(c.relays.to_string()),
                            Span::styled(t!("  Guards ", "  Guards "), dim),
                            Span::styled(c.guards.to_string(), Style::new().fg(ENTRY_C)),
                        ]),
                        Line::from(vec![
                            Span::styled(t!("Exits  ", "Exits  "), dim),
                            Span::styled(c.exits.to_string(), Style::new().fg(EXIT_C)),
                            match app.stats.as_ref().and_then(|s| s.exit_share(cc)).filter(|_| c.exit_bw > 0) {
                                Some(x) => Span::styled(tf!("  {} der Exit-Kapazität", "  {} of exit capacity", percent(x)), dim),
                                None => Span::raw(""),
                            },
                            Span::styled(cache, dim),
                        ]),
                    ]
                }
                None => vec![Line::from(l1), Line::styled(no_relay_data(), dim)],
            }
        }
    };
    let inner = b.inner(area);
    let used = lines.len() as u16;
    f.render_widget(Paragraph::new(lines).block(b), area);

    // Größer gezogen: die schnellsten Exit-Länder (Anteil an Tors Exit-Bandbreite), anklickbar.
    // Ohne Bandbreite (alter Cache): die mit den meisten Exits.
    let Some(st) = &app.stats else { return };
    let room = inner.height.saturating_sub(used + 2);
    if room == 0 {
        return;
    }
    let by_bw = st.exit_bw_total() > 0;
    let mut top: Vec<(&'static str, u64, u32)> = st
        .by_cc
        .iter()
        .map(|(cc, c)| (*cc, if by_bw { c.exit_bw } else { u64::from(c.exits) }, c.relays))
        .filter(|t| t.1 > 0)
        .collect();
    top.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)));
    let y0 = inner.y + used + 1;
    let head = if by_bw { t!("Schnellste Exit-Länder", "Fastest exit countries") } else { t!("Meiste Exits", "Most exits") };
    f.buffer_mut().set_stringn(inner.x, y0, head, inner.width as usize, dim.add_modifier(Modifier::BOLD));
    for (i, (cc, value, _)) in top.into_iter().take(room as usize).enumerate() {
        let r = Rect::new(inner.x, y0 + 1 + i as u16, inner.width, 1);
        let roles = app.sel.roles_of(cc);
        let mark = match roles.first() {
            Some(role) => Span::styled("● ", Style::new().fg(role_color(*role))),
            None if app.sel.is_excluded(cc) => Span::styled("× ", Style::new().fg(RED)),
            None => Span::raw("  "),
        };
        let num = if by_bw { percent(value as f64 / st.exit_bw_total() as f64) } else { value.to_string() };
        let num_w = num.chars().count() as u16;
        let name_w = (r.width as usize).saturating_sub(num_w as usize + 7);
        let name: String = countries::name(cc).chars().take(name_w).collect();
        let mut l = vec![
            mark,
            Span::styled(format!("{} ", cc.to_uppercase()), Style::new().fg(FAINT).bold()),
            Span::raw(name),
        ];
        let pad = r.width.saturating_sub(spans_width(&l) + num_w);
        l.push(Span::raw(" ".repeat(pad as usize)));
        l.push(Span::styled(num, Style::new().fg(EXIT_C)));
        f.render_widget(Paragraph::new(Line::from(l)), r);
        app.buttons.push((r, Action::ShowCountry(cc)));
    }
}

fn draw_vpn(f: &mut Frame, app: &mut App, area: Rect) {
    let dim = Style::new().fg(DIM);
    if app.configs.is_empty() {
        let l = Line::from(vec![
            Span::styled(" VPN: ", Style::new().fg(Color::White)),
            Span::styled(t!("nicht eingerichtet (README)", "not set up (README)"), dim),
        ]);
        f.render_widget(Paragraph::new(l), area);
        return;
    }
    if !app.is_root {
        let l = Line::styled(tf!(" VPN: braucht sudo ({} Configs)", " VPN: needs sudo ({} configs)", app.configs.len()), dim);
        f.render_widget(Paragraph::new(l), area);
        return;
    }
    let arrow = if app.vpn_expanded { "▾" } else { "▸" };
    let title = t!("VPN · nur für Tor", "VPN · Tor only");
    let b = block(title).title(Line::from(format!(" {arrow} v ")).fg(DIM).right_aligned());
    let inner = b.inner(area);
    f.render_widget(b, area);
    title_button(app, area, title, Action::ToggleVpn);
    app.buttons.push((Rect::new(area.right().saturating_sub(6), area.y, 5, 1), Action::ToggleVpn));

    let sel_name = app.selected_vpn().map(|v| format!("{}/{}", v.provider, v.name)).unwrap_or(t!("kein VPN", "no VPN").into());
    if !app.vpn_expanded {
        let (t, s) = match &app.vpn_live {
            Some(v) => (format!("● {}/{}", v.provider, v.name), Style::new().fg(VPN_C)),
            None => (tf!("○ aus · {sel_name}", "○ off · {sel_name}"; sel_name), dim),
        };
        segments(f, app, inner, vec![(t, s, Some(Action::ToggleVpn))]);
        return;
    }
    let mut rows: Vec<(String, Style, Option<Action>)> = Vec::new();
    let provider = app.provider().unwrap_or("–").to_string();
    let live = app.vpn_live.as_ref().map(|v| v.path.clone());
    let row_style = |selected: bool, is_live: bool| {
        let s = if is_live { Style::new().fg(VPN_C) } else { Style::new() };
        if selected {
            s.bg(Color::Rgb(45, 50, 70)).bold()
        } else {
            s
        }
    };
    let mark = if app.vpn_sel.is_none() { "▶" } else { " " };
    rows.push((tf!("{mark} Kein VPN", "{mark} No VPN"; mark), row_style(app.vpn_sel.is_none(), false), Some(Action::SelectVpn(None))));
    for i in app.provider_configs() {
        let c = &app.configs[i];
        let is_sel = app.vpn_sel == Some(i);
        let is_live = live.as_ref() == Some(&c.path);
        let mark = if is_sel { "▶" } else { " " };
        let cc = c.country.map(str::to_uppercase).unwrap_or("??".into());
        // OpenVPN und AmneziaWG mit Kennzeichen; WireGuard ist der Normalfall.
        let kind = c.kind.label().map(|k| format!(" · {k}")).unwrap_or_default();
        rows.push((
            format!("{mark} {cc} {}{kind}{}", c.name, if is_live { " ✓" } else { "" }),
            row_style(is_sel, is_live),
            Some(Action::SelectVpn(Some(i))),
        ));
    }
    let mut y = inner.y;
    if y < inner.bottom() {
        let p = if app.providers.len() > 1 { format!("‹ {provider} ›") } else { provider };
        segments(f, app, Rect::new(inner.x, y, inner.width, 1), vec![(p, Style::new().bold(), Some(Action::NextProvider))]);
        y += 1;
    }
    // Fenster um die Auswahl, falls die Liste länger als der Platz ist.
    let room = inner.bottom().saturating_sub(y) as usize;
    let sel_row = app.vpn_sel.and_then(|s| app.provider_configs().iter().position(|&i| i == s)).map(|p| p + 1).unwrap_or(0);
    let start = sel_row.saturating_sub(room.saturating_sub(1)).min(rows.len().saturating_sub(room));
    for (text, style, action) in rows.into_iter().skip(start).take(room) {
        let r = Rect::new(inner.x, y, inner.width, 1);
        f.buffer_mut().set_style(r, style);
        segments(f, app, r, vec![(text, style, action)]);
        if let Some(a) = action {
            // Ganze Zeile klickbar.
            app.buttons.push((r, a));
        }
        y += 1;
    }
}

// ---------------------------------------------------------------- Route, Buttons, Log

fn draw_route(f: &mut Frame, app: &mut App, area: Rect) {
    // Ergebnis des Geschwindigkeitstests im Titel: dort passt es immer hin.
    let title = match (&app.speed, app.speed_running) {
        (_, true) => t!("Route · Tempo misst …", "Route · measuring speed …").to_string(),
        (Some(Ok(sp)), _) => tf!("Route · {}", "Route · {}", mbit(sp.mbit)),
        _ => t!("Route", "Route").to_string(),
    };
    let keys = t!(" h: Details · n: neue Route · t: Tempo · i: prüfen ", " h: details · n: new route · t: speed · i: check ");
    let b = block(&title).title(Line::from(keys).fg(DIM).right_aligned());
    let inner = b.inner(area);
    f.render_widget(b, area);

    let build = |with_nicks: bool| -> Vec<Span<'static>> {
        let arrow = || Span::styled(" ➜ ", Style::new().fg(DIM));
        let mut l = vec![Span::styled(t!("Du", "You"), Style::new().bold()), arrow()];
        match &app.vpn_live {
            Some(v) => l.push(Span::styled(
                format!("VPN {} ({})", v.name, v.country.map(str::to_uppercase).unwrap_or("??".into())),
                Style::new().fg(VPN_C),
            )),
            None => l.push(Span::styled(t!("ISP (kein VPN)", "ISP (no VPN)"), Style::new().fg(DIM))),
        }
        if app.tor_live.is_none() && app.reconnect_at.is_some() {
            l.push(arrow());
            l.push(Span::styled(t!("Tor aus · verbinde gleich neu (d bricht ab)", "Tor off · reconnecting soon (d cancels)"), Style::new().fg(WARN)));
        } else if app.tor_live.is_none() {
            l.push(arrow());
            l.push(Span::styled(tf!("Tor aus · {}", "Tor off · {}", crate::worker::summary(&app.sel)), Style::new().fg(DIM)));
        } else if app.circuit.is_empty() {
            l.push(arrow());
            l.push(Span::styled(t!("Tor baut Route …", "Tor is building a route …"), Style::new().fg(WARN)));
        }
        for (i, h) in app.circuit.iter().enumerate() {
            let role = [Role::Entry, Role::Middle, Role::Exit][i.min(2)];
            let bridge = i == 0 && app.settings.bridges != BridgeMode::Off;
            let tag = if bridge { t!("Bridge", "Bridge") } else { [t!("Guard", "Guard"), "Middle", "Exit"][i.min(2)] };
            let cc = h.country.as_deref().map(str::to_uppercase).unwrap_or("??".into());
            l.push(arrow());
            let nick: String = h.nick.chars().take(14).collect();
            let text = if with_nicks { format!("{tag} {cc} {nick}") } else { format!("{tag} {cc}") };
            l.push(Span::styled(text, Style::new().fg(role_color(role))));
        }
        l
    };
    let full = build(true);
    let w: usize = full.iter().map(|s| s.width()).sum();
    let l1 = Line::from(if w <= inner.width as usize { full } else { build(false) });

    // Zeile 2: automatische Prüfung (über Tor? Exit-Land? Route passend?) + IP ohne Tor.
    let lvl_style = |l: Level| match l {
        Level::Ok => Style::new().fg(VPN_C),
        Level::Info => Style::new().fg(DIM),
        Level::Warn => Style::new().fg(WARN),
        Level::Err => Style::new().fg(Color::Red).bold(),
    };
    let mut l2 = vec![Span::styled(t!("Prüfung ", "Check "), Style::new().fg(DIM))];
    match app.exit_verdict() {
        Some((t, l)) => l2.push(Span::styled(t, lvl_style(l))),
        None if app.tor_live.is_none() => {
            l2.push(Span::styled(t!("– läuft nach dem Verbinden automatisch", "– runs automatically after connecting"), Style::new().fg(DIM)))
        }
        None => l2.push(Span::styled(t!("wartet auf Tor …", "waiting for Tor …"), Style::new().fg(DIM))),
    }
    if let Some((t, l)) = app.route_verdict() {
        l2.push(Span::styled(" · ", Style::new().fg(DIM)));
        l2.push(Span::styled(t, lvl_style(l)));
    }
    if let Some((t, ok)) = &app.ip_net {
        // Mit VPN gilt das VPN nur für Tor: Diese IP ist die direkte, die alle anderen Programme zeigen.
        let label = if app.vpn_live.is_some() { t!("   ohne Tor (direkt) ", "   without Tor (direct) ") } else { t!("   ohne Tor ", "   without Tor ") };
        l2.push(Span::styled(label, Style::new().fg(DIM)));
        l2.push(Span::styled(t.clone(), if *ok { Style::new().fg(Color::White) } else { Style::new().fg(Color::Red) }));
    }
    let l2 = Line::from(l2);
    f.render_widget(Paragraph::new(vec![l1, l2]), inner);
    // Klick auf die Route öffnet die Verbindungen.
    app.buttons.push((Rect { height: 1, ..inner }, Action::OpenCircuits));
}

fn draw_buttons(f: &mut Frame, app: &mut App, area: Rect) {
    let btn = |t: &str, c: Color| (format!(" {t} "), Style::new().fg(Color::Black).bg(c).bold());
    let mk = |(t, s): (String, Style), a| (t, s, Some(a));
    let mut list = Vec::new();
    if app.tor_live.is_some() || app.vpn_live.is_some() {
        list.push(mk(btn(t!("✕ Trennen d", "✕ Disconnect d"), RED), Action::Disconnect));
        if app.vpn_switch_pending() {
            list.push(mk(btn(t!("⇄ VPN wechseln c", "⇄ Switch VPN c"), VPN_C), Action::Connect));
        }
    } else {
        list.push(mk(btn(t!("⏻ Verbinden c", "⏻ Connect c"), VPN_C), Action::Connect));
    }
    list.push(mk(btn(t!("↻ Neue Route n", "↻ New route n"), EXIT_C), Action::NewRoute));
    list.push(mk(btn(t!("Prüfen i", "Check i"), ENTRY_C), Action::CheckIp));
    list.push(mk(btn(t!("★ Profile p", "★ Profiles p"), MIDDLE_C), Action::OpenProfiles));
    list.push(mk(btn(t!("Suchen /", "Search /"), FAINT), Action::OpenSearch));
    list.push(mk(btn("⚙ Extras o", Color::Rgb(120, 180, 200)), Action::OpenExtras));
    list.push(mk(btn(t!("Beenden q", "Quit q"), DIM), Action::Quit));
    list.push(mk(btn(t!("Hilfe ?", "Help ?"), DIM), Action::Help));
    let mut segs = Vec::new();
    for (i, b) in list.into_iter().enumerate() {
        if i > 0 {
            segs.push((" ".to_string(), Style::new(), None));
        }
        segs.push(b);
    }
    segments(f, app, area, segs);
}

fn draw_log(f: &mut Frame, app: &mut App, area: Rect) {
    let title = if app.log_expanded() { t!("Log · l: einklappen", "Log · l: collapse") } else { t!("Log · l: mehr", "Log · l: more") };
    let b = block(title);
    let inner = b.inner(area);
    title_button(app, area, title, Action::ToggleLog);
    let n = inner.height as usize;
    let lines: Vec<Line> = app.logs[app.logs.len().saturating_sub(n)..]
        .iter()
        .map(|(l, m)| {
            let (sym, c) = match l {
                Level::Info => ("·", Color::Gray),
                Level::Ok => ("✓", VPN_C),
                Level::Warn => ("!", WARN),
                Level::Err => ("✗", Color::Red),
            };
            Line::from(vec![Span::styled(format!("{sym} "), Style::new().fg(c).bold()), Span::raw(m.clone())])
        })
        .collect();
    f.render_widget(Paragraph::new(lines).block(b), area);
}

// ---------------------------------------------------------------- Popup & Hilfe

fn draw_popup(f: &mut Frame, app: &mut App) {
    let (Some(p), Some(r)) = (&app.popup, app.popup_rect()) else { return };
    let menu = app.menu(p.cc);
    let b = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(HILITE))
        .title(Span::styled(format!(" {} ({}) ", countries::name(p.cc), p.cc.to_uppercase()), Style::new().bold()));
    let inner = b.inner(r);
    f.render_widget(Clear, r);
    f.render_widget(b, r);
    let buf: &mut Buffer = f.buffer_mut();
    let head = match app.counts(p.cc) {
        Some(c) => tf!("{} Relays · {} Guards · {} Exits", "{} relays · {} guards · {} exits", c.relays, c.guards, c.exits),
        None => t!("Relay-Daten fehlen noch", "No relay data yet").into(),
    };
    buf.set_stringn(inner.x + 1, inner.y, head, inner.width.saturating_sub(1) as usize, Style::new().fg(DIM));
    for (i, e) in menu.iter().enumerate() {
        let y = inner.y + 1 + i as u16;
        if y >= inner.bottom() {
            break;
        }
        let cursor = i == p.cursor;
        let role_col = match e.item {
            crate::app::MenuItem::Role(r) => role_color(r),
            crate::app::MenuItem::Exclude => RED,
            _ => Color::White,
        };
        let base = if !e.enabled {
            Style::new().fg(DIM).add_modifier(Modifier::DIM)
        } else {
            Style::new().fg(role_col)
        };
        let base = if cursor { base.bg(Color::Rgb(55, 60, 85)).bold() } else { base };
        let row = Rect::new(inner.x, y, inner.width, 1);
        buf.set_style(row, base);
        let left = format!("{}{}{}", if cursor { "▶ " } else { "  " }, if e.checked { "✓ " } else { "  " }, e.label);
        buf.set_stringn(row.x, y, &left, row.width as usize, base);
        let dw = e.detail.chars().count() as u16;
        if dw + 1 < row.width && left.chars().count() as u16 + dw + 1 < row.width {
            buf.set_string(row.right() - dw - 1, y, &e.detail, base.fg(if e.enabled { DIM } else { WARN }));
        }
    }
}

// ---------------------------------------------------------------- Dialoge

/// Rechteck mittig im Frame.
fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let (w, h) = (w.min(area.width), h.min(area.height));
    Rect::new(area.x + (area.width - w) / 2, area.y + (area.height - h) / 2, w, h)
}

/// Rahmen zeichnen, Fläche merken (Klick daneben schließt) und Innenfläche zurückgeben.
fn dialog_frame(f: &mut Frame, app: &mut App, w: u16, h: u16, title: &str) -> Rect {
    let r = centered(f.area(), w, h);
    app.dialog_rect = r;
    let b = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(HILITE))
        .title(Span::styled(format!(" {title} "), Style::new().bold()))
        .title(Line::from(Span::styled(" ✕ ", Style::new().fg(DIM))).right_aligned());
    let inner = b.inner(r);
    f.render_widget(Clear, r);
    f.render_widget(b, r);
    app.dialog_buttons.push((Rect::new(r.right().saturating_sub(4), r.y, 3, 1), Action::DialogClose));
    inner
}

/// Eine Listenzeile: links Text, rechts optional mehr; ganze Zeile klickbar.
fn dialog_row(f: &mut Frame, app: &mut App, r: Rect, left: Vec<Span<'static>>, right: Vec<Span<'static>>, cursor: bool, a: Option<Action>) {
    let bg = if cursor { Style::new().bg(ROW_BG) } else { Style::new() };
    f.buffer_mut().set_style(r, bg);
    let mut l = vec![Span::styled(if cursor { "▶ " } else { "  " }, Style::new().fg(HILITE).bold())];
    l.extend(left);
    let lw = spans_width(&l);
    let rw = spans_width(&right);
    if lw + rw < r.width {
        l.push(Span::raw(" ".repeat((r.width - lw - rw) as usize)));
        l.extend(right);
    }
    let l: Vec<Span> = l.into_iter().map(|s| if cursor { s.patch_style(bg.add_modifier(Modifier::BOLD)) } else { s }).collect();
    f.render_widget(Paragraph::new(Line::from(l)), r);
    if let Some(a) = a {
        app.dialog_buttons.push((r, a));
    }
}

/// Zeile mit klickbaren Knöpfen (Text, Farbe, Aktion), linksbündig.
fn dialog_buttons(f: &mut Frame, app: &mut App, r: Rect, list: &[(&str, Color, Action)]) {
    let mut x = r.x;
    for (t, c, a) in list {
        let t = format!(" {t} ");
        let w = Span::raw(t.as_str()).width() as u16;
        if x + w > r.right() {
            break;
        }
        f.buffer_mut().set_span(x, r.y, &Span::styled(t, Style::new().fg(Color::Black).bg(*c).bold()), w);
        app.dialog_buttons.push((Rect::new(x, r.y, w, 1), *a));
        x += w + 2;
    }
}

/// „Entry CH · Exit DE,NL · VPN NL-FREE-12 · Bridges snowflake“
fn profile_summary(p: &store::Profile) -> String {
    let mut s = worker::summary(&p.sel);
    for part in [p.vpn.label(), p.extras_label()] {
        if !part.is_empty() {
            s.push_str(" · ");
            s.push_str(&part);
        }
    }
    s
}

fn draw_dialog(f: &mut Frame, app: &mut App) {
    match app.dialog.clone() {
        Some(Dialog::Profiles { cursor, confirm }) => draw_profiles_dialog(f, app, cursor, confirm),
        Some(Dialog::SaveProfile { name }) => draw_save_dialog(f, app, &name),
        Some(Dialog::Search { query, cursor }) => draw_search_dialog(f, app, &query, cursor),
        Some(Dialog::Extras { cursor }) => draw_extras_dialog(f, app, cursor),
        Some(Dialog::LaunchApp { cmd }) => draw_launch_dialog(f, app, &cmd),
        Some(Dialog::Circuits { history, cursor }) => draw_circuits_dialog(f, app, history, cursor),
        None => {}
    }
}

fn draw_extras_dialog(f: &mut Frame, app: &mut App, cursor: usize) {
    let rows = app.extra_rows();
    let inner = dialog_frame(f, app, 70, rows.len() as u16 + 8, "Extras");
    let dim = Style::new().fg(DIM);
    let mut y = inner.y;
    for (i, row) in rows.iter().enumerate() {
        // Trennlinie zwischen Knöpfen und Einstellungen.
        if i > 0 && row.item.is_setting() && !rows[i - 1].item.is_setting() {
            y += 1;
        }
        if y >= inner.bottom().saturating_sub(4) {
            break;
        }
        let r = Rect::new(inner.x, y, inner.width, 1);
        let (left, right) = if row.item.is_setting() {
            (
                vec![Span::styled(row.label.clone(), Style::new().fg(Color::White))],
                vec![Span::styled("‹ ", dim), Span::styled(row.value.clone(), if row.on { Style::new().fg(VPN_C) } else { dim }), Span::styled(" › ", dim)],
            )
        } else {
            let mut l = vec![Span::styled(row.label.clone(), Style::new().fg(EXIT_C))];
            if row.item == Extra::LaunchApp && !app.apps.is_empty() {
                l.push(Span::styled(tf!("  läuft: {}", "  running: {}", app.apps.join(", ")), Style::new().fg(VPN_C)));
            }
            (l, vec![Span::styled(format!("{} ", row.value), Style::new().fg(MIDDLE_C).bold())])
        };
        dialog_row(f, app, r, left, right, i == cursor, Some(Action::DialogPick(i)));
        y += 1;
    }
    if let Some(row) = rows.get(cursor) {
        let r = Rect::new(inner.x + 2, inner.bottom().saturating_sub(3), inner.width.saturating_sub(2), 2);
        f.render_widget(Paragraph::new(Line::styled(row.note.clone(), Style::new().fg(FAINT))).wrap(Wrap { trim: true }), r);
    }
    let foot = Rect::new(inner.x, inner.bottom() - 1, inner.width, 1);
    let keys = t!("↑↓ wählen · Enter/Klick: starten bzw. ändern · ←→ Wert · Esc", "↑↓ select · Enter/click: start or change · ←→ value · Esc");
    f.render_widget(Paragraph::new(Line::styled(keys, dim)), foot);
}

fn draw_launch_dialog(f: &mut Frame, app: &mut App, cmd: &str) {
    let inner = dialog_frame(f, app, 72, 12, t!("Programm über Tor starten", "Run a program over Tor"));
    let dim = Style::new().fg(DIM);
    let line = |y: u16| Rect::new(inner.x, inner.y + y, inner.width, 1);
    let field_w = inner.width.saturating_sub(10) as usize;
    let shown: String = {
        let n = cmd.chars().count();
        cmd.chars().skip(n.saturating_sub(field_w.saturating_sub(3))).collect()
    };
    let field = format!(" {shown}▏{}", " ".repeat(field_w.saturating_sub(shown.chars().count() + 2)));
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(t!("Befehl  ", "Command  "), Style::new().bold()),
            Span::styled(field, Style::new().fg(Color::White).bg(ROW_BG)),
        ])),
        line(0),
    );
    let text = vec![
        Line::styled(
            t!(
                "Eigenes Netz: TCP und DNS laufen über Tor, alles andere (UDP, IPv6) ist gesperrt.",
                "Own network: TCP and DNS go over Tor, everything else (UDP, IPv6) is blocked."
            ),
            dim,
        ),
        Line::styled(
            t!(
                "Startet als dein User, nicht als root. Ausgaben: /run/kaskade/apps.log",
                "Runs as your user, not as root. Output: /run/kaskade/apps.log"
            ),
            dim,
        ),
        Line::from(vec![
            Span::styled("⚠ ", Style::new().fg(WARN).bold()),
            Span::styled(
                t!(
                    "Läuft das Programm schon, öffnet es sich evtl. dort – ohne Tor.",
                    "If the program is already running, it may open there – without Tor."
                ),
                Style::new().fg(WARN),
            ),
        ]),
        Line::styled(t!("  Firefox mit eigenem Profil: firefox -P tor --no-remote", "  Firefox with its own profile: firefox -P tor --no-remote"), dim),
    ];
    f.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }), Rect::new(inner.x, inner.y + 2, inner.width, 5));
    let ok = if cmd.trim().is_empty() { DIM } else { VPN_C };
    dialog_buttons(
        f,
        app,
        line(inner.height - 1),
        &[(t!("Starten  Enter", "Start  Enter"), ok, Action::DialogPick(0)), (cancel_esc(), DIM, Action::DialogClose)],
    );
}

fn draw_profiles_dialog(f: &mut Frame, app: &mut App, cursor: usize, confirm: bool) {
    let n = app.profiles.len();
    let max_rows = f.area().height.saturating_sub(8).max(3) as usize;
    let rows = (n + 1).min(max_rows);
    let inner = dialog_frame(f, app, 74, rows as u16 + 6, t!("Profile", "Profiles"));
    let dim = Style::new().fg(DIM);
    let now = profile_summary(&app.snapshot(String::new()));
    f.render_widget(Paragraph::new(Line::from(vec![Span::styled(t!("Aktuell: ", "Current: "), dim), Span::raw(now)])), Rect { height: 1, ..inner });
    // Fenster um den Cursor, falls nicht alle Zeilen passen.
    let start = cursor.saturating_sub(rows.saturating_sub(1)).min((n + 1).saturating_sub(rows));
    let active = app.active_profile();
    for (row, i) in (start..=n).take(rows).enumerate() {
        let r = Rect::new(inner.x, inner.y + 2 + row as u16, inner.width, 1);
        if i == n {
            let l = vec![Span::styled(t!("+  Aktuelle Auswahl als Profil speichern …", "+  Save current selection as profile …"), Style::new().fg(VPN_C))];
            dialog_row(f, app, r, l, vec![], cursor == n, Some(Action::DialogPick(n)));
            continue;
        }
        let p = &app.profiles[i];
        let key = if i < 9 { format!("{} ", i + 1) } else { "  ".into() };
        let name_s = if active == Some(i) { Style::new().fg(VPN_C).bold() } else { Style::new().fg(Color::White).bold() };
        let name: String = p.name.chars().take(store::MAX_NAME).collect();
        let left = vec![
            Span::styled(key, Style::new().fg(MIDDLE_C).bold()),
            Span::styled(format!("{name:<w$}", w = store::MAX_NAME), name_s),
            Span::styled(format!(" {}", profile_summary(p)), dim),
        ];
        let right = if confirm && cursor == i {
            vec![Span::styled(t!(" löschen? Entf/✕ ", " delete? Del/✕ "), Style::new().fg(Color::Black).bg(RED).bold())]
        } else {
            vec![Span::styled(" ✕ ", dim)]
        };
        // Zeile lädt, das ✕ am Ende löscht (zweimal klicken).
        let xw = spans_width(&right);
        dialog_row(f, app, r, left, right, cursor == i, None);
        app.dialog_buttons.push((Rect { width: r.width - xw, ..r }, Action::DialogPick(i)));
        app.dialog_buttons.push((Rect::new(r.right() - xw, r.y, xw, 1), Action::DeleteProfile(i)));
    }
    let foot = Rect::new(inner.x, inner.bottom() - 1, inner.width, 1);
    if confirm && cursor < n {
        let n = &app.profiles[cursor].name;
        let t = tf!(
            "„{n}“ löschen? Noch einmal Entf oder ✕, sonst andere Taste.",
            "Delete “{n}”? Del or ✕ once more, or any other key."; n
        );
        f.render_widget(Paragraph::new(Line::styled(t, Style::new().fg(RED).bold())), foot);
    } else {
        let t = t!("Enter/Klick: laden + verbinden · s: speichern · Entf: löschen · Esc", "Enter/click: load + connect · s: save · Del: delete · Esc");
        f.render_widget(Paragraph::new(Line::styled(t, dim)), foot);
    }
}

fn draw_save_dialog(f: &mut Frame, app: &mut App, name: &str) {
    let clean = store::clean_name(name);
    let existing = app.profiles.iter().find(|p| !clean.is_empty() && p.name.eq_ignore_ascii_case(&clean)).map(|p| p.name.clone());
    let inner = dialog_frame(f, app, 62, 10, t!("Profil speichern", "Save profile"));
    let dim = Style::new().fg(DIM);
    let line = |y: u16| Rect::new(inner.x, inner.y + y, inner.width, 1);
    let labels = [t!("Name", "Name"), t!("Länder", "Countries"), "VPN", "Extras"];
    let w = labels.map(|l| l.chars().count()).into_iter().fold(0, usize::max) + 2;
    let label = |i: usize| Span::styled(format!("{:<w$}", labels[i]), dim);
    let field_w = store::MAX_NAME + 2;
    let field = format!(" {name}▏{}", " ".repeat(field_w.saturating_sub(name.chars().count() + 2)));
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(format!("{:<w$}", labels[0]), Style::new().bold()),
            Span::styled(field, Style::new().fg(Color::White).bg(ROW_BG)),
        ])),
        line(0),
    );
    f.render_widget(Paragraph::new(Line::from(vec![label(1), Span::raw(worker::summary(&app.sel))])), line(2));
    let vpn = match app.vpn_choice() {
        VpnChoice::Keep => t!("wird nicht festgelegt", "not set").to_string(),
        VpnChoice::Off => t!("ohne VPN", "no VPN").into(),
        VpnChoice::Server(s) => s,
    };
    f.render_widget(Paragraph::new(Line::from(vec![label(2), Span::raw(vpn)])), line(3));
    let extras = match app.snapshot(String::new()).extras_label() {
        e if e.is_empty() => t!("Bridges aus, kein Routen-Timer", "bridges off, no route timer").to_string(),
        e => e,
    };
    f.render_widget(Paragraph::new(Line::from(vec![label(3), Span::raw(extras)])), line(4));
    if let Some(e) = existing {
        f.render_widget(Paragraph::new(Line::styled(tf!("⚠ ersetzt das Profil „{e}“", "⚠ replaces the profile “{e}”"; e), Style::new().fg(WARN))), line(5));
    }
    let ok = if clean.is_empty() { DIM } else { VPN_C };
    dialog_buttons(f, app, line(7), &[(t!("Speichern  Enter", "Save  Enter"), ok, Action::DialogPick(0)), (cancel_esc(), DIM, Action::DialogClose)]);
}

fn draw_search_dialog(f: &mut Frame, app: &mut App, query: &str, cursor: usize) {
    let hits = app.search(query);
    let inner = dialog_frame(f, app, 64, 14, t!("Land suchen", "Find a country"));
    let dim = Style::new().fg(DIM);
    let field = format!(" {query}▏{}", " ".repeat(40usize.saturating_sub(query.chars().count() + 2)));
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(t!("Land  ", "Country  "), Style::new().bold()),
            Span::styled(field, Style::new().fg(Color::White).bg(ROW_BG)),
        ])),
        Rect { height: 1, ..inner },
    );
    if hits.is_empty() {
        let t = tf!(
            "Kein Land passt zu „{query}“ – Name (deutsch oder englisch) oder ISO-Code, z. B. ch.",
            "No country matches “{query}” – name (English or German) or ISO code, e.g. ch."; query
        );
        f.render_widget(Paragraph::new(Line::styled(t, Style::new().fg(WARN))).wrap(Wrap { trim: true }), Rect::new(inner.x, inner.y + 2, inner.width, 2));
    }
    for (i, cc) in hits.iter().enumerate() {
        let y = inner.y + 2 + i as u16;
        if y >= inner.bottom() - 1 {
            break;
        }
        let r = Rect::new(inner.x, y, inner.width, 1);
        let mut left = vec![
            Span::styled(format!("{}  ", cc.to_uppercase()), Style::new().fg(FAINT).bold()),
            Span::styled(countries::name(cc), Style::new().fg(Color::White)),
        ];
        for role in app.sel.roles_of(cc) {
            left.push(Span::styled(format!(" {}", role.label()), Style::new().fg(role_color(role)).bold()));
        }
        let right = match app.counts(cc) {
            Some(c) => vec![
                Span::styled(tf!("{} Relays", "{} relays", c.relays), dim),
                Span::styled(" · ", dim),
                Span::styled(tf!("{} Exits", "{} exits", c.exits), if c.exits > 0 { Style::new().fg(EXIT_C) } else { Style::new().fg(WARN) }),
            ],
            None => vec![],
        };
        dialog_row(f, app, r, left, right, i == cursor, Some(Action::DialogPick(i)));
    }
    let foot = Rect::new(inner.x, inner.bottom() - 1, inner.width, 1);
    let keys = t!("↑↓ wählen · Enter: Rolle wählen (Exit vorausgewählt) · Esc", "↑↓ select · Enter: choose a role (exit preselected) · Esc");
    f.render_widget(Paragraph::new(Line::styled(keys, dim)), foot);
}

// ---------------------------------------------------------------- Hilfe

fn help_lines(port: u16, http: Option<u16>) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = HELP.iter().map(|(k, d)| (k.get().into(), d.get().into())).collect();
    v.push(("Firefox".into(), tf!("SOCKS5 127.0.0.1:{port}, „DNS über SOCKS“ an", "SOCKS5 127.0.0.1:{port}, “Proxy DNS via SOCKS” on"; port)));
    v.push(("curl".into(), format!("curl --socks5-hostname 127.0.0.1:{port} URL")));
    if let Some(h) = http {
        v.push((t!("HTTP-Proxy", "HTTP proxy").into(), tf!("http_proxy=http://127.0.0.1:{h} (z. B. apt, git)", "http_proxy=http://127.0.0.1:{h} (e.g. apt, git)"; h)));
    }
    v
}

/// Tasten und Klicks: links, was man tut, rechts, was geschieht. Ohne rechte Seite eine Überschrift.
const HELP: &[(Text, Text)] = &[
    (tr!("Verbinden", "Connect"), tr!("", "")),
    (
        tr!("c  d", "c  d"),
        tr!("verbinden (oder VPN-Wechsel übernehmen) / trennen", "connect (or apply a VPN switch) / disconnect"),
    ),
    (
        tr!("1–9  p", "1–9  p"),
        tr!("Profil laden / Profile verwalten, speichern", "load a profile / manage, save profiles"),
    ),
    (
        tr!("/", "/"),
        tr!("Land suchen: Name oder Code (z. B. schweiz, ch)", "find a country: name or code (e.g. switzerland, ch)"),
    ),
    (
        tr!("n  i  h", "n  i  h"),
        tr!("neue Route / Exit + IP prüfen / Circuits, Relays", "new route / check exit + IP / circuits, relays"),
    ),
    (
        tr!("s  v", "s  v"),
        tr!("VPN-Server wechseln (auch „ohne VPN“) / Liste", "switch VPN server (also “no VPN”) / list"),
    ),
    (
        tr!("o  b r t", "o  b r t"),
        tr!("Extras / Tor Browser, Programm über Tor, Tempo", "extras / Tor Browser, program over Tor, speed"),
    ),
    (tr!("Karte", "Map"), tr!("", "")),
    (
        tr!("Klick auf Land", "Click a country"),
        tr!("Menü: Entry e, Middle m, Exit x, Nie n, Weg r", "menu: entry e, middle m, exit x, never n, remove r"),
    ),
    (
        tr!("Klick auf Chip", "Click a chip"),
        tr!("Land aus der Rolle entfernen", "remove the country from that role"),
    ),
    (
        tr!("Ziehen / Scrollrad", "Drag / scroll wheel"),
        tr!("Karte verschieben / zoomen", "move / zoom the map"),
    ),
    (
        tr!("Tab  Enter", "Tab  Enter"),
        tr!("nächstes Relay-Land / sein Rollen-Menü", "next relay country / its role menu"),
    ),
    (
        tr!("Entf  a", "Del  a"),
        tr!("Land aus allen Rollen / alles automatisch", "country out of all roles / all automatic"),
    ),
    (
        tr!("Pfeile + - 0 w", "Arrows + - 0 w"),
        tr!("verschieben, zoomen, Europa, Welt", "move, zoom, Europe, world"),
    ),
    (
        tr!("Ränder ziehen", "Drag borders"),
        tr!("Bereiche größer/kleiner, Doppelklick: Standard", "panes bigger/smaller, double-click: default"),
    ),
    (
        tr!("Auswahl ●●○○○", "Choice ●●○○○"),
        tr!("wie viele von Tors Wegen noch passen: ● = eng", "how many of Tor's routes still fit: ● = narrow"),
    ),
    (
        tr!("m  l  q", "m  l  q"),
        tr!("Kartenstil, Log, Beenden", "map style, log, quit"),
    ),
    (tr!("Proxy nutzen", "Using the proxy"), tr!("", "")),
];

fn draw_help(f: &mut Frame, port: u16, http: Option<u16>) {
    let lines_src = help_lines(port, http);
    let r = centered(f.area(), 74, lines_src.len() as u16 + 3);
    let lines: Vec<Line> = lines_src
        .into_iter()
        .map(|(k, v)| {
            if v.is_empty() {
                Line::styled(k, Style::new().fg(EXIT_C).bold())
            } else {
                Line::from(vec![Span::styled(format!("  {k:<20}"), Style::new().fg(MIDDLE_C)), Span::raw(v)])
            }
        })
        .chain(std::iter::once(Line::styled(t!("Beliebige Taste oder Klick schließt.", "Any key or click closes."), Style::new().fg(DIM))))
        .collect();
    f.render_widget(Clear, r);
    f.render_widget(Paragraph::new(lines).block(block(t!("Hilfe", "Help"))), r);
}

// ---------------------------------------------------------------- Verbindungen

/// „12 s“, „4 Min.“, „1 Std. 5 Min.“
fn short_duration(secs: u64) -> String {
    match secs {
        0..=59 => format!("{secs} s"),
        60..=3599 => tf!("{} Min.", "{} min", secs / 60),
        _ => tf!("{} Std. {} Min.", "{} h {} min", secs / 3600, secs / 60 % 60),
    }
}

/// Anteil eines Relays am gesamten Konsens-Gewicht: „0,21 %“.
fn weight_share(bw: u32, total: u64) -> Option<String> {
    if total == 0 || bw == 0 {
        return None;
    }
    let pct = bw as f64 / total as f64 * 100.0;
    let sp = crate::i18n::percent_space();
    Some(if pct < 0.01 { format!("<{}{sp}%", crate::i18n::decimal(0.01, 2)) } else { format!("{}{sp}%", crate::i18n::decimal(pct, 2)) })
}

/// Fingerprint in Vierergruppen, wie Relay Search ihn zeigt.
fn fp_groups(fp: &str) -> String {
    fp.as_bytes().chunks(4).map(String::from_utf8_lossy).collect::<Vec<_>>().join(" ")
}

/// Kürzt auf `w` Zeichen, mit „…“ am Ende.
fn ellipsize(s: &str, w: usize) -> String {
    if s.chars().count() <= w {
        return s.to_string();
    }
    let mut out: String = s.chars().take(w.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Rolle eines Hops nach seiner Lage im Circuit (vierstufige Circuits haben zwei Middles).
fn hop_role(i: usize, n: usize) -> Role {
    if i == 0 {
        Role::Entry
    } else if i + 1 == n {
        Role::Exit
    } else {
        Role::Middle
    }
}

/// „DE nick ➜ NL nick ➜ SE nick“ in den Farben der Rollen.
fn route_spans(hops: &[(Option<&str>, &str)], nick_w: usize) -> Vec<Span<'static>> {
    let mut v = Vec::new();
    for (i, (cc, nick)) in hops.iter().enumerate() {
        if i > 0 {
            v.push(Span::styled(" ➜ ", Style::new().fg(DIM)));
        }
        let cc = cc.map(str::to_uppercase).unwrap_or("??".into());
        let nick: String = nick.chars().take(nick_w).collect();
        v.push(Span::styled(format!("{cc} {nick}"), Style::new().fg(role_color(hop_role(i, hops.len())))));
    }
    v
}

/// Zeile mit Text links und rechts, ohne Cursor-Spalte.
fn spread(left: Vec<Span<'static>>, right: Vec<Span<'static>>, width: u16) -> Line<'static> {
    let (lw, rw) = (spans_width(&left), spans_width(&right));
    let mut l = left;
    if lw + rw < width {
        l.push(Span::raw(" ".repeat((width - lw - rw) as usize)));
        l.extend(right);
    }
    Line::from(l)
}

fn draw_circuits_dialog(f: &mut Frame, app: &mut App, history: bool, cursor: usize) {
    let area = f.area();
    // So hoch wie der Inhalt (beide Reiter gleich, damit nichts springt), höchstens fast das Fenster.
    let now_rows = app.insight.as_ref().map_or(1, |d| {
        let list: usize = d.circuits.iter().map(|c| 1 + usize::from(!c.streams.is_empty())).sum();
        list + 2 + 3 * d.circuits.iter().map(|c| c.hops.len()).max().unwrap_or(3)
    });
    let rows = now_rows.max(app.routes.len().max(1) + 2) as u16;
    let h = (rows + 6).max(14).min(area.height.saturating_sub(2).min(36));
    let inner = dialog_frame(f, app, area.width.saturating_sub(4).min(104), h, t!("Verbindungen", "Connections"));
    if inner.height < 6 {
        return;
    }
    let dim = Style::new().fg(DIM);
    let mut tabs: Vec<Span<'static>> = Vec::new();
    let mut x = inner.x;
    for (label, which) in [(t!("Jetzt", "Now"), false), (t!("Verlauf", "History"), true)] {
        let text = format!(" {label} ");
        let w = Span::raw(text.as_str()).width() as u16;
        let style = if which == history { Style::new().fg(Color::Black).bg(HILITE).bold() } else { Style::new().fg(FAINT) };
        tabs.push(Span::styled(text, style));
        tabs.push(Span::raw(" "));
        app.dialog_buttons.push((Rect::new(x, inner.y, w, 1), Action::CircuitsTab(which)));
        x += w + 1;
    }
    let summary = if history {
        tf!("{} Routen in dieser Sitzung", "{} routes this session", app.routes.len())
    } else {
        match &app.insight {
            Some(d) => {
                let n: usize = d.circuits.iter().map(|c| c.stream_count()).sum();
                let mut s = tf!("{} Circuits · {n} Verbindungen", "{} circuits · {n} connections", d.circuits.len(); n);
                if d.waiting > 0 {
                    s.push_str(&tf!(" · {} warten", " · {} waiting", d.waiting));
                }
                s
            }
            None => String::new(),
        }
    };
    f.render_widget(Paragraph::new(spread(tabs, vec![Span::styled(format!("{summary} "), dim)], inner.width)), Rect { height: 1, ..inner });

    let body = Rect::new(inner.x, inner.y + 2, inner.width, inner.height.saturating_sub(3));
    if history {
        draw_route_history(f, app, body, cursor);
    } else {
        draw_circuits_now(f, app, body, cursor);
    }
    let keys = if history {
        t!("↑↓ blättern · Tab: jetzt · Esc", "↑↓ scroll · Tab: now · Esc")
    } else {
        t!("↑↓ Circuit wählen · Tab: Verlauf · n: neue Route · Esc", "↑↓ pick a circuit · Tab: history · n: new route · Esc")
    };
    f.render_widget(Paragraph::new(Line::styled(keys, dim)), Rect::new(inner.x, inner.bottom() - 1, inner.width, 1));
}

fn draw_circuits_now(f: &mut Frame, app: &mut App, body: Rect, cursor: usize) {
    let dim = Style::new().fg(DIM);
    let msg = |f: &mut Frame, text: &str| f.render_widget(Paragraph::new(Line::styled(text.to_string(), dim)).wrap(Wrap { trim: true }), body);
    if app.tor_live.is_none() {
        return msg(f, t!("Tor läuft nicht – erst verbinden (c).", "Tor is not running – connect first (c)."));
    }
    let Some(data) = app.insight.clone() else {
        return msg(f, t!("Frage Tor …", "Asking Tor …"));
    };
    if data.circuits.is_empty() {
        return msg(f, t!("Noch kein fertiger Circuit – Tor baut gerade welche.", "No circuit ready yet – Tor is building some."));
    }
    let cursor = cursor.min(data.circuits.len() - 1);
    let bridges = app.settings.bridges != BridgeMode::Off;
    let total_bw = app.stats.as_ref().map_or(0, |s| s.bw_total());

    // Oben je Circuit eine Zeile, darunter seine Ziele. Nach einer Leerzeile die Relays des
    // gewählten Circuits: je nach Platz 3, 2 oder 1 Zeile pro Relay, die Liste behält mindestens 3.
    let mut rows: Vec<(usize, bool)> = Vec::new();
    for (i, c) in data.circuits.iter().enumerate() {
        rows.push((i, false));
        if !c.streams.is_empty() {
            rows.push((i, true));
        }
    }
    let sel = &data.circuits[cursor];
    let n_hops = sel.hops.len() as u16;
    let keep = rows.len().min(3) as u16;
    let per_hop = (1..=3).rev().find(|p| keep + 2 + n_hops * p <= body.height).unwrap_or(1);
    let details_h = (1 + n_hops * per_hop).min(body.height.saturating_sub(2));
    let list_h = rows.len().min(body.height.saturating_sub(details_h + 1) as usize);
    let cur_row = rows.iter().position(|&(i, s)| i == cursor && !s).unwrap_or(0);
    let start = (cur_row + 2).saturating_sub(list_h).min(rows.len().saturating_sub(list_h));
    for (k, &(i, targets)) in rows.iter().skip(start).take(list_h).enumerate() {
        let r = Rect::new(body.x, body.y + k as u16, body.width, 1);
        let c = &data.circuits[i];
        if targets {
            let mut text = String::new();
            if let Some(iso) = &c.isolation {
                text.push_str(iso);
                text.push_str(" → ");
            }
            let list: Vec<String> = c.streams.iter().map(|(t, n)| if *n > 1 { format!("{t} ×{n}") } else { t.clone() }).collect();
            text.push_str(&list.join(" · "));
            let text = ellipsize(&text, r.width.saturating_sub(9) as usize);
            f.render_widget(Paragraph::new(Line::from(vec![Span::raw("         "), Span::styled(text, Style::new().fg(FAINT))])), r);
            app.dialog_buttons.push((r, Action::DialogPick(i)));
            continue;
        }
        let hops: Vec<(Option<&str>, &str)> = c.hops.iter().map(|h| (data.relays.get(&h.fp).and_then(|r| r.cc), h.nick.as_str())).collect();
        let mut left = vec![Span::styled(format!("#{:<6}", c.id), dim)];
        left.extend(route_spans(&hops, 12));
        if c.conflux {
            left.push(Span::styled(" ⇉", dim));
        }
        let age = c.created.map(|t| short_duration(data.at.saturating_sub(t))).unwrap_or_default();
        let n = c.stream_count();
        let used = if n == 0 { "–".to_string() } else { tf!("{n} Verb.", "{n} conn."; n) };
        let right = vec![
            Span::styled(format!("{age:>10}  "), dim),
            Span::styled(format!("{used:>9} "), if n > 0 { Style::new().fg(VPN_C) } else { dim }),
        ];
        dialog_row(f, app, r, left, right, i == cursor, Some(Action::DialogPick(i)));
    }

    let mut y = body.y + list_h as u16 + 1;
    let head = tf!("── Relays in #{} ", "── Relays in #{} ", sel.id);
    let fill = (body.width as usize).saturating_sub(head.chars().count());
    f.render_widget(Paragraph::new(Line::styled(format!("{head}{}", "─".repeat(fill)), dim)), Rect::new(body.x, y, body.width, 1));
    y += 1;
    let tag_w = [t!("Bridge", "Bridge"), t!("Guard", "Guard")].map(|t| t.chars().count()).into_iter().fold(6, usize::max) + 1;
    for (i, h) in sel.hops.iter().enumerate() {
        if y + per_hop > body.bottom() {
            break;
        }
        let info = data.relays.get(&h.fp);
        let role = hop_role(i, sel.hops.len());
        let tag = match role {
            Role::Entry if bridges => t!("Bridge", "Bridge"),
            Role::Entry => t!("Guard", "Guard"),
            Role::Middle => "Middle",
            Role::Exit => "Exit",
        };
        let color = role_color(role);
        let cc = info.and_then(|r| r.cc).map(str::to_uppercase).unwrap_or("??".into());
        let nick = info.map(|r| r.nick.as_str()).filter(|n| !n.is_empty()).unwrap_or(&h.nick).to_string();
        let mut left = vec![
            Span::styled(format!("  {tag:<tag_w$}"), Style::new().fg(color).bold()),
            Span::styled(format!("{cc}  "), Style::new().fg(color)),
            Span::styled(nick, Style::new().fg(Color::White).bold()),
        ];
        if let Some(ip) = info.and_then(|r| r.ip.clone()) {
            left.push(Span::styled(format!("  {ip}"), dim));
        }
        let mut right = Vec::new();
        if let Some(share) = info.and_then(|r| weight_share(r.bw, total_bw)) {
            right.push(Span::styled(tf!("{share} des Netzes", "{share} of the network"; share), dim));
        }
        if let Some(n) = info.map(|r| r.family).filter(|&n| n > 1) {
            right.push(Span::styled(tf!(" · Familie: {n} Relays ", " · family: {n} relays "; n), dim));
        } else if !right.is_empty() {
            right.push(Span::raw(" "));
        }
        f.render_widget(Paragraph::new(spread(left, right, body.width)), Rect::new(body.x, y, body.width, 1));
        if per_hop >= 2 {
            let mut text = match info {
                Some(r) if !r.flags.is_empty() => r.flags.join(" "),
                _ if role == Role::Entry && bridges => t!("Bridge – steht nicht im öffentlichen Konsens", "bridge – not in the public consensus").into(),
                _ => t!("keine Konsens-Daten", "no consensus data").into(),
            };
            if let Some(v) = info.and_then(|r| r.version.as_ref()) {
                text.push_str(&format!("  ·  {v}"));
            }
            if role == Role::Exit {
                if let Some(p) = info.and_then(|r| r.ports.as_ref()) {
                    text.push_str(&tf!("  ·  Ports: {p}", "  ·  ports: {p}"; p));
                }
            }
            let text = ellipsize(&text, body.width.saturating_sub(11) as usize);
            f.render_widget(Paragraph::new(Line::styled(format!("           {text}"), Style::new().fg(FAINT))), Rect::new(body.x, y + 1, body.width, 1));
        }
        if per_hop >= 3 {
            f.render_widget(Paragraph::new(Line::styled(format!("           {}", fp_groups(&h.fp)), dim)), Rect::new(body.x, y + 2, body.width, 1));
        }
        y += per_hop;
    }
}

fn draw_route_history(f: &mut Frame, app: &mut App, body: Rect, cursor: usize) {
    let dim = Style::new().fg(DIM);
    let note = t!(
        "Nur im Speicher: Der Verlauf verschwindet, wenn kaskade beendet wird.",
        "Kept in memory only: the history is gone when kaskade exits."
    );
    f.render_widget(Paragraph::new(Line::styled(note, dim)), Rect::new(body.x, body.bottom().saturating_sub(1), body.width, 1));
    if app.routes.is_empty() {
        let text = t!("Noch keine Route in dieser Sitzung.", "No route yet in this session.");
        f.render_widget(Paragraph::new(Line::styled(text, dim)), Rect { height: 1, ..body });
        return;
    }
    let n = app.routes.len();
    let rows = body.height.saturating_sub(2) as usize;
    let cursor = cursor.min(n - 1);
    let start = cursor.saturating_sub(rows.saturating_sub(1)).min(n.saturating_sub(rows));
    let now = std::time::SystemTime::now();
    for (k, idx) in (start..n).take(rows).enumerate() {
        // Neueste zuerst. Springt die Uhr zurück, lieber 0 als ein Fehler.
        let e = app.routes[n - 1 - idx].clone();
        let ago = short_duration(now.duration_since(e.since).unwrap_or_default().as_secs());
        let (dur, dur_style) = match e.until {
            None => (t!("aktuell", "current").to_string(), Style::new().fg(VPN_C)),
            Some(u) => (short_duration(u.duration_since(e.since).unwrap_or_default().as_secs()), dim),
        };
        let mut left = vec![Span::styled(format!("{:<15}", tf!("vor {ago}", "{ago} ago"; ago)), dim), Span::styled(format!("{dur:<13}"), dur_style)];
        let hops: Vec<(Option<&str>, &str)> = e.hops.iter().map(|h| (h.country.as_deref(), h.nick.as_str())).collect();
        left.extend(route_spans(&hops, 14));
        let r = Rect::new(body.x, body.y + k as u16, body.width, 1);
        dialog_row(f, app, r, left, vec![], idx == cursor, Some(Action::DialogPick(idx)));
    }
}

fn no_relay_data() -> &'static str {
    t!("Relay-Daten nach dem Tor-Start", "Relay data once Tor has started")
}

fn cancel_esc() -> &'static str {
    t!("Abbrechen  Esc", "Cancel  Esc")
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::app::ROLES_MIN;
    use crate::relays::{Counts, RelayStats};
    use crate::tor::Hop;
    use crate::vpn::{VpnConfig, VpnKind};
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ratatui::Terminal;

    fn stats() -> RelayStats {
        let mut st = RelayStats::default();
        for (cc, r, g, e) in [
            ("us", 3385, 2131, 1075),
            ("de", 1767, 918, 387),
            ("nl", 1259, 513, 660),
            ("fr", 410, 321, 66),
            ("se", 299, 136, 168),
            ("ch", 220, 171, 27),
            ("lu", 34, 23, 18),
            ("be", 18, 9, 1),
            ("lv", 23, 11, 0),
        ] {
            // Exit-Kapazität grob wie im echten Netz: NL vor DE, US weit vorn.
            let exit_bw = u64::from(e) * if cc == "nl" { 40_000 } else { 20_000 };
            let bw = u64::from(r) * 15_000;
            st.by_cc.insert(cc, Counts { relays: r, guards: g, exits: e, bw, exit_bw, guard_bw: u64::from(g) * 10_000 });
            st.total += r;
        }
        st
    }

    fn render(app: &mut App, w: u16, h: u16, tag: &str) -> (String, Buffer) {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| draw(f, app)).unwrap();
        let buf = t.backend().buffer().clone();
        let mut s = String::new();
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                s.push_str(buf[(x, y)].symbol());
            }
            s.push('\n');
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/snapshots");
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join(format!("{tag}_{w}x{h}.txt")), &s);
        (s, buf)
    }

    #[test]
    fn color_themes() {
        use crate::theme::Theme;
        let mut app = app_live();
        let (_, dark) = render(&mut app, 120, 40, "theme_dark");
        let has = |buf: &Buffer, c: Color| buf.content.iter().any(|x| x.fg == c || x.bg == c);
        assert!(has(&dark, Color::White) && has(&dark, ENTRY_C));

        app.settings.theme = Some(Theme::Light);
        let (s, light) = render(&mut app, 120, 40, "theme_light");
        // Weiße Schrift wird schwarz, schwarze (auf farbigen Knöpfen) weiß.
        let count = |buf: &Buffer, c: Color| buf.content.iter().filter(|x| x.fg == c).count();
        assert_eq!(count(&light, Color::Black), count(&dark, Color::White));
        assert_eq!(count(&light, Color::White), count(&dark, Color::Black));
        assert!(count(&light, Color::Black) > 0);
        assert!(!has(&light, ENTRY_C) && has(&light, crate::theme::light(ENTRY_C)));
        // Inhalt bleibt gleich, nur die Farben ändern sich.
        app.settings.theme = Some(Theme::Dark);
        assert_eq!(s, render(&mut app, 120, 40, "theme_dark").0);

        // Ohne Farben (NO_COLOR): keine einzige Farbe, Hinterlegtes ist invertiert.
        let mut app = app_live();
        app.env_theme = Theme::Mono;
        let (_, mono) = render(&mut app, 120, 40, "theme_mono");
        assert!(mono.content.iter().all(|x| x.fg == Color::Reset && x.bg == Color::Reset));
        assert!(mono.content.iter().any(|x| x.modifier.contains(Modifier::REVERSED)), "Status-Chip u. a. invertiert");
    }

    fn app_live() -> App {
        let (tx, _rx) = std::sync::mpsc::channel();
        std::mem::forget(_rx);
        let mut app = App::new(tx, vec![], vec![]);
        app.stats = Some(stats());
        app.sel.entry = vec!["de"];
        app.sel.exit = vec!["nl", "ch", "se", "lu", "be"];
        app.tor_live = Some(100);
        // Guard und Middle im selben Land, Exit nebenan → "G·M" plus "E" ohne Überlappung.
        app.circuit = vec![
            Hop { nick: "guardy".into(), country: Some("de".into()), ip: Some("91.66.1.2".into()) },
            Hop { nick: "midnode".into(), country: Some("de".into()), ip: Some("5.9.1.2".into()) },
            Hop { nick: "exitus".into(), country: Some("nl".into()), ip: Some("185.220.1.2".into()) },
        ];
        app.exit_check = Some(crate::worker::ExitCheck {
            sel: app.sel.clone(),
            ip: Some("185.220.1.2".into()),
            is_tor: true,
            cc: Some("nl"),
            error: None,
        });
        app.log(Level::Ok, "Tor läuft, SOCKS5 auf 127.0.0.1:9250");
        app.log(Level::Info, "Kein VPN eingerichtet.");
        app
    }

    pub fn insight_demo() -> crate::insight::Insight {
        use crate::insight::{CircuitInfo, HopRef, Insight, RelayInfo};
        let fp = |c: char| c.to_string().repeat(40);
        let hop = |c: char, nick: &str| HopRef { fp: fp(c), nick: nick.into() };
        let relay = |nick: &str, ip: &str, cc: &'static str, flags: &[&str], bw: u32, family: usize, ports: Option<&str>| RelayInfo {
            nick: nick.into(),
            ip: Some(ip.into()),
            cc: Some(cc),
            flags: flags.iter().map(|f| f.to_string()).collect(),
            bw,
            version: None,
            family,
            family_ids: vec![],
            ports: ports.map(String::from),
        };
        let at = 1_797_446_401;
        let mut relays = std::collections::HashMap::new();
        relays.insert(fp('A'), relay("guardy", "91.66.1.2", "de", &["Fast", "Guard", "Stable"], 30_000, 2, None));
        relays.insert(fp('B'), relay("midnode", "5.9.1.2", "de", &["Fast", "HSDir"], 12_000, 0, None));
        relays.insert(fp('C'), relay("exitus", "185.220.1.2", "nl", &["Exit", "Fast", "Stable"], 60_000, 3, Some("accept 80,443")));
        relays.insert(fp('D'), relay("schwede", "46.246.1.2", "se", &["Exit", "Fast"], 20_000, 0, Some("accept 1-65535")));
        Insight {
            circuits: vec![
                CircuitInfo {
                    id: 16,
                    hops: vec![hop('A', "guardy"), hop('B', "midnode"), hop('C', "exitus")],
                    created: Some(at - 240),
                    conflux: false,
                    isolation: Some("example.org".into()),
                    streams: vec![("www.example.org:443".into(), 2), ("cdn.example.net:443".into(), 1)],
                },
                CircuitInfo {
                    id: 21,
                    hops: vec![hop('A', "guardy"), hop('B', "midnode"), hop('D', "schwede")],
                    created: Some(at - 30),
                    conflux: true,
                    isolation: None,
                    streams: vec![],
                },
            ],
            relays,
            waiting: 1,
            at,
        }
    }

    #[test]
    fn circuits_dialog() {
        for (w, h) in [(140, 45), (100, 30), (80, 24), (60, 16), (40, 12)] {
            let mut app = app_live();
            app.insight = Some(insight_demo());
            app.dialog = Some(Dialog::Circuits { history: false, cursor: 0 });
            let (s, _) = render(&mut app, w, h, "circuits");
            check_dialog_buttons(&app);
            if w >= 80 {
                for t in [
                    "Verbindungen",
                    " Jetzt ",
                    " Verlauf ",
                    "2 Circuits · 3 Verbindungen · 1 warten",
                    "#16",
                    "DE guardy ➜ DE midnode ➜ NL exitus",
                    "4 Min.",
                    "3 Verb.",
                    "example.org → www.example.org:443 ×2 · cdn.example.net:443",
                    "30 s",
                    "⇉",
                    "Relays in #16",
                    "Guard  DE  guardy  91.66.1.2",
                    "0,05 % des Netzes",
                    "Familie: 3 Relays",
                ] {
                    assert!(s.contains(t), "{t} fehlt bei {w}x{h}:\n{s}");
                }
            }
            if h >= 30 {
                for t in ["Exit Fast Stable  ·  Ports: accept 80,443", "Fast Guard Stable", "CCCC CCCC CCCC"] {
                    assert!(s.contains(t), "{t} fehlt bei {w}x{h}:\n{s}");
                }
            }
        }
        let mut app = app_live();
        app.insight = Some(insight_demo());
        app.dialog = Some(Dialog::Circuits { history: false, cursor: 1 });
        let (s, _) = render(&mut app, 100, 30, "circuits_second");
        assert!(s.contains("Relays in #21") && s.contains("schwede") && s.contains("accept 1-65535"), "{s}");
        // Klick auf eine Zeile wählt den Circuit, die Reiter schalten um.
        let pick = app.dialog_buttons.iter().find(|(_, a)| *a == Action::DialogPick(0)).map(|(r, _)| *r).unwrap();
        app.act(Action::DialogPick(0));
        assert_eq!(app.dialog, Some(Dialog::Circuits { history: false, cursor: 0 }), "{pick:?}");
        assert!(app.dialog_buttons.iter().any(|(_, a)| *a == Action::CircuitsTab(true)));

        app.insight = None;
        let (s, _) = render(&mut app, 100, 30, "circuits_wait");
        assert!(s.contains("Frage Tor"), "{s}");
        app.tor_live = None;
        let (s, _) = render(&mut app, 100, 30, "circuits_off");
        assert!(s.contains("Tor läuft nicht"), "{s}");

        // Verlauf: neueste Route oben, die aktuelle ist markiert. Mit Instant ginge „vor 10 Min.“
        // unter Windows auf einer frisch gestarteten Maschine nicht: Es kann nicht vor den Start.
        let now = std::time::SystemTime::now();
        let hops = |exit: &str, cc: &str| {
            vec![
                Hop { nick: "guardy".into(), country: Some("de".into()), ip: None },
                Hop { nick: "midnode".into(), country: Some("de".into()), ip: None },
                Hop { nick: exit.into(), country: Some(cc.into()), ip: None },
            ]
        };
        app.routes = vec![
            crate::app::RouteEntry { hops: hops("alt", "ch"), since: now - std::time::Duration::from_secs(600), until: Some(now - std::time::Duration::from_secs(120)) },
            crate::app::RouteEntry { hops: hops("exitus", "nl"), since: now - std::time::Duration::from_secs(120), until: None },
        ];
        app.dialog = Some(Dialog::Circuits { history: true, cursor: 0 });
        let (s, _) = render(&mut app, 100, 30, "circuits_history");
        check_dialog_buttons(&app);
        for t in ["2 Routen in dieser Sitzung", "vor 2 Min.", "aktuell", "vor 10 Min.", "8 Min.", "NL exitus", "CH alt", "Nur im Speicher"] {
            assert!(s.contains(t), "{t} fehlt:\n{s}");
        }
        assert!(s.find("NL exitus").unwrap() < s.find("CH alt").unwrap(), "neueste zuerst:\n{s}");
        app.routes.clear();
        let (s, _) = render(&mut app, 100, 30, "circuits_history_empty");
        assert!(s.contains("Noch keine Route"), "{s}");
    }

    #[test]
    fn tiny_windows_do_not_panic() {
        let dialogs = [
            None,
            Some(Dialog::Extras { cursor: 0 }),
            Some(Dialog::Profiles { cursor: 0, confirm: false }),
            Some(Dialog::Search { query: "sch".into(), cursor: 0 }),
            Some(Dialog::SaveProfile { name: "x".into() }),
            Some(Dialog::LaunchApp { cmd: "firefox".into() }),
            Some(Dialog::Circuits { history: false, cursor: 0 }),
            Some(Dialog::Circuits { history: true, cursor: 0 }),
        ];
        for (w, h) in [(30, 8), (20, 5), (12, 3), (1, 1), (200, 6), (8, 60), (40, 12), (41, 13), (45, 15), (60, 12), (40, 40)] {
            for d in &dialogs {
                let mut app = app_live();
                app.insight = Some(insight_demo());
                app.dialog = d.clone();
                let _ = render(&mut app, w, h, "tiny");
                app.show_help = true;
                let _ = render(&mut app, w, h, "tiny_help");
            }
        }
    }

    /// Der Spielraum der Auswahl: Zahl und Anteil je Rolle, darunter die Zeile mit den Punkten.
    #[test]
    fn spread_in_the_roles_panel() {
        let mut app = app_live();
        app.stats = RelayStats::from_tsv(include_str!("../tools/demo-relays.tsv"));
        let row = |s: &str, start: &str| {
            let l = s.lines().find(|l| l.contains(&format!("│{start}"))).unwrap_or_else(|| panic!("„{start}“ fehlt:\n{s}"));
            l[l.rfind(&format!("│{start}")).unwrap()..].trim_matches('│').trim_end().to_string()
        };
        app.sel = Selection { exit: vec!["ch"], ..Default::default() };
        for (w, h) in [(140, 45), (100, 30), (80, 24)] {
            let (s, _) = render(&mut app, w, h, "spread");
            let want = if w >= 120 { "Auswahl ●●○○○ eng · 1 von 120 Wegen" } else { "Auswahl ●●○○○ 1 von 120 Wegen" };
            assert_eq!(row(&s, "Auswahl"), want, "{s}");
            assert!(row(&s, "Exit").contains(" CH × ") && row(&s, "Exit").ends_with(" · 0,8 %"), "{s}");
            assert_eq!(row(&s, "Entry"), "Entry   automatisch", "alles offen: keine Zahl\n{s}");
        }
        assert!(app.warnings().iter().any(|w| w.starts_with("Exit hat nur 0,8 %")), "{:?}", app.warnings());

        // Vorlage gesperrt: Die Rollen bleiben automatisch, zeigen aber, was übrig ist.
        app.sel = Selection { exclude: crate::selection::PRESETS[0].1.to_vec(), ..Default::default() };
        let (s, _) = render(&mut app, 100, 30, "spread_eyes");
        assert_eq!(row(&s, "Auswahl"), "Auswahl ●●●●● 56 % der Wege", "{s}");
        assert!(row(&s, "Entry").starts_with("Entry   automatisch") && row(&s, "Entry").ends_with('%'), "{s}");

        // Viele einzeln gesperrte Länder verdrängen die Zeile nicht, auch wenn wenig Platz ist.
        app.sel.exclude = vec!["us", "gb", "ca", "au", "nz", "dk", "fr", "nl", "no", "be", "it", "es", "ru", "cn"];
        app.layout.land = Some(40);
        for (w, h) in [(140, 45), (100, 30), (80, 24)] {
            let (s, _) = render(&mut app, w, h, "spread_many");
            assert!(row(&s, "Nie").contains(" US × ") && row(&s, "Auswahl").contains('●'), "{w}x{h}:\n{s}");
        }
        assert!(row(&render(&mut app, 100, 30, "spread_many").0, "Nie").ends_with("+11"), "der Rest als „+n“");
        app.layout.land = None;

        // Mit Bridges zählt der Entry nicht, ohne Auswahl oder ohne Relay-Daten fehlt die Zeile.
        app.sel = Selection { entry: vec!["ch"], ..Default::default() };
        app.settings.bridges = BridgeMode::Obfs4;
        let (s, _) = render(&mut app, 100, 30, "spread_bridges");
        assert!(row(&s, "Auswahl") == "Auswahl ●●●●● 100 % der Wege" && row(&s, "Entry").contains("(Bridge)"), "{s}");
        app.settings.bridges = BridgeMode::Off;
        app.sel = Selection::default();
        assert!(!render(&mut app, 100, 30, "spread_none").0.contains("│Auswahl"));
        app.sel.exit = vec!["ch"];
        app.stats = None;
        assert!(!render(&mut app, 100, 30, "spread_none").0.contains("│Auswahl"));
    }

    #[test]
    fn small_helpers() {
        assert_eq!(short_duration(42), "42 s");
        assert_eq!(short_duration(240), "4 Min.");
        assert_eq!(short_duration(3900), "1 Std. 5 Min.");
        assert_eq!(weight_share(0, 100), None);
        assert_eq!(weight_share(1, 0), None);
        assert_eq!(weight_share(1, 1_000_000).as_deref(), Some("<0,01 %"));
        assert_eq!(weight_share(2_500, 100_000).as_deref(), Some("2,50 %"));
        assert_eq!(fp_groups("ABCDEFGH12"), "ABCD EFGH 12");
        assert_eq!(ellipsize("abcdef", 4), "abc…");
        assert_eq!(ellipsize("abc", 4), "abc");
        assert_eq!(hop_role(0, 4), Role::Entry);
        assert_eq!(hop_role(2, 4), Role::Middle);
        assert_eq!(hop_role(3, 4), Role::Exit);
    }

    #[test]
    fn route_click_opens_connections() {
        let mut app = app_live();
        let _ = render(&mut app, 120, 40, "route_click");
        let r = app.buttons.iter().find(|(_, a)| *a == Action::OpenCircuits).map(|(r, _)| *r).expect("Route klickbar");
        assert_eq!(r.height, 1);
        check_buttons(&app, 120, 40);
        let (s, _) = render(&mut app, 120, 40, "route_title");
        assert!(s.contains("h: Details"), "{s}");
    }

    /// Keine zwei Klickflächen überlappen, alle liegen im Frame.
    fn check_buttons(app: &App, w: u16, h: u16) {
        let frame = Rect::new(0, 0, w, h);
        let rows_ok = |a: &Rect| a.right() <= frame.right() && a.bottom() <= frame.bottom();
        for (i, (a, act)) in app.buttons.iter().enumerate() {
            assert!(rows_ok(a), "{act:?} außerhalb: {a:?}");
            for (b, act2) in &app.buttons[i + 1..] {
                // Ganze-Zeile-Flächen (Log-/VPN-Titel) dürfen nur sich selbst überdecken.
                if a.intersects(*b) && act != act2 {
                    panic!("{act:?} {a:?} überlappt {act2:?} {b:?}");
                }
            }
        }
    }

    fn layout_checks(w: u16, h: u16) {
        let mut app = app_live();
        let (s, buf) = render(&mut app, w, h, "layout");
        let lines: Vec<&str> = s.lines().collect();
        assert!(lines[0].contains("● Verbunden"), "{}", lines[0]);
        assert!(lines[0].contains("Exit Niederlande"), "{}", lines[0]);
        assert!(lines[0].contains("⚠ ohne VPN"), "{}", lines[0]);
        assert!(lines[0].contains("SOCKS 127.0.0.1:9250"), "{}", lines[0]);
        assert!(s.contains("VPN: nicht eingerichtet (README)"));
        assert!(s.contains(" G·M "), "zusammengefasste Hop-Labels fehlen");
        assert!(s.contains("✓ über Tor, Exit 185.220.1.2 (Niederlande) passt zur Auswahl"), "Exit-Prüfung fehlt");
        assert!(s.contains("✓ Route passt zur Auswahl"));
        assert!(s.contains(" E "));
        assert!(s.contains("Entry und Exit") || s.contains("Entry fest"));
        for b in ["Trennen d", "Neue Route", "Profile p", "Suchen /", "Beenden"] {
            assert!(s.contains(b), "Button {b} fehlt bei {w}x{h}");
        }
        // Rechte Kante der Karte und des Panels durchgehend intakt (nichts ragt hinein).
        let m = app.map_area;
        for y in m.y..m.bottom() {
            assert_eq!(buf[(m.right(), y)].symbol(), "│", "Kartenrand in Zeile {y}");
            // Das Panel besteht aus gestapelten Blöcken: Ecken sind erlaubt, alles andere nicht.
            let sym = buf[(w - 1, y)].symbol();
            assert!(["│", "╮", "╯", " "].contains(&sym), "Panelrand in Zeile {y}: {sym:?}");
        }
        // Alle Exit-Chips sichtbar und klickbar.
        let chips = app.buttons.iter().filter(|(_, a)| matches!(a, Action::RemoveChip(Role::Exit, _))).count();
        assert_eq!(chips, 5);
        check_buttons(&app, w, h);

        // Popup am rechten unteren Kartenrand bleibt vollständig im Bild.
        app.open_popup("lv", (m.right() - 1, m.bottom() - 1));
        let (s2, _) = render(&mut app, w, h, "popup");
        let r = app.popup_rect().unwrap();
        assert!(r.right() <= w && r.bottom() <= h);
        assert!(s2.contains("Als Entry (Guard)") && s2.contains("keine Exits") && s2.contains("Abbrechen"));

        app.popup = None;
        app.show_help = true;
        let (s3, _) = render(&mut app, w, h, "help");
        assert!(s3.contains("Rollen-Menü") && s3.contains("Beliebige Taste"), "Hilfe abgeschnitten bei {w}x{h}");
        assert!(s3.contains("--socks5-hostname 127.0.0.1:9250"));
    }

    fn with_profiles(app: &mut App, n: usize) {
        let ccs = ["de", "nl", "ch", "se", "fr", "us", "lu", "be", "lv", "at", "it"];
        for i in 0..n {
            let sel = crate::selection::Selection { exit: vec![ccs[i % ccs.len()]], ..Default::default() };
            app.profiles.push(crate::store::Profile { name: format!("Profil Nummer {}", i + 1), sel, ..Default::default() });
        }
    }

    /// Dialog-Klickflächen liegen im Dialog und überlappen nicht.
    fn check_dialog_buttons(app: &App) {
        let d = app.dialog_rect;
        for (i, (a, act)) in app.dialog_buttons.iter().enumerate() {
            assert!(a.x >= d.x && a.right() <= d.right() && a.y >= d.y && a.bottom() <= d.bottom(), "{act:?} {a:?} außerhalb {d:?}");
            for (b, act2) in &app.dialog_buttons[i + 1..] {
                assert!(!a.intersects(*b), "{act:?} {a:?} überlappt {act2:?} {b:?}");
            }
        }
    }

    fn profile_checks(w: u16, h: u16) {
        let mut app = app_live();
        with_profiles(&mut app, 3);
        // Profil 2 (Exit NL) als aktiv markieren.
        app.sel = app.profiles[1].sel.clone();
        let (s, _) = render(&mut app, w, h, "profiles");
        assert!(s.contains("Profile"), "Profil-Box fehlt bei {w}x{h}");
        assert!(s.contains("1   Profil Nummer 1") && s.contains("2 ● Profil Nummer 2"), "{s}");
        assert!(s.contains("+ Auswahl speichern"));
        check_buttons(&app, w, h);
        let load = app.buttons.iter().filter(|(_, a)| matches!(a, Action::LoadProfile(_))).count();
        assert_eq!(load, 3);

        // Viele Profile: was nicht passt, steckt hinter „… weitere“.
        with_profiles(&mut app, 9);
        let (s, _) = render(&mut app, w, h, "profiles_many");
        let load = app.buttons.iter().filter(|(_, a)| matches!(a, Action::LoadProfile(_))).count();
        assert!(load >= 2, "nur {load} Profile sichtbar bei {w}x{h}");
        if load < 12 {
            assert!(s.contains("weitere"), "Hinweis auf weitere Profile fehlt");
        }
        check_buttons(&app, w, h);

        // Profil-Dialog
        app.act(Action::OpenProfiles);
        let (s, _) = render(&mut app, w, h, "dlg_profiles");
        assert!(s.contains("Aktuell: Exit NL"));
        assert!(s.contains("Aktuelle Auswahl als Profil speichern"));
        assert!(s.contains("Entf: löschen · Esc"), "Fußzeile abgeschnitten bei {w}x{h}");
        check_dialog_buttons(&app);
        app.on_key(KeyEvent::new(KeyCode::Delete, KeyModifiers::NONE));
        let (s, _) = render(&mut app, w, h, "dlg_profiles_confirm");
        assert!(s.contains("“ löschen? Noch einmal Entf oder ✕, sonst andere Taste."));

        // Speichern-Dialog: gleicher Name warnt.
        app.dialog = Some(Dialog::SaveProfile { name: "profil nummer 2".into() });
        let (s, _) = render(&mut app, w, h, "dlg_save");
        assert!(s.contains("Profil speichern") && s.contains("Exit NL"));
        assert!(s.contains("ersetzt das Profil „Profil Nummer 2“"));
        assert!(s.contains("Speichern  Enter") && s.contains("Abbrechen  Esc"));
        check_dialog_buttons(&app);

        // Suche
        app.dialog = Some(Dialog::Search { query: "schw".into(), cursor: 0 });
        let (s, _) = render(&mut app, w, h, "dlg_search");
        assert!(s.contains("Schweiz") && s.contains("Schweden"), "{s}");
        assert!(s.contains("220 Relays"));
        check_dialog_buttons(&app);
        app.dialog = Some(Dialog::Search { query: "qqq".into(), cursor: 0 });
        let (s, _) = render(&mut app, w, h, "dlg_search_none");
        assert!(s.contains("Kein Land passt"));

        // Klick neben den Dialog schließt ihn.
        use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
        app.on_mouse(MouseEvent { kind: MouseEventKind::Down(MouseButton::Left), column: 0, row: h - 1, modifiers: KeyModifiers::NONE });
        assert!(app.dialog.is_none());
    }

    #[test]
    fn profiles_and_dialogs_140x45() {
        profile_checks(140, 45);
    }

    #[test]
    fn profiles_and_dialogs_100x30() {
        profile_checks(100, 30);
    }

    #[test]
    fn status_line_when_disconnected() {
        let (tx, _rx) = std::sync::mpsc::channel();
        let mut app = App::new(tx, vec![], vec![]);
        app.sel.exit = vec!["de"];
        let (s, _) = render(&mut app, 100, 30, "disconnected");
        let l0 = s.lines().next().unwrap();
        assert!(l0.contains("○ Getrennt") && l0.contains("Exit DE") && l0.contains("kein VPN"), "{l0}");
        assert!(s.contains("⏻ Verbinden c"));
        assert!(s.contains("+ Auswahl als Profil speichern"));
        // Klick auf den Status-Schalter verbindet.
        let chip = app.buttons.iter().find(|(_, a)| *a == Action::ToggleConnect).unwrap().0;
        assert!(chip.x > 0 && chip.y == 0);
    }

    #[test]
    fn offscreen_hop_gets_edge_tag() {
        let mut app = app_live();
        app.circuit[2].country = Some("us".into());
        let (s, _) = render(&mut app, 140, 45, "offscreen");
        assert!(s.contains("◀ E US"), "Exit in den USA liegt links außerhalb von Europa");
    }

    #[test]
    fn arrows_point_the_right_way() {
        assert_eq!(arrow_glyph(1.0, 0.0), "→");
        assert_eq!(arrow_glyph(-1.0, 0.0), "←");
        assert_eq!(arrow_glyph(0.0, -1.0), "↑", "y zeigt nach unten");
        assert_eq!(arrow_glyph(0.0, 1.0), "↓");
        assert_eq!(arrow_glyph(1.0, -1.0), "↗");
        assert_eq!(arrow_glyph(-1.0, 1.0), "↙");
    }

    /// FR → RU → DE: Hin- und Rückweg dürfen nicht aufeinander liegen.
    #[test]
    fn opposite_legs_do_not_overlap() {
        let area = Rect::new(0, 0, 160, 50);
        let (xb, yb) = ([-20.0, 60.0], [30.0, 72.0]);
        let c = |cc: &str| {
            let c = countries::by_code(cc).unwrap();
            (c.lon, c.lat, ENTRY_C)
        };
        let arcs = route_arcs(&[c("fr"), c("ru"), c("de")], xb, yb, area);
        assert_eq!(arcs.len(), 2);
        // Gleiche Strecke (FR→RU und RU→DE laufen fast parallel): Mitten klar getrennt.
        let (m1, m2) = (arcs[0].point(0.5), arcs[1].point(0.5));
        let gap = ((m1.0 - m2.0).powi(2) + (m1.1 - m2.1).powi(2)).sqrt();
        assert!(gap > 6.0, "Bögen nur {gap:.1} Einheiten auseinander");
        // Hin nach Osten, zurück nach Westen.
        assert!(arcs[0].tangent(0.5).0 > 0.0 && arcs[1].tangent(0.5).0 < 0.0);
        // Gleiches Land hintereinander (G·M) ergibt keinen Bogen.
        assert!(route_arcs(&[c("de"), c("de")], xb, yb, area).is_empty());
    }

    #[test]
    fn name_label_only_on_hover() {
        let mut app = app_live();
        app.focus = Some("fr");
        let (_, buf) = render(&mut app, 140, 45, "hover");
        let map_text = |buf: &Buffer, m: Rect| {
            let mut t = String::new();
            for y in m.y..m.bottom() {
                for x in m.x..m.right() {
                    t.push_str(buf[(x, y)].symbol());
                }
            }
            t
        };
        let m = app.map_area;
        assert!(!map_text(&buf, m).contains("Frankreich"), "Fokus allein zeigt keinen Namen");
        app.hover = Some("fr");
        let (_, buf) = render(&mut app, 140, 45, "hover");
        assert!(map_text(&buf, m).contains("Frankreich"), "Hover zeigt den Namen");
        // Route DE → NL hat einen Richtungspfeil auf der Karte.
        let t = map_text(&buf, m);
        assert!(["←", "↖", "↙"].iter().any(|g| t.contains(g)), "kein Pfeil nach Westen");
    }

    /// Der Fall aus dem Screenshot: Guard FR, Middle RU, Exit DE.
    #[test]
    fn route_fr_ru_de_has_arrows() {
        let mut app = app_live();
        app.sel = crate::selection::Selection { entry: vec!["fr"], middle: vec!["ru"], exit: vec!["de"], exclude: vec![] };
        app.circuit = vec![
            Hop { nick: "Limassol".into(), country: Some("fr".into()), ip: None },
            Hop { nick: "ididedit".into(), country: Some("ru".into()), ip: None },
            Hop { nick: "artikel10".into(), country: Some("de".into()), ip: None },
        ];
        let (s, _) = render(&mut app, 200, 55, "route_fr_ru_de");
        let arrows = s.matches(['→', '↗', '↑', '↖', '←', '↙', '↓', '↘']).count();
        assert!(arrows >= 2, "nur {arrows} Pfeile");
        assert!(s.contains(" G ") && s.contains(" M ") && s.contains(" E "));
    }

    #[test]
    fn layout_140x45() {
        layout_checks(140, 45);
    }

    #[test]
    fn layout_100x30() {
        layout_checks(100, 30);
    }

    #[test]
    fn vpn_section_states() {
        let (tx, _rx) = std::sync::mpsc::channel();
        let cfg = |n: &str| VpnConfig {
            provider: "mullvad".into(),
            name: n.into(),
            country: crate::countries::from_filename(n),
            path: n.into(),
            kind: VpnKind::WireGuard,
        };
        let mut app = App::new(tx, vec!["mullvad".into()], vec![cfg("ch-zrh-wg-001"), cfg("de-fra-wg-001")]);
        let (s, _) = render(&mut app, 100, 30, "vpn");
        assert!(s.contains("VPN: braucht sudo (2 Configs)"));

        app.is_root = true;
        let (s, _) = render(&mut app, 100, 30, "vpn");
        assert!(s.contains("○ aus · mullvad/ch-zrh-wg-001"));
        app.act(Action::ToggleVpn);
        let (s, _) = render(&mut app, 100, 30, "vpn");
        assert!(s.contains("Kein VPN") && s.contains("DE de-fra-wg-001"));
        let row = app.buttons.iter().find(|(_, a)| *a == Action::SelectVpn(Some(1))).unwrap().0;
        use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
        app.on_mouse(MouseEvent { kind: MouseEventKind::Down(MouseButton::Left), column: row.x + 2, row: row.y, modifiers: KeyModifiers::NONE });
        assert_eq!(app.selected_vpn().unwrap().name, "de-fra-wg-001");
        check_buttons(&app, 100, 30);
    }

    // ---------- Ziehbare Ränder ----------

    fn mouse(app: &mut App, kind: ratatui::crossterm::event::MouseEventKind, x: u16, y: u16) {
        use ratatui::crossterm::event::MouseEvent;
        app.on_mouse(MouseEvent { kind, column: x, row: y, modifiers: KeyModifiers::NONE });
    }

    fn drag(app: &mut App, from: (u16, u16), to: (u16, u16)) {
        use ratatui::crossterm::event::{MouseButton, MouseEventKind};
        mouse(app, MouseEventKind::Down(MouseButton::Left), from.0, from.1);
        mouse(app, MouseEventKind::Drag(MouseButton::Left), (from.0 + to.0) / 2, (from.1 + to.1) / 2);
        mouse(app, MouseEventKind::Drag(MouseButton::Left), to.0, to.1);
        mouse(app, MouseEventKind::Up(MouseButton::Left), to.0, to.1);
    }

    fn click_at(app: &mut App, x: u16, y: u16) {
        use ratatui::crossterm::event::{MouseButton, MouseEventKind};
        mouse(app, MouseEventKind::Down(MouseButton::Left), x, y);
        mouse(app, MouseEventKind::Up(MouseButton::Left), x, y);
    }

    fn split(app: &App, s: Splitter) -> SplitHit {
        *app.splitters.iter().find(|h| h.split == s).unwrap_or_else(|| panic!("{s:?} fehlt: {:?}", app.splitters))
    }

    #[test]
    fn borders_can_be_dragged() {
        let (w, h) = (140, 45);
        let mut app = app_live();
        let dir = std::env::temp_dir().join(format!("kaskade-drag-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ui_toml = dir.join("ui.toml");
        app.ui_config = Some((ui_toml.clone(), None));
        render(&mut app, w, h, "drag");

        // Log: am freien Teil der Titelzeile greifen, 6 Zeilen nach oben ziehen.
        let log = split(&app, Splitter::Log);
        let x = log.rect.right() - 5;
        drag(&mut app, (x, log.rect.y), (x, log.rect.y - 6));
        assert_eq!(app.layout.log, Some(11));
        let (s, _) = render(&mut app, w, h, "drag_log");
        assert!(s.lines().nth((h - 11) as usize).unwrap().contains("Log · l: einklappen"));
        assert!(std::fs::read_to_string(&ui_toml).unwrap().contains("log_hoehe = 11"), "beim Loslassen gemerkt");

        // Seitenpanel 10 Spalten breiter.
        let side = split(&app, Splitter::Side);
        drag(&mut app, (side.rect.x, 10), (side.rect.x - 10, 10));
        assert_eq!(app.layout.side, Some(48));
        render(&mut app, w, h, "drag_side");
        assert_eq!(split(&app, Splitter::Side).b, 48);

        // Tor-Rollen kleiner, Land größer: Land zeigt dann die schnellsten Exit-Länder.
        let rl = split(&app, Splitter::Panes(Pane::Roles, Pane::Land));
        drag(&mut app, (rl.rect.x + 20, rl.rect.y + 1), (rl.rect.x + 20, rl.rect.y + 1 - 8));
        assert_eq!(app.layout.land, Some(rl.b + 8));
        let (s, _) = render(&mut app, w, h, "drag_land");
        assert!(s.contains("Schnellste Exit-Länder"), "{s}");
        let first = app.buttons.iter().find(|(_, a)| matches!(a, Action::ShowCountry(_))).copied().unwrap();
        assert_eq!(first.1, Action::ShowCountry("nl"), "nach Exit-Kapazität, nicht nach Anzahl der Exits");
        check_buttons(&app, w, h);
        // Weiter als möglich: Tor-Rollen behält Rahmen + 3 Zeilen.
        let rl = split(&app, Splitter::Panes(Pane::Roles, Pane::Land));
        drag(&mut app, (rl.rect.x + 20, rl.rect.y + 1), (rl.rect.x + 20, 0));
        render(&mut app, w, h, "drag_land_max");
        assert_eq!(split(&app, Splitter::Panes(Pane::Roles, Pane::Land)).a, app.roles_min());
        assert_eq!(app.roles_min(), ROLES_MIN + 1, "eine Zeile mehr für den Spielraum");
        // Klick auf ein Land der Liste öffnet sein Rollen-Menü.
        let (r, a) = *app.buttons.iter().find(|(_, a)| *a == Action::ShowCountry("nl")).unwrap();
        click_at(&mut app, r.x + 3, r.y);
        assert_eq!(app.popup.as_ref().map(|p| p.cc), Some("nl"), "{a:?}");
        app.popup = None;

        // Ein Klick ohne Ziehen auf den Log-Titel klappt wie bisher ein.
        render(&mut app, w, h, "drag");
        let log = split(&app, Splitter::Log);
        click_at(&mut app, log.rect.x + 3, log.rect.y);
        assert!(!app.log_expanded());

        // Hover: Rand leuchtet, Statuszeile erklärt.
        use ratatui::crossterm::event::MouseEventKind;
        let side = split(&app, Splitter::Side);
        mouse(&mut app, MouseEventKind::Moved, side.rect.x, 12);
        let (s, buf) = render(&mut app, w, h, "drag_hover");
        assert!(s.lines().next().unwrap().contains("↔ ziehen: Breite ändern"));
        assert_eq!(buf[(side.rect.x, 12)].fg, GRAB_C);

        // Doppelklick auf den freien Rand: zurück auf Standard.
        click_at(&mut app, side.rect.x, 12);
        click_at(&mut app, side.rect.x, 12);
        assert_eq!(app.layout.side, None);
        let rl = split(&app, Splitter::Panes(Pane::Roles, Pane::Land));
        click_at(&mut app, rl.rect.x + 20, rl.rect.y);
        click_at(&mut app, rl.rect.x + 20, rl.rect.y);
        assert_eq!(app.layout.land, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vpn_box_grows_into_list() {
        let (tx, _rx) = std::sync::mpsc::channel();
        std::mem::forget(_rx);
        let cfg = |n: &str| VpnConfig { provider: "mullvad".into(), name: n.into(), country: crate::countries::from_filename(n), path: n.into(), kind: VpnKind::WireGuard };
        let mut app = App::new(tx, vec!["mullvad".into()], vec![cfg("ch-zrh-wg-001"), cfg("de-fra-wg-001"), cfg("se-sto-wg-001")]);
        app.is_root = true;
        render(&mut app, 100, 30, "vpn_drag");
        let hit = *app.splitters.iter().find(|h| matches!(h.split, Splitter::Panes(_, Pane::Vpn))).unwrap();
        assert_eq!(hit.b, VPN_SMALL);
        drag(&mut app, (hit.rect.x + 15, hit.rect.y + 1), (hit.rect.x + 15, hit.rect.y + 1 - 5));
        assert!(app.vpn_expanded);
        assert_eq!(app.layout.vpn, Some(VPN_SMALL + 5));
        let (s, _) = render(&mut app, 100, 30, "vpn_drag");
        assert!(s.contains("Kein VPN") && s.contains("SE se-sto-wg-001"), "{s}");
        // Zurück nach unten: wieder eine Zeile.
        let hit = *app.splitters.iter().find(|h| matches!(h.split, Splitter::Panes(_, Pane::Vpn))).unwrap();
        drag(&mut app, (hit.rect.x + 15, hit.rect.y + 1), (hit.rect.x + 15, 29));
        assert!(!app.vpn_expanded);
        check_buttons(&app, 100, 30);
    }

    #[test]
    fn oversized_prefs_fit_small_window() {
        let mut app = app_live();
        with_profiles(&mut app, 4);
        app.layout = crate::store::LayoutPrefs { side: Some(200), log: Some(100), profiles: Some(40), land: Some(50), vpn: Some(40) };
        for (w, h) in [(100, 30), (80, 24), (140, 45)] {
            let (s, _) = render(&mut app, w, h, "oversized");
            assert!(app.map_area.width + 2 >= MAP_MIN, "Karte zu schmal bei {w}x{h}");
            assert!(app.map_area.height + 2 >= MAIN_MIN, "Karte zu niedrig bei {w}x{h}");
            assert!(s.contains("Tor-Rollen") && s.contains("Exit "), "Tor-Rollen fehlen bei {w}x{h}");
            check_buttons(&app, w, h);
        }
    }

    fn extras_checks(w: u16, h: u16) {
        let mut app = app_live();
        // Gesperrt mit Vorlage: ein Chip; eigene Liste: ein Chip pro Land.
        app.sel.apply_preset(crate::selection::PRESETS[0].1);
        let (s, _) = render(&mut app, w, h, "nie_preset");
        assert!(s.contains("Nie") && s.contains(" Five Eyes × "), "{s}");
        assert!(app.buttons.iter().any(|(_, a)| *a == Action::ClearExclude));
        check_buttons(&app, w, h);
        app.sel.exclude = vec!["us", "ru"];
        let (s, _) = render(&mut app, w, h, "nie_custom");
        assert!(s.contains(" US × ") && s.contains(" RU × "), "{s}");
        assert!(app.buttons.iter().any(|(_, a)| *a == Action::Unexclude("ru")));
        check_buttons(&app, w, h);

        // Extras-Dialog: alle Zeilen, Erklärung, klickbar.
        app.settings.bridges = BridgeMode::Snowflake;
        app.speed = Some(Ok(crate::worker::Speed { mbit: 23.4, ttfb_ms: 700, bytes: 30_000_000 }));
        // Route: erster Hop heißt mit Bridges „Bridge“, Tempo steht in der Prüfzeile.
        let (s, _) = render(&mut app, w, h, "bridge_route");
        assert!(s.contains("Bridge DE") && s.contains("Route · 23,4 Mbit/s"), "{s}");
        app.dialog = Some(Dialog::Extras { cursor: 4 });
        let (s, _) = render(&mut app, w, h, "extras");
        for t in ["Tor Browser starten", "Programm über Tor starten", "23,4 Mbit/s", "Länder sperren", "‹ eigene (2) ›", "‹ Snowflake ›", "Auto-Neuverbinden", "Neue Route alle", "HTTP-Proxy 127.0.0.1:9252", "snowflake-client"] {
            assert!(s.contains(t), "{t} fehlt:\n{s}");
        }
        let picks = app.dialog_buttons.iter().filter(|(_, a)| matches!(a, Action::DialogPick(_))).count();
        assert_eq!(picks, Extra::ALL.len());
        check_dialog_buttons(&app);

        app.dialog = Some(Dialog::LaunchApp { cmd: "firefox -P tor --no-remote".into() });
        let (s, _) = render(&mut app, w, h, "launch");
        assert!(s.contains("firefox -P tor --no-remote") && s.contains("Starten  Enter") && s.contains("ohne Tor"), "{s}");
        check_dialog_buttons(&app);

        // Getrennt mit geplanter Neuverbindung.
        app.dialog = None;
        app.tor_live = None;
        app.circuit.clear();
        app.reconnect_at = Some(std::time::Instant::now() + std::time::Duration::from_secs(9));
        let (s, _) = render(&mut app, w, h, "reconnect");
        assert!(s.lines().next().unwrap().contains("⟳ Neu in"), "{s}");
        assert!(s.contains("verbinde gleich neu"), "{s}");
        // Hilfe passt ins Fenster (mit HTTP-Zeile).
        assert!(help_lines(9250, Some(9252)).len() as u16 + 3 <= h, "Hilfe zu lang für {h} Zeilen");
    }

    #[test]
    fn extras_140x45() {
        extras_checks(140, 45);
    }

    #[test]
    fn extras_100x30() {
        extras_checks(100, 30);
    }

    #[test]
    fn extras_80x24() {
        extras_checks(80, 24);
    }

    // ---------- Englisch ----------

    /// Deutsche Wörter, die in der englischen Oberfläche nicht vorkommen dürfen.
    const GERMAN: &[&str] = &[
        "und", "oder", "nicht", "mit", "der", "die", "das", "dem", "den", "ein", "eine", "kein", "keine", "land", "karte",
        "hilfe", "beenden", "suchen", "prüfung", "prüfen", "trennen", "verbinden", "verbunden", "getrennt", "auswahl",
        "rollen", "wählen", "automatisch", "gesperrt", "sperren", "läuft", "über", "für", "nur", "alle", "neue", "nie",
        "speichern", "löschen", "abbrechen", "starten", "befehl", "weitere", "schnellste", "meiste", "tempo", "welt",
        "europa", "einklappen", "mehr", "ziehen", "eigene", "aus", "aktuell", "ohne", "niederlande", "schweiz", "eng", "breit",
        "mittel", "wege", "wegen",
    ];

    /// Kein deutsches Wort und keine Umlaute auf dem Schirm (das Wort „Sprache“ in der Extras-Zeile ist gewollt).
    fn assert_english(s: &str, what: &str) {
        let s = s.replace("Language · Sprache", "");
        for c in ['ä', 'ö', 'ü', 'Ä', 'Ö', 'Ü', 'ß', '„'] {
            assert!(!s.contains(c), "{what}: {c} in\n{s}");
        }
        for w in s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
            assert!(!GERMAN.contains(&w.to_lowercase().as_str()), "{what}: deutsches Wort „{w}“ in\n{s}");
        }
    }

    /// Verbunden, mit VPN, eigener Bridge, Profilen, Route und Prüfungen: fast alle Texte sind zu sehen.
    fn app_full() -> App {
        let (tx, _rx) = std::sync::mpsc::channel();
        std::mem::forget(_rx);
        let cfg = |n: &str| VpnConfig { provider: "proton".into(), name: n.into(), country: crate::countries::from_filename(n), path: n.into(), kind: VpnKind::WireGuard };
        let mut app = App::new(tx, vec!["proton".into()], vec![cfg("NL-FREE-12"), cfg("CH-FREE-3")]);
        app.is_root = true;
        app.stats = Some(stats());
        app.sel.entry = vec!["de"];
        app.sel.exit = vec!["nl", "ch"];
        app.sel.apply_preset(crate::selection::PRESETS[0].1);
        app.tor_live = Some(100);
        app.vpn_live = app.configs.first().cloned();
        app.vpn_sel = Some(1); // anderer Server gewählt: „Switch VPN“
        app.vpn_expanded = true;
        app.connected_at = Some(std::time::Instant::now());
        app.traffic = Some(crate::app::Traffic::default());
        app.settings.bridges = BridgeMode::Custom;
        app.speed = Some(Ok(crate::worker::Speed { mbit: 23.4, ttfb_ms: 700, bytes: 30_000_000 }));
        app.circuit = vec![
            Hop { nick: "guardy".into(), country: Some("de".into()), ip: Some("91.66.1.2".into()) },
            Hop { nick: "midnode".into(), country: Some("se".into()), ip: Some("5.9.1.2".into()) },
            Hop { nick: "exitus".into(), country: Some("nl".into()), ip: Some("185.220.1.2".into()) },
        ];
        app.exit_check =
            Some(crate::worker::ExitCheck { sel: app.sel.clone(), ip: Some("185.220.1.2".into()), is_tor: true, cc: Some("nl"), error: None });
        app.ip_net = Some(("203.0.113.9 (Germany)".into(), true));
        with_profiles(&mut app, 2);
        for p in &mut app.profiles {
            p.name = p.name.replace("Profil Nummer", "Profile no.");
        }
        app.logs.clear();
        app
    }

    fn english_screens(w: u16, h: u16) {
        crate::i18n::set(crate::i18n::Lang::En);
        let mut app = app_full();
        let (s, _) = render(&mut app, w, h, "en_main");
        let first = s.lines().next().unwrap();
        assert!(first.contains("● Connected") && first.contains("Exit Netherlands"), "{first}");
        assert!(w < 140 || first.contains("Bridge custom"), "{first}");
        for t in ["Disconnect d", "Switch VPN c", "New route n", "Profiles p", "Search /", "You", "Check ", "Never", "Five Eyes", "Choice  ●●●●○", "Tor roles", "VPN · Tor only", "No VPN", "Route · 23.4 Mbit/s"] {
            assert!(s.contains(t), "{t} fehlt bei {w}x{h}:\n{s}");
        }
        assert_english(&s, "Hauptansicht");
        check_buttons(&app, w, h);

        app.hover_split = Some(Splitter::Side);
        let (s, _) = render(&mut app, w, h, "en_grab");
        // Der Hinweis braucht Platz neben der Statuszeile (wie auf Deutsch).
        assert!(w < 120 || s.contains("drag: change width"), "{s}");
        app.hover_split = None;

        app.open_popup("de", (10, 10));
        let (s, _) = render(&mut app, w, h, "en_popup");
        for t in ["Germany (DE)", "As entry (guard)", "As middle", "As exit", "Never use", "Remove", "Cancel", "relays · "] {
            assert!(s.contains(t), "{t} fehlt im Menü:\n{s}");
        }
        assert_english(&s, "Rollen-Menü");
        app.popup = None;

        let dialogs = [
            Dialog::Profiles { cursor: 1, confirm: true },
            Dialog::Profiles { cursor: 0, confirm: false },
            Dialog::SaveProfile { name: "Profile no. 1".into() },
            Dialog::Search { query: "switz".into(), cursor: 0 },
            Dialog::Search { query: "xyzzy".into(), cursor: 0 },
            Dialog::Extras { cursor: Extra::ALL.len() - 1 },
            Dialog::Extras { cursor: 3 },
            Dialog::LaunchApp { cmd: "firefox -P tor --no-remote".into() },
        ];
        for d in dialogs {
            app.dialog = Some(d.clone());
            let (s, _) = render(&mut app, w, h, "en_dialog");
            assert_english(&s, &format!("{d:?}"));
            check_dialog_buttons(&app);
        }
        app.dialog = Some(Dialog::Search { query: "schweiz".into(), cursor: 0 });
        let (s, _) = render(&mut app, w, h, "en_search");
        assert!(s.contains("CH  Switzerland"), "deutscher Name findet das Land, gezeigt wird der englische:\n{s}");
        app.dialog = Some(Dialog::Extras { cursor: Extra::ALL.len() - 1 });
        let (s, _) = render(&mut app, w, h, "en_extras");
        for t in ["Start Tor Browser", "Block countries", "‹ Five Eyes ›", "‹ custom (bridges.txt) ›", "Auto-reconnect", "‹ on ›", "‹ English ›", "system language"] {
            assert!(s.contains(t), "{t} fehlt in den Extras:\n{s}");
        }
        app.dialog = None;

        app.show_help = true;
        let (s, _) = render(&mut app, w, h, "en_help");
        assert!(s.contains("Any key or click closes.") && s.contains("Proxy DNS via SOCKS"), "{s}");
        assert_english(&s, "Hilfe");
        app.show_help = false;

        // Getrennt, Neuverbindung geplant, ohne Relay-Daten.
        app.tor_live = None;
        app.vpn_live = None;
        app.circuit.clear();
        app.stats = None;
        app.reconnect_at = Some(std::time::Instant::now() + std::time::Duration::from_secs(9));
        let (s, _) = render(&mut app, w, h, "en_reconnect");
        assert!(s.lines().next().unwrap().contains("⟳ Retry in"), "{s}");
        assert!(s.contains("reconnecting soon") && s.contains("Connect c"), "{s}");
        assert_english(&s, "getrennt");
        app.reconnect_at = None;
        app.is_root = false;
        let (s, _) = render(&mut app, w, h, "en_nosudo");
        assert!(s.contains("○ Disconnected") && s.contains("VPN: needs sudo (2 configs)"), "{s}");
        assert_english(&s, "ohne sudo");
        crate::i18n::set(crate::i18n::Lang::De);
    }

    #[test]
    fn english_140x45() {
        english_screens(140, 45);
    }

    #[test]
    fn english_100x30() {
        english_screens(100, 30);
    }

    // ---------- Alle Sprachen ----------

    /// Eine Ansicht aus dem Rundgang: bei einem Dialog nur dieser, sonst der ganze Bildschirm.
    struct View {
        name: String,
        lines: Vec<String>,
        words: std::collections::HashSet<String>,
    }

    impl View {
        /// Steht der Text ganz da? Für Platzhalter darf irgendetwas stehen.
        fn shows(&self, text: &str) -> bool {
            let parts: Vec<&str> = text.trim().split(['{', '}']).step_by(2).collect();
            // Beschriftungen („Exits  “) und Texte mit einem Wert am Rand („1 von {}“) stehen direkt neben anderem.
            let open = [text.starts_with([' ', '{']), text.ends_with([' ', '}'])];
            // Schnell vorab: Fehlt schon das längste Wort, braucht es keinen Vergleich Zeile für Zeile.
            let longest = text.split_whitespace().filter(|w| !w.contains(['{', '}'])).map(bare).max_by_key(|w| w.len());
            longest.is_none_or(|w| self.words.contains(w)) && self.lines.iter().any(|l| contains_parts(l, &parts, open))
        }
    }

    /// Wort ohne Satzzeichen und Rahmen am Rand.
    fn bare(w: &str) -> &str {
        w.trim_matches(|c: char| !c.is_alphanumeric())
    }

    /// Alle Teile der Reihe nach in der Zeile, und das Ganze für sich: davor und danach geht kein Satz
    /// weiter (Zeilenende, Satzzeichen oder mindestens zwei Leerzeichen); wo `open` gilt, ist das egal.
    fn contains_parts(line: &str, parts: &[&str], open: [bool; 2]) -> bool {
        let apart = |side: usize, gap: usize, c: Option<char>| open[side] || gap >= 2 || !c.is_some_and(char::is_alphanumeric);
        line.match_indices(parts[0]).any(|(start, first)| {
            let mut end = start + first.len();
            let rest_fits = parts[1..].iter().all(|p| line[end..].find(p).map(|i| end += i + p.len()).is_some());
            let (before, after) = (line[..start].trim_end(), line[end..].trim_start());
            rest_fits && apart(0, start - before.len(), before.chars().next_back()) && apart(1, line.len() - end - after.len(), after.chars().next())
        })
    }

    /// Rundgang durch die Ansichten in der eingestellten Sprache.
    fn tour(w: u16, h: u16) -> Vec<View> {
        let lang = crate::i18n::get().key();
        let mut views = Vec::new();
        let mut look = |app: &mut App, name: String| {
            let (s, buf) = render(app, w, h, &format!("{lang}_{name}"));
            check_buttons(app, w, h);
            let lines: Vec<String> = if app.dialog.is_some() {
                check_dialog_buttons(app);
                let d = app.dialog_rect;
                let row = |y| (d.x + 1..d.right().saturating_sub(1)).map(|x| buf[(x, y)].symbol()).collect::<String>().trim().to_string();
                let rows: Vec<String> = (d.y..d.bottom()).map(row).collect();
                // Erklärungen gehen über mehrere Zeilen: zusätzlich alles am Stück.
                let flow = rows.join(" ");
                rows.into_iter().chain([flow]).collect()
            } else {
                s.lines().map(str::to_string).collect()
            };
            let words = lines.iter().flat_map(|l| l.split(|c: char| c.is_whitespace() || ('─'..='╿').contains(&c))).map(|w| bare(w).to_string()).collect();
            views.push(View { name, lines, words });
        };
        let mut app = app_full();
        look(&mut app, "main".into());
        app.vpn_expanded = false;
        look(&mut app, "vpn_closed".into());
        app.hover_split = Some(Splitter::Side);
        look(&mut app, "grab_side".into());
        app.hover_split = Some(Splitter::Log);
        look(&mut app, "grab_log".into());
        app.hover_split = None;
        app.open_popup("de", (10, 10));
        look(&mut app, "popup".into());
        app.popup = None;
        app.show_help = true;
        look(&mut app, "help".into());
        app.show_help = false;

        app.insight = Some(insight_demo());
        let mut dialogs: Vec<Dialog> = (0..Extra::ALL.len()).map(|cursor| Dialog::Extras { cursor }).collect();
        dialogs.extend([
            Dialog::Profiles { cursor: 0, confirm: false },
            Dialog::Profiles { cursor: 1, confirm: true },
            Dialog::SaveProfile { name: "Profile no. 1".into() },
            Dialog::SaveProfile { name: "abc".into() },
            Dialog::Search { query: "bf".into(), cursor: 0 },
            Dialog::Search { query: "xyzzy".into(), cursor: 0 },
            Dialog::LaunchApp { cmd: "firefox -P tor --no-remote".into() },
            Dialog::Circuits { history: false, cursor: 0 },
            Dialog::Circuits { history: true, cursor: 0 },
        ]);
        for (i, d) in dialogs.into_iter().enumerate() {
            app.dialog = Some(d);
            look(&mut app, format!("dialog{i}"));
        }
        app.insight = None;
        app.dialog = Some(Dialog::Circuits { history: false, cursor: 0 });
        look(&mut app, "no_circuits".into());
        app.dialog = None;

        // Warnungen: feste Entry-Länder, zu enge Auswahl, falscher Exit.
        app.settings.bridges = BridgeMode::Off;
        app.sel.middle = vec!["se"];
        app.exit_check.as_mut().unwrap().cc = Some("us");
        look(&mut app, "warnings".into());
        app.sel = Selection::default();
        app.exit_check = None;
        app.exit_checking = true;
        app.speed = None;
        look(&mut app, "automatic".into());
        app.tor_live = Some(45);
        app.circuit.clear();
        look(&mut app, "connecting".into());
        app.tor_live = None;
        app.vpn_live = None;
        app.stats = None;
        app.reconnect_at = Some(std::time::Instant::now() + std::time::Duration::from_secs(9));
        look(&mut app, "reconnect".into());
        app.reconnect_at = None;
        app.profiles.clear();
        app.is_root = false;
        look(&mut app, "no_sudo".into());
        app.configs.clear();
        look(&mut app, "no_vpn".into());
        views
    }

    /// Was auf Deutsch und Englisch ganz zu sehen ist, muss auch in jeder anderen Sprache hinpassen.
    fn translations_fit(w: u16, h: u16) {
        use crate::i18n::Lang;
        // Ein Wort mit Platzhalter („Bridges {}“) sagt nichts: Das passt auch auf andere Texte.
        let mut texts = crate::i18n::all_texts();
        texts.retain(|(en, _)| !en.contains('{') || en.split_whitespace().filter(|w| !w.contains('{') && w.chars().any(char::is_alphabetic)).count() > 1);
        // Je Sprache ein Thread: Die eingestellte Sprache gilt in Tests pro Thread.
        let tours: Vec<Vec<View>> = std::thread::scope(|s| {
            let threads = Lang::ALL.map(|l| {
                s.spawn(move || {
                    crate::i18n::set(l);
                    tour(w, h)
                })
            });
            threads.into_iter().map(|t| t.join().unwrap()).collect()
        });
        let mut missing: std::collections::BTreeMap<String, Vec<&str>> = Default::default();
        for (i, view) in tours[0].iter().enumerate() {
            let shown: Vec<_> = texts.iter().filter(|(_, t)| [Lang::De, Lang::En].iter().all(|&l| tours[l as usize][i].shows(&t[l as usize]))).collect();
            // Nur scheinbar da ist ein Text, der in einem längeren steckt („aus“ in „○ aus · ohne VPN“).
            let part_of = |a: &str, b: &str| a.len() < b.len() && a.trim().split(['{', '}']).step_by(2).try_fold(b, |b, p| b.split_once(p).map(|x| x.1)).is_some();
            for (en, t) in &shown {
                for l in Lang::ALL.into_iter().skip(2).filter(|&l| !tours[l as usize][i].shows(&t[l as usize])) {
                    if !shown.iter().any(|(_, b)| part_of(&t[0], &b[0]) && part_of(&t[1], &b[1])) {
                        missing.entry(format!("{}: „{}“ für „{en}“", l.key(), t[l as usize])).or_default().push(&view.name);
                    }
                }
            }
        }
        let list: Vec<String> = missing.into_iter().map(|(t, views)| format!("{t} in {}", views.join(", "))).collect();
        assert!(list.is_empty(), "passt bei {w}x{h} nicht ganz hin (Ansichten: target/snapshots):\n{}", list.join("\n"));
    }

    #[test]
    fn translations_fit_140x45() {
        translations_fit(140, 45);
    }

    #[test]
    fn translations_fit_100x30() {
        translations_fit(100, 30);
    }

    #[test]
    fn translations_fit_80x24() {
        translations_fit(80, 24);
    }
}
