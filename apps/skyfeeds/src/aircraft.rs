//! Aircraft as the feeds report them, in SI units, and the parsers of each
//! feed's answer: OpenSky's state vectors and tracks, and the readsb-style
//! aircraft lists of adsb.lol and adsb.fi.

use crate::geo::{FT, KT, LatLon};
use serde_json::Value;

/// Which feed a report came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Origin {
    OpenSky,
    AdsbLol,
    AdsbFi,
}

/// adsb.lol's database flags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    pub military: bool,
    /// adsb.lol's own "interesting" mark.
    pub interesting: bool,
    /// Privacy ICAO address (a rotating, anonymous address).
    pub pia: bool,
    /// On the FAA's limited aircraft data display list.
    pub ladd: bool,
}

impl Flags {
    fn from_bits(b: u64) -> Flags {
        Flags {
            military: b & 1 != 0,
            interesting: b & 2 != 0,
            pia: b & 4 != 0,
            ladd: b & 8 != 0,
        }
    }
}

/// One aircraft at its last report.
#[derive(Clone, Debug, PartialEq)]
pub struct Aircraft {
    /// The ICAO 24-bit address.
    pub hex: u32,
    pub callsign: Option<String>,
    pub registration: Option<String>,
    /// ICAO type designator ("B738", "A321").
    pub type_code: Option<String>,
    /// The feed's description of the type ("BOEING 737 MAX 9").
    pub type_name: Option<String>,
    pub pos: LatLon,
    /// Barometric and geometric (GNSS) altitude, metres.
    pub alt_baro: Option<f64>,
    pub alt_geom: Option<f64>,
    pub on_ground: bool,
    /// Ground speed, m/s.
    pub speed: Option<f64>,
    /// True track over the ground, degrees from north.
    pub track: Option<f64>,
    /// Climb (+) or descent, m/s.
    pub vertical_rate: Option<f64>,
    pub squawk: Option<String>,
    /// ADS-B emitter category ("A3" large, "A7" rotorcraft, ...).
    pub category: Option<String>,
    /// The emergency the transponder declares ("general", "nordo",
    /// "unlawful", "minfuel", "lifeguard", "downed"), none for none.
    pub emergency: Option<String>,
    pub flags: Flags,
    /// When the position was measured, Unix seconds.
    pub seen: f64,
    pub origin: Origin,
}

impl Aircraft {
    /// Altitude, metres: barometric, else geometric, 0 on the ground.
    pub fn alt(&self) -> f64 {
        if self.on_ground {
            return 0.0;
        }
        self.alt_baro.or(self.alt_geom).unwrap_or(0.0).max(0.0)
    }

    /// Hex as six lower-case digits, as the feeds write it.
    pub fn hex_str(&self) -> String {
        hex_str(self.hex)
    }

    /// The callsign, else the registration, else the hex.
    pub fn label(&self) -> String {
        self.callsign
            .clone()
            .or_else(|| self.registration.clone())
            .unwrap_or_else(|| self.hex_str().to_uppercase())
    }

    /// `other`'s newer facts over this one's: its position if it is newer,
    /// and any field it knows that this one doesn't.
    pub fn merge(&mut self, other: &Aircraft) {
        let newer = other.seen > self.seen;
        let keep = |a: &mut Option<String>, b: &Option<String>| {
            if b.is_some() && (newer || a.is_none()) {
                a.clone_from(b);
            }
        };
        keep(&mut self.callsign, &other.callsign);
        keep(&mut self.registration, &other.registration);
        keep(&mut self.type_code, &other.type_code);
        keep(&mut self.type_name, &other.type_name);
        keep(&mut self.category, &other.category);
        keep(&mut self.squawk, &other.squawk);
        let flags = Flags {
            military: self.flags.military || other.flags.military,
            interesting: self.flags.interesting || other.flags.interesting,
            pia: self.flags.pia || other.flags.pia,
            ladd: self.flags.ladd || other.flags.ladd,
        };
        if newer {
            let (cs, reg, ty, tn, cat, sq) = (
                self.callsign.take(),
                self.registration.take(),
                self.type_code.take(),
                self.type_name.take(),
                self.category.take(),
                self.squawk.take(),
            );
            // OpenSky doesn't say: an emergency adsb.lol saw stands.
            let emergency = if other.origin == Origin::OpenSky {
                self.emergency.take()
            } else {
                other.emergency.clone()
            };
            *self = Aircraft {
                emergency,
                callsign: cs,
                registration: reg,
                type_code: ty,
                type_name: tn,
                category: cat,
                squawk: sq,
                ..other.clone()
            };
        }
        self.flags = flags;
    }
}

pub fn hex_str(h: u32) -> String {
    format!("{h:06x}")
}

