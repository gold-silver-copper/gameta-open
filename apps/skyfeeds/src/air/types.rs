//! What each aircraft type is: ICAO's type designators (Doc 8643: maker,
//! model, engines, wake category; every type in use) and the FAA's
//! aircraft characteristics database (wingspan, length, tail height,
//! maximum take-off weight, approach speed; about 400 common types). Both
//! public, fetched monthly.

use super::parse::xlsx_rows;
use crate::net::Fail;
use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;

/// ICAO's list: POSTed with an empty body.
pub const ICAO: &str = "https://doc8643.icao.int/external/aircrafttypes";
/// The FAA's spreadsheet (.xlsx).
pub const FAA: &str =
    "https://www.faa.gov/airports/engineering/aircraft_char_database/aircraft_data";
pub const EVERY: f64 = 30.0 * 86_400.0;

/// One aircraft type.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TypeInfo {
    /// "B738".
    pub designator: String,
    /// "Boeing 737-800".
    pub name: Option<String>,
    pub maker: Option<String>,
    /// ICAO's description ("L2J": landplane, two jets).
    pub description: Option<String>,
    pub engines: Option<u32>,
    /// "Jet", "Turboprop/Turboshaft", "Piston", "Electric", "Rocket".
    pub engine_kind: Option<String>,
    /// "L" light, "M" medium, "H" heavy, "J" super.
    pub wake: Option<String>,
    pub wingspan_ft: Option<f64>,
    pub length_ft: Option<f64>,
    pub tail_height_ft: Option<f64>,
    pub max_takeoff_lb: Option<f64>,
    pub approach_kt: Option<f64>,
    /// US-registered aircraft of the type (FAA).
    pub us_registered: Option<f64>,
}

/// ICAO's answer, by designator: one entry per type, the maker with the
/// most entries for it, the shortest model name.
pub fn parse_icao(bytes: &[u8]) -> Result<HashMap<String, TypeInfo>, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("icao types: {e}"))?;
    let list = v.as_array().ok_or("icao types: not a list")?;
    let s = |e: &Value, k: &str| super::parse::string(e.get(k));
    let mut by: HashMap<String, Vec<&Value>> = HashMap::new();
    for e in list {
        if let Some(d) = s(e, "Designator") {
            by.entry(d).or_default().push(e);
        }
    }
    let mut out = HashMap::new();
    for (d, entries) in by {
        let mut makers: HashMap<String, usize> = HashMap::new();
        for e in &entries {
            *makers
                .entry(s(e, "ManufacturerCode").unwrap_or_default())
                .or_default() += 1;
        }
        let Some(maker) = makers
            .into_iter()
            .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
            .map(|m| m.0)
        else {
            continue;
        };
        let Some(e) = entries
            .iter()
            .filter(|e| s(e, "ManufacturerCode").unwrap_or_default() == maker)
            .min_by_key(|e| s(e, "ModelFullName").map_or(usize::MAX, |n| n.len()))
        else {
            continue;
        };
        let model = s(e, "ModelFullName");
        let maker_t = super::airspace::title(&maker);
        out.insert(
            d.clone(),
            TypeInfo {
                designator: d,
                name: model.map(|m| format!("{maker_t} {m}")),
                maker: Some(maker_t),
                description: s(e, "Description"),
                engines: s(e, "EngineCount").and_then(|c| c.parse().ok()),
                engine_kind: s(e, "EngineType"),
                wake: s(e, "WTC"),
                ..TypeInfo::default()
            },
        );
    }
    Ok(out)
}

/// The FAA's spreadsheet, by ICAO code.
pub fn parse_faa(xlsx: &[u8]) -> Result<HashMap<String, TypeInfo>, String> {
    let rows = xlsx_rows(xlsx)?;
    let mut it = rows.iter();
    let head = it.next().ok_or("faa types: empty")?;
    let col = |k: &str| head.iter().position(|h| h == k);
    let icao = col("ICAO_Code").ok_or("faa types: no ICAO_Code")?;
    let c = |k: &str| col(k);
    let (maker, model, engines, kind, wake) = (
        c("Manufacturer"),
        c("Model_FAA"),
        c("Num_Engines"),
        c("Physical_Class_Engine"),
        c("ICAO_WTC"),
    );
    let (span, span_w, length, tail, mtow, appr, reg) = (
        c("Wingspan_ft_without_winglets_sharklets"),
        c("Wingspan_ft_with_winglets_sharklets"),
        c("Length_ft"),
        c("Tail_Height_at_OEW_ft"),
        c("MTOW_lb"),
        c("Approach_Speed_knot"),
        c("Registration_Count"),
    );
    let mut out = HashMap::new();
    for r in it {
        let cell = |i: Option<usize>| {
            i.and_then(|i| r.get(i))
                .filter(|s| !s.is_empty() && *s != "tbd" && *s != "N/A")
        };
        let n = |i: Option<usize>| cell(i).and_then(|s| s.parse::<f64>().ok());
        let Some(code) = cell(Some(icao)) else {
            continue;
        };
        out.insert(
            code.clone(),
            TypeInfo {
                designator: code.clone(),
                name: cell(model).cloned(),
                maker: cell(maker).map(|m| super::airspace::title(m)),
                engines: n(engines).map(|e| e as u32),
                engine_kind: cell(kind).cloned(),
                wake: cell(wake).map(|w| w.chars().take(1).collect::<String>().replace('S', "J")),
                wingspan_ft: n(span_w).or(n(span)),
                length_ft: n(length),
                tail_height_ft: n(tail),
                max_takeoff_lb: n(mtow),
                approach_kt: n(appr),
                us_registered: n(reg),
                ..TypeInfo::default()
            },
        );
    }
    Ok(out)
}

