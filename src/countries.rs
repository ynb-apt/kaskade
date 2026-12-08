//! Länder-Tabelle: ISO-Code, deutscher Name, ungefähre Koordinaten (Breite, Länge).
//! Der Punkt liegt meist bei der Hauptstadt bzw. dem typischen Server-Standort,
//! bei großen Ländern nicht in der Mitte. Enthält alle ISO-3166-Länder mit Bevölkerung,
//! damit jedes Land aus dem Tor-Konsens einen Platz auf der Karte hat.

pub struct Country {
    pub code: &'static str,
    pub name: &'static str,
    pub lat: f64,
    pub lon: f64,
}

macro_rules! c {
    ($code:expr, $name:expr, $lat:expr, $lon:expr) => {
        Country { code: $code, name: $name, lat: $lat, lon: $lon }
    };
}

#[rustfmt::skip]
pub const COUNTRIES: &[Country] = &[
    c!("ad", "Andorra", 42.5, 1.5),
    c!("ae", "VAE", 24.5, 54.4),
    c!("af", "Afghanistan", 34.5, 69.2),
    c!("ag", "Antigua und Barbuda", 17.1, -61.8),
    c!("ai", "Anguilla", 18.2, -63.1),
    c!("al", "Albanien", 41.2, 20.2),
    c!("am", "Armenien", 40.2, 44.5),
    c!("ao", "Angola", -8.8, 13.2),
    c!("ar", "Argentinien", -34.6, -58.4),
    c!("as", "Amerikanisch-Samoa", -14.3, -170.7),
    c!("at", "Österreich", 47.5, 14.5),
    c!("au", "Australien", -33.8, 151.2),
    c!("aw", "Aruba", 12.5, -70.0),
    c!("ax", "Åland", 60.1, 19.9),
    c!("az", "Aserbaidschan", 40.4, 49.9),
    c!("ba", "Bosnien und Herzegowina", 43.9, 17.7),
    c!("bb", "Barbados", 13.1, -59.6),
    c!("bd", "Bangladesch", 23.8, 90.4),
    c!("be", "Belgien", 50.6, 4.6),
    c!("bf", "Burkina Faso", 12.4, -1.5),
    c!("bg", "Bulgarien", 42.7, 25.5),
    c!("bh", "Bahrain", 26.2, 50.6),
    c!("bi", "Burundi", -3.4, 29.4),
    c!("bj", "Benin", 6.5, 2.6),
    c!("bl", "Saint-Barthélemy", 17.9, -62.8),
    c!("bm", "Bermuda", 32.3, -64.8),
    c!("bn", "Brunei", 4.9, 114.9),
    c!("bo", "Bolivien", -16.5, -68.1),
    c!("bq", "Bonaire", 12.2, -68.3),
    c!("br", "Brasilien", -23.5, -46.6),
    c!("bs", "Bahamas", 25.0, -77.4),
    c!("bt", "Bhutan", 27.5, 89.6),
    c!("bw", "Botsuana", -24.7, 25.9),
    c!("by", "Belarus", 53.9, 27.6),
    c!("bz", "Belize", 17.3, -88.8),
    c!("ca", "Kanada", 45.4, -75.7),
    c!("cd", "Kongo (Dem. Rep.)", -2.9, 23.6),
    c!("cf", "Zentralafrik. Republik", 4.4, 18.6),
    c!("cg", "Kongo", -4.3, 15.3),
    c!("ch", "Schweiz", 46.8, 8.2),
    c!("ci", "Elfenbeinküste", 5.3, -4.0),
    c!("ck", "Cookinseln", -21.2, -159.8),
    c!("cl", "Chile", -33.4, -70.6),
    c!("cm", "Kamerun", 3.9, 11.5),
    c!("cn", "China", 39.9, 116.4),
    c!("co", "Kolumbien", 4.7, -74.1),
    c!("cr", "Costa Rica", 9.9, -84.1),
    c!("cu", "Kuba", 23.1, -82.4),
    c!("cv", "Kap Verde", 14.9, -23.5),
    c!("cw", "Curaçao", 12.1, -68.9),
    c!("cy", "Zypern", 35.1, 33.4),
    c!("cz", "Tschechien", 49.8, 15.5),
    c!("de", "Deutschland", 51.2, 10.4),
    c!("dj", "Dschibuti", 11.6, 43.1),
    c!("dk", "Dänemark", 56.0, 10.0),
    c!("dm", "Dominica", 15.3, -61.4),
    c!("do", "Dominikanische Rep.", 18.5, -69.9),
    c!("dz", "Algerien", 36.8, 3.1),
    c!("ec", "Ecuador", -0.2, -78.5),
    c!("ee", "Estland", 58.6, 25.0),
    c!("eg", "Ägypten", 30.0, 31.2),
    c!("eh", "Westsahara", 27.2, -13.2),
    c!("er", "Eritrea", 15.3, 38.9),
    c!("es", "Spanien", 40.4, -3.7),
    c!("et", "Äthiopien", 9.0, 38.7),
    c!("fi", "Finnland", 61.9, 25.7),
    c!("fj", "Fidschi", -18.1, 178.4),
    c!("fk", "Falklandinseln", -51.7, -57.9),
    c!("fm", "Mikronesien", 6.9, 158.2),
    c!("fo", "Färöer", 62.0, -6.8),
    c!("fr", "Frankreich", 46.6, 2.2),
    c!("ga", "Gabun", 0.4, 9.5),
    c!("gb", "Großbritannien", 52.4, -1.5),
    c!("gd", "Grenada", 12.1, -61.7),
    c!("ge", "Georgien", 42.3, 43.4),
    c!("gf", "Französisch-Guayana", 4.9, -52.3),
    c!("gg", "Guernsey", 49.5, -2.6),
    c!("gh", "Ghana", 5.6, -0.2),
    c!("gi", "Gibraltar", 36.1, -5.4),
    c!("gl", "Grönland", 64.2, -51.7),
    c!("gm", "Gambia", 13.5, -16.6),
    c!("gn", "Guinea", 9.5, -13.7),
    c!("gp", "Guadeloupe", 16.2, -61.5),
    c!("gq", "Äquatorialguinea", 3.8, 8.8),
    c!("gr", "Griechenland", 39.1, 21.8),
    c!("gt", "Guatemala", 14.6, -90.5),
    c!("gu", "Guam", 13.4, 144.8),
    c!("gw", "Guinea-Bissau", 11.9, -15.6),
    c!("gy", "Guyana", 6.8, -58.2),
    c!("hk", "Hongkong", 22.3, 114.2),
    c!("hn", "Honduras", 14.1, -87.2),
    c!("hr", "Kroatien", 45.1, 15.9),
    c!("ht", "Haiti", 18.5, -72.3),
    c!("hu", "Ungarn", 47.2, 19.5),
    c!("id", "Indonesien", -6.2, 106.8),
    c!("ie", "Irland", 53.4, -8.2),
    c!("il", "Israel", 31.0, 34.9),
    c!("im", "Isle of Man", 54.2, -4.5),
    c!("in", "Indien", 20.6, 79.0),
    c!("iq", "Irak", 33.3, 44.4),
    c!("ir", "Iran", 35.7, 51.4),
    c!("is", "Island", 64.9, -19.0),
    c!("it", "Italien", 41.9, 12.6),
    c!("je", "Jersey", 49.2, -2.1),
    c!("jm", "Jamaika", 18.0, -76.8),
    c!("jo", "Jordanien", 31.9, 35.9),
    c!("jp", "Japan", 35.7, 139.7),
    c!("ke", "Kenia", -1.3, 36.8),
    c!("kg", "Kirgisistan", 42.9, 74.6),
    c!("kh", "Kambodscha", 11.6, 104.9),
    c!("ki", "Kiribati", 1.3, 173.0),
    c!("km", "Komoren", -11.7, 43.3),
    c!("kn", "St. Kitts und Nevis", 17.3, -62.7),
    c!("kp", "Nordkorea", 39.0, 125.8),
    c!("kr", "Südkorea", 37.5, 127.0),
    c!("kw", "Kuwait", 29.4, 48.0),
    c!("ky", "Kaimaninseln", 19.3, -81.4),
    c!("kz", "Kasachstan", 43.2, 76.9),
    c!("la", "Laos", 18.0, 102.6),
    c!("lb", "Libanon", 33.9, 35.5),
    c!("lc", "St. Lucia", 14.0, -61.0),
    c!("li", "Liechtenstein", 47.1, 9.5),
    c!("lk", "Sri Lanka", 6.9, 79.9),
    c!("lr", "Liberia", 6.3, -10.8),
    c!("ls", "Lesotho", -29.3, 27.5),
    c!("lt", "Litauen", 55.2, 23.9),
    c!("lu", "Luxemburg", 49.8, 6.1),
    c!("lv", "Lettland", 56.9, 24.6),
    c!("ly", "Libyen", 32.9, 13.2),
    c!("ma", "Marokko", 34.0, -6.8),
    c!("mc", "Monaco", 43.7, 7.4),
    c!("md", "Moldau", 47.4, 28.4),
    c!("me", "Montenegro", 42.4, 19.3),
    c!("mf", "Saint-Martin", 18.1, -63.1),
    c!("mg", "Madagaskar", -18.9, 47.5),
    c!("mh", "Marshallinseln", 7.1, 171.4),
    c!("mk", "Nordmazedonien", 41.6, 21.4),
    c!("ml", "Mali", 12.6, -8.0),
    c!("mm", "Myanmar", 16.8, 96.2),
    c!("mn", "Mongolei", 47.9, 106.9),
    c!("mo", "Macau", 22.2, 113.5),
    c!("mp", "Nördliche Marianen", 15.2, 145.7),
    c!("mq", "Martinique", 14.6, -61.0),
    c!("mr", "Mauretanien", 18.1, -15.9),
    c!("ms", "Montserrat", 16.7, -62.2),
    c!("mt", "Malta", 35.9, 14.4),
    c!("mu", "Mauritius", -20.2, 57.5),
    c!("mv", "Malediven", 4.2, 73.5),
    c!("mw", "Malawi", -13.9, 33.8),
    c!("mx", "Mexiko", 19.4, -99.1),
    c!("my", "Malaysia", 3.1, 101.7),
    c!("mz", "Mosambik", -25.9, 32.6),
    c!("na", "Namibia", -22.6, 17.1),
    c!("nc", "Neukaledonien", -22.3, 166.5),
    c!("ne", "Niger", 13.5, 2.1),
    c!("ng", "Nigeria", 9.1, 8.7),
    c!("ni", "Nicaragua", 12.1, -86.3),
    c!("nl", "Niederlande", 52.1, 5.3),
    c!("no", "Norwegen", 60.5, 8.5),
    c!("np", "Nepal", 27.7, 85.3),
    c!("nr", "Nauru", -0.5, 166.9),
    c!("nz", "Neuseeland", -36.8, 174.8),
    c!("om", "Oman", 23.6, 58.4),
    c!("pa", "Panama", 9.0, -79.5),
    c!("pe", "Peru", -12.0, -77.0),
    c!("pf", "Französisch-Polynesien", -17.5, -149.6),
    c!("pg", "Papua-Neuguinea", -9.4, 147.2),
    c!("ph", "Philippinen", 14.6, 121.0),
    c!("pk", "Pakistan", 33.7, 73.0),
    c!("pl", "Polen", 51.9, 19.1),
    c!("pm", "Saint-Pierre und Miquelon", 46.8, -56.2),
    c!("pr", "Puerto Rico", 18.5, -66.1),
    c!("ps", "Palästina", 31.9, 35.2),
    c!("pt", "Portugal", 39.4, -8.2),
    c!("pw", "Palau", 7.5, 134.6),
    c!("py", "Paraguay", -25.3, -57.6),
    c!("qa", "Katar", 25.3, 51.5),
    c!("re", "Réunion", -20.9, 55.5),
    c!("ro", "Rumänien", 45.9, 25.0),
    c!("rs", "Serbien", 44.0, 21.0),
    c!("ru", "Russland", 55.7, 37.6),
    c!("rw", "Ruanda", -1.9, 30.1),
    c!("sa", "Saudi-Arabien", 24.7, 46.7),
    c!("sb", "Salomonen", -9.4, 160.0),
    c!("sc", "Seychellen", -4.6, 55.5),
    c!("sd", "Sudan", 15.6, 32.5),
    c!("se", "Schweden", 60.1, 18.6),
    c!("sg", "Singapur", 1.35, 103.8),
    c!("si", "Slowenien", 46.2, 14.6),
    c!("sk", "Slowakei", 48.7, 19.7),
    c!("sl", "Sierra Leone", 8.5, -13.2),
    c!("sm", "San Marino", 43.9, 12.4),
    c!("sn", "Senegal", 14.7, -17.4),
    c!("so", "Somalia", 2.0, 45.3),
    c!("sr", "Suriname", 5.8, -55.2),
    c!("ss", "Südsudan", 4.9, 31.6),
    c!("st", "São Tomé und Príncipe", 0.3, 6.7),
    c!("sv", "El Salvador", 13.7, -89.2),
    c!("sx", "Sint Maarten", 18.0, -63.1),
    c!("sy", "Syrien", 33.5, 36.3),
    c!("sz", "Eswatini", -26.3, 31.1),
    c!("tc", "Turks- und Caicosinseln", 21.5, -71.1),
    c!("td", "Tschad", 12.1, 15.0),
    c!("tg", "Togo", 6.1, 1.2),
    c!("th", "Thailand", 13.8, 100.5),
    c!("tj", "Tadschikistan", 38.6, 68.8),
    c!("tl", "Osttimor", -8.6, 125.6),
    c!("tm", "Turkmenistan", 37.9, 58.4),
    c!("tn", "Tunesien", 36.8, 10.2),
    c!("to", "Tonga", -21.1, -175.2),
    c!("tr", "Türkei", 41.0, 29.0),
    c!("tt", "Trinidad und Tobago", 10.7, -61.5),
    c!("tv", "Tuvalu", -8.5, 179.2),
    c!("tw", "Taiwan", 25.0, 121.5),
    c!("tz", "Tansania", -6.8, 39.3),
    c!("ua", "Ukraine", 50.4, 30.5),
    c!("ug", "Uganda", 0.3, 32.6),
    c!("us", "USA", 39.8, -98.6),
    c!("uy", "Uruguay", -34.9, -56.2),
    c!("uz", "Usbekistan", 41.3, 69.2),
    c!("va", "Vatikanstadt", 41.9, 12.45),
    c!("vc", "St. Vincent", 13.2, -61.2),
    c!("ve", "Venezuela", 10.5, -66.9),
    c!("vg", "Brit. Jungferninseln", 18.4, -64.6),
    c!("vi", "Amerik. Jungferninseln", 18.3, -64.9),
    c!("vn", "Vietnam", 10.8, 106.7),
    c!("vu", "Vanuatu", -17.7, 168.3),
    c!("ws", "Samoa", -13.8, -171.8),
    c!("xk", "Kosovo", 42.7, 21.2),
    c!("ye", "Jemen", 15.4, 44.2),
    c!("yt", "Mayotte", -12.8, 45.2),
    c!("za", "Südafrika", -26.2, 28.0),
    c!("zm", "Sambia", -15.4, 28.3),
    c!("zw", "Simbabwe", -17.8, 31.0),
];