pub fn parse_hex(s: &str) -> Option<u32> {
    let s = s.trim().trim_start_matches('~');
    if s.is_empty() || s.len() > 6 {
        return None;
    }
    u32::from_str_radix(s, 16).ok()
}

fn text(v: Option<&Value>) -> Option<String> {
    let s = v?.as_str()?.trim();
    (!s.is_empty()).then(|| s.to_string())
}

/// OpenSky's numeric category as the ADS-B emitter category.
fn opensky_category(n: u64) -> Option<&'static str> {
    const C: [&str; 21] = [
        "", "", "A1", "A2", "A3", "A4", "A5", "A6", "A7", "B1", "B2", "B3", "B4", "", "B6", "B7",
        "C1", "C2", "C3", "C4", "C5",
    ];
    C.get(n as usize).copied().filter(|c| !c.is_empty())
}

/// OpenSky's state vectors (`/states/all`, with `extended=1` for the
/// category): (the answer's time, every aircraft with a position).
pub fn parse_opensky(bytes: &[u8]) -> Result<(f64, Vec<Aircraft>), String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("opensky: {e}"))?;
    let time = v
        .get("time")
        .and_then(Value::as_f64)
        .ok_or("opensky: no time")?;
    // An empty sky comes as "states": null.
    let states = v
        .get("states")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut out = Vec::with_capacity(states.len());
    for s in states {
        let Some(s) = s.as_array() else { continue };
        let f = |i: usize| s.get(i).and_then(Value::as_f64);
        let (Some(hex), Some(lon), Some(lat)) = (
            s.first().and_then(Value::as_str).and_then(parse_hex),
            f(5),
            f(6),
        ) else {
            continue;
        };
        out.push(Aircraft {
            hex,
            callsign: text(s.get(1)),
            registration: None,
            type_code: None,
            type_name: None,
            pos: LatLon::new(lat, lon),
            alt_baro: f(7),
            alt_geom: f(13),
            on_ground: s.get(8).and_then(Value::as_bool).unwrap_or(false),
            speed: f(9),
            track: f(10),
            vertical_rate: f(11),
            squawk: text(s.get(14)),
            category: s
                .get(17)
                .and_then(Value::as_u64)
                .and_then(opensky_category)
                .map(str::to_string),
            emergency: None,
            flags: Flags::default(),
            seen: f(3).or(f(4)).unwrap_or(time),
            origin: Origin::OpenSky,
        });
    }
    Ok((time, out))
}

/// A readsb-style answer (aircraft.json: adsb.lol's `/v2/...`, adsb.fi's
/// `/v3/lat/...`): (the answer's time, every aircraft with a position).
pub fn parse_readsb(bytes: &[u8], origin: Origin) -> Result<(f64, Vec<Aircraft>), String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("{origin:?}: {e}"))?;
    let now = v
        .get("now")
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("{origin:?}: no time"))?
        / 1000.0;
    let list = v
        .get("ac")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut out = Vec::with_capacity(list.len());
    for a in list {
        let f = |k: &str| a.get(k).and_then(Value::as_f64);
        let (Some(hex), Some(lat), Some(lon)) = (
            a.get("hex").and_then(Value::as_str).and_then(parse_hex),
            f("lat"),
            f("lon"),
        ) else {
            continue;
        };
        let ground = a.get("alt_baro").and_then(Value::as_str) == Some("ground");
        let emergency = text(a.get("emergency")).filter(|e| e != "none");
        out.push(Aircraft {
            hex,
            callsign: text(a.get("flight")),
            registration: text(a.get("r")),
            type_code: text(a.get("t")),
            type_name: text(a.get("desc")),
            pos: LatLon::new(lat, lon),
            alt_baro: f("alt_baro").map(|x| x * FT),
            alt_geom: f("alt_geom").map(|x| x * FT),
            on_ground: ground,
            speed: f("gs").map(|x| x * KT),
            track: f("track").or(f("true_heading")),
            vertical_rate: f("baro_rate").or(f("geom_rate")).map(|x| x * FT / 60.0),
            squawk: text(a.get("squawk")),
            category: text(a.get("category")),
            emergency,
            flags: Flags::from_bits(a.get("dbFlags").and_then(Value::as_u64).unwrap_or(0)),
            seen: now - f("seen_pos").or(f("seen")).unwrap_or(0.0),
            origin,
        });
    }
    Ok((now, out))
}

/// One point of a flown path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrailPoint {
    pub t: f64,
    pub pos: LatLon,
    /// Metres.
    pub alt: f64,
}

