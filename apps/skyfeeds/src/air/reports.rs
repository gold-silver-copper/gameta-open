//! What pilots report and forecasters warn of, from NOAA's Aviation
//! Weather Center (public): every pilot report (PIREP, turbulence and
//! icing) and airliner position report (AIREP, with the wind and
//! temperature measured aloft) of the last hours, the whole world in one
//! cached file; and the centre weather advisories (CWA).
//!
//! The winds-aloft forecast tables (FB) were discontinued with the NAM
//! model (2026); the AIREPs' measured winds and the GFS winds (`gfs`)
//! take their place.

use super::parse::{num, string};
use crate::astro::iso_unix;
use crate::geo::LatLon;
use crate::reference::csv_fields;
use serde_json::Value;

pub const REPORTS: &str = "https://aviationweather.gov/data/cache/aircraftreports.cache.csv.gz";
pub const CWA: &str = "https://aviationweather.gov/api/data/cwa?format=json";
/// The cache file is rewritten every few minutes; asked every ten.
pub const EVERY: f64 = 600.0;

/// A layer of turbulence or icing.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    /// "NEG", "TRC", "LGT", "LGT-MOD", "MOD", "MOD-SEV", "SEV", "EXTM".
    pub intensity: String,
    /// "CAT" (clear air), "CHOP"; "RIME", "CLEAR", "MIXED" for icing.
    pub kind: Option<String>,
    pub base_ft: Option<f64>,
    pub top_ft: Option<f64>,
}

impl Layer {
    /// "moderate", "light to moderate", "none"...
    pub fn intensity_plain(&self) -> String {
        self.intensity
            .split('-')
            .map(|w| match w {
                "NEG" | "NIL" => "none",
                "TRC" | "TRACE" => "a trace of",
                "LGT" => "light",
                "MOD" => "moderate",
                "SEV" => "severe",
                "EXTM" | "EXTRM" => "extreme",
                o => o,
            })
            .collect::<Vec<_>>()
            .join(" to ")
    }

    /// Worst first: 0 none ... 5 extreme.
    pub fn severity(&self) -> u8 {
        self.intensity
            .split('-')
            .map(|w| match w {
                "LGT" | "TRC" => 1,
                "MOD" => 3,
                "SEV" => 4,
                "EXTM" | "EXTRM" => 5,
                _ => 0,
            })
            .max()
            .unwrap_or(0)
    }
}

/// What the report is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportKind {
    Pirep,
    /// An urgent PIREP (UUA): severe weather.
    Urgent,
    /// An airliner's automatic position report.
    Airep,
}

/// One report from an aircraft.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub kind: ReportKind,
    pub time: f64,
    pub pos: LatLon,
    pub alt_ft: Option<f64>,
    /// The aircraft type (PIREP) or callsign (AIREP).
    pub aircraft: Option<String>,
    pub turbulence: Option<Layer>,
    pub icing: Option<Layer>,
    pub temp_c: Option<f64>,
    pub wind_dir: Option<f64>,
    pub wind_kt: Option<f64>,
    pub raw: String,
}

impl Report {
    /// "Moderate turbulence (clear air) at 36,900 feet" plus the wind and
    /// temperature, "reported 12 minutes ago by a B77W".
    pub fn plain(&self, now: f64) -> String {
        let mut parts = Vec::new();
        if let Some(t) = &self.turbulence {
            let k = match t.kind.as_deref() {
                Some("CAT") => " (clear air)",
                Some("CHOP") => " (chop)",
                _ => "",
            };
            parts.push(if t.severity() == 0 {
                "smooth air".to_string()
            } else {
                format!("{} turbulence{k}", t.intensity_plain())
            });
        }
        if let Some(i) = &self.icing {
            parts.push(if i.severity() == 0 {
                "no ice".to_string()
            } else {
                let k = i
                    .kind
                    .as_deref()
                    .map(|k| format!(" {}", k.to_lowercase()))
                    .unwrap_or_default();
                format!("{}{k} ice", i.intensity_plain())
            });
        }
        if let (Some(d), Some(s)) = (self.wind_dir, self.wind_kt) {
            parts.push(format!(
                "wind from the {} at {s:.0} knots",
                crate::words::direction(d)
            ));
        }
        if let Some(t) = self.temp_c {
            parts.push(format!("{t:.0} C"));
        }
        let mut s = parts.join(", ");
        if let Some(c) = s.get(..1) {
            s = c.to_uppercase() + s.get(1..).unwrap_or("");
        }
        if let Some(a) = self.alt_ft {
            s += &format!(" at {} feet", crate::words::thousands(a));
        }
        let ago = ((now - self.time) / 60.0).max(0.0);
        let by = self
            .aircraft
            .as_ref()
            .map(|a| format!(" by {a}"))
            .unwrap_or_default();
        let urgent = if self.kind == ReportKind::Urgent {
            " (urgent)"
        } else {
            ""
        };
        format!("{s}, reported {ago:.0} minutes ago{by}{urgent}")
    }
}