/// Länder mit vielen Tor-Relays. Wird nur angezeigt, solange noch keine echten
/// Konsens-Daten vorliegen (erster Start, Tor noch nicht gebootstrappt).
pub const FALLBACK_RELAY_COUNTRIES: &[&str] = &[
    "de", "nl", "us", "fr", "ch", "se", "fi", "ro", "ca", "gb", "at", "lu", "no", "pl", "cz",
    "is", "es", "it", "pt", "dk", "be", "md", "bg", "sg", "jp", "au",
];

pub fn by_code(code: &str) -> Option<&'static Country> {
    let code = normalize(code)?;
    COUNTRIES.iter().find(|c| c.code == code)
}

/// Andere Namen für die Suche: Umgangssprache und Englisch für die häufigsten Relay-Länder.
pub const ALIASES: &[(&str, &str)] = &[
    ("us", "Vereinigte Staaten"),
    ("us", "Amerika"),
    ("us", "United States"),
    ("gb", "England"),
    ("gb", "Vereinigtes Königreich"),
    ("gb", "United Kingdom"),
    ("nl", "Holland"),
    ("nl", "Netherlands"),
    ("de", "Germany"),
    ("ch", "Switzerland"),
    ("se", "Sweden"),
    ("at", "Austria"),
    ("fr", "France"),
    ("fi", "Finland"),
    ("no", "Norway"),
    ("pl", "Poland"),
    ("cz", "Czechia"),
    ("cz", "Tschechische Republik"),
    ("ca", "Canada"),
    ("ro", "Romania"),
    ("lu", "Luxembourg"),
    ("ae", "Vereinigte Arabische Emirate"),
    ("kr", "Korea"),
    ("ru", "Russia"),
    ("jp", "Japan"),
    ("is", "Iceland"),
];

