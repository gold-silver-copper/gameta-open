//! The viewer's settings: from `--home LAT,LON`, the settings file in the
//! user's config directory (`skywatch/settings.txt`, lines such as
//! `home = 32.72, -117.16`), else the defaults (San Diego). The settings
//! screen (`S`) changes them and saves the file, keeping its comments and
//! any line it does not know. Nothing personal is ever kept in the repo.

use crate::units::Units;
use skyfeeds::geo::LatLon;
use std::path::PathBuf;

/// What the viewer asked to be told about (banners with a soft chime).
#[derive(Clone, Debug, PartialEq)]
pub struct Alerts {
    /// An emergency squawk or declared emergency within this many km of
    /// home (0: never).
    pub emergency_km: f64,
    /// ICAO type designators to announce when one comes within
    /// `nearby_km` of home ("A388", "B748").
    pub types: Vec<String>,
    pub nearby_km: f64,
    /// Callsigns or registrations to announce when they land.
    pub flights: Vec<String>,
    /// A rocket launch from the coast (Vandenberg) within the hour.
    pub launches: bool,
    /// The chime with each banner.
    pub chime: bool,
}

impl Default for Alerts {
    fn default() -> Alerts {
        Alerts {
            emergency_km: 800.0,
            types: [
                "A388", "B748", "A124", "C5M", "B52", "A3ST", "A337", "BLCF", "A400", "U2",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
            nearby_km: 60.0,
            flights: Vec::new(),
            launches: true,
            chime: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub home: LatLon,
    /// What home is called on screen.
    pub home_name: String,
    /// The UI's text scale.
    pub ui_scale: f32,
    /// Hours from UTC for the local clock (from the file; else Pacific
    /// time for San Diego, else the longitude's solar zone, labelled so).
    pub utc_offset_h: Option<f64>,
    /// A contact URL or email for the User-Agent of the APIs that ask for
    /// one (Planespotters requires it): SKYWATCH's own unless the file
    /// says otherwise; an empty `contact =` turns photos off.
    pub contact: Option<String>,
    pub units: Units,
    /// The layers on at start (ids), when the viewer saved a set; else
    /// each layer's own default.
    pub layers: Option<Vec<String>>,
    pub alerts: Alerts,
    /// The welcome was seen.
    pub welcomed: bool,
    /// The selected thing's full card is shown (else a slim strip: V).
    pub card: bool,
    /// The picture's quality held at a level; none: steered by the frame
    /// times (a slow machine gets a lighter picture by itself).
    pub picture: Option<engine::geo::quality::Level>,
    /// The most frames a second (60, or 30 to save the battery).
    pub max_fps: u32,
    /// The download cache's limit, MB (0: none).
    pub cache_mb: u64,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            home: skyfeeds::geo::SAN_DIEGO,
            home_name: "San Diego".into(),
            ui_scale: 1.0,
            utc_offset_h: None,
            contact: Some(skyfeeds::photo::CONTACT.into()),
            units: Units::default(),
            layers: None,
            alerts: Alerts::default(),
            welcomed: false,
            card: true,
            picture: None,
            max_fps: 60,
            cache_mb: 2000,
        }
    }
}

pub fn path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("skywatch").join("settings.txt"))
}

/// "32.72,-117.16" or "32.72, -117.16".
pub fn parse_latlon(s: &str) -> Result<LatLon, String> {
    let (a, b) = s
        .split_once(',')
        .ok_or_else(|| format!("{s:?}: want LAT,LON"))?;
    let lat: f64 = a.trim().parse().map_err(|e| format!("{s:?}: {e}"))?;
    let lon: f64 = b.trim().parse().map_err(|e| format!("{s:?}: {e}"))?;
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return Err(format!("{s:?}: out of range"));
    }
    Ok(LatLon::new(lat, lon))
}

/// "A388, b748 ,," as ["A388", "B748"].
pub fn list(v: &str) -> Vec<String> {
    v.split([',', ' '])
        .map(|s| s.trim().to_uppercase())
        .filter(|s| !s.is_empty())
        .collect()
}

fn on_off(v: &str) -> Option<bool> {
    match v.to_ascii_lowercase().as_str() {
        "on" | "yes" | "true" | "1" => Some(true),
        "off" | "no" | "false" | "0" => Some(false),
        _ => None,
    }
}

/// `auto` (none) or a level, by name.
fn picture_level(v: &str) -> Option<Option<engine::geo::quality::Level>> {
    use engine::geo::quality::Level;
    match v.to_ascii_lowercase().as_str() {
        "auto" => Some(None),
        "high" => Some(Some(Level::High)),
        "medium" => Some(Some(Level::Medium)),
        "low" => Some(Some(Level::Low)),
        _ => None,
    }
}

pub fn picture_name(p: Option<engine::geo::quality::Level>) -> &'static str {
    use engine::geo::quality::Level;
    match p {
        None => "auto",
        Some(Level::High) => "high",
        Some(Level::Medium) => "medium",
        Some(Level::Low) => "low",
    }
}

