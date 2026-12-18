//! Plain words for the codes the feeds speak: METAR and TAF weather ("wind
//! from the west at 9 knots, 10 miles or more visibility, few clouds at
//! 2,500 feet, 18 C"), flight categories, hazard areas, squawk codes,
//! ADS-B emitter categories and ICAO type designators (OpenFlights'
//! `planes.dat`, ODbL, kept in the crate).

use crate::astro::clock;
use crate::wx::{Hazard, HazardKind, Metar, TafPeriod};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::OnceLock;

/// Appends `x` rounded to an integer with thousands commas ("2,500") to `out`.
pub fn write_thousands(out: &mut String, x: f64) {
    if !x.is_finite() {
        out.push('0');
        return;
    }
    let n = x.round() as i64;
    if n < 0 {
        out.push('-');
    }
    let mut v = n.unsigned_abs();
    let mut buf = [0u8; 26];
    let mut idx = buf.len();
    let mut group = 0u8;
    loop {
        if group == 3 {
            idx -= 1;
            if let Some(slot) = buf.get_mut(idx) {
                *slot = b',';
            }
            group = 0;
        }
        idx -= 1;
        if let Some(slot) = buf.get_mut(idx) {
            *slot = b'0' + (v % 10) as u8;
        }
        v /= 10;
        group += 1;
        if v == 0 {
            break;
        }
    }
    if let Some(s) = buf.get(idx..).and_then(|b| std::str::from_utf8(b).ok()) {
        out.push_str(s);
    }
}

/// "2,500".
pub fn thousands(x: f64) -> String {
    let mut out = String::with_capacity(16);
    write_thousands(&mut out, x);
    out
}

/// The sixteen-point compass in words: 270 -> "west", 300 -> "west-northwest".
pub fn direction(deg: f64) -> &'static str {
    const P: [&str; 16] = [
        "north",
        "north-northeast",
        "northeast",
        "east-northeast",
        "east",
        "east-southeast",
        "southeast",
        "south-southeast",
        "south",
        "south-southwest",
        "southwest",
        "west-southwest",
        "west",
        "west-northwest",
        "northwest",
        "north-northwest",
    ];
    let i = ((deg.rem_euclid(360.0) + 11.25) / 22.5) as usize % 16;
    P.get(i).copied().unwrap_or("north")
}

/// "wind from the west at 9 knots, gusting 20", "calm", "wind variable
/// at 4 knots"; none when nothing is known.
pub fn wind(dir: Option<f64>, kt: Option<f64>, gust: Option<f64>) -> Option<String> {
    let kt = kt?;
    if kt < 0.5 {
        return Some("calm".into());
    }
    let mut out = String::with_capacity(48);
    match dir {
        Some(d) => {
            let _ = write!(out, "wind from the {} at {kt:.0} knots", direction(d));
        }
        None => {
            let _ = write!(out, "wind variable at {kt:.0} knots");
        }
    }
    if let Some(g) = gust {
        let _ = write!(out, ", gusting {g:.0}");
    }
    Some(out)
}

/// A cloud layer: ("FEW", 2500) -> "few clouds at 2,500 feet".
pub fn cloud(cover: &str, base_ft: Option<f64>) -> String {
    let (head, prefix) = match cover {
        "SKC" | "CLR" | "NCD" | "NSC" => return "clear sky".into(),
        "CAVOK" => return "clear, good visibility".into(),
        "FEW" => ("few clouds", " at "),
        "SCT" => ("scattered clouds", " at "),
        "BKN" => ("broken clouds", " at "),
        "OVC" => ("overcast", " at "),
        "VV" | "OVX" => ("sky hidden", ", can see up "),
        other => (other, " at "),
    };
    let mut out = String::from(head);
    if let Some(b) = base_ft {
        out.push_str(prefix);
        write_thousands(&mut out, b);
        out.push_str(" feet");
    }
    out
}

/// METAR present weather in words: "-RA BR" -> "light rain, mist";
/// "+TSRA" -> "heavy thunderstorm with rain"; "VCSH" -> "showers nearby".
pub fn weather(codes: &str) -> String {
    codes
        .split_whitespace()
        .map(weather_group)
        .collect::<Vec<_>>()
        .join(", ")
}

