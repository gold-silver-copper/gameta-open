//! The latitude and longitude the map screen's row chooses to set down at:
//! whole minutes of arc, stepped by clicks (south and west negative, as
//! `--spot` takes them), and the line that keeps them between runs.

/// Latitude's limits, minutes: the South Pole to 60 S (the map's edge).
pub const SOUTHMOST: i32 = -90 * 60;
pub const NORTHMOST: i32 = -60 * 60;
/// Minutes of longitude around the world.
const ROUND: i32 = 360 * 60;

/// The steppers either side of a value: what each says and how many
/// minutes it moves the value by.
pub const STEPS: [(&str, i32); 8] = [
    ("-10°", -600),
    ("-1°", -60),
    ("-10'", -10),
    ("-1'", -1),
    ("+1'", 1),
    ("+10'", 10),
    ("+1°", 60),
    ("+10°", 600),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coords {
    /// Minutes of arc, south negative, from the pole to 60 S.
    pub lat: i32,
    /// Minutes of arc, west negative, from 180 W (taken as -180) up to
    /// just short of 180 E.
    pub lon: i32,
}

impl Default for Coords {
    /// The South Pole.
    fn default() -> Coords {
        Coords {
            lat: SOUTHMOST,
            lon: 0,
        }
    }
}

/// Minutes of longitude brought round into -180 up to 180.
fn wrap(m: i32) -> i32 {
    (m + ROUND / 2).rem_euclid(ROUND) - ROUND / 2
}

/// Whole degrees and minutes of `m` minutes, and its hemisphere's letter.
fn text(m: i32, minus: char, plus: char) -> String {
    let a = m.unsigned_abs();
    let side = if m < 0 { minus } else { plus };
    format!("{}°{:02}' {side}", a / 60, a % 60)
}

impl Coords {
    /// The nearest whole minutes to `lat`, `lon` degrees, latitude held to
    /// the map's range and longitude brought round.
    pub fn of(lat: f64, lon: f64) -> Coords {
        Coords {
            lat: ((lat * 60.0).round() as i32).clamp(SOUTHMOST, NORTHMOST),
            lon: wrap((lon * 60.0).round() as i32),
        }
    }

    /// Latitude moved by `m` minutes, held between the pole and 60 S.
    pub fn lat_by(self, m: i32) -> Coords {
        Coords {
            lat: (self.lat + m).clamp(SOUTHMOST, NORTHMOST),
            ..self
        }
    }

    /// Longitude moved by `m` minutes, round past 180 to the other side.
    pub fn lon_by(self, m: i32) -> Coords {
        Coords {
            lon: wrap(self.lon + m),
            ..self
        }
    }

    /// Degrees (south and west negative).
    pub fn degrees(self) -> (f64, f64) {
        (f64::from(self.lat) / 60.0, f64::from(self.lon) / 60.0)
    }

    /// Map metres.
    pub fn map(self) -> (f64, f64) {
        let (lat, lon) = self.degrees();
        antarctica::tiles::proj::to_map(lat, lon)
    }

    /// Like 77°36' S.
    pub fn lat_text(self) -> String {
        text(self.lat, 'S', 'N')
    }

    /// Like 163°00' E.
    pub fn lon_text(self) -> String {
        text(self.lon, 'W', 'E')
    }

    /// The line they are kept as: the two in minutes.
    pub fn line(self) -> String {
        format!("{} {}\n", self.lat, self.lon)
    }

    /// Read back from [`Coords::line`]; `None` for anything else.
    pub fn read(line: &str) -> Option<Coords> {
        let mut parts = line.split_whitespace().map(str::parse::<i32>);
        let (Some(Ok(lat)), Some(Ok(lon)), None) = (parts.next(), parts.next(), parts.next())
        else {
            return None;
        };
        ((SOUTHMOST..=NORTHMOST).contains(&lat) && (-ROUND / 2..ROUND / 2).contains(&lon))
            .then_some(Coords { lat, lon })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_stepper_moves_by_its_amount_and_the_ends_hold_or_wrap() {
        // 77°36' S 163°00' E (by McMurdo Sound).
        let c = Coords::of(-77.6, 163.0);
        assert_eq!(
            (c.lat_text(), c.lon_text()),
            ("77°36' S".into(), "163°00' E".into())
        );
        for (label, m) in STEPS {
            assert_eq!(c.lat_by(m).lat, c.lat + m, "latitude {label}");
            assert_eq!(c.lon_by(m).lon, c.lon + m, "longitude {label}");
        }
        assert_eq!(c.lat_by(60).lat_text(), "76°36' S", "+1° goes north");
        assert_eq!(c.lon_by(-1).lon_text(), "162°59' E");
        // Latitude stops at the pole and at 60 S.
        assert_eq!(c.lat_by(-600).lat_by(-600).lat, SOUTHMOST);
        assert_eq!(Coords::default().lat_text(), "90°00' S");
        assert_eq!(c.lat_by(600).lat_by(600).lat, NORTHMOST);
        // Longitude goes round past 180.
        let east = Coords::of(-75.0, 179.5);
        assert_eq!(east.lon_by(60).lon_text(), "179°30' W");
        assert_eq!(east.lon_by(30).lon_text(), "180°00' W");
        assert_eq!(east.lon_by(30).lon_by(-1).lon_text(), "179°59' E");
        assert_eq!(
            Coords::of(-75.0, -179.5).lon_by(-60).lon_text(),
            "179°30' E"
        );
        assert_eq!(Coords::of(-75.0, 0.0).lon_by(-1).lon_text(), "0°01' W");
    }

    #[test]
    fn coordinates_read_back_as_kept_and_nothing_else_does() {
        let c = Coords::of(-71.86, 8.33);
        assert_eq!(Coords::read(&c.line()), Some(c));
        // Out of range, the largest numbers (which once overflowed), not numbers.
        for bad in [
            "",
            "-4311",
            "-4311 499 1",
            "-3000 0",
            "-4311 20000",
            "-5400 10800",
            "-5400 2147483647",
            "-5400 -2147483648",
            "-2147483648 0",
            "a b",
        ] {
            assert_eq!(Coords::read(bad), None, "{bad:?}");
        }
    }
}
