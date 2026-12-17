//! Volcanoes: the ash clouds the Washington Volcanic Ash Advisory Centre
//! (NOAA, the Americas) has drawn, observed and forecast, from its
//! advisories' KML; and the Smithsonian Global Volcanism Program's weekly
//! activity report (with the USGS). Ash SIGMETs from every centre are
//! already among the aviation hazards (`wx`).

use crate::geo::LatLon;
use crate::kml;

pub const VAAC: &str = "https://www.ospo.noaa.gov/products/atmosphere/vaac/messages.html";
pub const VAAC_HOST: &str = "https://www.ospo.noaa.gov";
pub const GVP: &str = "https://volcano.si.edu/news/WeeklyVolcanoRSS.xml";

/// One advisory listed: its volcano, issue time and ash KML.
#[derive(Clone, Debug, PartialEq)]
pub struct Advisory {
    /// "SANGAY".
    pub volcano: String,
    pub issued: f64,
    pub kml: String,
}

/// "...kml_files/SANGAY_ASH_202611150336.kml": the volcano and the time.
fn kml_name(url: &str) -> Option<(String, f64)> {
    let file = url.rsplit('/').next()?.strip_suffix(".kml")?;
    let (name, stamp) = file.rsplit_once("_ASH_")?;
    let n = |a: usize, b: usize| stamp.get(a..b)?.parse::<i64>().ok();
    let days = crate::astro::days_from_civil(
        n(0, 4)?,
        u32::try_from(n(4, 6)?).ok()?,
        u32::try_from(n(6, 8)?).ok()?,
    );
    Some((
        name.replace('_', " "),
        days as f64 * 86_400.0 + n(8, 10)? as f64 * 3600.0 + n(10, 12)? as f64 * 60.0,
    ))
}

/// The newest advisory with an ash KML for each volcano on the list page.
pub fn parse_vaac_list(bytes: &[u8]) -> Result<Vec<Advisory>, String> {
    let text = String::from_utf8_lossy(bytes);
    let mut out: Vec<Advisory> = Vec::new();
    for part in text.split("href=\"").skip(1) {
        let Some(link) = part.split('"').next() else {
            continue;
        };
        if !link.ends_with(".kml") || !link.contains("_ASH_") {
            continue;
        }
        let Some((volcano, issued)) = kml_name(link) else {
            continue;
        };
        let kml = if link.starts_with("http") {
            link.to_string()
        } else {
            format!("{VAAC_HOST}{link}")
        };
        match out.iter_mut().find(|a| a.volcano == volcano) {
            Some(a) if a.issued >= issued => {}
            Some(a) => {
                *a = Advisory {
                    volcano,
                    issued,
                    kml,
                }
            }
            None => out.push(Advisory {
                volcano,
                issued,
                kml,
            }),
        }
    }
    Ok(out)
}

/// An ash cloud, observed or forecast.
#[derive(Clone, Debug, PartialEq)]
pub struct Ash {
    pub volcano: String,
    /// "Observed Ash", "6hr Forecast Ash".
    pub when: String,
    /// The time it is drawn for (Unix).
    pub valid: Option<f64>,
    /// Hours after the observation (0 for the observed cloud).
    pub forecast_h: f64,
    /// Its base and top, feet (none for the ground).
    pub base_ft: Option<f64>,
    pub top_ft: Option<f64>,
    pub area: Vec<LatLon>,
}

impl Ash {
    /// "Ash from Sangay up to 20,000 feet (forecast for 09:00 UTC)".
    pub fn plain(&self) -> String {
        let mut name = self.volcano.to_lowercase();
        if let Some(c) = name.get(..1) {
            name = c.to_uppercase() + name.get(1..).unwrap_or("");
        }
        let mut s = format!("Ash from {name}");
        if let Some(t) = self.top_ft {
            s.push_str(&format!(" up to {} feet", crate::words::thousands(t)));
        }
        if let Some(v) = self.valid {
            let when = crate::astro::clock(v);
            let hm = when.get(..5).unwrap_or("");
            if self.forecast_h > 0.0 {
                s.push_str(&format!(" (forecast for {hm} UTC)"));
            } else {
                s.push_str(&format!(" (seen at {hm} UTC)"));
            }
        }
        s
    }
}

/// "FL200" or "SFC" in feet.
fn level(s: &str) -> Option<f64> {
    let s = s.trim().to_ascii_uppercase();
    s.strip_prefix("FL")
        .and_then(|n| n.parse::<f64>().ok())
        .map(|n| n * 100.0)
}

/// "15/0900Z" near `issued`: the day of that month (or the next).
fn day_time(s: &str, issued: f64) -> Option<f64> {
    let (d, hm) = s.trim().trim_end_matches('Z').split_once('/')?;
    let d: i64 = d.parse().ok()?;
    let h: f64 = hm.get(..2)?.parse().ok()?;
    let m: f64 = hm.get(2..4)?.parse().ok()?;
    let (y, mo, _) = crate::astro::civil((issued / 86_400.0).floor() as i64);
    let at = |y: i64, mo: u32| {
        crate::astro::days_from_civil(y, mo, 1) as f64 * 86_400.0
            + (d - 1) as f64 * 86_400.0
            + h * 3600.0
            + m * 60.0
    };
    let t = at(y, mo);
    // Late in a month an advisory may forecast into the next.
    Some(if t < issued - 3.0 * 86_400.0 {
        if mo == 12 {
            at(y + 1, 1)
        } else {
            at(y, mo + 1)
        }
    } else {
        t
    })
}

