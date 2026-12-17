//! Space weather from the NOAA Space Weather Prediction Center (SWPC):
//! the planetary K index (every three hours, and estimated each minute),
//! the NOAA scales now (R radio blackouts, S solar radiation storms, G
//! geomagnetic storms), SWPC's alerts, watches and warnings in plain
//! words, and the OVATION aurora forecast (the chance of seeing an aurora
//! overhead, a one-degree world grid, for about half an hour ahead).
//!
//! Terms: SWPC's products are US Government work, free to use; SWPC asks
//! to be credited ([`CREDIT`]). Cadence: the 1-minute Kp and OVATION
//! change every minute or so (poll every 5 to 10 minutes is plenty), the
//! 3-hour Kp every 3 hours (poll hourly), alerts and scales every few
//! minutes at most (poll every 5 to 15 minutes).

use crate::imagery::Rgba;

pub const KP_3H: &str = "https://services.swpc.noaa.gov/products/noaa-planetary-k-index.json";
pub const KP_1M: &str = "https://services.swpc.noaa.gov/json/planetary_k_index_1m.json";
pub const ALERTS: &str = "https://services.swpc.noaa.gov/products/alerts.json";
pub const SCALES: &str = "https://services.swpc.noaa.gov/products/noaa-scales.json";
pub const OVATION: &str = "https://services.swpc.noaa.gov/json/ovation_aurora_latest.json";
pub const CREDIT: &str = "NOAA Space Weather Prediction Center";

fn json(bytes: &[u8], what: &str) -> Result<serde_json::Value, String> {
    serde_json::from_slice(bytes).map_err(|e| format!("{what}: {e}"))
}

fn num(v: &serde_json::Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

/// SWPC's times ("2026-11-15T06:42:00", "2026-11-15 05:16:57.317"), UTC.
fn time(v: &serde_json::Value) -> Option<f64> {
    crate::astro::iso_unix(v.as_str()?)
}

// ---------------------------------------------------------------- Kp

/// One reading of the planetary K index (0..9).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kp {
    /// Start of its period, Unix seconds.
    pub unix: f64,
    pub kp: f64,
}

/// Either Kp product, oldest first: the 3-hour one ([`KP_3H`]: objects
/// with "Kp", or the older table of rows with a header) or the 1-minute
/// estimate ([`KP_1M`]: "estimated_kp").
pub fn parse_kp(bytes: &[u8]) -> Result<Vec<Kp>, String> {
    let v = json(bytes, "kp")?;
    let rows = v.as_array().ok_or("kp: not a list")?;
    let mut out: Vec<Kp> = rows
        .iter()
        .filter_map(|r| {
            if let Some(a) = r.as_array() {
                // [time_tag, Kp, a_running, station_count], header first.
                return Some(Kp {
                    unix: time(a.first()?)?,
                    kp: num(a.get(1)?)?,
                });
            }
            let kp = ["estimated_kp", "Kp", "kp_index"]
                .iter()
                .find_map(|k| r.get(*k).and_then(num))?;
            Some(Kp {
                unix: time(r.get("time_tag")?)?,
                kp,
            })
        })
        .filter(|k| (0.0..=9.0).contains(&k.kp))
        .collect();
    if out.is_empty() {
        return Err(format!("kp: no readings in {} rows", rows.len()));
    }
    out.sort_by(|a, b| a.unix.total_cmp(&b.unix));
    Ok(out)
}

/// The geomagnetic storm level of a Kp: 0 below 5, G1 at 5 .. G5 at 9.
pub fn g_of_kp(kp: f64) -> u8 {
    match kp {
        k if k >= 9.0 => 5,
        k if k >= 8.0 => 4,
        k if k >= 7.0 => 3,
        k if k >= 6.0 => 2,
        k if k >= 5.0 => 1,
        _ => 0,
    }
}

/// A Kp in words: "quiet", "unsettled", "active", or the storm it means
/// ("strong geomagnetic storm (G3)").
pub fn kp_words(kp: f64) -> String {
    match g_of_kp(kp) {
        0 if kp < 3.0 => "quiet".into(),
        0 if kp < 4.0 => "unsettled".into(),
        0 => "active".into(),
        g => scale_words('G', g),
    }
}

