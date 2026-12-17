//! The FAA's National Airspace System status (nasstatus.faa.gov, public,
//! US airports): ground stops, ground delay programs, arrival and
//! departure delays, closures, de-icing, and the runways in use with the
//! arrival rate: the core of "why is this flight late".

use super::parse::{num, string};
use crate::astro::iso_unix;
use crate::geo::LatLon;
use serde_json::Value;

pub const EVENTS: &str = "https://nasstatus.faa.gov/api/airport-events";
/// The FAA refreshes it every minute or so; asked every two.
pub const EVERY: f64 = 120.0;

/// A ground stop: departures for the airport held at their origins.
#[derive(Clone, Debug, PartialEq)]
pub struct GroundStop {
    pub from: Option<f64>,
    pub until: Option<f64>,
    pub reason: String,
    /// "HIGH", "MEDIUM", "LOW": how likely it is to be extended.
    pub extension: Option<String>,
    /// Which centres' departures are held (none: all).
    pub facilities: Vec<String>,
}

/// A ground delay program: departures for the airport given later slots.
#[derive(Clone, Debug, PartialEq)]
pub struct GroundDelay {
    pub from: Option<f64>,
    pub until: Option<f64>,
    pub average_min: Option<f64>,
    pub reason: String,
    /// Departures within this many miles are included.
    pub scope_mi: Option<f64>,
}

/// Arrivals or departures running late.
#[derive(Clone, Debug, PartialEq)]
pub struct Delay {
    pub average_min: Option<f64>,
    /// "increasing", "decreasing", or none.
    pub trend: Option<String>,
    pub reason: String,
    pub updated: Option<f64>,
}

/// A closure (the airport, or to some traffic), from its NOTAM.
#[derive(Clone, Debug, PartialEq)]
pub struct Closure {
    pub from: Option<f64>,
    pub until: Option<f64>,
    /// The NOTAM as written.
    pub notam: String,
    /// What it closes to, in the NOTAM's words ("TO NON SKED TRANSIENT GA
    /// ACFT"); none: closed to everyone.
    pub except: Option<String>,
}

/// One US airport's events.
#[derive(Clone, Debug, PartialEq)]
pub struct AirportStatus {
    /// The FAA location id ("SAN", not "KSAN").
    pub airport: String,
    pub name: Option<String>,
    pub pos: Option<LatLon>,
    pub ground_stop: Option<GroundStop>,
    pub ground_delay: Option<GroundDelay>,
    pub arrival_delay: Option<Delay>,
    pub departure_delay: Option<Delay>,
    pub closures: Vec<Closure>,
    pub deicing: bool,
    /// Runways landing on and taking off from ("28L, 28R").
    pub arrival_runways: Option<String>,
    pub departure_runways: Option<String>,
    /// Arrivals it can take an hour.
    pub arrival_rate: Option<f64>,
}

fn time(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_str).and_then(iso_unix)
}

fn facilities(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::Array(a)) => a.iter().filter_map(|x| string(Some(x))).collect(),
        Some(Value::String(s)) => s
            .split([',', ' '])
            .filter(|x| !x.is_empty())
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

/// The FAA's airport events answer.
pub fn parse(bytes: &[u8]) -> Result<Vec<AirportStatus>, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("nas status: {e}"))?;
    let list = v.as_array().ok_or("nas status: not a list")?;
    let mut out = Vec::new();
    for e in list {
        let Some(airport) = string(e.get("airportId")) else {
            continue;
        };
        let obj = |k: &str| e.get(k).filter(|x| x.is_object());
        let ground_stop = obj("groundStop").map(|g| GroundStop {
            from: time(g.get("startTime")),
            until: time(g.get("endTime")),
            reason: string(g.get("impactingCondition")).unwrap_or_default(),
            extension: string(g.get("probabilityOfExtension")),
            facilities: facilities(g.get("includedFacilities")),
        });
        let ground_delay = obj("groundDelay").map(|g| GroundDelay {
            from: time(g.get("startTime")),
            until: time(g.get("endTime")),
            average_min: num(g.get("avgDelay")),
            reason: string(g.get("impactingCondition")).unwrap_or_default(),
            scope_mi: num(g.get("departureScope")),
        });
        let delay = |k: &str| {
            obj(k).map(|d| Delay {
                average_min: num(d.get("averageDelay")),
                trend: string(d.get("trend")),
                reason: string(d.get("reason")).unwrap_or_default(),
                updated: time(d.get("updateTime")),
            })
        };
        let closures = ["airportClosure", "freeForm"]
            .iter()
            .filter_map(|k| obj(k))
            .map(|c| Closure {
                from: time(c.get("startTime")),
                until: time(c.get("endTime")),
                notam: string(c.get("simpleText")).unwrap_or_default(),
                except: string(c.get("text")),
            })
            .collect();
        let config = obj("airportConfig");
        let cfg = |k: &str| config.and_then(|c| string(c.get(k)));
        out.push(AirportStatus {
            name: string(e.get("airportLongName")),
            pos: num(e.get("latitude"))
                .zip(num(e.get("longitude")))
                .map(|(a, o)| LatLon::new(a, o)),
            ground_stop,
            ground_delay,
            arrival_delay: delay("arrivalDelay"),
            departure_delay: delay("departureDelay"),
            closures,
            deicing: obj("deicing").is_some(),
            arrival_runways: cfg("arrivalRunwayConfig"),
            departure_runways: cfg("departureRunwayConfig"),
            arrival_rate: config.and_then(|c| num(c.get("arrivalRate"))),
            airport,
        });
    }
    Ok(out)
}