/// The ash clouds of one advisory's KML.
pub fn parse_ash(bytes: &[u8], a: &Advisory) -> Result<Vec<Ash>, String> {
    let text = String::from_utf8_lossy(bytes);
    if !text.contains("<kml") {
        return Err("vaac: not KML".into());
    }
    let mut out = Vec::new();
    for p in kml::placemarks(&text) {
        let when = p.folder.clone().unwrap_or_default();
        let valid = p
            .folder_description
            .as_deref()
            .and_then(|d| d.rsplit(':').next())
            .and_then(|t| day_time(t, a.issued));
        let forecast_h = when
            .split(|c: char| !c.is_ascii_digit())
            .find(|n| !n.is_empty())
            .and_then(|n| n.parse().ok())
            .filter(|_| !when.to_ascii_lowercase().starts_with("observed"))
            .unwrap_or(0.0);
        // "VA to FL200", "VA FL150-FL300", "SFC/FL250".
        let name = p.name.clone().unwrap_or_default().to_ascii_uppercase();
        let levels: Vec<f64> = name
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter_map(level)
            .collect();
        let (base_ft, top_ft) = match levels.as_slice() {
            [top] => (None, Some(*top)),
            [base, top, ..] => (Some(*base), Some(*top)),
            [] => (None, None),
        };
        for s in p.shapes {
            if let kml::Shape::Polygon(area) = s {
                out.push(Ash {
                    volcano: a.volcano.clone(),
                    when: when.clone(),
                    valid,
                    forecast_h,
                    base_ft,
                    top_ft,
                    area,
                });
            }
        }
    }
    Ok(out)
}

/// One volcano in the weekly report.
#[derive(Clone, Debug, PartialEq)]
pub struct Activity {
    /// "Krakatau".
    pub volcano: String,
    /// "Indonesia".
    pub country: String,
    /// "New Eruptive Activity", "Ongoing Activity"...
    pub kind: String,
    /// "Report for 8 October-14 October 2026".
    pub period: String,
    pub at: Option<LatLon>,
    /// The report, as plain text.
    pub summary: String,
    pub link: String,
}

pub fn parse_gvp(bytes: &[u8]) -> Result<Vec<Activity>, String> {
    let text = String::from_utf8_lossy(bytes);
    if !text.contains("<rss") {
        return Err("gvp: not RSS".into());
    }
    Ok(kml::elements(&text, "item")
        .into_iter()
        .filter_map(|(_, item, _)| {
            let title = kml::text(item, "title")?;
            let mut parts = title.split(" - ");
            let head = parts.next()?;
            let period = parts.next().unwrap_or("").to_string();
            let kind = parts.next().unwrap_or("").to_string();
            let (volcano, country) = match head.split_once(" (") {
                Some((v, c)) => (v.trim().to_string(), c.trim_end_matches(')').to_string()),
                None => (head.trim().to_string(), String::new()),
            };
            let at = kml::text(item, "georss:point").and_then(|p| {
                let mut it = p.split_whitespace().map(str::parse::<f64>);
                Some(LatLon::new(it.next()?.ok()?, it.next()?.ok()?))
            });
            Some(Activity {
                volcano,
                country,
                kind,
                period,
                at,
                summary: kml::plain(&kml::text(item, "description").unwrap_or_default()),
                link: kml::text(item, "guid")
                    .or(kml::text(item, "link"))
                    .unwrap_or_default(),
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ash_advisories_read() {
        let list = parse_vaac_list(include_bytes!("../samples/vaac_messages.html")).unwrap();
        let s = list.iter().find(|a| a.volcano == "SANGAY").unwrap();
        assert!(
            s.kml.starts_with("https://www.ospo.noaa.gov/")
                && s.kml.ends_with("SANGAY_ASH_202611150336.kml")
        );
        assert_eq!(crate::astro::clock(s.issued), "03:36:00");
        let names: Vec<&str> = list.iter().map(|a| a.volcano.as_str()).collect();
        assert_eq!(
            names.iter().filter(|n| **n == "FUEGO").count(),
            1,
            "the newest each: {names:?}"
        );
        let ash = parse_ash(include_bytes!("../samples/vaac_ash.kml"), s).unwrap();
        assert_eq!(ash.len(), 3);
        let obs = ash.first().unwrap();
        assert_eq!(obs.forecast_h, 0.0);
        assert_eq!(obs.top_ft, Some(20_000.0));
        assert_eq!(
            obs.valid.map(crate::astro::clock).as_deref(),
            Some("03:00:00")
        );
        let last = ash.last().unwrap();
        assert_eq!(last.forecast_h, 12.0);
        assert_eq!(last.valid.unwrap() - obs.valid.unwrap(), 12.0 * 3600.0);
        assert_eq!(
            last.plain(),
            "Ash from Sangay up to 20,000 feet (forecast for 15:00 UTC)"
        );
    }

    #[test]
    fn weekly_report_reads() {
        let a = parse_gvp(include_bytes!("../samples/gvp_weekly.xml")).unwrap();
        assert!(a.len() > 5);
        let k = a.iter().find(|a| a.volcano == "Krakatau").unwrap();
        assert_eq!(k.country, "Indonesia");
        assert_eq!(k.kind, "New Eruptive Activity");
        assert!(k.at.is_some_and(|p| (p.lat + 6.1).abs() < 0.1));
        assert!(k.summary.len() > 40 && !k.summary.contains('<'));
    }
}
