//! Farbschema: dunkel (Standard), hell (für Terminals mit hellem Hintergrund) oder ohne Farben.
//!
//! Gezeichnet wird immer im dunklen Schema; danach wird jedes Bild einmal umgefärbt. So braucht
//! keine Zeichenfunktion etwas vom Schema zu wissen:
//! - **hell:** Die Helligkeit jeder Farbe wird umgedreht (Farbton bleibt): Weiß wird Schwarz,
//!   helles Gelb ein dunkles Ocker, dunkle Hinterlegungen werden hell.
//! - **ohne Farben:** alle Farben auf den Terminal-Standard; was hinterlegt war (Knöpfe, Auswahl),
//!   wird invertiert, damit es sichtbar bleibt.
//!
//! Ohne eigene Wahl gilt die Umgebungsvariable `NO_COLOR` (<https://no-color.org>).

use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Dark,
    Light,
    Mono,
}

impl Theme {
    pub const ALL: [Theme; 3] = [Theme::Dark, Theme::Light, Theme::Mono];

    /// Wert in ui.toml (in jeder Sprache gleich).
    pub fn key(self) -> &'static str {
        match self {
            Theme::Dark => "dunkel",
            Theme::Light => "hell",
            Theme::Mono => "ohne",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Theme::Dark => t!("dunkel", "dark"),
            Theme::Light => t!("hell", "light"),
            Theme::Mono => t!("ohne Farben", "no colors"),
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "dunkel" | "dark" => Some(Theme::Dark),
            "hell" | "light" => Some(Theme::Light),
            "ohne" | "none" | "mono" | "aus" | "off" => Some(Theme::Mono),
            _ => None,
        }
    }

    /// Das Schema, das gilt: die eigene Wahl, sonst `NO_COLOR` (gesetzt und nicht leer), sonst dunkel.
    pub fn effective(chosen: Option<Theme>, no_color: Option<&str>) -> Self {
        chosen.unwrap_or(if no_color.is_some_and(|v| !v.is_empty()) { Theme::Mono } else { Theme::Dark })
    }
}

/// RGB → HSL (alles 0..1).
fn hsl(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let (r, g, b) = (f64::from(r) / 255.0, f64::from(g) / 255.0, f64::from(b) / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;
    (h, s, l)
}

fn rgb(h: f64, s: f64, l: f64) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h * 6.0;
    let x = c * (1.0 - (hp.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let to = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    (to(r), to(g), to(b))
}

/// Farbe fürs helle Schema: Helligkeit umgedreht, Farbton und Sättigung bleiben.
pub fn light(c: Color) -> Color {
    match c {
        Color::Rgb(r, g, b) => {
            let (h, s, l) = hsl(r, g, b);
            let (r, g, b) = rgb(h, s, 1.0 - l);
            Color::Rgb(r, g, b)
        }
        Color::White => Color::Black,
        Color::Black => Color::White,
        Color::Gray => Color::DarkGray,
        Color::DarkGray => Color::Gray,
        other => other,
    }
}

/// Färbt ein fertig gezeichnetes Bild ins gewählte Schema um.
pub fn apply(buf: &mut Buffer, theme: Theme) {
    match theme {
        Theme::Dark => {}
        Theme::Light => {
            for cell in &mut buf.content {
                cell.fg = light(cell.fg);
                cell.bg = light(cell.bg);
            }
        }
        Theme::Mono => {
            for cell in &mut buf.content {
                if cell.bg != Color::Reset {
                    cell.modifier.insert(Modifier::REVERSED);
                }
                cell.fg = Color::Reset;
                cell.bg = Color::Reset;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::layout::Rect;
    use ratatui::style::Style;

    #[test]
    fn choice_and_no_color() {
        assert_eq!(Theme::effective(None, None), Theme::Dark);
        assert_eq!(Theme::effective(None, Some("1")), Theme::Mono);
        assert_eq!(Theme::effective(None, Some("")), Theme::Dark, "leeres NO_COLOR zählt nicht");
        assert_eq!(Theme::effective(Some(Theme::Light), Some("1")), Theme::Light, "eigene Wahl schlägt NO_COLOR");
        for t in Theme::ALL {
            assert_eq!(Theme::parse(t.key()), Some(t));
        }
        assert_eq!(Theme::parse("Light"), Some(Theme::Light));
        assert_eq!(Theme::parse("bunt"), None);
    }

    #[test]
    fn light_inverts_lightness_keeps_hue() {
        assert_eq!(light(Color::Rgb(255, 255, 255)), Color::Rgb(0, 0, 0));
        assert_eq!(light(Color::Rgb(0, 0, 0)), Color::Rgb(255, 255, 255));
        assert_eq!(light(Color::White), Color::Black);
        assert_eq!(light(Color::Reset), Color::Reset);
        // Helles Gelb (Middle) wird dunkel, bleibt aber gelblich: Rot > Grün > Blau.
        let Color::Rgb(r, g, b) = light(Color::Rgb(255, 200, 80)) else { panic!() };
        assert!(r > g && g > b && u16::from(r) + u16::from(g) + u16::from(b) < 300, "{r} {g} {b}");
        // Hin und zurück ergibt (fast) die Ausgangsfarbe.
        for c in [(90, 200, 255), (230, 110, 255), (80, 220, 120), (110, 115, 135), (55, 60, 85)] {
            let Color::Rgb(r, g, b) = light(light(Color::Rgb(c.0, c.1, c.2))) else { panic!() };
            let diff = |a: u8, b: u8| (i16::from(a) - i16::from(b)).abs();
            assert!(diff(r, c.0) <= 1 && diff(g, c.1) <= 1 && diff(b, c.2) <= 1, "{c:?} → {r} {g} {b}");
        }
    }

    #[test]
    fn mono_keeps_highlights_visible() {
        let mut buf = Buffer::empty(Rect::new(0, 0, 4, 1));
        buf.set_string(0, 0, "ab", Style::new().fg(Color::Black).bg(Color::Rgb(80, 220, 120)));
        buf.set_string(2, 0, "cd", Style::new().fg(Color::Rgb(110, 115, 135)));
        apply(&mut buf, Theme::Mono);
        let a = &buf.content[0];
        assert_eq!((a.fg, a.bg), (Color::Reset, Color::Reset));
        assert!(a.modifier.contains(Modifier::REVERSED), "hinterlegt → invertiert");
        let c = &buf.content[2];
        assert_eq!(c.fg, Color::Reset);
        assert!(!c.modifier.contains(Modifier::REVERSED));
        // Hell: Vorder- und Hintergrund getauscht hell/dunkel.
        let mut buf = Buffer::empty(Rect::new(0, 0, 2, 1));
        buf.set_string(0, 0, "x", Style::new().fg(Color::White).bg(Color::Rgb(55, 60, 85)));
        apply(&mut buf, Theme::Light);
        assert_eq!(buf.content[0].fg, Color::Black);
        let Color::Rgb(r, g, b) = buf.content[0].bg else { panic!() };
        assert!(r > 150 && g > 150 && b > 150, "dunkle Hinterlegung wird hell: {r} {g} {b}");
    }
}
