//! Open-Meteo (open-meteo.com, free for non-commercial use, data CC BY
//! 4.0; under 10,000 calls a day): the weather now and the next two days
//! anywhere, the air quality, and the place's time zone and UTC offset
//! (its local time).

use crate::geo::LatLon;
use serde_json::Value;

pub const FORECAST: &str = "https://api.open-meteo.com/v1/forecast";
pub const AIR: &str = "https://air-quality-api.open-meteo.com/v1/air-quality";

/// The forecast request for `p`.
pub fn forecast_url(p: LatLon) -> String {
    format!(
        "{FORECAST}?latitude={:.2}&longitude={:.2}&current=temperature_2m,relative_humidity_2m,weather_code,wind_speed_10m,wind_direction_10m,wind_gusts_10m,cloud_cover,visibility,pressure_msl,is_day&hourly=temperature_2m,weather_code,precipitation_probability,wind_speed_10m,wind_direction_10m&forecast_days=2&timezone=auto&wind_speed_unit=kn",
        p.lat, p.lon
    )
}

pub fn air_url(p: LatLon) -> String {
    format!(
        "{AIR}?latitude={:.2}&longitude={:.2}&current=us_aqi,pm2_5,pm10,ozone,dust&timezone=auto",
        p.lat, p.lon
    )
}

/// The weather at a place.
#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    pub at: LatLon,
    /// "America/Los_Angeles" and the offset from UTC now, seconds.
    pub time_zone: String,
    pub utc_offset_s: f64,
    /// "PST" (or "GMT-8" where there is no abbreviation).
    pub zone_abbrev: String,
    pub now: Hour,
    pub humidity_pct: Option<f64>,
    pub cloud_pct: Option<f64>,
    pub visibility_m: Option<f64>,
    pub pressure_hpa: Option<f64>,
    pub gust_kt: Option<f64>,
    pub day: Option<bool>,
    /// The next 48 hours.
    pub hours: Vec<Hour>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hour {
    /// Unix seconds.
    pub time: f64,
    pub temp_c: Option<f64>,
    /// WMO weather code: see [`code_words`].
    pub code: Option<u32>,
    pub wind_kt: Option<f64>,
    pub wind_from: Option<f64>,
    pub rain_chance: Option<f64>,
}

impl Weather {
    /// Local time at the place, as seconds into its day.
    pub fn local_seconds(&self, t: f64) -> f64 {
        (t + self.utc_offset_s).rem_euclid(86_400.0)
    }

    /// "14:05 PST".
    pub fn local_clock(&self, t: f64) -> String {
        let s = self.local_seconds(t) as u32;
        format!("{:02}:{:02} {}", s / 3600, s / 60 % 60, self.zone_abbrev)
    }

    /// "Overcast, 18 C, wind from the north-east at 2 knots".
    pub fn plain(&self) -> String {
        let mut parts = Vec::new();
        if let Some(c) = self.now.code {
            parts.push(code_words(c).to_string());
        }
        if let Some(t) = self.now.temp_c {
            parts.push(format!("{t:.0} C"));
        }
        if let Some(w) = crate::words::wind(self.now.wind_from, self.now.wind_kt, self.gust_kt) {
            parts.push(w);
        }
        let mut s = parts.join(", ");
        if let Some(c) = s.get(..1) {
            s = c.to_uppercase() + s.get(1..).unwrap_or("");
        }
        s
    }
}

/// Open-Meteo's times are local ("2026-11-14T22:45"): to Unix.
fn local_time(s: &str, offset: f64) -> Option<f64> {
    crate::astro::iso_unix(s).map(|t| t - offset)
}