/// The southernmost geomagnetic latitude (degrees) where an aurora may be
/// seen at a Kp, the usual rule of thumb (66 at Kp 0, 48 at Kp 9).
pub fn aurora_latitude(kp: f64) -> f64 {
    66.0 - 2.0 * kp.clamp(0.0, 9.0)
}

// ---------------------------------------------------------------- scales

/// A NOAA scale and its level: 'R' radio blackout, 'S' solar radiation
/// storm, 'G' geomagnetic storm; 1 (minor) .. 5 (extreme).
pub fn scale_words(kind: char, level: u8) -> String {
    let what = match kind {
        'R' => "radio blackout",
        'S' => "solar radiation storm",
        'G' => "geomagnetic storm",
        _ => "space weather event",
    };
    let how = match level {
        0 => return format!("no {what}"),
        1 => "minor",
        2 => "moderate",
        3 => "strong",
        4 => "severe",
        _ => "extreme",
    };
    format!("{how} {what} ({kind}{level})")
}

/// The NOAA scales now, and the chances SWPC gives for today.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Scales {
    /// When SWPC last set them, Unix seconds.
    pub unix: f64,
    pub r: u8,
    pub s: u8,
    pub g: u8,
    /// Today's chance (percent) of an R1-R2, an R3 or worse, and an S1 or
    /// worse, when SWPC gives them.
    pub r_minor_chance: Option<f64>,
    pub r_major_chance: Option<f64>,
    pub s_chance: Option<f64>,
    /// The highest G level predicted for the next three days.
    pub g_predicted: u8,
}

impl Scales {
    /// Everything above zero now, in words ("strong geomagnetic storm
    /// (G3)"); empty when all is quiet.
    pub fn words(&self) -> Vec<String> {
        [('R', self.r), ('S', self.s), ('G', self.g)]
            .into_iter()
            .filter(|(_, l)| *l > 0)
            .map(|(k, l)| scale_words(k, l))
            .collect()
    }
}

/// SWPC's scales ([`SCALES`]): "0" is now (observed), "1".."3" today and
/// the next days (predicted).
pub fn parse_scales(bytes: &[u8]) -> Result<Scales, String> {
    let v = json(bytes, "scales")?;
    let now = v.get("0").ok_or("scales: no current entry")?;
    let level = |e: &serde_json::Value, k: &str| -> u8 {
        e.get(k)
            .and_then(|s| s.get("Scale"))
            .and_then(num)
            .map_or(0, |n| n.clamp(0.0, 5.0) as u8)
    };
    let field =
        |e: &serde_json::Value, k: &str, f: &str| e.get(k).and_then(|s| s.get(f)).and_then(num);
    let stamp = [now.get("DateStamp"), now.get("TimeStamp")]
        .iter()
        .map(|s| s.and_then(|s| s.as_str()).unwrap_or(""))
        .collect::<Vec<_>>()
        .join(" ");
    let today = v.get("1");
    let g_predicted = ["1", "2", "3"]
        .iter()
        .filter_map(|d| v.get(*d))
        .map(|e| level(e, "G"))
        .max()
        .unwrap_or(0);
    Ok(Scales {
        unix: crate::astro::iso_unix(&stamp).unwrap_or(0.0),
        r: level(now, "R"),
        s: level(now, "S"),
        g: level(now, "G"),
        r_minor_chance: today.and_then(|t| field(t, "R", "MinorProb")),
        r_major_chance: today.and_then(|t| field(t, "R", "MajorProb")),
        s_chance: today.and_then(|t| field(t, "S", "Prob")),
        g_predicted,
    })
}

// ---------------------------------------------------------------- alerts

/// What kind of message SWPC sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Something happened (a threshold was reached).
    Alert,
    /// Something is about to happen (hours).
    Warning,
    /// Something is expected (days).
    Watch,
    /// An event has ended: its summary.
    Summary,
    /// An earlier warning or watch is withdrawn.
    Cancel,
    Other,
}