fn word(b: bool) -> &'static str {
    if b { "on" } else { "off" }
}

/// The keys the app writes (the file's other lines are kept as they are).
const KEYS: [&str; 22] = [
    "home",
    "home_name",
    "ui_scale",
    "utc_offset",
    "contact",
    "units_alt",
    "units_speed",
    "units_dist",
    "units_temp",
    "clock",
    "layers",
    "alert_emergency_km",
    "alert_types",
    "alert_nearby_km",
    "alert_flights",
    "alert_launches",
    "chime",
    "welcomed",
    "card",
    "picture",
    "max_fps",
    "cache_mb",
];

impl Settings {
    /// The settings file's values over the defaults (a missing file is the
    /// defaults; a bad line is reported and skipped).
    pub fn load() -> Settings {
        let mut s = Settings::default();
        let Some(p) = path() else { return s };
        let Ok(text) = std::fs::read_to_string(&p) else {
            return s;
        };
        s.apply(&text, &p.display().to_string());
        s
    }

    pub fn apply(&mut self, text: &str, from: &str) {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                eprintln!("skywatch: {from}: not `key = value`: {line}");
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            let bad = |what: &str| eprintln!("skywatch: {from}: {k}: {v:?} ({what})");
            match k {
                "home" => match parse_latlon(v) {
                    Ok(h) => self.home = h,
                    Err(e) => eprintln!("skywatch: {from}: home: {e}"),
                },
                "home_name" => self.home_name = v.to_string(),
                "ui_scale" => match v.parse::<f32>() {
                    Ok(x) if (0.5..=3.0).contains(&x) => self.ui_scale = x,
                    _ => bad("0.5 to 3"),
                },
                "utc_offset" => match v.parse::<f64>() {
                    Ok(x) if (-14.0..=14.0).contains(&x) => self.utc_offset_h = Some(x),
                    _ => bad("hours"),
                },
                "contact" => self.contact = Some(v.to_string()).filter(|c| !c.is_empty()),
                "units_alt" | "units_speed" | "units_dist" | "units_temp" | "clock" => {
                    if !self.units.set(k, v) {
                        bad("see the settings screen for the choices");
                    }
                }
                "layers" => {
                    self.layers = Some(
                        v.split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect(),
                    )
                }
                "alert_emergency_km" => match v.parse::<f64>() {
                    Ok(x) if x >= 0.0 => self.alerts.emergency_km = x,
                    _ => bad("km, 0 for never"),
                },
                "alert_types" => self.alerts.types = list(v),
                "alert_nearby_km" => match v.parse::<f64>() {
                    Ok(x) if x > 0.0 => self.alerts.nearby_km = x,
                    _ => bad("km"),
                },
                "alert_flights" => self.alerts.flights = list(v),
                "alert_launches" => match on_off(v) {
                    Some(b) => self.alerts.launches = b,
                    None => bad("on or off"),
                },
                "chime" => match on_off(v) {
                    Some(b) => self.alerts.chime = b,
                    None => bad("on or off"),
                },
                "welcomed" => self.welcomed = on_off(v).unwrap_or(true),
                "card" => match v {
                    "full" => self.card = true,
                    "slim" => self.card = false,
                    _ => bad("full or slim"),
                },
                "picture" => match picture_level(v) {
                    Some(l) => self.picture = l,
                    None => bad("auto, high, medium or low"),
                },
                "max_fps" => match v.parse::<u32>() {
                    Ok(x @ (30 | 60)) => self.max_fps = x,
                    _ => bad("60 or 30"),
                },
                "cache_mb" => match v.parse::<u64>() {
                    Ok(x) => self.cache_mb = x,
                    _ => bad("megabytes, 0 for no limit"),
                },
                other => eprintln!("skywatch: {from}: unknown setting {other}"),
            }
        }
    }

    /// The lines for the keys the app writes.
    pub fn lines(&self) -> Vec<String> {
        let mut v = vec![
            format!("home = {:.4}, {:.4}", self.home.lat, self.home.lon),
            format!("home_name = {}", self.home_name),
            format!("ui_scale = {:.2}", self.ui_scale),
        ];
        if let Some(h) = self.utc_offset_h {
            v.push(format!("utc_offset = {h}"));
        }
        if self.contact.as_deref() != Some(skyfeeds::photo::CONTACT) {
            v.push(format!(
                "contact = {}",
                self.contact.clone().unwrap_or_default()
            ));
        }
        v.extend(self.units.lines());
        if let Some(l) = &self.layers {
            v.push(format!("layers = {}", l.join(", ")));
        }
        let a = &self.alerts;
        v.push(format!("alert_emergency_km = {:.0}", a.emergency_km));
        v.push(format!("alert_types = {}", a.types.join(", ")));
        v.push(format!("alert_nearby_km = {:.0}", a.nearby_km));
        v.push(format!("alert_flights = {}", a.flights.join(", ")));
        v.push(format!("alert_launches = {}", word(a.launches)));
        v.push(format!("chime = {}", word(a.chime)));
        v.push(format!("welcomed = {}", word(self.welcomed)));
        v.push(format!(
            "card = {}",
            if self.card { "full" } else { "slim" }
        ));
        v.push(format!("picture = {}", picture_name(self.picture)));
        v.push(format!("max_fps = {}", self.max_fps));
        v.push(format!("cache_mb = {}", self.cache_mb));
        v
    }

    /// `old` (the file as it is) with the app's keys replaced by these
    /// settings: comments and lines the app does not know stay.
    pub fn merged(&self, old: &str) -> String {
        let mut out: Vec<String> = old
            .lines()
            .filter(|l| {
                let k = l.split_once('=').map_or("", |(k, _)| k.trim());
                l.trim_start().starts_with('#') || !KEYS.contains(&k)
            })
            .map(String::from)
            .collect();
        if out.is_empty() {
            out.push("# SKYWATCH settings (the settings screen, S, writes this file)".into());
        }
        out.extend(self.lines());
        out.join("\n") + "\n"
    }

    /// Writes the settings file; says why not on failure.
    pub fn save(&self) -> Result<(), String> {
        let p = path().ok_or("no config directory")?;
        let old = std::fs::read_to_string(&p).unwrap_or_default();
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        std::fs::write(&p, self.merged(&old)).map_err(|e| format!("{}: {e}", p.display()))
    }

    /// Hours from UTC at home at Unix time `t`, and the zone's name.
    pub fn offset(&self, t: f64) -> (f64, String) {
        if let Some(h) = self.utc_offset_h {
            return (h, format!("UTC{h:+}"));
        }
        if self.home == skyfeeds::geo::SAN_DIEGO
            || (self.home.lon > -125.0
                && self.home.lon < -114.0
                && self.home.lat > 32.0
                && self.home.lat < 49.0)
        {
            return pacific(t);
        }
        let h = (self.home.lon / 15.0).round();
        (h, format!("solar UTC{h:+}"))
    }
}