pub fn parse_forecast(bytes: &[u8]) -> Result<Weather, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("open-meteo: {e}"))?;
    if v.get("error").and_then(Value::as_bool) == Some(true) {
        let why = v.get("reason").and_then(Value::as_str).unwrap_or("error");
        return Err(format!("open-meteo: {why}"));
    }
    let f = |p: &str| v.pointer(p).and_then(Value::as_f64);
    let offset = f("/utc_offset_seconds").ok_or("open-meteo: no offset")?;
    let c = v.get("current").ok_or("open-meteo: no current")?;
    let cf = |k: &str| c.get(k).and_then(Value::as_f64);
    let now = Hour {
        time: c
            .get("time")
            .and_then(Value::as_str)
            .and_then(|t| local_time(t, offset))
            .ok_or("open-meteo: no time")?,
        temp_c: cf("temperature_2m"),
        code: cf("weather_code").map(|x| x as u32),
        wind_kt: cf("wind_speed_10m"),
        wind_from: cf("wind_direction_10m"),
        rain_chance: None,
    };
    let h = v.get("hourly");
    let col = |k: &str| -> Vec<Option<f64>> {
        h.and_then(|h| h.get(k))
            .and_then(Value::as_array)
            .map(|a| a.iter().map(Value::as_f64).collect())
            .unwrap_or_default()
    };
    let (temp, code, rain, wind, dir) = (
        col("temperature_2m"),
        col("weather_code"),
        col("precipitation_probability"),
        col("wind_speed_10m"),
        col("wind_direction_10m"),
    );
    let at = |c: &[Option<f64>], i: usize| c.get(i).copied().flatten();
    let hours = h
        .and_then(|h| h.get("time"))
        .and_then(Value::as_array)
        .map(|ts| {
            ts.iter()
                .enumerate()
                .filter_map(|(i, t)| {
                    Some(Hour {
                        time: local_time(t.as_str()?, offset)?,
                        temp_c: at(&temp, i),
                        code: at(&code, i).map(|x| x as u32),
                        wind_kt: at(&wind, i),
                        wind_from: at(&dir, i),
                        rain_chance: at(&rain, i),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let s = |p: &str| {
        v.pointer(p)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    Ok(Weather {
        at: LatLon::new(
            f("/latitude").unwrap_or(0.0),
            f("/longitude").unwrap_or(0.0),
        ),
        time_zone: s("/timezone"),
        utc_offset_s: offset,
        zone_abbrev: s("/timezone_abbreviation"),
        humidity_pct: cf("relative_humidity_2m"),
        cloud_pct: cf("cloud_cover"),
        visibility_m: cf("visibility"),
        pressure_hpa: cf("pressure_msl"),
        gust_kt: cf("wind_gusts_10m"),
        day: cf("is_day").map(|d| d > 0.5),
        now,
        hours,
    })
}

/// The air now.
#[derive(Clone, Debug, PartialEq)]
pub struct Air {
    pub time: f64,
    /// US Air Quality Index.
    pub us_aqi: Option<f64>,
    /// Micrograms per cubic metre.
    pub pm2_5: Option<f64>,
    pub pm10: Option<f64>,
    pub ozone: Option<f64>,
    pub dust: Option<f64>,
}

impl Air {
    /// "53, moderate".
    pub fn plain(&self) -> Option<String> {
        let a = self.us_aqi?;
        Some(format!("air quality {a:.0}, {}", aqi_words(a)))
    }
}

/// The US AQI's bands.
pub fn aqi_words(aqi: f64) -> &'static str {
    match aqi {
        a if a <= 50.0 => "good",
        a if a <= 100.0 => "moderate",
        a if a <= 150.0 => "unhealthy for sensitive groups",
        a if a <= 200.0 => "unhealthy",
        a if a <= 300.0 => "very unhealthy",
        _ => "hazardous",
    }
}

pub fn parse_air(bytes: &[u8]) -> Result<Air, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("open-meteo air: {e}"))?;
    let offset = v
        .get("utc_offset_seconds")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let c = v.get("current").ok_or("open-meteo air: no current")?;
    let cf = |k: &str| c.get(k).and_then(Value::as_f64);
    Ok(Air {
        time: c
            .get("time")
            .and_then(Value::as_str)
            .and_then(|t| local_time(t, offset))
            .ok_or("open-meteo air: no time")?,
        us_aqi: cf("us_aqi"),
        pm2_5: cf("pm2_5"),
        pm10: cf("pm10"),
        ozone: cf("ozone"),
        dust: cf("dust"),
    })
}

/// WMO weather interpretation codes, as Open-Meteo documents them.
pub fn code_words(code: u32) -> &'static str {
    match code {
        0 => "clear sky",
        1 => "mainly clear",
        2 => "partly cloudy",
        3 => "overcast",
        45 => "fog",
        48 => "freezing fog",
        51 => "light drizzle",
        53 => "drizzle",
        55 => "heavy drizzle",
        56 | 57 => "freezing drizzle",
        61 => "light rain",
        63 => "rain",
        65 => "heavy rain",
        66 | 67 => "freezing rain",
        71 => "light snow",
        73 => "snow",
        75 => "heavy snow",
        77 => "snow grains",
        80 => "light showers",
        81 => "showers",
        82 => "violent showers",
        85 | 86 => "snow showers",
        95 => "thunderstorm",
        96 | 99 => "thunderstorm with hail",
        _ => "unknown weather",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forecast_reads_with_local_time() {
        let w = parse_forecast(include_bytes!("../samples/openmeteo.json")).unwrap();
        assert_eq!(w.time_zone, "America/Los_Angeles");
        assert_eq!(w.utc_offset_s, -8.0 * 3600.0);
        // "2026-11-14T22:45" local is 06:45 UTC the next day.
        assert_eq!(crate::astro::clock(w.now.time), "06:45:00");
        assert!(w.local_clock(w.now.time).starts_with("22:45"));
        assert_eq!(w.hours.len(), 48);
        assert!(w.hours.windows(2).all(|p| p[1].time - p[0].time == 3600.0));
        assert_eq!(
            w.plain(),
            format!(
                "Overcast, 18 C, {}",
                crate::words::wind(Some(65.0), Some(1.8), Some(5.1)).unwrap()
            )
        );
    }

    #[test]
    fn air_reads() {
        let a = parse_air(include_bytes!("../samples/openmeteo_aq.json")).unwrap();
        assert_eq!(a.us_aqi, Some(53.0));
        assert_eq!(a.plain().as_deref(), Some("air quality 53, moderate"));
        assert!(
            parse_forecast(br#"{"error":true,"reason":"Latitude must be in range"}"#)
                .unwrap_err()
                .contains("Latitude")
        );
    }
}