fn weather_group(g: &str) -> String {
    let (intensity, mut rest) = match g.as_bytes().first() {
        Some(b'-') => ("light ", g.get(1..).unwrap_or("")),
        Some(b'+') => ("heavy ", g.get(1..).unwrap_or("")),
        _ => ("", g),
    };
    let nearby = rest.starts_with("VC");
    if nearby {
        rest = rest.get(2..).unwrap_or("");
    }
    let mut words: Vec<&str> = Vec::new();
    let mut thunder = false;
    let mut showers = false;
    let mut i = 0;
    while let Some(code) = rest.get(i..i + 2) {
        i += 2;
        let w = match code {
            "TS" => {
                thunder = true;
                continue;
            }
            "SH" => {
                showers = true;
                continue;
            }
            "MI" => "shallow",
            "BC" => "patches of",
            "PR" => "partial",
            "DR" => "drifting",
            "BL" => "blowing",
            "FZ" => "freezing",
            "DZ" => "drizzle",
            "RA" => "rain",
            "SN" => "snow",
            "SG" => "snow grains",
            "IC" => "ice crystals",
            "PL" => "ice pellets",
            "GR" => "hail",
            "GS" => "small hail",
            "UP" => "unknown precipitation",
            "BR" => "mist",
            "FG" => "fog",
            "FU" => "smoke",
            "VA" => "volcanic ash",
            "DU" => "dust",
            "SA" => "sand",
            "HZ" => "haze",
            "PY" => "spray",
            "PO" => "dust whirls",
            "SQ" => "squalls",
            "FC" => "funnel cloud",
            "SS" => "sandstorm",
            "DS" => "duststorm",
            _ => return g.to_string(),
        };
        words.push(w);
    }
    let what = words.join(" ");
    let mut s = match (thunder, showers, what.is_empty()) {
        (true, _, true) => "thunderstorm".to_string(),
        (true, _, false) => format!("thunderstorm with {what}"),
        (false, true, true) => "showers".to_string(),
        (false, true, false) => format!("{what} showers"),
        (false, false, _) => what,
    };
    s.insert_str(0, intensity);
    if nearby {
        s.push_str(" nearby");
    }
    s
}

/// The flight category from the ceiling (lowest broken, overcast or
/// hidden-sky layer, feet) and visibility (statute miles), by the FAA's
/// bands. None when neither is known.
pub fn flight_category(
    ceiling_ft: Option<f64>,
    visibility_mi: Option<f64>,
) -> Option<&'static str> {
    let ceiling_ft = ceiling_ft.filter(|x| x.is_finite());
    let visibility_mi = visibility_mi.filter(|x| x.is_finite());
    if ceiling_ft.is_none() && visibility_mi.is_none() {
        return None;
    }
    let c = ceiling_ft.unwrap_or(f64::INFINITY);
    let v = visibility_mi.unwrap_or(f64::INFINITY);
    Some(if c < 500.0 || v < 1.0 {
        "LIFR"
    } else if c < 1000.0 || v < 3.0 {
        "IFR"
    } else if c <= 3000.0 || v <= 5.0 {
        "MVFR"
    } else {
        "VFR"
    })
}

/// What a flight category means.
pub fn category_meaning(cat: &str) -> &'static str {
    match cat {
        "VFR" => "good flying weather: clouds above 3,000 feet and more than 5 miles visibility",
        "MVFR" => "marginal: clouds 1,000 to 3,000 feet or 3 to 5 miles visibility",
        "IFR" => "poor: clouds 500 to 1,000 feet or 1 to 3 miles visibility; instruments needed",
        "LIFR" => "very poor: clouds below 500 feet or under 1 mile visibility",
        _ => "unknown",
    }
}

/// The lowest broken, overcast or hidden-sky layer, feet.
pub fn ceiling(clouds: &[(String, Option<f64>)]) -> Option<f64> {
    clouds
        .iter()
        .filter(|(c, _)| matches!(c.as_str(), "BKN" | "OVC" | "VV" | "OVX"))
        .filter_map(|(_, b)| (*b).filter(|x| x.is_finite()))
        .min_by(f64::total_cmp)
}

fn join(parts: Vec<String>) -> String {
    let s = parts.join(", ");
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => s,
    }
}