/// One SWPC message.
#[derive(Clone, Debug, PartialEq)]
pub struct Alert {
    /// SWPC's message code ("ALTK05": an alert of K index 5).
    pub code: String,
    pub serial: Option<u32>,
    /// When it was issued, Unix seconds.
    pub issued: f64,
    pub kind: Kind,
    /// Its first statement ("ALERT: Geomagnetic K-index of 5").
    pub headline: String,
    /// The highest NOAA scale it names, if any ('G', 3).
    pub scale: Option<(char, u8)>,
    /// In plain words: "Alert: minor geomagnetic storm (G1) — geomagnetic
    /// K-index of 5".
    pub words: String,
    /// The whole message.
    pub text: String,
}

/// The NOAA scales a message names ("NOAA Scale: G1", "Category G1",
/// "G3 (Strong)"): the highest of each kind found, highest first.
fn scales_in(text: &str) -> Option<(char, u8)> {
    let mut best: Option<(char, u8)> = None;
    let words: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')')
        .filter(|w| !w.is_empty())
        .collect();
    for (i, w) in words.iter().enumerate() {
        let mut ch = w.chars();
        let (Some(k), Some(d), None) = (ch.next(), ch.next(), ch.next()) else {
            continue;
        };
        let Some(level) = d.to_digit(10).filter(|l| (1..=5).contains(l)) else {
            continue;
        };
        // Only where the text says it is a scale: after "Scale:",
        // "Category", a day ("Nov 07: G1"), or before a level word.
        let before = i
            .checked_sub(1)
            .and_then(|j| words.get(j))
            .copied()
            .unwrap_or("");
        let after = words.get(i + 1).copied().unwrap_or("");
        let named = before.eq_ignore_ascii_case("scale:")
            || before.eq_ignore_ascii_case("category")
            || before.ends_with(':')
            || ["minor", "moderate", "strong", "severe", "extreme"]
                .iter()
                .any(|l| {
                    after.eq_ignore_ascii_case(l)
                        || after.trim_start_matches('-').is_empty()
                            && words.get(i + 2).is_some_and(|w| w.eq_ignore_ascii_case(l))
                });
        if !named || !matches!(k, 'R' | 'S' | 'G') {
            continue;
        }
        let level = level as u8;
        if best.is_none_or(|(_, b)| level > b) {
            best = Some((k, level));
        }
    }
    best
}

fn kind_of(code: &str, headline: &str) -> Kind {
    let h = headline.to_ascii_uppercase();
    if h.starts_with("CANCEL") || code.contains("CAN") {
        Kind::Cancel
    } else if code.starts_with("ALT") || h.starts_with("ALERT") || h.starts_with("CONTINUED ALERT")
    {
        Kind::Alert
    } else if code.starts_with("WAR")
        || h.starts_with("WARNING")
        || h.starts_with("EXTENDED WARNING")
    {
        Kind::Warning
    } else if code.starts_with("WAT") || h.starts_with("WATCH") {
        Kind::Watch
    } else if code.starts_with("SUM") || h.starts_with("SUMMARY") {
        Kind::Summary
    } else {
        Kind::Other
    }
}

/// SWPC's alerts, watches and warnings ([`ALERTS`], the last few days),
/// newest first.
pub fn parse_alerts(bytes: &[u8]) -> Result<Vec<Alert>, String> {
    let v = json(bytes, "alerts")?;
    let rows = v.as_array().ok_or("alerts: not a list")?;
    let mut out: Vec<Alert> = rows
        .iter()
        .filter_map(|r| {
            let text = r.get("message")?.as_str()?.replace("\r\n", "\n");
            let issued = time(r.get("issue_datetime")?)?;
            let line = |key: &str| {
                text.lines()
                    .find_map(|l| l.strip_prefix(key))
                    .map(|s| s.trim().to_string())
            };
            let code = line("Space Weather Message Code:").unwrap_or_default();
            let serial = line("Serial Number:").and_then(|s| s.parse().ok());
            // The first line after the header block that says something.
            let headline = text
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .find(|l| {
                    ![
                        "Space Weather Message Code:",
                        "Serial Number:",
                        "Issue Time:",
                    ]
                    .iter()
                    .any(|k| l.starts_with(k))
                })
                .unwrap_or("")
                .to_string();
            let kind = kind_of(&code, &headline);
            let scale = scales_in(&text);
            Some(Alert {
                words: alert_words(kind, &headline, scale),
                code,
                serial,
                issued,
                kind,
                headline,
                scale,
                text,
            })
        })
        .collect();
    if out.is_empty() && !rows.is_empty() {
        return Err(format!("alerts: none of {} messages read", rows.len()));
    }
    out.sort_by(|a, b| b.issued.total_cmp(&a.issued));
    Ok(out)
}

