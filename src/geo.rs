//! Weltkarte als durchgehende Linien: Küsten und Landesgrenzen aus Natural Earth 1:50m
//! (Public Domain, siehe tools/ne_to_bin.py). Die Daten stecken in der Binary.

use std::sync::OnceLock;

use ratatui::style::Color;
use ratatui::widgets::canvas::{Line, Painter, Shape};

static RAW: &[u8] = include_bytes!("../assets/world.bin");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Coast,
    Border,
}

pub struct Polyline {
    pub kind: Kind,
    /// min_lon, min_lat, max_lon, max_lat
    pub bbox: [f64; 4],
    pub pts: Vec<(f64, f64)>,
}

pub fn world() -> &'static [Polyline] {
    static W: OnceLock<Vec<Polyline>> = OnceLock::new();
    W.get_or_init(|| parse(RAW).unwrap_or_default())
}

/// Liest das Format aus tools/ne_to_bin.py. None bei kaputten Daten.
pub fn parse(b: &[u8]) -> Option<Vec<Polyline>> {
    let mut pos = 0usize;
    let mut take = |n: usize| -> Option<&[u8]> {
        let s = b.get(pos..pos + n)?;
        pos += n;
        Some(s)
    };
    if take(4)? != b"KMAP" || take(1)?[0] != 1 {
        return None;
    }
    let u32le = |s: &[u8]| u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
    let count = u32le(take(4)?) as usize;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let kind = match take(1)?[0] {
            0 => Kind::Coast,
            1 => Kind::Border,
            _ => return None,
        };
        let n = u32le(take(4)?) as usize;
        let raw = take(n.checked_mul(4)?)?;
        let mut bbox = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        let pts: Vec<(f64, f64)> = raw
            .chunks_exact(4)
            .map(|c| {
                let lon = i16::from_le_bytes([c[0], c[1]]) as f64 / 100.0;
                let lat = i16::from_le_bytes([c[2], c[3]]) as f64 / 100.0;
                bbox = [bbox[0].min(lon), bbox[1].min(lat), bbox[2].max(lon), bbox[3].max(lat)];
                (lon, lat)
            })
            .collect();
        out.push(Polyline { kind, bbox, pts });
    }
    Some(out)
}

/// Schneidet die Strecke auf das Rechteck zu (Liang-Barsky). None, wenn sie ganz außerhalb liegt.
pub fn clip(a: (f64, f64), b: (f64, f64), xb: [f64; 2], yb: [f64; 2]) -> Option<((f64, f64), (f64, f64))> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-dx, a.0 - xb[0]), (dx, xb[1] - a.0), (-dy, a.1 - yb[0]), (dy, yb[1] - a.1)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
            if t0 > t1 {
                return None;
            }
        }
    }
    Some(((a.0 + t0 * dx, a.1 + t0 * dy), (a.0 + t1 * dx, a.1 + t1 * dy)))
}

/// Zeichnet Grenzen und Küsten für den sichtbaren Ausschnitt.
pub struct WorldMap {
    pub x_bounds: [f64; 2],
    pub y_bounds: [f64; 2],
    /// Grad pro Pixel des Canvas-Rasters; kürzere Strecken werden zusammengefasst.
    pub px: (f64, f64),
    pub coast: Color,
    pub border: Color,
}