impl Metar {
    /// "Wind from the west at 9 knots, 10 miles or more visibility, few
    /// clouds at 2,500 feet, 18 C".
    pub fn plain(&self) -> String {
        let mut v = Vec::new();
        v.extend(wind(self.wind_dir, self.wind_kt, self.gust_kt));
        if let Some(x) = self.visibility_mi {
            v.push(if x >= 10.0 {
                "10 miles or more visibility".to_string()
            } else {
                format!("{} miles visibility", trim(x))
            });
        }
        if let Some(w) = &self.weather {
            v.push(weather(w));
        }
        v.extend(self.clouds.iter().map(|(c, b)| cloud(c, *b)));
        if let Some(t) = self.temp_c {
            v.push(format!("{t:.0} C"));
        }
        join(v)
    }

    /// The flight category it reports, else the one its clouds and
    /// visibility give.
    pub fn flight_category(&self) -> Option<&str> {
        self.category
            .as_deref()
            .or_else(|| flight_category(ceiling(&self.clouds), self.visibility_mi))
    }
}

fn trim(x: f64) -> String {
    if (x - x.round()).abs() < 0.01 {
        format!("{x:.0}")
    } else {
        format!("{x:.1}").trim_end_matches('0').to_string()
    }
}

impl TafPeriod {
    /// "From 02:00 UTC: wind variable at 4 knots, more than 6 miles
    /// visibility, showers nearby, scattered clouds at 2,500 feet";
    /// "Sometimes, 06:00 to 10:00 UTC: ...", "40% chance, ...".
    pub fn plain(&self) -> String {
        let span = format!("{} to {} UTC", hm(self.from), hm(self.to));
        let when = match (self.change.as_deref(), self.probability) {
            (Some("FM"), _) => format!("From {} UTC", hm(self.from)),
            (Some("BECMG"), _) => format!("Becoming, {span}"),
            (Some("TEMPO"), Some(p)) => format!("{p:.0}% chance at times, {span}"),
            (Some("TEMPO"), None) => format!("At times, {span}"),
            (_, Some(p)) => format!("{p:.0}% chance, {span}"),
            _ => span,
        };
        let mut v = Vec::new();
        v.extend(wind(self.wind_dir, self.wind_kt, self.gust_kt));
        if let Some(x) = self.visibility_mi {
            v.push(if x >= 6.0 {
                "more than 6 miles visibility".to_string()
            } else {
                format!("{} miles visibility", trim(x))
            });
        }
        if let Some(w) = &self.weather {
            v.push(weather(w));
        }
        v.extend(self.clouds.iter().map(|(c, b)| cloud(c, *b)));
        format!("{when}: {}", v.join(", "))
    }
}

fn hm(t: f64) -> String {
    clock(t).get(..5).unwrap_or("").to_string()
}

/// A hazard code in words: "CONVECTIVE" -> "thunderstorms", "MT_OBSC" ->
/// "mountains hidden in cloud".
pub fn hazard_name(code: &str) -> String {
    match code {
        "CONVECTIVE" | "TS" | "TSGR" => "thunderstorms".into(),
        "TURB" => "turbulence".into(),
        "TURB-LO" => "turbulence below 18,000 feet".into(),
        "TURB-HI" => "turbulence above 18,000 feet".into(),
        "ICE" | "ICING" => "icing".into(),
        "IFR" => "low clouds and poor visibility".into(),
        "MT_OBSC" | "MTN OBSCN" | "MT OBSC" => "mountains hidden in cloud".into(),
        "VA" | "ASH" => "volcanic ash".into(),
        "TC" => "tropical cyclone".into(),
        "MTW" => "mountain waves".into(),
        "LLWS" => "low-level wind shear".into(),
        "SFC_WND" => "strong surface winds".into(),
        "DS" => "duststorm".into(),
        "SS" => "sandstorm".into(),
        "RDOACT CLD" => "radioactive cloud".into(),
        other => other.to_lowercase().replace('_', " "),
    }
}