/// US Pacific time at Unix time `t`: daylight time from the second Sunday
/// of March to the first Sunday of November, 2:00 local.
pub fn pacific(t: f64) -> (f64, String) {
    let (y, _, _) = skyfeeds::astro::civil((t / 86_400.0).floor() as i64);
    let sunday = |m: u32, nth: i64| {
        let first = skyfeeds::astro::days_from_civil(y, m, 1);
        // 1970-01-01 was a Thursday (day 4, Sunday 0).
        let wd = (first + 4).rem_euclid(7);
        first + (7 - wd) % 7 + 7 * (nth - 1)
    };
    let start = sunday(3, 2) as f64 * 86_400.0 + 10.0 * 3600.0;
    let end = sunday(11, 1) as f64 * 86_400.0 + 9.0 * 3600.0;
    if (start..end).contains(&t) {
        (-7.0, "PDT".into())
    } else {
        (-8.0, "PST".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_comes_from_the_file() {
        let mut s = Settings::default();
        s.apply(
            "# mine\nhome = 51.5, -0.12\nui_scale = 1.5\nnonsense\n",
            "test",
        );
        assert_eq!(s.home, LatLon::new(51.5, -0.12));
        assert!((s.ui_scale - 1.5).abs() < 1e-6);
        assert!(parse_latlon("91,0").is_err());
    }

    #[test]
    fn photos_have_a_contact_unless_the_file_says_otherwise() {
        let mut s = Settings::default();
        assert_eq!(s.contact.as_deref(), Some(skyfeeds::photo::CONTACT));
        s.apply("contact = me@example.org\n", "test");
        assert_eq!(s.contact.as_deref(), Some("me@example.org"));
        s.apply("contact =\n", "test");
        assert_eq!(s.contact, None);
    }

    #[test]
    fn san_diego_keeps_pacific_time() {
        let s = Settings::default();
        // 2026-07-01 and 2026-12-01, noon UTC.
        assert_eq!(s.offset(1_782_907_200.0).1, "PDT");
        assert_eq!(s.offset(1_796_126_400.0).1, "PST");
    }

    /// What the settings screen saves reads back the same, and the file's
    /// comments and unknown lines survive the save.
    #[test]
    fn a_saved_file_reads_back_and_keeps_its_comments() {
        let mut s = Settings {
            home_name: "Point Loma".into(),
            ..Settings::default()
        };
        s.units.cycle(0, 1);
        s.layers = Some(vec!["radar".into(), "aircraft".into()]);
        s.alerts.flights = vec!["UAL1".into()];
        s.alerts.launches = false;
        s.welcomed = true;
        s.card = false;
        s.picture = Some(engine::geo::quality::Level::Low);
        s.max_fps = 30;
        s.cache_mb = 5000;
        let text = s.merged("# my notes\nhome_name = old\nsomething_new = 3\n");
        assert!(
            text.starts_with("# my notes\nsomething_new = 3\n"),
            "{text}"
        );
        assert_eq!(text.matches("home_name").count(), 1);
        let mut back = Settings::default();
        back.apply(&text, "test");
        assert_eq!(back, s);
    }
}