/// Normalisiert Codes (Groß/klein, "uk" -> "gb"). None, wenn kein bekanntes Land.
pub fn normalize(code: &str) -> Option<&'static str> {
    if code.len() != 2 {
        return None;
    }
    let lower = code.to_ascii_lowercase();
    let lower = if lower == "uk" { "gb" } else { lower.as_str() };
    COUNTRIES.iter().find(|c| c.code == lower).map(|c| c.code)
}

pub fn name(code: &str) -> String {
    by_code(code).map(|c| c.name.to_string()).unwrap_or_else(|| code.to_uppercase())
}

/// Ermittelt das Land aus einem Config-Dateinamen.
/// Mullvad: "de-fra-wg-001.conf", Proton: "DE-FREE-12.conf", "wg-CH-7.conf", "proton_nl_3.conf"
///
/// Großgeschriebene Codes haben Vorrang: in "my-laptop-NL-FREE-1" ist NL gemeint, nicht
/// Malaysia (`my`).
pub fn from_filename(stem: &str) -> Option<&'static str> {
    upper_code(stem).or_else(|| tokens(stem).find_map(normalize))
}

/// Nur großgeschriebene Ländercodes, z. B. aus Protons Servernamen "NL-FREE#12" oder "US-CA#7"
/// (der erste Code zählt: CA ist hier Kalifornien, nicht Kanada).
pub fn upper_code(s: &str) -> Option<&'static str> {
    tokens(s).filter(|t| t.chars().all(|c| c.is_ascii_uppercase())).find_map(normalize)
}

