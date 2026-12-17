//! The house log (local, pure): every aircraft that passes within a few
//! kilometres of home, one line each in an append-only file in the data
//! directory (`house-log.jsonl`): when, how close, how high, how fast,
//! what it was. Then "today", the records (the first of each type, the
//! highest, lowest, fastest, closest, the rarest types) and counts by
//! airline and type.

use crate::geo::{self, LatLon};
use crate::traffic::Traffic;
use serde_json::{Value, json};
use std::collections::HashMap;

/// The file, in the cache directory.
pub const FILE: &str = "house-log.jsonl";
/// A pass ends when the aircraft leaves the circle or has no news for
/// this long.
pub const QUIET: f64 = 300.0;

/// One aircraft's pass over home.
#[derive(Clone, Debug, PartialEq)]
pub struct Pass {
    pub hex: u32,
    pub callsign: Option<String>,
    pub registration: Option<String>,
    pub type_code: Option<String>,
    pub type_name: Option<String>,
    pub military: bool,
    /// First and last report inside the circle, Unix seconds.
    pub first: f64,
    pub last: f64,
    /// When it was closest, how far (metres over the ground), and how
    /// high then (metres).
    pub closest_t: f64,
    pub closest_m: f64,
    pub closest_alt_m: f64,
    pub max_alt_m: f64,
    pub min_alt_m: f64,
    /// Metres a second.
    pub max_speed: f64,
}

impl Pass {
    /// "SWA1234 (B38M)", else the registration, else the hex.
    pub fn label(&self) -> String {
        let who = self
            .callsign
            .clone()
            .or_else(|| self.registration.clone())
            .unwrap_or_else(|| format!("{:06X}", self.hex));
        match &self.type_code {
            Some(t) => format!("{who} ({t})"),
            None => who,
        }
    }

    /// The airline's ICAO code from the callsign ("SWA" of "SWA1234").
    pub fn airline(&self) -> Option<String> {
        let c = self.callsign.as_deref()?;
        let head: String = c.chars().take(3).collect();
        let next = c.chars().nth(3);
        (head.len() == 3
            && head.chars().all(|x| x.is_ascii_uppercase())
            && next.is_some_and(|x| x.is_ascii_digit()))
        .then_some(head)
    }

    fn to_json(&self) -> Value {
        json!({
            "hex": format!("{:06x}", self.hex),
            "callsign": self.callsign, "reg": self.registration,
            "type": self.type_code, "type_name": self.type_name, "mil": self.military,
            "first": self.first, "last": self.last,
            "closest_t": self.closest_t, "closest_m": self.closest_m,
            "closest_alt_m": self.closest_alt_m,
            "max_alt_m": self.max_alt_m, "min_alt_m": self.min_alt_m,
            "max_speed": self.max_speed,
        })
    }

    fn from_json(v: &Value) -> Option<Pass> {
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
        let f = |k: &str| v.get(k).and_then(Value::as_f64);
        Some(Pass {
            hex: crate::aircraft::parse_hex(v.get("hex")?.as_str()?)?,
            callsign: s("callsign"),
            registration: s("reg"),
            type_code: s("type"),
            type_name: s("type_name"),
            military: v.get("mil").and_then(Value::as_bool).unwrap_or(false),
            first: f("first")?,
            last: f("last")?,
            closest_t: f("closest_t")?,
            closest_m: f("closest_m")?,
            closest_alt_m: f("closest_alt_m").unwrap_or(0.0),
            max_alt_m: f("max_alt_m").unwrap_or(0.0),
            min_alt_m: f("min_alt_m").unwrap_or(0.0),
            max_speed: f("max_speed").unwrap_or(0.0),
        })
    }

    /// One line of the file.
    pub fn line(&self) -> String {
        format!("{}\n", self.to_json())
    }
}

/// The records of the log.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Records {
    pub highest: Option<Pass>,
    pub lowest: Option<Pass>,
    pub fastest: Option<Pass>,
    pub closest: Option<Pass>,
    /// The first pass of each type, newest first.
    pub firsts: Vec<Pass>,
    /// Types seen only once (or the fewest times), with their pass.
    pub rarest: Vec<Pass>,
}

/// The most closed passes kept in memory, newest (the file keeps all).
pub const MAX_PASSES: usize = 200_000;

/// The log: closed passes (shared, so a copy of the log is cheap) and
/// those under way.
#[derive(Clone, Debug, Default)]
pub struct HouseLog {
    pub passes: std::sync::Arc<Vec<Pass>>,
    open: HashMap<u32, Pass>,
}

impl HouseLog {
    /// The log from its file's text (lines that don't read are skipped).
    pub fn load(text: &str) -> HouseLog {
        let mut passes: Vec<Pass> = text
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter_map(|v| Pass::from_json(&v))
            .collect();
        passes.drain(..passes.len().saturating_sub(MAX_PASSES));
        HouseLog {
            passes: std::sync::Arc::new(passes),
            open: HashMap::new(),
        }
    }