/// OpenSky's `/tracks/all` answer: (the hex, its path).
pub fn parse_opensky_track(bytes: &[u8]) -> Result<(u32, Vec<TrailPoint>), String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("opensky track: {e}"))?;
    let hex = v
        .get("icao24")
        .and_then(Value::as_str)
        .and_then(parse_hex)
        .ok_or("opensky track: no icao24")?;
    let path = v
        .get("path")
        .and_then(Value::as_array)
        .ok_or("opensky track: no path")?;
    let pts = path
        .iter()
        .filter_map(|p| {
            let p = p.as_array()?;
            let f = |i: usize| p.get(i).and_then(Value::as_f64);
            Some(TrailPoint {
                t: f(0)?,
                pos: LatLon::new(f(1)?, f(2)?),
                alt: f(3).unwrap_or(0.0).max(0.0),
            })
        })
        .collect();
    Ok((hex, pts))
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPENSKY: &[u8] = include_bytes!("../samples/opensky.json");
    const ADSBLOL: &[u8] = include_bytes!("../samples/adsblol.json");
    const TRACK: &[u8] = include_bytes!("../samples/opensky_track.json");
    const ADSBFI: &[u8] = include_bytes!("../samples/adsbfi.json");

    #[test]
    fn opensky_reads() {
        let (t, a) = parse_opensky(OPENSKY).unwrap();
        assert!(t > 1.79e9 && !a.is_empty());
        let dal = a
            .iter()
            .find(|x| x.callsign.as_deref() == Some("DAL1824"))
            .unwrap();
        assert_eq!(dal.hex_str(), "ac21e4");
        assert_eq!(dal.squawk.as_deref(), Some("2142"));
        assert!((dal.alt() - 3078.48).abs() < 0.01 && !dal.on_ground);
        assert!(a.iter().any(|x| x.on_ground && x.alt() == 0.0));
        assert_eq!(
            parse_opensky(br#"{"time":5,"states":null}"#).unwrap().1,
            vec![]
        );
    }

    #[test]
    fn adsblol_reads() {
        let (t, a) = parse_readsb(ADSBLOL, Origin::AdsbLol).unwrap();
        assert!(t > 1.79e9 && !a.is_empty());
        let qxe = a.iter().find(|x| x.hex == 0xa8a82f).unwrap();
        assert_eq!(
            (
                qxe.callsign.as_deref(),
                qxe.registration.as_deref(),
                qxe.type_code.as_deref()
            ),
            (Some("QXE2132"), Some("N657QX"), Some("E75L"))
        );
        assert!((qxe.alt() / FT - 16675.0).abs() < 0.5);
        assert!((qxe.speed.unwrap() / KT - 355.3).abs() < 0.01);
        assert!((qxe.vertical_rate.unwrap() * 60.0 / FT - 1280.0).abs() < 0.5);
        assert!((t - qxe.seen - 0.149).abs() < 1e-3);
        assert!(qxe.emergency.is_none() && !qxe.flags.military);
        assert!(
            a.iter().any(|x| x.on_ground),
            "\"ground\" altitude reads as on the ground"
        );
    }

    /// adsb.fi answers in the same shape, with its own origin.
    #[test]
    fn adsbfi_reads() {
        let (t, a) = parse_readsb(ADSBFI, Origin::AdsbFi).unwrap();
        assert!(t > 1.79e9 && !a.is_empty());
        let asa = a.iter().find(|x| x.hex == 0xad3fd6).unwrap();
        assert_eq!(
            (
                asa.callsign.as_deref(),
                asa.type_code.as_deref(),
                asa.origin
            ),
            (Some("ASA574"), Some("B39M"), Origin::AdsbFi)
        );
        assert!((asa.alt() / FT - 13100.0).abs() < 0.5);
        assert_eq!(asa.type_name.as_deref(), Some("BOEING 737 MAX 9"));
    }

    #[test]
    fn tracks_read() {
        let (hex, p) = parse_opensky_track(TRACK).unwrap();
        assert_eq!(hex, 0xac21e4);
        assert!(p.len() > 5 && p.windows(2).all(|w| w[0].t <= w[1].t));
    }

    /// A newer report moves the aircraft; an older one only fills in
    /// what's missing.
    #[test]
    fn reports_merge() {
        let (_, a) = parse_readsb(ADSBLOL, Origin::AdsbLol).unwrap();
        let mut x = a[0].clone();
        let mut older = x.clone();
        older.seen -= 10.0;
        older.pos.lat += 1.0;
        older.registration = None;
        let mut o2 = older.clone();
        o2.merge(&x);
        assert_eq!(o2.pos, x.pos);
        assert_eq!(o2.registration, x.registration, "kept from the newer");
        x.registration = None;
        x.merge(&a[0]);
        assert!(x.registration.is_some());
        let before = x.pos;
        x.merge(&older);
        assert_eq!(x.pos, before, "an older position doesn't win");
    }
}
