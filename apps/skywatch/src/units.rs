//! The units the viewer chose (settings screen, `S`): altitude in feet or
//! metres, speed in knots, mph or km/h, distance in km, miles or nautical
//! miles, temperature in C or F, the clock in 12 or 24 hours. Every number
//! on screen goes through these.

use skyfeeds::geo;
use std::fmt::Write as _;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alt {
    Ft,
    M,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speed {
    Kt,
    Mph,
    Kmh,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dist {
    Km,
    Mi,
    Nm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Temp {
    C,
    F,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Units {
    pub alt: Alt,
    pub speed: Speed,
    pub dist: Dist,
    pub temp: Temp,
    pub clock24: bool,
}

impl Default for Units {
    /// What a US plane spotter reads: feet, knots, miles, Fahrenheit, a
    /// 12-hour clock.
    fn default() -> Units {
        Units {
            alt: Alt::Ft,
            speed: Speed::Kt,
            dist: Dist::Mi,
            temp: Temp::F,
            clock24: false,
        }
    }
}

/// 12345 as "12,345".
pub fn thousands(n: f64) -> String {
    skyfeeds::words::thousands(n)
}

/// A span of seconds: "40 s", "12 min", "3 h", "2 days".
pub fn span(s: f64) -> String {
    let s = s.abs();
    if s < 90.0 {
        format!("{s:.0} s")
    } else if s < 5400.0 {
        format!("{:.0} min", s / 60.0)
    } else if s < 2.0 * 86_400.0 {
        format!("{:.0} h", s / 3600.0)
    } else {
        format!("{:.0} days", s / 86_400.0)
    }
}

fn parse_commas(s: &str) -> Option<f64> {
    if !s.contains(',') {
        return s.parse().ok();
    }
    let mut buf = [0u8; 32];
    let mut n = 0;
    for &b in s.as_bytes() {
        if b == b',' {
            continue;
        }
        let slot = buf.get_mut(n)?;
        *slot = b;
        n += 1;
    }
    std::str::from_utf8(buf.get(..n)?).ok()?.parse().ok()
}

/// What follows "km" in a word that is the unit ("km," "km)"), none for
/// other words ("km/h", "kmz").
fn unit_tail(w: &str) -> Option<&str> {
    let tail = w.strip_prefix("km")?;
    (!tail.starts_with(|c: char| c.is_alphanumeric() || c == '/')).then_some(tail)
}

impl Units {
    /// An altitude: "35,000 ft" or "10,670 m" (to the nearest 100 ft or 10 m).
    pub fn alt(&self, m: f64) -> String {
        match self.alt {
            Alt::Ft => format!("{} ft", thousands((m / geo::FT / 100.0).round() * 100.0)),
            Alt::M => format!("{} m", thousands((m / 10.0).round() * 10.0)),
        }
    }

    /// An altitude as a short number for map labels ("35,000").
    pub fn alt_short(&self, m: f64) -> String {
        match self.alt {
            Alt::Ft => thousands((m / geo::FT / 100.0).round() * 100.0),
            Alt::M => thousands((m / 10.0).round() * 10.0),
        }
    }

    /// A climb rate (m/s): "1,500 ft a minute" or "7.6 m/s".
    pub fn climb(&self, mps: f64) -> String {
        match self.alt {
            Alt::Ft => format!(
                "{} ft a minute",
                thousands((mps.abs() / geo::FT * 60.0 / 50.0).round() * 50.0)
            ),
            Alt::M => format!("{:.1} m/s", mps.abs()),
        }
    }

    /// A speed (m/s).
    pub fn speed(&self, mps: f64) -> String {
        match self.speed {
            Speed::Kt => format!("{:.0} kt", mps / geo::KT),
            Speed::Mph => format!("{:.0} mph", mps * 2.236_94),
            Speed::Kmh => format!("{:.0} km/h", mps * 3.6),
        }
    }

    /// A distance (m): one decimal when short.
    pub fn dist(&self, m: f64) -> String {
        let (v, u) = match self.dist {
            Dist::Km => (m / 1000.0, "km"),
            Dist::Mi => (m / 1609.344, "mi"),
            Dist::Nm => (m / geo::NM, "nm"),
        };
        if v < 10.0 {
            format!("{v:.1} {u}")
        } else {
            format!("{} {u}", thousands(v))
        }
    }

    /// A feed's own text with its distances in the chosen unit: "8 km W of
    /// Holtville" reads "5.0 mi W of Holtville" (USGS, the towns below,
    /// launches write kilometres). Speeds ("km/h") and words are left alone.
    pub fn in_dist(&self, text: &str) -> String {
        if self.dist == Dist::Km || !text.contains("km") {
            return text.to_string();
        }
        let mut out = String::with_capacity(text.len() + 8);
        let mut it = text.split(' ').peekable();
        let mut first = true;
        while let Some(w) = it.next() {
            if !first {
                out.push(' ');
            }
            first = false;
            // A number, perhaps after an opening bracket: "(5".
            let open = w.len() - w.trim_start_matches(['(', '[']).len();
            let (lead, num) = w.split_at(open);
            let n = parse_commas(num);
            if let Some(v) = n
                && let Some(&next) = it.peek()
            {
                if let Some(tail) = unit_tail(next) {
                    let _ = it.next();
                    let _ = write!(out, "{lead}{}{tail}", self.dist(v * 1000.0));
                    continue;
                }
                if next == "square" {
                    let mut probe = it.clone();
                    let _ = probe.next();
                    if let Some(after) = probe.next()
                        && let Some(tail) = unit_tail(after)
                    {
                        let _ = it.next();
                        let _ = it.next();
                        let (k, name) = match self.dist {
                            Dist::Mi => (0.386_102, "square mi"),
                            _ => (0.291_553, "square nm"),
                        };
                        out.push_str(lead);
                        skyfeeds::words::write_thousands(&mut out, v * k);
                        let _ = write!(out, " {name}{tail}");
                        continue;
                    }
                }
            }
            out.push_str(w);
        }
        out
    }

    /// A temperature (Celsius in).
    pub fn temp(&self, c: f64) -> String {
        match self.temp {
            Temp::C => format!("{c:.0} °C"),
            Temp::F => format!("{:.0} °F", c * 1.8 + 32.0),
        }
    }

    /// The clock at Unix time `t` shifted by `off_h` hours: "3:05 pm" or
    /// "15:05"; with seconds if asked.
    pub fn clock(&self, t: f64, off_h: f64, seconds: bool) -> String {
        let s = (t + off_h * 3600.0).rem_euclid(86_400.0) as u32;
        let (h, m, sec) = (s / 3600, s / 60 % 60, s % 60);
        match (self.clock24, seconds) {
            (true, true) => format!("{h:02}:{m:02}:{sec:02}"),
            (true, false) => format!("{h:02}:{m:02}"),
            (false, sec_on) => {
                let h12 = if h % 12 == 0 { 12 } else { h % 12 };
                let ap = if h < 12 { "am" } else { "pm" };
                if sec_on {
                    format!("{h12}:{m:02}:{sec:02} {ap}")
                } else {
                    format!("{h12}:{m:02} {ap}")
                }
            }
        }
    }

    // ---- the settings file and the settings screen

    pub fn alt_name(&self) -> &'static str {
        match self.alt {
            Alt::Ft => "feet",
            Alt::M => "metres",
        }
    }
    pub fn speed_name(&self) -> &'static str {
        match self.speed {
            Speed::Kt => "knots",
            Speed::Mph => "mph",
            Speed::Kmh => "km/h",
        }
    }
    pub fn dist_name(&self) -> &'static str {
        match self.dist {
            Dist::Km => "km",
            Dist::Mi => "miles",
            Dist::Nm => "nautical miles",
        }
    }
    pub fn temp_name(&self) -> &'static str {
        match self.temp {
            Temp::C => "Celsius",
            Temp::F => "Fahrenheit",
        }
    }
    pub fn clock_name(&self) -> &'static str {
        if self.clock24 { "24 hours" } else { "12 hours" }
    }

    /// Sets one from the settings file (`alt = m`); false if unknown.
    pub fn set(&mut self, key: &str, v: &str) -> bool {
        let v = v.to_ascii_lowercase();
        match (key, v.as_str()) {
            ("units_alt", "ft" | "feet") => self.alt = Alt::Ft,
            ("units_alt", "m" | "metres" | "meters") => self.alt = Alt::M,
            ("units_speed", "kt" | "knots") => self.speed = Speed::Kt,
            ("units_speed", "mph") => self.speed = Speed::Mph,
            ("units_speed", "km/h" | "kmh") => self.speed = Speed::Kmh,
            ("units_dist", "km") => self.dist = Dist::Km,
            ("units_dist", "mi" | "miles") => self.dist = Dist::Mi,
            ("units_dist", "nm") => self.dist = Dist::Nm,
            ("units_temp", "c" | "celsius") => self.temp = Temp::C,
            ("units_temp", "f" | "fahrenheit") => self.temp = Temp::F,
            ("clock", "24") => self.clock24 = true,
            ("clock", "12") => self.clock24 = false,
            _ => return false,
        }
        true
    }

    /// The lines the settings file keeps.
    pub fn lines(&self) -> Vec<String> {
        vec![
            format!(
                "units_alt = {}",
                match self.alt {
                    Alt::Ft => "ft",
                    Alt::M => "m",
                }
            ),
            format!(
                "units_speed = {}",
                match self.speed {
                    Speed::Kt => "kt",
                    Speed::Mph => "mph",
                    Speed::Kmh => "km/h",
                }
            ),
            format!(
                "units_dist = {}",
                match self.dist {
                    Dist::Km => "km",
                    Dist::Mi => "mi",
                    Dist::Nm => "nm",
                }
            ),
            format!(
                "units_temp = {}",
                match self.temp {
                    Temp::C => "c",
                    Temp::F => "f",
                }
            ),
            format!("clock = {}", if self.clock24 { 24 } else { 12 }),
        ]
    }

    /// The next choice of altitude, speed, distance, temperature or clock
    /// (the settings screen's Left/Right).
    pub fn cycle(&mut self, what: usize, dir: i32) {
        fn step<T: Copy + PartialEq>(all: &[T], cur: T, dir: i32) -> T {
            let n = all.len() as i32;
            let i = all.iter().position(|x| *x == cur).unwrap_or(0) as i32;
            all.get((i + dir).rem_euclid(n.max(1)) as usize)
                .copied()
                .unwrap_or(cur)
        }
        match what {
            0 => self.alt = step(&[Alt::Ft, Alt::M], self.alt, dir),
            1 => self.speed = step(&[Speed::Kt, Speed::Mph, Speed::Kmh], self.speed, dir),
            2 => self.dist = step(&[Dist::Km, Dist::Mi, Dist::Nm], self.dist, dir),
            3 => self.temp = step(&[Temp::C, Temp::F], self.temp, dir),
            _ => self.clock24 = !self.clock24,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_unit_reads_back_from_its_settings_line() {
        let mut u = Units::default();
        for what in 0..5 {
            u.cycle(what, 1);
        }
        let mut back = Units::default();
        for l in u.lines() {
            let (k, v) = l.split_once(" = ").unwrap_or_default();
            assert!(back.set(k, v), "{l}");
        }
        assert_eq!(back, u);
    }

    #[test]
    fn numbers_read_in_the_chosen_units() {
        let mut u = Units::default();
        assert_eq!(u.alt(10_668.0), "35,000 ft");
        assert_eq!(u.clock(13.0 * 3600.0 + 5.0 * 60.0, 0.0, false), "1:05 pm");
        assert_eq!(u.clock(0.0, 0.0, false), "12:00 am");
        u.alt = Alt::M;
        u.clock24 = true;
        u.speed = Speed::Kmh;
        assert_eq!(u.alt(10_668.0), "10,670 m");
        assert_eq!(u.speed(100.0), "360 km/h");
        assert_eq!(u.clock(13.0 * 3600.0 + 5.0 * 60.0, -1.0, false), "12:05");
        assert_eq!(thousands(1_234_567.0), "1,234,567");
        assert_eq!(thousands(-0.4), "0");
    }

    /// A feed's kilometres follow the chosen unit; speeds and other words
    /// that hold "km" do not change.
    #[test]
    fn feed_text_distances_follow_the_unit() {
        let mut u = Units::default();
        assert_eq!(
            u.in_dist("8 km W of Holtville, CA"),
            "5.0 mi W of Holtville, CA"
        );
        assert_eq!(
            u.in_dist("Night launch 384 km away: look low"),
            "Night launch 239 mi away: look low"
        );
        assert_eq!(
            u.in_dist("1,200 acres (5 square km)"),
            "1,200 acres (2 square mi)"
        );
        assert_eq!(
            u.in_dist("at 40 km/h, the kmz file"),
            "at 40 km/h, the kmz file"
        );
        assert_eq!(u.in_dist("(1 km, every 2 min)"), "(0.6 mi, every 2 min)");
        u.dist = Dist::Km;
        assert_eq!(u.in_dist("8 km W of Holtville"), "8 km W of Holtville");
        u.dist = Dist::Nm;
        assert_eq!(u.in_dist("18.52 km up"), "10 nm up");
    }
}
