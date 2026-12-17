//! Temporary flight restrictions from tfr.faa.gov (public, US): the list,
//! then each one's detail (its areas as polygons with floors, ceilings and
//! times), and why, in plain words.

use super::airspace::{Datum, Limit};
use super::parse::{elements, string, text};
use crate::astro::iso_unix;
use crate::geo::LatLon;
use serde_json::Value;

pub const LIST: &str = "https://tfr.faa.gov/tfrapi/exportTfrList";
/// One TFR's detail: `{DETAIL}{year digit}_{number}.xml` ("6/7567" is
/// `detail_6_7567.xml`).
pub const DETAIL: &str = "https://tfr.faa.gov/download/detail_";
/// The list is asked for every quarter hour; a detail once (they don't
/// change; a changed TFR gets a new number).
pub const EVERY: f64 = 900.0;

/// One entry of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    /// "6/7567".
    pub id: String,
    /// "HAZARDS", "VIP", "SPACE OPERATIONS", "SECURITY", "AIR SHOWS/SPORTS",
    /// "UAS PUBLIC GATHERING"...
    pub kind: String,
    pub facility: Option<String>,
    pub state: Option<String>,
    pub description: String,
}

impl Listed {
    /// Its detail's URL.
    pub fn detail_url(&self) -> String {
        format!("{DETAIL}{}.xml", self.id.replace('/', "_"))
    }
}

/// tfr.faa.gov's list.
pub fn parse_list(bytes: &[u8]) -> Result<Vec<Listed>, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("tfr list: {e}"))?;
    let a = v.as_array().ok_or("tfr list: not a list")?;
    Ok(a.iter()
        .filter_map(|t| {
            Some(Listed {
                id: string(t.get("notam_id"))?,
                kind: string(t.get("type")).unwrap_or_default(),
                facility: string(t.get("facility")),
                state: string(t.get("state")),
                description: string(t.get("description")).unwrap_or_default(),
            })
        })
        .collect())
}

/// One area of a TFR.
#[derive(Clone, Debug, PartialEq)]
pub struct TfrArea {
    pub name: Option<String>,
    /// The outline, closed (circles come as polygons).
    pub ring: Vec<LatLon>,
    pub floor: Limit,
    pub ceiling: Limit,
    pub from: Option<f64>,
    pub until: Option<f64>,
}

/// A temporary flight restriction.
#[derive(Clone, Debug, PartialEq)]
pub struct Tfr {
    pub id: String,
    /// The list's kind ("VIP").
    pub kind: String,
    /// The regulation ("91.141" VIP, "91.137(a)(2)" disaster, "99.7"
    /// security, "91.143" space operations, "91.145" air show or sport).
    pub rule: Option<String>,
    pub name: Option<String>,
    pub city: Option<String>,
    pub state: Option<String>,
    pub from: Option<f64>,
    pub until: Option<f64>,
    /// Why, in the NOTAM's own words.
    pub purpose: Option<String>,
    /// The NOTAM as written.
    pub notam: Option<String>,
    pub areas: Vec<TfrArea>,
}

/// "29.85019472N" / "090.06775836W".
fn coord(s: &str) -> Option<f64> {
    let s = s.trim();
    let (num, hemi) = s.split_at(s.len().checked_sub(1)?);
    let v: f64 = num.parse().ok()?;
    match hemi {
        "N" | "E" => Some(v),
        "S" | "W" => Some(-v),
        _ => None,
    }
}

fn limit(area: &str, which: &str) -> Limit {
    let code = text(area, &format!("codeDistVer{which}"));
    let val: f64 = text(area, &format!("valDistVer{which}"))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    let uom = text(area, &format!("uomDistVer{which}"));
    let (feet, datum) = match (code.as_deref(), uom.as_deref()) {
        (_, Some("FL")) => (val * 100.0, Datum::Standard),
        (Some("HEI"), _) => (val, Datum::Ground),
        (Some("ALT"), _) => (val, Datum::Msl),
        (Some("STD"), _) => (val * 100.0, Datum::Standard),
        _ => (val, Datum::Msl),
    };
    let feet = if uom.as_deref() == Some("M") {
        val / crate::geo::FT
    } else {
        feet
    };
    Limit { feet, datum }
}

