//! Place names from the SCAR Composite Gazetteer of Antarctica (data/names.tsv),
//! and the places the map offers to set down at.

use antarctica::tiles::proj;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Name {
    pub name: String,
    pub kind: String,
    pub lat: f64,
    pub lon: f64,
    /// Map metres.
    pub x: f64,
    pub y: f64,
}

/// Feature types too broad to say where someone stands.
const BROAD: &[&str] = &["Continent", "Territory", "Region", "Ocean", "Sea"];

/// Every name, and a grid of them by 50 km square for finding the nearest.
pub struct Names {
    pub all: Vec<Name>,
    grid: HashMap<(i32, i32), Vec<usize>>,
}

const SQUARE: f64 = 50_000.0;

fn square(x: f64, y: f64) -> (i32, i32) {
    ((x / SQUARE).floor() as i32, (y / SQUARE).floor() as i32)
}

impl Names {
    /// The gazetteer's text: a header line, then name, lat, lon, altitude,
    /// feature type, tab-separated. Lines that don't parse are skipped.
    pub fn parse(text: &str) -> Names {
        let mut all = Vec::new();
        for line in text.lines().skip(1) {
            let f: Vec<&str> = line.split('\t').collect();
            let (Some(name), Some(lat), Some(lon)) = (f.first(), f.get(1), f.get(2)) else {
                continue;
            };
            let (Ok(lat), Ok(lon)) = (lat.trim().parse::<f64>(), lon.trim().parse::<f64>()) else {
                continue;
            };
            if !(-90.0..=-50.0).contains(&lat) || name.is_empty() {
                continue;
            }
            let (x, y) = proj::to_map(lat, lon);
            all.push(Name {
                name: (*name).to_owned(),
                kind: f.get(4).map(|s| (*s).to_owned()).unwrap_or_default(),
                lat,
                lon,
                x,
                y,
            });
        }
        let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (i, n) in all.iter().enumerate() {
            grid.entry(square(n.x, n.y)).or_default().push(i);
        }
        Names { all, grid }
    }

    /// The nearest name within `reach` metres of `x`, `y`, and how far it is.
    pub fn nearest(&self, x: f64, y: f64, reach: f64) -> Option<(&Name, f64)> {
        let (sx, sy) = square(x, y);
        let r = (reach / SQUARE).ceil() as i32;
        let mut best: Option<(&Name, f64)> = None;
        for gx in sx - r..=sx + r {
            for gy in sy - r..=sy + r {
                for &i in self.grid.get(&(gx, gy)).into_iter().flatten() {
                    let Some(n) = self.all.get(i) else { continue };
                    // A continent or a claimed territory is not a place one
                    // stands at, nor a name with no feature type (such as
                    // the continent's own names in other languages, at the pole).
                    if n.kind.is_empty() || BROAD.contains(&n.kind.as_str()) {
                        continue;
                    }
                    let d = (n.x - x).hypot(n.y - y);
                    // The game's font draws ASCII only: of names within a
                    // metre of each other, one it can draw is taken.
                    let rank = |m: &Name, d: f64| d + if m.name.is_ascii() { 0.0 } else { 1.0 };
                    if d <= reach && best.is_none_or(|b| rank(n, d) < rank(b.0, b.1)) {
                        best = Some((n, d));
                    }
                }
            }
        }
        best
    }

    /// The first name spelled exactly so.
    pub fn named(&self, name: &str) -> Option<&Name> {
        self.all.iter().find(|n| n.name == name)
    }
}

/// Whether a gazetteer feature type is a summit (setting down there means standing on top).
pub fn is_summit(kind: &str) -> bool {
    ["Mountain", "Peak", "Summit", "Massif", "Volcano", "Nunatak"]
        .iter()
        .any(|k| kind.contains(k))
}

/// A place the map offers: what the button says, and the gazetteer's name for
/// the spot it sets you down at (so where it is comes from the data).
pub const PLACES: &[(&str, &str)] = &[
    ("Dry Valleys: Taylor Valley", "Taylor Valley"),
    ("Dry Valleys: Lake Vanda", "Lake Vanda"),
    ("Dry Valleys: Victoria Valley", "Victoria Valley"),
    ("Mount Erebus", "Mount Erebus"),
    ("Vinson Massif: the summit", "Mount Vinson"),
    ("Beardmore Glacier", "Beardmore Glacier"),
    ("Ross Ice Shelf: Cape Crozier", "Cape Crozier"),
    ("South Pole", "South Pole"),
    ("Dome Argus", "Dome Argus"),
    ("Queen Maud Land: Ulvetanna", "Ulvetanna Peak"),
    ("Peninsula: Lemaire Channel", "Lemaire Channel"),
    ("Byrd Glacier", "Byrd Glacier"),
    ("Pine Island Glacier", "Pine Island Glacier"),
];