    /// Passes under way.
    pub fn open(&self) -> impl Iterator<Item = &Pass> {
        self.open.values()
    }

    /// Looks at `traffic` at `t`: aircraft in the air within `radius_m`
    /// of `home` open or extend a pass; the passes that ended are
    /// returned (and kept) to be appended to the file.
    pub fn observe(&mut self, traffic: &Traffic, home: LatLon, radius_m: f64, t: f64) -> Vec<Pass> {
        for (hex, track) in &traffic.tracks {
            let a = &track.now;
            if a.on_ground || t - a.seen > QUIET {
                continue;
            }
            let d = geo::distance(home, a.pos);
            if d > radius_m {
                continue;
            }
            let alt = a.alt();
            let speed = a.speed.unwrap_or(0.0);
            let p = self.open.entry(*hex).or_insert_with(|| Pass {
                hex: *hex,
                callsign: None,
                registration: None,
                type_code: None,
                type_name: None,
                military: false,
                first: a.seen,
                last: a.seen,
                closest_t: a.seen,
                closest_m: d,
                closest_alt_m: alt,
                max_alt_m: alt,
                min_alt_m: alt,
                max_speed: speed,
            });
            p.callsign = a.callsign.clone().or(p.callsign.take());
            p.registration = a.registration.clone().or(p.registration.take());
            p.type_code = a.type_code.clone().or(p.type_code.take());
            p.type_name = a.type_name.clone().or(p.type_name.take());
            p.military |= a.flags.military;
            p.last = p.last.max(a.seen);
            if d < p.closest_m {
                p.closest_m = d;
                p.closest_t = a.seen;
                p.closest_alt_m = alt;
            }
            p.max_alt_m = p.max_alt_m.max(alt);
            p.min_alt_m = p.min_alt_m.min(alt);
            p.max_speed = p.max_speed.max(speed);
        }
        let ended: Vec<u32> = self
            .open
            .iter()
            .filter(|(hex, p)| {
                let gone = traffic.tracks.get(hex).is_none_or(|tr| {
                    let a = &tr.now;
                    a.on_ground || geo::distance(home, a.pos) > radius_m
                });
                gone || t - p.last > QUIET
            })
            .map(|(h, _)| *h)
            .collect();
        let mut out = Vec::new();
        for h in ended {
            if let Some(p) = self.open.remove(&h) {
                out.push(p);
            }
        }
        if !out.is_empty() {
            let passes = std::sync::Arc::make_mut(&mut self.passes);
            passes.extend(out.iter().cloned());
            passes.drain(..passes.len().saturating_sub(MAX_PASSES));
        }
        out
    }

    /// Passes that began at or after `t0`, newest first.
    pub fn since(&self, t0: f64) -> Vec<&Pass> {
        let mut v: Vec<&Pass> = self
            .passes
            .iter()
            .chain(self.open.values())
            .filter(|p| p.first >= t0)
            .collect();
        v.sort_by(|a, b| b.first.total_cmp(&a.first));
        v
    }

    /// Today's passes (the local day: `utc_offset_s` east of UTC).
    pub fn today(&self, now: f64, utc_offset_s: f64) -> Vec<&Pass> {
        let local = now + utc_offset_s;
        let midnight = local - local.rem_euclid(86_400.0) - utc_offset_s;
        self.since(midnight)
    }

    /// The records over every closed pass.
    pub fn records(&self) -> Records {
        let all: &[Pass] = &self.passes;
        let best = |f: &dyn Fn(&Pass) -> f64| -> Option<Pass> {
            all.iter().max_by(|a, b| f(a).total_cmp(&f(b))).cloned()
        };
        let mut firsts: HashMap<String, &Pass> = HashMap::new();
        let mut counts: HashMap<String, usize> = HashMap::new();
        for p in all {
            let Some(t) = &p.type_code else { continue };
            *counts.entry(t.clone()).or_default() += 1;
            let e = firsts.entry(t.clone()).or_insert(p);
            if p.first < e.first {
                *e = p;
            }
        }
        let mut firsts: Vec<Pass> = firsts.into_values().cloned().collect();
        firsts.sort_by(|a, b| b.first.total_cmp(&a.first));
        let fewest = counts.values().copied().min().unwrap_or(0);
        let rarest = firsts
            .iter()
            .filter(|p| p.type_code.as_ref().and_then(|t| counts.get(t)) == Some(&fewest))
            .cloned()
            .collect();
        Records {
            highest: best(&|p| p.max_alt_m),
            lowest: best(&|p| -p.min_alt_m),
            fastest: best(&|p| p.max_speed),
            closest: best(&|p| -(p.closest_m.powi(2) + p.closest_alt_m.powi(2)).sqrt()),
            firsts,
            rarest,
        }
    }