impl TypeInfo {
    /// `other`'s facts where this one has none.
    pub fn fill(&mut self, other: &TypeInfo) {
        macro_rules! take {
            ($($f:ident),*) => {$(if self.$f.is_none() { self.$f.clone_from(&other.$f); })*};
        }
        take!(
            name,
            maker,
            description,
            engines,
            engine_kind,
            wake,
            wingspan_ft,
            length_ft,
            tail_height_ft,
            max_takeoff_lb,
            approach_kt,
            us_registered
        );
    }

    /// "landplane with 2 jet engines", from ICAO's description.
    pub fn shape(&self) -> Option<String> {
        let d = self.description.as_deref()?;
        let mut c = d.chars();
        let body = match c.next()? {
            'L' => "landplane",
            'S' => "seaplane",
            'A' => "amphibian",
            'H' => "helicopter",
            'G' => "gyroplane",
            'T' => "tilt-rotor",
            _ => "aircraft",
        };
        let n = c.next()?;
        let kind = match c.next()? {
            'J' => "jet",
            'T' if body == "helicopter" => "turboshaft",
            'T' => "turboprop",
            'P' => "piston",
            'E' => "electric",
            'R' => "rocket",
            _ => "",
        };
        let s = if n == '1' { "" } else { "s" };
        Some(format!("{body} with {n} {kind} engine{s}"))
    }

    /// "Boeing 737-800: landplane with 2 jet engines, medium wake;
    /// wingspan 117 feet, length 129 feet, up to 174,200 lb, lands at 142
    /// knots."
    pub fn plain(&self) -> String {
        let name = self.name.clone().unwrap_or_else(|| self.designator.clone());
        let mut parts: Vec<String> = Vec::new();
        if let Some(s) = self.shape() {
            parts.push(s);
        }
        if let Some(w) = self.wake.as_deref() {
            parts.push(
                match w {
                    "L" => "light wake",
                    "M" => "medium wake",
                    "H" => "heavy wake",
                    "J" => "super heavy wake",
                    _ => "",
                }
                .to_string(),
            );
        }
        let mut size: Vec<String> = Vec::new();
        let t = crate::words::thousands;
        if let Some(x) = self.wingspan_ft {
            size.push(format!("wingspan {} feet", t(x.round())));
        }
        if let Some(x) = self.length_ft {
            size.push(format!("length {} feet", t(x.round())));
        }
        if let Some(x) = self.max_takeoff_lb {
            size.push(format!("up to {} lb", t((x / 100.0).round() * 100.0)));
        }
        if let Some(x) = self.approach_kt {
            size.push(format!("lands at {x:.0} knots"));
        }
        let mut s = name;
        let a = parts
            .into_iter()
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        if !a.is_empty() {
            s = format!("{s}: {a}");
        }
        if !size.is_empty() {
            s = format!("{s}; {}", size.join(", "));
        }
        s + "."
    }
}

/// Fetches ICAO's list (a POST with an empty body), with User-Agent `ua`.
pub fn fetch_icao(ua: &str) -> Result<Vec<u8>, Fail> {
    let url = ICAO;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .http_status_as_error(false)
        .user_agent(ua)
        .build()
        .into();
    let mut r = agent
        .post(url)
        .header("Content-Length", "0")
        .send_empty()
        .map_err(|e| Fail::Net(format!("{url}: {e}")))?;
    let status = r.status().as_u16();
    if status == 429 {
        return Err(Fail::RateLimited { retry: None });
    }
    if !(200..300).contains(&status) {
        return Err(Fail::Http(status, url.to_string()));
    }
    r.body_mut()
        .with_config()
        .limit(32 << 20)
        .read_to_vec()
        .map_err(|e| Fail::Net(format!("{url}: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_lists_read_and_merge() {
        let icao = parse_icao(include_bytes!("../../samples/air/icao_types.json")).unwrap();
        let c172 = icao.get("C172").unwrap();
        assert_eq!(c172.name.as_deref(), Some("Cessna 172"));
        let a388 = icao.get("A388").unwrap();
        assert_eq!((a388.wake.as_deref(), a388.engines), (Some("J"), Some(4)));
        assert_eq!(
            icao.get("A320").and_then(|t| t.name.as_deref()),
            Some("Airbus A-320")
        );
        let faa = parse_faa(include_bytes!("../../samples/air/faa_acd.xlsx")).unwrap();
        let mut b = icao.get("B738").cloned().unwrap();
        b.fill(faa.get("B738").unwrap());
        assert_eq!(b.name.as_deref(), Some("Boeing 737-800"));
        assert!(b.wingspan_ft.is_some_and(|w| (110.0..120.0).contains(&w)));
        assert!(
            b.plain().starts_with(
                "Boeing 737-800: landplane with 2 jet engines, medium wake; wingspan 11"
            )
        );
        let big = faa.get("A388").unwrap();
        assert_eq!(
            (big.wake.as_deref(), big.length_ft),
            (Some("J"), Some(238.6))
        );
    }
}