fn alert_words(kind: Kind, headline: &str, scale: Option<(char, u8)>) -> String {
    let lead = match kind {
        Kind::Alert => "Alert",
        Kind::Warning => "Warning",
        Kind::Watch => "Watch",
        Kind::Summary => "Summary",
        Kind::Cancel => "Cancelled",
        Kind::Other => "Notice",
    };
    // "ALERT: Geomagnetic K-index of 5" -> "geomagnetic K-index of 5".
    let body = headline.split_once(':').map_or(headline, |(_, b)| b).trim();
    let mut c = body.chars();
    let body = c.next().map_or(String::new(), |f| {
        f.to_lowercase().chain(c).collect::<String>()
    });
    match scale {
        Some((k, l)) => {
            let expected = if kind == Kind::Watch { " expected" } else { "" };
            format!("{lead}: {}{expected} — {body}", scale_words(k, l))
        }
        None => format!("{lead}: {body}"),
    }
}

// ---------------------------------------------------------------- aurora

/// OVATION's aurora forecast: the chance (0..1) of an aurora overhead on
/// a one-degree grid, longitudes 0..359 east, latitudes -90..90.
#[derive(Clone, Debug, PartialEq)]
pub struct Aurora {
    /// When the solar wind it is built from was observed, and the time it
    /// is for (about 30 to 90 minutes later), Unix seconds.
    pub observed: f64,
    pub forecast: f64,
    /// Percent, [lat + 90][lon] flattened (181 x 360).
    grid: Vec<u8>,
}

const LONS: usize = 360;
const LATS: usize = 181;

impl Aurora {
    fn at(&self, lat: i64, lon: i64) -> f64 {
        let lat = (lat + 90).clamp(0, LATS as i64 - 1) as usize;
        let lon = lon.rem_euclid(LONS as i64) as usize;
        self.grid
            .get(lat * LONS + lon)
            .map_or(0.0, |p| f64::from(*p) / 100.0)
    }

    /// The chance (0..1) of an aurora overhead at a place, interpolated.
    /// It can often be seen on the horizon a few hundred km farther
    /// toward the pole than where it is overhead.
    pub fn chance(&self, lat: f64, lon: f64) -> f64 {
        let (y, x) = (lat.clamp(-90.0, 90.0), lon.rem_euclid(360.0));
        let (y0, x0) = (y.floor(), x.floor());
        let (fy, fx) = (y - y0, x - x0);
        let (y0, x0) = (y0 as i64, x0 as i64);
        let a = self.at(y0, x0) * (1.0 - fx) + self.at(y0, x0 + 1) * fx;
        let b = self.at(y0 + 1, x0) * (1.0 - fx) + self.at(y0 + 1, x0 + 1) * fx;
        a * (1.0 - fy) + b * fy
    }

    /// The highest chance anywhere (0..1).
    pub fn peak(&self) -> f64 {
        self.grid
            .iter()
            .copied()
            .max()
            .map_or(0.0, |p| f64::from(p) / 100.0)
    }