impl Shape for WorldMap {
    fn draw(&self, painter: &mut Painter) {
        // Minimal nach innen, damit gerundete Endpunkte nicht aus dem Raster fallen.
        let ex = (self.x_bounds[1] - self.x_bounds[0]) * 1e-9;
        let ey = (self.y_bounds[1] - self.y_bounds[0]) * 1e-9;
        let xb = [self.x_bounds[0] + ex, self.x_bounds[1] - ex];
        let yb = [self.y_bounds[0] + ey, self.y_bounds[1] - ey];
        // Grenzen zuerst, Küsten darüber.
        for kind in [Kind::Border, Kind::Coast] {
            let color = if kind == Kind::Coast { self.coast } else { self.border };
            for l in world().iter().filter(|l| l.kind == kind) {
                let [x0, y0, x1, y1] = l.bbox;
                if x1 < xb[0] || x0 > xb[1] || y1 < yb[0] || y0 > yb[1] {
                    continue;
                }
                let mut last = l.pts[0];
                let n = l.pts.len();
                for (i, &p) in l.pts.iter().enumerate().skip(1) {
                    // Level of Detail: Punkte unter einem Pixel Abstand überspringen.
                    if i + 1 < n && (p.0 - last.0).abs() < self.px.0 && (p.1 - last.1).abs() < self.px.1 {
                        continue;
                    }
                    if let Some((a, b)) = clip(last, p, xb, yb) {
                        Line::new(a.0, a.1, b.0, b.1, color).draw(painter);
                    }
                    last = p;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use ratatui::symbols::Marker;
    use ratatui::widgets::canvas::Canvas;
    use ratatui::widgets::Widget;

    #[test]
    fn data_loads() {
        let w = world();
        assert!(w.len() > 1000, "{} Linien", w.len());
        assert!(w.iter().any(|l| l.kind == Kind::Border));
        assert!(w.iter().all(|l| l.pts.len() >= 2));
        // Berlin liegt in keiner Küsten-Box, Irland hat eine eigene Küstenlinie.
        assert!(w.iter().any(|l| l.kind == Kind::Coast && l.bbox[0] < -9.0 && l.bbox[2] > -6.5 && l.bbox[1] > 51.0 && l.bbox[3] < 55.6));
        assert!(parse(b"KMAP\x01\x05\x00\x00\x00").is_none(), "abgeschnittene Daten");
        assert!(parse(b"nope").is_none());
    }

    #[test]
    fn clipping() {
        let (xb, yb) = ([0.0, 10.0], [0.0, 10.0]);
        assert_eq!(clip((1.0, 1.0), (2.0, 2.0), xb, yb), Some(((1.0, 1.0), (2.0, 2.0))));
        assert_eq!(clip((-5.0, 5.0), (5.0, 5.0), xb, yb), Some(((0.0, 5.0), (5.0, 5.0))));
        assert_eq!(clip((-5.0, -5.0), (-1.0, 20.0), xb, yb), None);
        let (a, b) = clip((-10.0, -10.0), (20.0, 20.0), xb, yb).unwrap();
        assert_eq!((a, b), ((0.0, 0.0), (10.0, 10.0)));
    }

    /// Europa als zusammenhängende Linien: deutlich mehr belegte Zellen als die alte Punktkarte
    /// und keine Lücke an den Rändern des Ausschnitts.
    #[test]
    fn europe_is_drawn_with_lines() {
        let area = Rect::new(0, 0, 120, 40);
        let (xb, yb) = ([-12.0, 40.0], [34.0, 70.0]);
        let px = ((xb[1] - xb[0]) / 119.0, (yb[1] - yb[0]) / 79.0);
        let count = |buf: &Buffer| buf.content().iter().filter(|c| c.symbol() != " ").count();
        let mut buf = Buffer::empty(area);
        Canvas::default()
            .marker(Marker::HalfBlock)
            .x_bounds(xb)
            .y_bounds(yb)
            .paint(|ctx| ctx.draw(&WorldMap { x_bounds: xb, y_bounds: yb, px, coast: Color::Blue, border: Color::Gray }))
            .render(area, &mut buf);
        // Zum Vergleich die alte Punktkarte von ratatui.
        let mut old = Buffer::empty(area);
        Canvas::default()
            .marker(Marker::HalfBlock)
            .x_bounds(xb)
            .y_bounds(yb)
            .paint(|ctx| {
                ctx.draw(&ratatui::widgets::canvas::Map {
                    resolution: ratatui::widgets::canvas::MapResolution::High,
                    color: Color::Blue,
                })
            })
            .render(area, &mut old);
        let (new_n, old_n) = (count(&buf), count(&old));
        assert!(new_n > old_n * 3, "Linien {new_n} Zellen vs. Punkte {old_n} Zellen");
        // Grenzen haben eine eigene Farbe.
        assert!(buf.content().iter().any(|c| c.fg == Color::Gray || c.bg == Color::Gray));
    }
}
