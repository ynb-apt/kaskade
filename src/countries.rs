//! Länder-Tabelle: ISO-Code, deutscher und englischer Name, ungefähre Koordinaten (Breite, Länge).
//! Der Punkt liegt meist bei der Hauptstadt bzw. dem typischen Server-Standort,
//! bei großen Ländern nicht in der Mitte. Enthält alle ISO-3166-Länder mit Bevölkerung,
//! damit jedes Land aus dem Tor-Konsens einen Platz auf der Karte hat.

pub struct Country {
    pub code: &'static str,
    /// Deutscher Name.
    pub name: &'static str,
    pub name_en: &'static str,
    pub lat: f64,
    pub lon: f64,
}

macro_rules! c {
    ($code:expr, $name:expr, $name_en:expr, $lat:expr, $lon:expr) => {
        Country { code: $code, name: $name, name_en: $name_en, lat: $lat, lon: $lon }
    };
}

#[rustfmt::skip]
pub const COUNTRIES: &[Country] = &[
    c!("ad", "Andorra", "Andorra", 42.5, 1.5),
    c!("ae", "VAE", "UAE", 24.5, 54.4),
    c!("af", "Afghanistan", "Afghanistan", 34.5, 69.2),
    c!("ag", "Antigua und Barbuda", "Antigua and Barbuda", 17.1, -61.8),
    c!("ai", "Anguilla", "Anguilla", 18.2, -63.1),
    c!("al", "Albanien", "Albania", 41.2, 20.2),
    c!("am", "Armenien", "Armenia", 40.2, 44.5),
    c!("ao", "Angola", "Angola", -8.8, 13.2),
    c!("ar", "Argentinien", "Argentina", -34.6, -58.4),
    c!("as", "Amerikanisch-Samoa", "American Samoa", -14.3, -170.7),
    c!("at", "Österreich", "Austria", 47.5, 14.5),
    c!("au", "Australien", "Australia", -33.8, 151.2),
    c!("aw", "Aruba", "Aruba", 12.5, -70.0),
    c!("ax", "Åland", "Åland", 60.1, 19.9),
    c!("az", "Aserbaidschan", "Azerbaijan", 40.4, 49.9),
    c!("ba", "Bosnien und Herzegowina", "Bosnia and Herzegovina", 43.9, 17.7),
    c!("bb", "Barbados", "Barbados", 13.1, -59.6),
    c!("bd", "Bangladesch", "Bangladesh", 23.8, 90.4),
    c!("be", "Belgien", "Belgium", 50.6, 4.6),
    c!("bf", "Burkina Faso", "Burkina Faso", 12.4, -1.5),
    c!("bg", "Bulgarien", "Bulgaria", 42.7, 25.5),
    c!("bh", "Bahrain", "Bahrain", 26.2, 50.6),
    c!("bi", "Burundi", "Burundi", -3.4, 29.4),
    c!("bj", "Benin", "Benin", 6.5, 2.6),
    c!("bl", "Saint-Barthélemy", "Saint Barthélemy", 17.9, -62.8),
    c!("bm", "Bermuda", "Bermuda", 32.3, -64.8),
    c!("bn", "Brunei", "Brunei", 4.9, 114.9),
    c!("bo", "Bolivien", "Bolivia", -16.5, -68.1),
    c!("bq", "Bonaire", "Bonaire", 12.2, -68.3),
    c!("br", "Brasilien", "Brazil", -23.5, -46.6),
    c!("bs", "Bahamas", "Bahamas", 25.0, -77.4),
    c!("bt", "Bhutan", "Bhutan", 27.5, 89.6),
    c!("bw", "Botsuana", "Botswana", -24.7, 25.9),
    c!("by", "Belarus", "Belarus", 53.9, 27.6),
    c!("bz", "Belize", "Belize", 17.3, -88.8),
    c!("ca", "Kanada", "Canada", 45.4, -75.7),
    c!("cd", "Kongo (Dem. Rep.)", "Congo (DR)", -2.9, 23.6),
    c!("cf", "Zentralafrik. Republik", "Central African Rep.", 4.4, 18.6),
    c!("cg", "Kongo", "Congo", -4.3, 15.3),
    c!("ch", "Schweiz", "Switzerland", 46.8, 8.2),
    c!("ci", "Elfenbeinküste", "Ivory Coast", 5.3, -4.0),
    c!("ck", "Cookinseln", "Cook Islands", -21.2, -159.8),
    c!("cl", "Chile", "Chile", -33.4, -70.6),
    c!("cm", "Kamerun", "Cameroon", 3.9, 11.5),
    c!("cn", "China", "China", 39.9, 116.4),
    c!("co", "Kolumbien", "Colombia", 4.7, -74.1),
    c!("cr", "Costa Rica", "Costa Rica", 9.9, -84.1),
    c!("cu", "Kuba", "Cuba", 23.1, -82.4),
    c!("cv", "Kap Verde", "Cape Verde", 14.9, -23.5),
    c!("cw", "Curaçao", "Curaçao", 12.1, -68.9),
    c!("cy", "Zypern", "Cyprus", 35.1, 33.4),
    c!("cz", "Tschechien", "Czechia", 49.8, 15.5),
    c!("de", "Deutschland", "Germany", 51.2, 10.4),
    c!("dj", "Dschibuti", "Djibouti", 11.6, 43.1),
    c!("dk", "Dänemark", "Denmark", 56.0, 10.0),
    c!("dm", "Dominica", "Dominica", 15.3, -61.4),
    c!("do", "Dominikanische Rep.", "Dominican Republic", 18.5, -69.9),
    c!("dz", "Algerien", "Algeria", 36.8, 3.1),
    c!("ec", "Ecuador", "Ecuador", -0.2, -78.5),
    c!("ee", "Estland", "Estonia", 58.6, 25.0),
    c!("eg", "Ägypten", "Egypt", 30.0, 31.2),
    c!("eh", "Westsahara", "Western Sahara", 27.2, -13.2),
    c!("er", "Eritrea", "Eritrea", 15.3, 38.9),
    c!("es", "Spanien", "Spain", 40.4, -3.7),
    c!("et", "Äthiopien", "Ethiopia", 9.0, 38.7),
    c!("fi", "Finnland", "Finland", 61.9, 25.7),
    c!("fj", "Fidschi", "Fiji", -18.1, 178.4),
    c!("fk", "Falklandinseln", "Falkland Islands", -51.7, -57.9),
    c!("fm", "Mikronesien", "Micronesia", 6.9, 158.2),
    c!("fo", "Färöer", "Faroe Islands", 62.0, -6.8),
    c!("fr", "Frankreich", "France", 46.6, 2.2),
    c!("ga", "Gabun", "Gabon", 0.4, 9.5),
    c!("gb", "Großbritannien", "United Kingdom", 52.4, -1.5),
    c!("gd", "Grenada", "Grenada", 12.1, -61.7),
    c!("ge", "Georgien", "Georgia", 42.3, 43.4),
    c!("gf", "Französisch-Guayana", "French Guiana", 4.9, -52.3),
    c!("gg", "Guernsey", "Guernsey", 49.5, -2.6),
    c!("gh", "Ghana", "Ghana", 5.6, -0.2),
    c!("gi", "Gibraltar", "Gibraltar", 36.1, -5.4),
    c!("gl", "Grönland", "Greenland", 64.2, -51.7),
    c!("gm", "Gambia", "Gambia", 13.5, -16.6),
    c!("gn", "Guinea", "Guinea", 9.5, -13.7),
    c!("gp", "Guadeloupe", "Guadeloupe", 16.2, -61.5),
    c!("gq", "Äquatorialguinea", "Equatorial Guinea", 3.8, 8.8),
    c!("gr", "Griechenland", "Greece", 39.1, 21.8),
    c!("gt", "Guatemala", "Guatemala", 14.6, -90.5),
    c!("gu", "Guam", "Guam", 13.4, 144.8),
    c!("gw", "Guinea-Bissau", "Guinea-Bissau", 11.9, -15.6),
    c!("gy", "Guyana", "Guyana", 6.8, -58.2),
    c!("hk", "Hongkong", "Hong Kong", 22.3, 114.2),
    c!("hn", "Honduras", "Honduras", 14.1, -87.2),
    c!("hr", "Kroatien", "Croatia", 45.1, 15.9),
    c!("ht", "Haiti", "Haiti", 18.5, -72.3),
    c!("hu", "Ungarn", "Hungary", 47.2, 19.5),
    c!("id", "Indonesien", "Indonesia", -6.2, 106.8),
    c!("ie", "Irland", "Ireland", 53.4, -8.2),
    c!("il", "Israel", "Israel", 31.0, 34.9),
    c!("im", "Isle of Man", "Isle of Man", 54.2, -4.5),
    c!("in", "Indien", "India", 20.6, 79.0),
    c!("iq", "Irak", "Iraq", 33.3, 44.4),
    c!("ir", "Iran", "Iran", 35.7, 51.4),
    c!("is", "Island", "Iceland", 64.9, -19.0),
    c!("it", "Italien", "Italy", 41.9, 12.6),
    c!("je", "Jersey", "Jersey", 49.2, -2.1),
    c!("jm", "Jamaika", "Jamaica", 18.0, -76.8),
    c!("jo", "Jordanien", "Jordan", 31.9, 35.9),
    c!("jp", "Japan", "Japan", 35.7, 139.7),
    c!("ke", "Kenia", "Kenya", -1.3, 36.8),
    c!("kg", "Kirgisistan", "Kyrgyzstan", 42.9, 74.6),
    c!("kh", "Kambodscha", "Cambodia", 11.6, 104.9),
    c!("ki", "Kiribati", "Kiribati", 1.3, 173.0),
    c!("km", "Komoren", "Comoros", -11.7, 43.3),
    c!("kn", "St. Kitts und Nevis", "St Kitts and Nevis", 17.3, -62.7),
    c!("kp", "Nordkorea", "North Korea", 39.0, 125.8),
    c!("kr", "Südkorea", "South Korea", 37.5, 127.0),
    c!("kw", "Kuwait", "Kuwait", 29.4, 48.0),
    c!("ky", "Kaimaninseln", "Cayman Islands", 19.3, -81.4),
    c!("kz", "Kasachstan", "Kazakhstan", 43.2, 76.9),
    c!("la", "Laos", "Laos", 18.0, 102.6),
    c!("lb", "Libanon", "Lebanon", 33.9, 35.5),
    c!("lc", "St. Lucia", "St Lucia", 14.0, -61.0),
    c!("li", "Liechtenstein", "Liechtenstein", 47.1, 9.5),
    c!("lk", "Sri Lanka", "Sri Lanka", 6.9, 79.9),
    c!("lr", "Liberia", "Liberia", 6.3, -10.8),
    c!("ls", "Lesotho", "Lesotho", -29.3, 27.5),
    c!("lt", "Litauen", "Lithuania", 55.2, 23.9),
    c!("lu", "Luxemburg", "Luxembourg", 49.8, 6.1),
    c!("lv", "Lettland", "Latvia", 56.9, 24.6),
    c!("ly", "Libyen", "Libya", 32.9, 13.2),
    c!("ma", "Marokko", "Morocco", 34.0, -6.8),
    c!("mc", "Monaco", "Monaco", 43.7, 7.4),
    c!("md", "Moldau", "Moldova", 47.4, 28.4),
    c!("me", "Montenegro", "Montenegro", 42.4, 19.3),
    c!("mf", "Saint-Martin", "Saint Martin", 18.1, -63.1),
    c!("mg", "Madagaskar", "Madagascar", -18.9, 47.5),
    c!("mh", "Marshallinseln", "Marshall Islands", 7.1, 171.4),
    c!("mk", "Nordmazedonien", "North Macedonia", 41.6, 21.4),
    c!("ml", "Mali", "Mali", 12.6, -8.0),
    c!("mm", "Myanmar", "Myanmar", 16.8, 96.2),
    c!("mn", "Mongolei", "Mongolia", 47.9, 106.9),
    c!("mo", "Macau", "Macao", 22.2, 113.5),
    c!("mp", "Nördliche Marianen", "Northern Mariana Isl.", 15.2, 145.7),
    c!("mq", "Martinique", "Martinique", 14.6, -61.0),
    c!("mr", "Mauretanien", "Mauritania", 18.1, -15.9),
    c!("ms", "Montserrat", "Montserrat", 16.7, -62.2),
    c!("mt", "Malta", "Malta", 35.9, 14.4),
    c!("mu", "Mauritius", "Mauritius", -20.2, 57.5),
    c!("mv", "Malediven", "Maldives", 4.2, 73.5),
    c!("mw", "Malawi", "Malawi", -13.9, 33.8),
    c!("mx", "Mexiko", "Mexico", 19.4, -99.1),
    c!("my", "Malaysia", "Malaysia", 3.1, 101.7),
    c!("mz", "Mosambik", "Mozambique", -25.9, 32.6),
    c!("na", "Namibia", "Namibia", -22.6, 17.1),
    c!("nc", "Neukaledonien", "New Caledonia", -22.3, 166.5),
    c!("ne", "Niger", "Niger", 13.5, 2.1),
    c!("ng", "Nigeria", "Nigeria", 9.1, 8.7),
    c!("ni", "Nicaragua", "Nicaragua", 12.1, -86.3),
    c!("nl", "Niederlande", "Netherlands", 52.1, 5.3),
    c!("no", "Norwegen", "Norway", 60.5, 8.5),
    c!("np", "Nepal", "Nepal", 27.7, 85.3),
    c!("nr", "Nauru", "Nauru", -0.5, 166.9),
    c!("nz", "Neuseeland", "New Zealand", -36.8, 174.8),
    c!("om", "Oman", "Oman", 23.6, 58.4),
    c!("pa", "Panama", "Panama", 9.0, -79.5),
    c!("pe", "Peru", "Peru", -12.0, -77.0),
    c!("pf", "Französisch-Polynesien", "French Polynesia", -17.5, -149.6),
    c!("pg", "Papua-Neuguinea", "Papua New Guinea", -9.4, 147.2),
    c!("ph", "Philippinen", "Philippines", 14.6, 121.0),
    c!("pk", "Pakistan", "Pakistan", 33.7, 73.0),
    c!("pl", "Polen", "Poland", 51.9, 19.1),
    c!("pm", "Saint-Pierre und Miquelon", "St Pierre and Miquelon", 46.8, -56.2),
    c!("pr", "Puerto Rico", "Puerto Rico", 18.5, -66.1),
    c!("ps", "Palästina", "Palestine", 31.9, 35.2),
    c!("pt", "Portugal", "Portugal", 39.4, -8.2),
    c!("pw", "Palau", "Palau", 7.5, 134.6),
    c!("py", "Paraguay", "Paraguay", -25.3, -57.6),
    c!("qa", "Katar", "Qatar", 25.3, 51.5),
    c!("re", "Réunion", "Réunion", -20.9, 55.5),
    c!("ro", "Rumänien", "Romania", 45.9, 25.0),
    c!("rs", "Serbien", "Serbia", 44.0, 21.0),
    c!("ru", "Russland", "Russia", 55.7, 37.6),
    c!("rw", "Ruanda", "Rwanda", -1.9, 30.1),
    c!("sa", "Saudi-Arabien", "Saudi Arabia", 24.7, 46.7),
    c!("sb", "Salomonen", "Solomon Islands", -9.4, 160.0),
    c!("sc", "Seychellen", "Seychelles", -4.6, 55.5),
    c!("sd", "Sudan", "Sudan", 15.6, 32.5),
    c!("se", "Schweden", "Sweden", 60.1, 18.6),
    c!("sg", "Singapur", "Singapore", 1.35, 103.8),
    c!("si", "Slowenien", "Slovenia", 46.2, 14.6),
    c!("sk", "Slowakei", "Slovakia", 48.7, 19.7),
    c!("sl", "Sierra Leone", "Sierra Leone", 8.5, -13.2),
    c!("sm", "San Marino", "San Marino", 43.9, 12.4),
    c!("sn", "Senegal", "Senegal", 14.7, -17.4),
    c!("so", "Somalia", "Somalia", 2.0, 45.3),
    c!("sr", "Suriname", "Suriname", 5.8, -55.2),
    c!("ss", "Südsudan", "South Sudan", 4.9, 31.6),
    c!("st", "São Tomé und Príncipe", "São Tomé and Príncipe", 0.3, 6.7),
    c!("sv", "El Salvador", "El Salvador", 13.7, -89.2),
    c!("sx", "Sint Maarten", "Sint Maarten", 18.0, -63.1),
    c!("sy", "Syrien", "Syria", 33.5, 36.3),
    c!("sz", "Eswatini", "Eswatini", -26.3, 31.1),
    c!("tc", "Turks- und Caicosinseln", "Turks and Caicos", 21.5, -71.1),
    c!("td", "Tschad", "Chad", 12.1, 15.0),
    c!("tg", "Togo", "Togo", 6.1, 1.2),
    c!("th", "Thailand", "Thailand", 13.8, 100.5),
    c!("tj", "Tadschikistan", "Tajikistan", 38.6, 68.8),
    c!("tl", "Osttimor", "Timor-Leste", -8.6, 125.6),
    c!("tm", "Turkmenistan", "Turkmenistan", 37.9, 58.4),
    c!("tn", "Tunesien", "Tunisia", 36.8, 10.2),
    c!("to", "Tonga", "Tonga", -21.1, -175.2),
    c!("tr", "Türkei", "Turkey", 41.0, 29.0),
    c!("tt", "Trinidad und Tobago", "Trinidad and Tobago", 10.7, -61.5),
    c!("tv", "Tuvalu", "Tuvalu", -8.5, 179.2),
    c!("tw", "Taiwan", "Taiwan", 25.0, 121.5),
    c!("tz", "Tansania", "Tanzania", -6.8, 39.3),
    c!("ua", "Ukraine", "Ukraine", 50.4, 30.5),
    c!("ug", "Uganda", "Uganda", 0.3, 32.6),
    c!("us", "USA", "USA", 39.8, -98.6),
    c!("uy", "Uruguay", "Uruguay", -34.9, -56.2),
    c!("uz", "Usbekistan", "Uzbekistan", 41.3, 69.2),
    c!("va", "Vatikanstadt", "Vatican City", 41.9, 12.45),
    c!("vc", "St. Vincent", "St Vincent", 13.2, -61.2),
    c!("ve", "Venezuela", "Venezuela", 10.5, -66.9),
    c!("vg", "Brit. Jungferninseln", "British Virgin Isl.", 18.4, -64.6),
    c!("vi", "Amerik. Jungferninseln", "US Virgin Islands", 18.3, -64.9),
    c!("vn", "Vietnam", "Vietnam", 10.8, 106.7),
    c!("vu", "Vanuatu", "Vanuatu", -17.7, 168.3),
    c!("ws", "Samoa", "Samoa", -13.8, -171.8),
    c!("xk", "Kosovo", "Kosovo", 42.7, 21.2),
    c!("ye", "Jemen", "Yemen", 15.4, 44.2),
    c!("yt", "Mayotte", "Mayotte", -12.8, 45.2),
    c!("za", "Südafrika", "South Africa", -26.2, 28.0),
    c!("zm", "Sambia", "Zambia", -15.4, 28.3),
    c!("zw", "Simbabwe", "Zimbabwe", -17.8, 31.0),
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

/// Andere Namen für die Suche (zusätzlich zum deutschen und englischen Namen).
pub const ALIASES: &[(&str, &str)] = &[
    ("us", "Vereinigte Staaten"),
    ("us", "United States"),
    ("us", "Amerika"),
    ("us", "America"),
    ("gb", "England"),
    ("gb", "Vereinigtes Königreich"),
    ("gb", "Great Britain"),
    ("gb", "Britain"),
    ("nl", "Holland"),
    ("cz", "Tschechische Republik"),
    ("cz", "Czech Republic"),
    ("ae", "Vereinigte Arabische Emirate"),
    ("ae", "United Arab Emirates"),
    ("kr", "Korea"),
    ("tr", "Türkiye"),
    ("ci", "Côte d'Ivoire"),
    ("mk", "Macedonia"),
    ("tl", "East Timor"),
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

/// Name in der Sprache der Oberfläche; unbekannte Codes groß geschrieben.
pub fn name(code: &str) -> String {
    by_code(code).map(|c| t!(c.name, c.name_en).to_string()).unwrap_or_else(|| code.to_uppercase())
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
            assert!(!c.name.is_empty() && !c.name_en.is_empty());
            // Passt in den Titel des Rollen-Menüs und die Liste im Land-Kasten.
            assert!(c.name.chars().count() <= 26 && c.name_en.chars().count() <= 26, "{} zu lang", c.code);
            assert!((-60.0..=85.0).contains(&c.lat), "{} lat", c.code);
            assert!((-180.0..=180.0).contains(&c.lon), "{} lon", c.code);
        }
        for (cc, _) in ALIASES {
            assert!(by_code(cc).is_some(), "Alias für unbekanntes Land {cc}");
        }
        // Auch übersetzt: eindeutig und nicht länger.
        for l in crate::i18n::Lang::ALL {
            crate::i18n::set(l);
            let mut names: Vec<String> = COUNTRIES.iter().map(|c| name(c.code)).collect();
            assert!(names.iter().all(|n| n.chars().count() <= 26), "{}: {names:?}", l.key());
            names.sort();
            names.dedup();
            assert_eq!(names.len(), COUNTRIES.len(), "{}: ein Name steht doppelt da", l.key());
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