    /// The forecast as an RGBA picture to drape on the globe:
    /// equirectangular, `width` x `height`, longitude -180 at the left,
    /// latitude 90 at the top (as `imagery`'s). Green where it is likely,
    /// through yellow to red where it is near certain; clear below 5%.
    pub fn drape(&self, width: u32, height: u32) -> Rgba {
        let mut img = Rgba::new(width, height);
        let (w, h) = (f64::from(width.max(1)), f64::from(height.max(1)));
        for (i, px) in img.pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (
                (i % width.max(1) as usize) as f64,
                (i / width.max(1) as usize) as f64,
            );
            let lon = -180.0 + (x + 0.5) * 360.0 / w;
            let lat = 90.0 - (y + 0.5) * 180.0 / h;
            let p = self.chance(lat, lon);
            if p < 0.05 {
                continue;
            }
            let t = ((p - 0.05) / 0.65).clamp(0.0, 1.0);
            // Green (0.05) -> yellow (0.4) -> red (0.7 and up).
            let (r, g, b) = if t < 0.5 {
                (t * 2.0 * 255.0, 255.0, 90.0 * (1.0 - t * 2.0))
            } else {
                (255.0, 255.0 * (1.0 - (t - 0.5) * 2.0), 0.0)
            };
            let a = (0.25 + 0.6 * t) * 255.0;
            px.copy_from_slice(&[r as u8, g as u8, b as u8, a as u8]);
        }
        img
    }
}

/// The chance (0..1) of an aurora overhead at `lat`, `lon` (degrees).
pub fn aurora_chance(a: &Aurora, lat: f64, lon: f64) -> f64 {
    a.chance(lat, lon)
}