impl Hazard {
    /// "Moderate turbulence from 20,000 to 31,000 feet, until 18:00 UTC
    /// (SIGMET)".
    pub fn plain(&self) -> String {
        let severity = match self.severity.as_deref() {
            Some("MOD") => "moderate ",
            Some("SEV") => "severe ",
            Some("LGT") => "light ",
            _ => "",
        };
        let mut s = format!("{severity}{}", hazard_name(&self.hazard));
        match (self.base_ft, self.top_ft) {
            (Some(b), Some(t)) => {
                s.push_str(" from ");
                write_thousands(&mut s, b);
                s.push_str(" to ");
                write_thousands(&mut s, t);
                s.push_str(" feet");
            }
            (None, Some(t)) => {
                s.push_str(" from the ground to ");
                write_thousands(&mut s, t);
                s.push_str(" feet");
            }
            (Some(b), None) => {
                s.push_str(" above ");
                write_thousands(&mut s, b);
                s.push_str(" feet");
            }
            (None, None) => {}
        }
        if let Some(to) = self.to {
            let _ = write!(s, ", until {} UTC", hm(to));
        }
        let kind = match self.kind {
            HazardKind::Sigmet => "SIGMET",
            HazardKind::Airmet | HazardKind::GAirmet => "AIRMET",
            HazardKind::IntlSigmet => "international SIGMET",
        };
        let _ = write!(s, " ({kind})");
        let mut c = s.chars();
        match c.next() {
            Some(f) => f.to_uppercase().chain(c).collect(),
            None => s,
        }
    }
}

/// What a squawk code means, for the codes with a fixed meaning (US use
/// where countries differ); none for an ordinary assigned code.
pub fn squawk(code: &str) -> Option<&'static str> {
    Some(match code {
        "7500" => "hijacking",
        "7600" => "radio failure",
        "7700" => "emergency",
        "7400" => "drone lost its control link",
        "7777" => "military interceptor",
        "1200" => "flying by sight, not talking to air traffic control",
        "7000" => "flying by sight (Europe)",
        "1202" => "glider",
        "1255" => "firefighting",
        "1277" => "search and rescue",
        "2000" => "entering controlled airspace, no code given yet",
        "0000" => "no code set",
        _ => return None,
    })
}

/// The ADS-B emitter category in words ("A3" -> "large airliner").
pub fn emitter_category(cat: &str) -> Option<&'static str> {
    Some(match cat {
        "A1" => "light aircraft",
        "A2" => "small aircraft",
        "A3" => "large aircraft",
        "A4" => "Boeing 757-sized aircraft",
        "A5" => "heavy aircraft",
        "A6" => "high-performance aircraft",
        "A7" => "helicopter",
        "B1" => "glider",
        "B2" => "balloon or airship",
        "B3" => "parachutist or skydiver",
        "B4" => "ultralight or hang glider",
        "B6" => "drone",
        "B7" => "spacecraft",
        "C1" => "emergency vehicle on the ground",
        "C2" => "service vehicle on the ground",
        "C3" => "fixed obstacle",
        "C4" => "cluster obstacle",
        "C5" => "line obstacle",
        _ => return None,
    })
}

/// The transponder's declared emergency in words.
pub fn emergency(kind: &str) -> &str {
    match kind {
        "general" => "emergency",
        "lifeguard" => "medical flight",
        "minfuel" => "low on fuel",
        "nordo" => "radio failure",
        "unlawful" => "hijacking",
        "downed" => "aircraft down",
        "reserved" => "emergency (reserved code)",
        other => other,
    }
}

const PLANES: &str = include_str!("planes.dat");