/// The FAA's delay reasons in plain words: "WEATHER / LOW CEILINGS" and
/// "WX:Low Ceilings" are "bad weather (low clouds)"; "VOL:Volume" is "a
/// lot of traffic".
pub fn reason(r: &str) -> String {
    let parts: Vec<String> = r
        .split(['/', ':', ';'])
        .map(|p| p.trim().to_lowercase())
        .filter(|p| !p.is_empty())
        .collect();
    let word = |p: &str| -> Option<&'static str> {
        Some(match p {
            "wx" | "weather" => "bad weather",
            "vol" | "volume" | "compacted demand" | "multi-taxi" => "a lot of traffic",
            "rwy" | "runway" | "runway construction" | "construction" => "runway work",
            "eq" | "equipment" | "equipment outage" => "equipment trouble",
            "tm initiatives" | "tmi" | "mit" | "traffic management" => "traffic management",
            "stfd" | "staffing" => "too few controllers",
            "low ceilings" | "ceilings" | "low clouds" => "low clouds",
            "thunderstorms" | "tstms" | "ts" => "thunderstorms",
            "wind" | "winds" | "high winds" => "strong wind",
            "fog" | "low visibility" | "visibility" => "poor visibility",
            "snow" | "snow/ice" | "ice" => "snow and ice",
            "rain" => "rain",
            "other" => "other reasons",
            "vip" | "vip movement" => "a VIP movement",
            "security" => "security",
            "airshow" | "air show" => "an air show",
            "rwy-taxi" | "rwy/taxi" => "runway or taxiway work",
            _ => return None,
        })
    };
    let words: Vec<String> = parts
        .iter()
        .map(|p| word(p).map_or_else(|| p.clone(), str::to_string))
        .collect();
    match words.as_slice() {
        [] => "no reason given".into(),
        [one] => one.clone(),
        [first, rest @ ..] => {
            let rest: Vec<&String> = rest.iter().filter(|r| *r != first).collect();
            if rest.is_empty() {
                first.clone()
            } else {
                let r: Vec<&str> = rest.iter().map(|s| s.as_str()).collect();
                format!("{first} ({})", r.join(", "))
            }
        }
    }
}

/// A closure NOTAM's remark in plain words: "TO NON SKED TRANSIENT GA
/// ACFT EXC 24HR PPR 702-261-7775" is "to unscheduled visiting private
/// aircraft except with 24 hours' notice". Phone numbers and contacts
/// are dropped.
pub fn notam_words(s: &str) -> String {
    let s = s.to_uppercase();
    let s = s.split(" CTC ").next().unwrap_or("");
    let words: Vec<&str> = s
        .split_whitespace()
        .filter(|w| !w.chars().any(|c| c.is_ascii_digit()) || w.ends_with("HR"))
        .collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while let Some(w) = words.get(i) {
        let next = words.get(i + 1).copied();
        let (text, used) = match (*w, next) {
            ("NON", Some("SKED")) => ("unscheduled".to_string(), 2),
            ("HEL", Some("OPS")) => ("helicopters".to_string(), 2),
            (h, Some("PPR")) if h.ends_with("HR") => (
                format!("with {} hours' notice", h.trim_end_matches("HR")),
                2,
            ),
            ("PPR", _) => ("with permission".to_string(), 1),
            ("SKED", _) => ("scheduled".to_string(), 1),
            ("TRANSIENT", _) => ("visiting".to_string(), 1),
            ("GA", _) => ("private".to_string(), 1),
            ("ACFT", _) => ("aircraft".to_string(), 1),
            ("EXC", _) => ("except".to_string(), 1),
            ("OPS", _) => ("flights".to_string(), 1),
            ("OR", _) => (String::new(), 1),
            (o, _) => (o.to_lowercase(), 1),
        };
        if !text.is_empty() {
            out.push(text);
        }
        i += used;
    }
    out.join(" ")
}

fn hhmm(t: f64) -> String {
    format!("{} UTC", crate::astro::clock(t).get(..5).unwrap_or(""))
}

fn minutes(m: Option<f64>) -> String {
    m.map_or_else(
        || "some time".into(),
        |m| {
            if m >= 90.0 {
                format!("about {:.1} hours", m / 60.0).replace(".0 ", " ")
            } else {
                format!("about {m:.0} minutes")
            }
        },
    )
}

impl AirportStatus {
    /// Whether anything is wrong (closures to some traffic aside).
    pub fn delayed(&self) -> bool {
        self.ground_stop.is_some()
            || self.ground_delay.is_some()
            || self.arrival_delay.is_some()
            || self.departure_delay.is_some()
    }