/// OVATION's latest forecast ([`OVATION`]: "coordinates" as [lon, lat,
/// percent]); points missing from the file read as no aurora.
pub fn parse_ovation(bytes: &[u8]) -> Result<Aurora, String> {
    let v = json(bytes, "ovation")?;
    let pts = v
        .get("coordinates")
        .and_then(|c| c.as_array())
        .ok_or("ovation: no coordinates")?;
    let mut grid = vec![0u8; LONS * LATS];
    let mut n = 0;
    for p in pts {
        let Some([lon, lat, pc]) = p.as_array().and_then(|a| {
            let f = |i: usize| a.get(i).and_then(num);
            Some([f(0)?, f(1)?, f(2)?])
        }) else {
            continue;
        };
        let (lon, lat) = (lon.round() as i64, lat.round() as i64);
        if !(-90..=90).contains(&lat) {
            continue;
        }
        let i = (lat + 90) as usize * LONS + lon.rem_euclid(LONS as i64) as usize;
        if let Some(c) = grid.get_mut(i) {
            *c = pc.clamp(0.0, 100.0) as u8;
            n += 1;
        }
    }
    if n == 0 {
        return Err(format!("ovation: no grid points in {} entries", pts.len()));
    }
    Ok(Aurora {
        observed: v.get("Observation Time").and_then(time).unwrap_or(0.0),
        forecast: v.get("Forecast Time").and_then(time).unwrap_or(0.0),
        grid,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn sample(name: &str) -> Vec<u8> {
        std::fs::read(format!("{}/samples/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    #[test]
    fn kp_reads_both_products() {
        let k3 = parse_kp(&sample("swpc_kp.json")).unwrap();
        assert!(k3.len() > 5);
        assert!(
            k3.windows(2)
                .all(|w| w[1].unix - w[0].unix >= 3.0 * 3600.0 - 1.0)
        );
        let k1 = parse_kp(&sample("swpc_kp_1m.json")).unwrap();
        assert!(
            k1.windows(2)
                .all(|w| (w[1].unix - w[0].unix - 60.0).abs() < 1.0)
        );
        for k in k3.iter().chain(&k1) {
            assert!((0.0..=9.0).contains(&k.kp) && k.unix > 1.7e9);
        }
        // The old table form reads too.
        let old = br#"[["time_tag","Kp","a_running","station_count"],["2024-05-10 21:00:00.000","9.00","400","8"]]"#;
        assert_eq!(parse_kp(old).unwrap().first().map(|k| k.kp), Some(9.0));
        assert!(parse_kp(b"[]").is_err());
    }

    #[test]
    fn kp_says_what_it_means() {
        assert_eq!(kp_words(1.0), "quiet");
        assert_eq!(kp_words(7.33), "strong geomagnetic storm (G3)");
        assert_eq!(g_of_kp(4.67), 0);
        assert_eq!(g_of_kp(9.0), 5);
        assert!(aurora_latitude(9.0) < aurora_latitude(3.0));
    }

    #[test]
    fn scales_read() {
        let s = parse_scales(&sample("swpc_scales.json")).unwrap();
        assert!(s.unix > 1.7e9 && s.r <= 5 && s.s <= 5 && s.g <= 5);
        assert!(s.r_minor_chance.is_some_and(|p| (0.0..=100.0).contains(&p)));
        assert_eq!(
            s.words().len(),
            usize::from(s.r > 0) + usize::from(s.s > 0) + usize::from(s.g > 0)
        );
        assert_eq!(scale_words('R', 3), "strong radio blackout (R3)");
        assert_eq!(scale_words('S', 0), "no solar radiation storm");
    }

    #[test]
    fn alerts_read_in_plain_words() {
        let a = parse_alerts(&sample("swpc_alerts.json")).unwrap();
        assert!(a.len() >= 5);
        assert!(a.windows(2).all(|w| w[0].issued >= w[1].issued));
        for x in &a {
            assert!(
                !x.code.is_empty() && !x.headline.is_empty() && x.words.contains(':'),
                "{x:?}"
            );
        }
        // A K-index 5 alert is a minor storm; a G1 watch is expected.
        let k5 = a.iter().find(|x| x.code == "ALTK05").unwrap();
        assert_eq!((k5.kind, k5.scale), (Kind::Alert, Some(('G', 1))));
        assert!(
            k5.words.contains("minor geomagnetic storm (G1)"),
            "{}",
            k5.words
        );
        let watch = a.iter().find(|x| x.kind == Kind::Watch).unwrap();
        assert!(
            watch.scale.is_some_and(|(k, l)| k == 'G' && l >= 1),
            "{watch:?}"
        );
        assert!(watch.words.contains("expected"));
        // Electron flux has no NOAA scale.
        let ef = a.iter().find(|x| x.code == "ALTEF3").unwrap();
        assert_eq!(ef.scale, None);
        assert!(ef.words.starts_with("Alert: electron"), "{}", ef.words);
    }

    #[test]
    fn aurora_grid_reads_and_drapes() {
        let bytes = crate::net::gunzip(&sample("ovation.json.gz")).unwrap();
        let a = parse_ovation(&bytes).unwrap();
        assert!(a.forecast > a.observed && a.observed > 1.7e9);
        // The sample keeps 124..110 W: the oval is far north, the tropics
        // clear.
        assert!(a.peak() > 0.0 && a.peak() <= 1.0);
        assert!(a.chance(0.0, -117.0) < 0.05);
        let north = (55..85)
            .map(|l| a.chance(f64::from(l), -117.0))
            .fold(0.0, f64::max);
        assert!(north >= a.chance(32.7, -117.2), "{north}");
        // Interpolation stays between its neighbours.
        let (c0, c1) = (a.chance(65.0, -117.0), a.chance(66.0, -117.0));
        let mid = a.chance(65.5, -117.0);
        assert!(mid >= c0.min(c1) - 1e-9 && mid <= c0.max(c1) + 1e-9);
        let img = a.drape(360, 180);
        assert_eq!(img.pixels.len(), 360 * 180 * 4);
        // Clear over the equator, coloured where the chance is high.
        assert_eq!(img.pixel(63, 90).map(|p| p[3]), Some(0));
        let tiny = br#"{"Observation Time":"2026-11-15T06:42:00Z","Forecast Time":"2026-11-15T07:52:00Z","coordinates":[[243,65,80],[0,-90,0]]}"#;
        let t = parse_ovation(tiny).unwrap();
        assert!((t.chance(65.0, -117.0) - 0.8).abs() < 1e-9);
        assert!(t.drape(360, 180).pixel(63, 24).is_some_and(|p| p[3] > 0));
        assert!(parse_ovation(br#"{"coordinates":[]}"#).is_err());
    }
}