    /// Passes by type code, most first.
    pub fn by_type(&self) -> Vec<(String, usize)> {
        count(self.passes.iter().filter_map(|p| p.type_code.clone()))
    }

    /// Passes by airline (ICAO code from the callsign), most first.
    pub fn by_airline(&self) -> Vec<(String, usize)> {
        count(self.passes.iter().filter_map(Pass::airline))
    }
}

fn count(it: impl Iterator<Item = String>) -> Vec<(String, usize)> {
    let mut m: HashMap<String, usize> = HashMap::new();
    for k in it {
        *m.entry(k).or_default() += 1;
    }
    let mut v: Vec<(String, usize)> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aircraft::{Aircraft, Flags, Origin};
    use crate::geo::{FT, KT, SAN_DIEGO};

    fn report(
        hex: u32,
        cs: &str,
        ty: &str,
        pos: LatLon,
        alt_ft: f64,
        kt: f64,
        seen: f64,
    ) -> Aircraft {
        Aircraft {
            hex,
            callsign: Some(cs.into()),
            registration: None,
            type_code: Some(ty.into()),
            type_name: None,
            pos,
            alt_baro: Some(alt_ft * FT),
            alt_geom: None,
            on_ground: false,
            speed: Some(kt * KT),
            track: Some(90.0),
            vertical_rate: None,
            squawk: None,
            category: None,
            emergency: None,
            flags: Flags::default(),
            seen,
            origin: Origin::AdsbFi,
        }
    }

    /// Two aircraft fly across home's circle; each pass closes when it
    /// leaves, is written as a line and read back, and counts as records.
    #[test]
    fn passes_are_logged_and_counted() {
        let mut log = HouseLog::default();
        let mut traffic = Traffic::default();
        let mut written = String::new();
        for i in 0..30 {
            let t = 1_000_000.0 + f64::from(i) * 10.0;
            let east = -6000.0 + f64::from(i) * 400.0;
            let a = report(
                1,
                "SWA1234",
                "B38M",
                geo::travel(SAN_DIEGO, 90.0, east),
                3000.0,
                180.0,
                t,
            );
            let b = report(
                2,
                "UAE215",
                "A388",
                geo::travel(geo::travel(SAN_DIEGO, 0.0, 1500.0), 90.0, east),
                9000.0,
                250.0,
                t,
            );
            traffic.apply(&[a, b], t, 600.0, 3600.0);
            for p in log.observe(&traffic, SAN_DIEGO, 5000.0, t) {
                written += &p.line();
            }
        }
        assert_eq!(log.passes.len(), 2, "both left the circle");
        let back = HouseLog::load(&written);
        assert_eq!(back.passes.len(), log.passes.len());
        for (a, b) in back.passes.iter().zip(log.passes.iter()) {
            assert_eq!(
                (a.hex, a.label(), a.first, a.last),
                (b.hex, b.label(), b.first, b.last)
            );
            assert!(
                (a.closest_m - b.closest_m).abs() < 1e-6
                    && (a.max_alt_m - b.max_alt_m).abs() < 1e-6
            );
        }
        let swa = back.passes.iter().find(|p| p.hex == 1).unwrap();
        assert!(swa.closest_m < 250.0);
        assert_eq!(
            (swa.label(), swa.airline().as_deref()),
            ("SWA1234 (B38M)".to_string(), Some("SWA"))
        );
        let r = back.records();
        assert_eq!(r.highest.map(|p| p.hex), Some(2));
        assert_eq!(r.fastest.map(|p| p.hex), Some(2));
        assert_eq!(r.closest.map(|p| p.hex), Some(1));
        assert_eq!(r.firsts.len(), 2);
        assert_eq!(
            back.by_airline(),
            [("SWA".to_string(), 1), ("UAE".to_string(), 1)]
        );
        assert_eq!(back.today(1_000_400.0, 0.0).len(), 2);
        assert!(back.since(1_000_400.0).is_empty());
    }

    /// Years of passes load as the newest [`MAX_PASSES`].
    #[test]
    fn the_log_in_memory_is_bounded() {
        let line = |i: usize| {
            format!(
                "{{\"hex\":\"{:06x}\",\"first\":{i},\"last\":{i},\"closest_t\":{i},\"closest_m\":1.0,\"closest_alt_m\":1.0,\"max_alt_m\":1.0,\"min_alt_m\":1.0,\"max_speed\":1.0,\"mil\":false}}\n",
                i % 0xffffff
            )
        };
        let text: String = (0..MAX_PASSES + 10).map(line).collect();
        let log = HouseLog::load(&text);
        assert_eq!(log.passes.len(), MAX_PASSES);
        assert_eq!(log.passes.first().map(|p| p.first), Some(10.0));
    }
}