    /// Each event in plain words, the worst first: "Ground stop: flights
    /// to SFO are held at their airports until 18:30 UTC, because of bad
    /// weather (low clouds); likely to be extended."
    pub fn plain(&self, now: f64) -> Vec<String> {
        let a = &self.airport;
        let mut out = Vec::new();
        if let Some(g) = &self.ground_stop {
            let until = g
                .until
                .map(|t| format!(" until {}", hhmm(t)))
                .unwrap_or_default();
            let ext = match g.extension.as_deref().map(str::to_lowercase).as_deref() {
                Some("high") => "; likely to be extended",
                Some("medium") => "; may be extended",
                _ => "",
            };
            out.push(format!(
                "Ground stop: flights to {a} are held at their airports{until}, because of {}{ext}.",
                reason(&g.reason)
            ));
        }
        if let Some(g) = &self.ground_delay {
            let until = g
                .until
                .map(|t| format!(" until {}", hhmm(t)))
                .unwrap_or_default();
            out.push(format!(
                "Ground delay program: flights to {a} leave {} late on average{until}, because of {}.",
                minutes(g.average_min),
                reason(&g.reason)
            ));
        }
        for (what, d) in [
            ("Arrivals", &self.arrival_delay),
            ("Departures", &self.departure_delay),
        ] {
            if let Some(d) = d {
                let trend = match d.trend.as_deref() {
                    Some("increasing") => ", and growing",
                    Some("decreasing") => ", and shrinking",
                    _ => "",
                };
                out.push(format!(
                    "{what} at {a} are {} late{trend}, because of {}.",
                    minutes(d.average_min),
                    reason(&d.reason)
                ));
            }
        }
        for c in &self.closures {
            if c.from.is_some_and(|f| f > now + 86_400.0) {
                continue;
            }
            let until = c
                .until
                .map(|t| format!(" until {} {}", crate::astro::date(t), hhmm(t)))
                .unwrap_or_default();
            out.push(match c.except.as_deref().map(notam_words) {
                Some(x) if !x.is_empty() => format!("{a} is closed {x}{until}."),
                _ => format!("{a} is closed{until}."),
            });
        }
        if self.deicing {
            out.push(format!("Aircraft at {a} are being de-iced."));
        }
        if let Some(r) = &self.arrival_runways {
            let rate = self
                .arrival_rate
                .map(|x| format!(", taking {x:.0} arrivals an hour"))
                .unwrap_or_default();
            let dep = self
                .departure_runways
                .as_ref()
                .map(|d| format!(", departing {d}"))
                .unwrap_or_default();
            out.push(format!("Landing on {r}{dep}{rate}."));
        }
        out
    }
}

/// The status of the airport `code`: an FAA id ("SAN") or the ICAO code
/// of a US airport ("KSAN", "PANC").
pub fn find<'a>(list: &'a [AirportStatus], code: &str) -> Option<&'a AirportStatus> {
    let c = code.trim().to_uppercase();
    let short = match c.len() {
        4 if c.starts_with('K') || c.starts_with('P') => c.get(1..).unwrap_or(""),
        _ => c.as_str(),
    };
    list.iter()
        .find(|s| s.airport == c)
        .or_else(|| list.iter().find(|s| s.airport == short))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The recorded answer (a quiet night: closures and runway configs)
    /// with one airport added by hand carrying every kind of event, named
    /// as nasstatus.faa.gov's own page reads them.
    #[test]
    fn events_read() {
        let v = parse(include_bytes!("../../samples/air/nas_events.json")).unwrap();
        assert_eq!(v.len(), 6);
        let las = find(&v, "KLAS").unwrap();
        assert_eq!(las.arrival_runways.as_deref(), Some("19R/26L"));
        assert_eq!(las.arrival_rate, Some(48.0));
        assert!(!las.delayed());
        let san = find(&v, "SAN").unwrap();
        assert_eq!(san.closures.len(), 1);
        let sfo = find(&v, "KSFO").unwrap();
        assert!(sfo.delayed());
        let t = iso_unix("2026-11-15T17:10:00Z").unwrap();
        let p = sfo.plain(t);
        assert_eq!(
            p.first().map(String::as_str),
            Some(
                "Ground stop: flights to SFO are held at their airports until 18:30 UTC, because of bad weather (low clouds); likely to be extended."
            )
        );
        assert!(p.iter().any(|l| l == "Arrivals at SFO are about 45 minutes late, and growing, because of bad weather (low clouds)."));
        assert!(p.iter().any(|l| {
            l.starts_with("Ground delay program: flights to SFO leave about 87 minutes late on average until 03:59 UTC")
        }));
        assert_eq!(reason("VOL:Volume"), "a lot of traffic");
        assert_eq!(
            notam_words(
                "TO NON SKED TRANSIENT GA ACFT EXC 24HR PPR CTC ATLANTIC AVIATION 310-258-9884"
            ),
            "to unscheduled visiting private aircraft except with 24 hours' notice"
        );
        assert_eq!(notam_words("except HEL OPS"), "except helicopters");
        assert_eq!(reason(""), "no reason given");
    }
}