/// "1NM NEW ORLEANS" as "New Orleans" (the FAA puts the radius first).
fn city(s: &str) -> String {
    let mut w: Vec<&str> = s.split_whitespace().collect();
    if w.first()
        .is_some_and(|f| f.ends_with("NM") && f.chars().next().is_some_and(|c| c.is_ascii_digit()))
    {
        w.remove(0);
    }
    super::airspace::title(&w.join(" "))
}

/// One TFR's detail XML; `listed` gives its kind.
pub fn parse_detail(xml: &[u8], listed: &Listed) -> Result<Tfr, String> {
    let s = String::from_utf8_lossy(xml);
    let s = s.trim_start_matches('\u{feff}');
    let not = elements(s, "Not")
        .into_iter()
        .next()
        .ok_or_else(|| format!("tfr {}: no NOTAM", listed.id))?;
    let mut areas = Vec::new();
    for group in elements(not, "TFRAreaGroup") {
        let area = elements(group, "aseTFRArea")
            .into_iter()
            .next()
            .unwrap_or("");
        let merged = elements(group, "abdMergedArea")
            .into_iter()
            .next()
            .unwrap_or("");
        let ring: Vec<LatLon> = elements(merged, "Avx")
            .iter()
            .filter_map(|v| {
                Some(LatLon::new(
                    coord(&text(v, "geoLat")?)?,
                    coord(&text(v, "geoLong")?)?,
                ))
            })
            .collect();
        if ring.len() < 3 {
            continue;
        }
        let sched = elements(area, "ScheduleGroup")
            .into_iter()
            .next()
            .unwrap_or("");
        areas.push(TfrArea {
            name: text(area, "txtName"),
            ring,
            floor: limit(area, "Lower"),
            ceiling: limit(area, "Upper"),
            from: text(sched, "dateEffective").and_then(|t| iso_unix(&t)),
            until: text(sched, "dateExpire").and_then(|t| iso_unix(&t)),
        });
    }
    let tfr_not = elements(not, "TfrNot").into_iter().next().unwrap_or("");
    Ok(Tfr {
        id: listed.id.clone(),
        kind: listed.kind.clone(),
        rule: text(tfr_not, "codeType"),
        name: text(not, "txtLocalName"),
        city: text(not, "txtNameCity").map(|c| city(&c)),
        state: text(not, "txtNameUSState").or_else(|| listed.state.clone()),
        from: text(not, "dateEffective").and_then(|t| iso_unix(&t)),
        until: text(not, "dateExpire").and_then(|t| iso_unix(&t)),
        purpose: text(not, "txtDescrPurpose"),
        notam: text(not, "txtDescrUSNS"),
        areas,
    })
}