fn tokens(s: &str) -> impl Iterator<Item = &str> {
    s.split(['-', '_', '.', ' ', '#']).filter(|t| t.len() == 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filenames() {
        assert_eq!(from_filename("de-fra-wg-001"), Some("de"));
        assert_eq!(from_filename("DE-FREE-12"), Some("de"));
        assert_eq!(from_filename("wg-CH-7"), Some("ch"));
        assert_eq!(from_filename("proton_UK_3"), Some("gb"));
        assert_eq!(from_filename("us-nyc-wg-301"), Some("us"));
        assert_eq!(from_filename("meinvpn"), None);
        assert_eq!(from_filename("my-laptop-NL-FREE-1"), Some("nl"));
        assert_eq!(upper_code("US-CA#12"), Some("us"));
        assert_eq!(upper_code("NL-FREE#3"), Some("nl"));
        assert_eq!(upper_code("my server"), None);
    }

    #[test]
    fn table_is_sane() {
        let mut codes: Vec<&str> = COUNTRIES.iter().map(|c| c.code).collect();
        let n = codes.len();
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), n, "doppelte Codes");
        for c in COUNTRIES {
            assert_eq!(c.code.len(), 2, "{}", c.code);
            assert!(c.code.chars().all(|ch| ch.is_ascii_lowercase()), "{}", c.code);
            assert!(!c.name.is_empty());
            assert!((-60.0..=85.0).contains(&c.lat), "{} lat", c.code);
            assert!((-180.0..=180.0).contains(&c.lon), "{} lon", c.code);
        }
        for (cc, _) in ALIASES {
            assert!(by_code(cc).is_some(), "Alias für unbekanntes Land {cc}");
        }
    }

    #[test]
    fn fallback_known() {
        for c in FALLBACK_RELAY_COUNTRIES {
            assert!(by_code(c).is_some(), "{c} fehlt");
        }
    }

    /// Alle Länder, die im Tor-Konsens vom Dezember 2026 vorkamen (GeoIP von Tor 0.4.9).
    #[test]
    fn consensus_countries_known() {
        let seen = "us de nl fr se at gb ch ca fi ro pl cz it es no jp hu sg bg ua au md dk lu br in za cl ee \
                    lt hk is lv id pt be kr nz my mx gr ie vn hr rs tw tr al co ae sk il cr sc si th ng ba ru \
                    pe cy ar cn kz ma az ph kg bd sa mk am pa hn";
        for cc in seen.split_whitespace() {
            assert!(by_code(cc).is_some(), "{cc} fehlt in der Tabelle");
        }
        // Pseudo-Codes aus der GeoIP-Datenbank sind keine Länder.
        assert!(by_code("eu").is_none());
        assert!(by_code("??").is_none());
    }
}