/// The reports cache file (gunzipped).
pub fn parse_reports(text: &[u8]) -> Result<Vec<Report>, String> {
    let text = String::from_utf8_lossy(text);
    let mut lines = text.lines();
    let head = csv_fields(lines.next().ok_or("aircraft reports: empty")?);
    if head.first().map(String::as_str) != Some("receipt_time") {
        return Err("aircraft reports: not the reports file".into());
    }
    // Columns by position: the file repeats its names for second layers.
    let mut out = Vec::new();
    for l in lines {
        let r = csv_fields(l);
        let f = |i: usize| r.get(i).map(|s| s.trim()).filter(|s| !s.is_empty());
        let n = |i: usize| f(i).and_then(|s| s.parse::<f64>().ok());
        // No time stamp. (A "bad location" is placed roughly: kept.)
        if f(3).is_some() {
            continue;
        }
        let (Some(lat), Some(lon), Some(time)) = (n(9), n(10), f(1).and_then(iso_unix)) else {
            continue;
        };
        if lat == 0.0 && lon == 0.0 {
            continue;
        }
        let layer = |kind: usize, int: usize, base: usize, top: usize| {
            f(int).map(|i| Layer {
                intensity: i.to_uppercase(),
                kind: f(kind).map(str::to_string),
                base_ft: n(base),
                top_ft: n(top),
            })
        };
        let kind = match f(42) {
            Some("AIREP") => ReportKind::Airep,
            Some(k) if k.starts_with("Urgent") => ReportKind::Urgent,
            _ => ReportKind::Pirep,
        };
        out.push(Report {
            kind,
            time,
            pos: LatLon::new(lat, lon),
            alt_ft: n(11).filter(|a| *a > 0.0),
            aircraft: f(8).map(str::to_string),
            turbulence: layer(18, 19, 20, 21),
            icing: layer(28, 29, 30, 31),
            temp_c: n(38),
            wind_dir: n(39),
            wind_kt: n(40),
            raw: f(43).unwrap_or("").to_string(),
        });
    }
    Ok(out)
}

/// A centre weather advisory: a short-notice warning from a US en-route
/// centre's weather unit.
#[derive(Clone, Debug, PartialEq)]
pub struct Cwa {
    /// "ZFW", and its name ("Fort Worth").
    pub centre: String,
    pub name: Option<String>,
    /// "IFR", "TS", "TURB", "ICE"...
    pub hazard: String,
    pub qualifier: Option<String>,
    pub from: Option<f64>,
    pub until: Option<f64>,
    pub area: Vec<LatLon>,
    pub base_ft: Option<f64>,
    pub top_ft: Option<f64>,
    pub raw: String,
}

impl Cwa {
    /// "Fort Worth centre warns of very low clouds or fog (LIFR) until 03:00 UTC".
    pub fn plain(&self) -> String {
        let what = match self.hazard.as_str() {
            "IFR" => "low clouds or poor visibility",
            "TS" | "CONVECTIVE" => "thunderstorms",
            "TURB" => "turbulence",
            "ICE" => "icing",
            "LLWS" => "wind shear near the ground",
            o => o,
        };
        let q = self
            .qualifier
            .as_ref()
            .map(|q| format!(" ({q})"))
            .unwrap_or_default();
        let until = self
            .until
            .map(|u| {
                format!(
                    " until {} UTC",
                    crate::astro::clock(u).get(..5).unwrap_or("")
                )
            })
            .unwrap_or_default();
        let who = self.name.as_deref().unwrap_or(&self.centre);
        format!("{who} centre warns of {what}{q}{until}")
    }
}

/// The CWA answer (empty when there are none: the API says 204).
pub fn parse_cwas(bytes: &[u8]) -> Result<Vec<Cwa>, String> {
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Ok(Vec::new());
    }
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("cwa: {e}"))?;
    let a = v.as_array().ok_or("cwa: not a list")?;
    Ok(a.iter()
        .filter_map(|c| {
            let area: Vec<LatLon> = c
                .get("coords")?
                .as_array()?
                .iter()
                .filter_map(|p| Some(LatLon::new(num(p.get("lat"))?, num(p.get("lon"))?)))
                .collect();
            Some(Cwa {
                centre: string(c.get("cwsu"))?,
                name: string(c.get("name")),
                hazard: string(c.get("hazard")).unwrap_or_default(),
                qualifier: string(c.get("qualifier")),
                from: num(c.get("validTimeFrom")),
                until: num(c.get("validTimeTo")),
                area,
                base_ft: num(c.get("base")),
                top_ft: num(c.get("top")),
                raw: string(c.get("rawText")).unwrap_or_default(),
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_read() {
        let v = parse_reports(include_bytes!("../../samples/air/aircraftreports.csv")).unwrap();
        assert_eq!(v.len(), 7, "the two with no time dropped");
        let ice = v
            .iter()
            .find(|r| r.aircraft.as_deref() == Some("C56X"))
            .unwrap();
        let i = ice.icing.as_ref().unwrap();
        assert_eq!(
            (i.intensity.as_str(), i.kind.as_deref(), i.severity()),
            ("MOD", Some("RIME"), 3)
        );
        assert_eq!(ice.alt_ft, Some(24_000.0));
        let airep = v
            .iter()
            .find(|r| r.aircraft.as_deref() == Some("AAL20"))
            .unwrap();
        assert_eq!(
            (airep.kind, airep.wind_dir, airep.wind_kt, airep.temp_c),
            (ReportKind::Airep, Some(302.0), Some(45.0), Some(-51.0))
        );
        assert!(v.iter().any(|r| r.kind == ReportKind::Urgent));
        let cat = v
            .iter()
            .find(|r| {
                r.turbulence
                    .as_ref()
                    .is_some_and(|t| t.kind.as_deref() == Some("CAT"))
            })
            .unwrap();
        assert!(
            cat.plain(cat.time + 600.0)
                .starts_with("Moderate turbulence (clear air), wind from the")
        );
        assert!(
            cat.plain(cat.time + 600.0)
                .contains("reported 10 minutes ago")
        );
        let c = parse_cwas(include_bytes!("../../samples/air/cwa.json")).unwrap();
        let c = c.first().unwrap();
        assert_eq!(c.area.len(), 7);
        assert_eq!(
            c.plain(),
            "Fort Worth centre warns of low clouds or poor visibility (LIFR) until 03:00 UTC"
        );
    }
}