impl Tfr {
    /// Why, in a few plain words: "a VIP visit", "a rocket launch", "a
    /// fire or other disaster"...
    pub fn reason(&self) -> &'static str {
        let rule = self.rule.as_deref().unwrap_or("");
        let purpose = self.purpose.as_deref().unwrap_or("").to_uppercase();
        let notam = self.notam.as_deref().unwrap_or("").to_uppercase();
        let says = |w: &str| purpose.contains(w) || notam.contains(w);
        match self.kind.as_str() {
            "VIP" => "a VIP visit (often the President or Vice President)",
            "SPACE OPERATIONS" => "a rocket launch or re-entry",
            "AIR SHOWS/SPORTS" if says("STADIUM") => "a game at a stadium",
            "AIR SHOWS/SPORTS" => "an air show or sporting event",
            "UAS PUBLIC GATHERING" => "a large public gathering (no drones)",
            "SECURITY" if says("STADIUM") => "a game at a stadium",
            "SECURITY" => "security (a sensitive site)",
            "HAZARDS" | "HAZARD" if says("FIRE") => "a wildfire",
            "HAZARDS" | "HAZARD" if says("SAR ") || says("SEARCH AND RESCUE") => {
                "a search and rescue"
            }
            "HAZARDS" | "HAZARD" if says("VOLCAN") => "a volcano",
            "HAZARDS" | "HAZARD" => "a hazard (a disaster, fire or rescue)",
            _ if rule.starts_with("91.141") => "a VIP visit",
            _ if rule.starts_with("91.143") => "a rocket launch or re-entry",
            _ if rule.starts_with("91.145") => "an air show or sporting event",
            _ if rule.starts_with("91.137") => "a hazard (a disaster, fire or rescue)",
            _ if rule.starts_with("99.7") => "security (a sensitive site)",
            _ => "a temporary restriction",
        }
    }

    /// Whether it is in force at `t`.
    pub fn active(&self, t: f64) -> bool {
        self.from.is_none_or(|f| f <= t) && self.until.is_none_or(|u| t <= u)
    }

    /// "No flying near Cape Canaveral, FLORIDA from the ground to FL180,
    /// 17 NOV 2026 16:18-18:07 UTC, for a rocket launch or re-entry."
    pub fn plain(&self) -> String {
        let place = match (&self.city, &self.state) {
            (Some(c), Some(s)) => format!(" near {c}, {s}"),
            (Some(c), None) => format!(" near {c}"),
            (None, Some(s)) => format!(" in {s}"),
            _ => String::new(),
        };
        let heights = self
            .areas
            .first()
            .map(|a| format!(" from {} to {}", a.floor.plain(), a.ceiling.plain()))
            .unwrap_or_default();
        let at = |t: f64| {
            format!(
                "{} {}",
                crate::astro::date(t),
                crate::astro::clock(t).get(..5).unwrap_or("")
            )
        };
        let when = match (self.from, self.until) {
            (Some(f), Some(u)) if crate::astro::date(f) == crate::astro::date(u) => format!(
                ", {}-{} UTC",
                at(f),
                crate::astro::clock(u).get(..5).unwrap_or("")
            ),
            (Some(f), Some(u)) => format!(", from {} to {} UTC", at(f), at(u)),
            (Some(f), None) => format!(", from {} UTC", at(f)),
            (None, Some(u)) => format!(", until {} UTC", at(u)),
            _ => String::new(),
        };
        format!("No flying{place}{heights}{when}, for {}.", self.reason())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_and_detail_read() {
        let list = parse_list(include_bytes!("../../samples/air/tfr_list.json")).unwrap();
        assert_eq!(list.len(), 4);
        let first = list.first().unwrap();
        assert_eq!(
            first.detail_url(),
            "https://tfr.faa.gov/download/detail_6_7567.xml"
        );
        let t = parse_detail(include_bytes!("../../samples/air/tfr_detail.xml"), first).unwrap();
        assert_eq!(t.rule.as_deref(), Some("91.137(a)(2)"));
        assert_eq!(t.reason(), "a search and rescue");
        let a = t.areas.first().unwrap();
        assert_eq!((a.floor.feet, a.floor.datum), (0.0, Datum::Ground));
        assert_eq!((a.ceiling.feet, a.ceiling.datum), (1000.0, Datum::Ground));
        // A 1 NM circle round 29.937 N 90.068 W.
        let c = LatLon::new(29.93705204, -90.06775836);
        for p in &a.ring {
            let d = crate::geo::distance(c, *p) / crate::geo::NM;
            assert!((d - 1.0).abs() < 0.05, "{d} NM from the centre");
        }
        assert!(t.active(iso_unix("2026-11-15T00:00:00Z").unwrap()));
        assert!(!t.active(iso_unix("2026-11-17T00:00:00Z").unwrap()));
        assert_eq!(
            t.plain(),
            "No flying near New Orleans, LOUISIANA from the ground to 1,000 feet above the ground, from 14 NOV 2026 18:29 to 16 NOV 2026 14:00 UTC, for a search and rescue."
        );
    }
}