/// A view the map offers of something with no name in the gazetteer:
/// what the button says, the point to face, where to stand from it, and
/// the local sun time its shape reads best at.
pub struct View {
    pub label: &'static str,
    /// Degrees (south and west negative).
    pub at: (f64, f64),
    /// Where to stand: this compass bearing from `at`, so many metres off.
    pub bearing: f64,
    pub off: f64,
    /// Hours of local sun time (noon: the sun due north).
    pub hour: f64,
}

pub const VIEWS: &[View] = &[View {
    // The Heritage Range's "pyramid", 1,309 m in REMA's 32 m data: steep
    // faces east, south and west. From the south-east the south and east
    // faces stand either side of the ridge between them, and at six in
    // the morning the sun, low in the east, lights the one and leaves the
    // other in shade.
    label: "Pyramid (Heritage Range)",
    at: (-79.9773, -81.9623),
    bearing: 150.0,
    off: 3000.0,
    hour: 6.0,
}];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_name_is_the_nearest() {
        let n = Names::parse(
            "name\tlat\tlon\talt\tkind\nAntarctica\t-77.6\t163.0\t\tContinent\nAntártica\t-77.6\t163.0\t\t\nA\t-77.6\t163.0\t\tValley\nB\t-77.5\t161.6\t100\tLake\nbad line\nC\t10\t0\t\tNot Antarctic\n",
        );
        assert_eq!(n.all.len(), 4);
        let (x, y) = proj::to_map(-77.61, 163.1);
        assert_eq!(
            n.nearest(x, y, 30_000.0).map(|(m, _)| m.name.as_str()),
            Some("A")
        );
        assert!(n.nearest(0.0, 0.0, 30_000.0).is_none());
    }

    #[test]
    fn of_names_at_one_spot_the_one_the_font_can_draw_is_chosen() {
        // The game's font draws ASCII only: an accented letter shows as '?'.
        let n = Names::parse(
            "name\tlat\tlon\talt\tkind\nGuardia, bah\u{ed}a\t-62.0\t-58.0\t\tBay\nGuardia Bay\t-62.0\t-58.0\t\tBay\n",
        );
        let (x, y) = proj::to_map(-62.0, -58.0);
        assert_eq!(
            n.nearest(x, y, 1000.0).map(|(m, _)| m.name.as_str()),
            Some("Guardia Bay")
        );
    }

    #[test]
    fn every_place_offered_is_where_it_is_known_to_be() -> Result<(), String> {
        // The English-language gazetteers' positions (degrees and minutes, or
        // seconds for summits), and Australia's for Dome Argus, whose US entry
        // gives whole degrees: no place offered moves more than a kilometre.
        let known: [(&str, f64, f64); 13] = [
            ("Taylor Valley", -77.616_666_7, 163.0),
            ("Lake Vanda", -77.533_333_3, 161.55),
            ("Victoria Valley", -77.383_333_3, 162.0),
            ("Mount Erebus", -77.533_333_3, 167.166_666_7),
            ("Mount Vinson", -78.525_277_8, -85.617_222_2),
            ("Beardmore Glacier", -83.75, 171.0),
            ("Cape Crozier", -77.516_666_7, 169.4),
            ("South Pole", -90.0, 0.0),
            ("Dome Argus", -80.35, 77.4),
            ("Ulvetanna Peak", -71.85, 8.333_333_3),
            ("Lemaire Channel", -65.066_666_7, -63.95),
            ("Byrd Glacier", -80.333_333_3, 159.0),
            ("Pine Island Glacier", -75.166_666_7, -100.0),
        ];
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/data/names.tsv"))
            .map_err(|e| e.to_string())?;
        let names = Names::parse(&text);
        for (_, name) in PLACES {
            let (_, lat, lon) = known
                .iter()
                .find(|k| k.0 == *name)
                .ok_or(format!("{name} not in the known list"))?;
            let n = names.named(name).ok_or(format!("no {name}"))?;
            let (x, y) = proj::to_map(*lat, *lon);
            let off = (n.x - x).hypot(n.y - y);
            assert!(
                off < 1000.0,
                "{name} is {:.1} km from where it is known to be",
                off / 1000.0
            );
        }
        Ok(())
    }

    #[test]
    fn every_place_offered_is_in_the_gazetteer() -> Result<(), String> {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/data/names.tsv"))
            .map_err(|e| e.to_string())?;
        let names = Names::parse(&text);
        for (label, name) in PLACES {
            assert!(
                names.named(name).is_some(),
                "{label}: no {name} in the gazetteer"
            );
        }
        Ok(())
    }
}