/// An ICAO type designator's name from OpenFlights' table ("B38M" ->
/// "Boeing 737 MAX 8"); about 250 common types and the unusual ones the
/// interest rules know ("C17"). The feeds' own
/// description (`Aircraft::type_name`) covers the rest.
pub fn type_name(icao: &str) -> Option<&'static str> {
    static TABLE: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut m = HashMap::with_capacity(300);
        for l in PLANES.lines() {
            // Names may hold commas; the codes are the last two fields.
            let mut f = l.rsplitn(3, ',').map(|s| s.trim_matches('"'));
            if let (Some(code), Some(_iata), Some(name)) = (f.next(), f.next(), f.next())
                && !code.is_empty()
            {
                m.entry(code).or_insert(name);
            }
        }
        m
    });
    let trimmed = icao.trim();
    let mut buf = [0u8; 16];
    let lookup = if trimmed.is_ascii() && trimmed.len() <= buf.len() {
        for (d, &b) in buf.iter_mut().zip(trimmed.as_bytes()) {
            *d = b.to_ascii_uppercase();
        }
        let s = std::str::from_utf8(buf.get(..trimmed.len()).unwrap_or(&[])).unwrap_or("");
        return table
            .get(s)
            .copied()
            .or_else(|| crate::traffic::unusual_type(s));
    } else {
        trimmed.to_ascii_uppercase()
    };
    table
        .get(lookup.as_str())
        .copied()
        .or_else(|| crate::traffic::unusual_type(&lookup))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_winds() {
        assert_eq!(thousands(2500.0), "2,500");
        assert_eq!(thousands(31000.0), "31,000");
        assert_eq!(thousands(900.0), "900");
        assert_eq!(direction(270.0), "west");
        assert_eq!(direction(300.0), "west-northwest");
        assert_eq!(direction(359.0), "north");
        assert_eq!(
            wind(Some(270.0), Some(9.0), None).as_deref(),
            Some("wind from the west at 9 knots")
        );
        assert_eq!(wind(None, Some(0.0), None).as_deref(), Some("calm"));
        assert_eq!(
            wind(None, Some(4.0), Some(15.0)).as_deref(),
            Some("wind variable at 4 knots, gusting 15")
        );
    }

    #[test]
    fn weather_codes() {
        assert_eq!(weather("-RA BR"), "light rain, mist");
        assert_eq!(weather("+TSRA"), "heavy thunderstorm with rain");
        assert_eq!(weather("VCSH"), "showers nearby");
        assert_eq!(weather("-SHSN"), "light snow showers");
        assert_eq!(weather("FZFG"), "freezing fog");
        assert_eq!(weather("XYZ"), "XYZ", "unknown codes stay as they are");
    }

    #[test]
    fn categories() {
        assert_eq!(flight_category(None, Some(10.0)), Some("VFR"));
        assert_eq!(flight_category(Some(2500.0), Some(10.0)), Some("MVFR"));
        assert_eq!(flight_category(Some(800.0), Some(10.0)), Some("IFR"));
        assert_eq!(flight_category(Some(5000.0), Some(0.5)), Some("LIFR"));
        assert_eq!(flight_category(None, None), None);
        assert_eq!(flight_category(Some(f64::NAN), None), None);
        assert_eq!(flight_category(Some(f64::NAN), Some(2.0)), Some("IFR"));
        let clouds = vec![
            ("FEW".into(), Some(500.0)),
            ("BKN".into(), Some(f64::NAN)),
            ("BKN".into(), Some(1200.0)),
        ];
        assert_eq!(ceiling(&clouds), Some(1200.0), "few clouds are no ceiling");
    }

    #[test]
    fn metars_and_tafs_in_words() {
        let m = crate::wx::parse_metars(
            &crate::net::gunzip(include_bytes!("../samples/metars.cache.csv.gz")).unwrap(),
        )
        .unwrap();
        let c = m.iter().find(|x| x.station == "CYAH").unwrap();
        assert_eq!(
            c.plain(),
            "Wind from the north at 5 knots, 2.5 miles visibility, light snow, overcast at 1,100 feet, -3 C"
        );
        assert_eq!(c.flight_category(), Some("IFR"));
        let t = crate::wx::parse_tafs(include_bytes!("../samples/taf.json")).unwrap();
        let p = t[0].periods[1].plain();
        assert!(
            p.starts_with("From 02:00 UTC: wind variable at 4 knots, more than 6 miles"),
            "{p}"
        );
        assert!(
            p.contains("showers nearby, scattered clouds at 2,500 feet"),
            "{p}"
        );
    }

    #[test]
    fn hazards_in_words() {
        let a = crate::wx::parse_airsigmets(include_bytes!("../samples/airsigmet.json")).unwrap();
        let turb = a.iter().find(|h| h.hazard == "TURB").unwrap();
        let p = turb.plain();
        assert!(
            p.starts_with("Turbulence from 20,000 to 31,000 feet, until "),
            "{p}"
        );
        assert!(p.ends_with("(SIGMET)"));
        let g = crate::wx::parse_gairmets(include_bytes!("../samples/gairmet.json")).unwrap();
        let lo = g.iter().find(|h| h.hazard == "TURB-LO").unwrap();
        assert!(
            lo.plain().starts_with(
                "Moderate turbulence below 18,000 feet from the ground to 10,000 feet"
            )
        );
    }

    #[test]
    fn codes_and_types() {
        assert_eq!(squawk("7700"), Some("emergency"));
        assert_eq!(squawk("4521"), None);
        assert_eq!(emitter_category("A7"), Some("helicopter"));
        assert_eq!(type_name("B38M"), Some("Boeing 737 MAX 8"));
        assert_eq!(type_name("a20n"), Some("Airbus A320neo"));
        assert_eq!(type_name("C17"), Some("C-17 Globemaster"));
        assert_eq!(type_name("QQQQ"), None);
    }
}
