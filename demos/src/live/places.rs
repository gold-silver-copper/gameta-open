//! Places to name what the feeds show: big cities (for "nearest city",
//! sunrise and sunset), the regions the flights and fires are counted in,
//! and the city lights as a grid, to weigh how much of them is in the dark.

use crate::live::sky;

/// Cities: name, latitude, longitude.
pub const CITIES: [(&str, f64, f64); 96] = [
    ("TOKYO", 35.68, 139.69),
    ("DELHI", 28.61, 77.21),
    ("SHANGHAI", 31.23, 121.47),
    ("SAO PAULO", -23.55, -46.63),
    ("MEXICO CITY", 19.43, -99.13),
    ("CAIRO", 30.04, 31.24),
    ("MUMBAI", 19.08, 72.88),
    ("BEIJING", 39.90, 116.41),
    ("DHAKA", 23.81, 90.41),
    ("OSAKA", 34.69, 135.50),
    ("NEW YORK", 40.71, -74.01),
    ("KARACHI", 24.86, 67.01),
    ("BUENOS AIRES", -34.60, -58.38),
    ("ISTANBUL", 41.01, 28.98),
    ("KOLKATA", 22.57, 88.36),
    ("MANILA", 14.60, 120.98),
    ("LAGOS", 6.52, 3.38),
    ("RIO DE JANEIRO", -22.91, -43.17),
    ("KINSHASA", -4.44, 15.27),
    ("LOS ANGELES", 34.05, -118.24),
    ("MOSCOW", 55.76, 37.62),
    ("SHENZHEN", 22.54, 114.06),
    ("LAHORE", 31.55, 74.34),
    ("BANGALORE", 12.97, 77.59),
    ("PARIS", 48.86, 2.35),
    ("BOGOTA", 4.71, -74.07),
    ("JAKARTA", -6.21, 106.85),
    ("CHENNAI", 13.08, 80.27),
    ("LIMA", -12.05, -77.04),
    ("BANGKOK", 13.76, 100.50),
    ("SEOUL", 37.57, 126.98),
    ("NAGOYA", 35.18, 136.91),
    ("HYDERABAD", 17.39, 78.49),
    ("LONDON", 51.51, -0.13),
    ("TEHRAN", 35.69, 51.39),
    ("CHICAGO", 41.88, -87.63),
    ("CHENGDU", 30.57, 104.07),
    ("HO CHI MINH CITY", 10.82, 106.63),
    ("LUANDA", -8.84, 13.23),
    ("KUALA LUMPUR", 3.139, 101.69),
    ("HONG KONG", 22.32, 114.17),
    ("RIYADH", 24.71, 46.68),
    ("BAGHDAD", 33.31, 44.36),
    ("SANTIAGO", -33.45, -70.67),
    ("MADRID", 40.42, -3.70),
    ("TORONTO", 43.65, -79.38),
    ("NAIROBI", -1.29, 36.82),
    ("JOHANNESBURG", -26.20, 28.05),
    ("SINGAPORE", 1.35, 103.82),
    ("SYDNEY", -33.87, 151.21),
    ("MELBOURNE", -37.81, 144.96),
    ("PERTH", -31.95, 115.86),
    ("AUCKLAND", -36.85, 174.76),
    ("HONOLULU", 21.31, -157.86),
    ("ANCHORAGE", 61.22, -149.90),
    ("VANCOUVER", 49.28, -123.12),
    ("SAN FRANCISCO", 37.77, -122.42),
    ("DENVER", 39.74, -104.99),
    ("DALLAS", 32.78, -96.80),
    ("HOUSTON", 29.76, -95.37),
    ("ATLANTA", 33.75, -84.39),
    ("MIAMI", 25.76, -80.19),
    ("HAVANA", 23.11, -82.37),
    ("CARACAS", 10.48, -66.90),
    ("QUITO", -0.18, -78.47),
    ("LA PAZ", -16.49, -68.12),
    ("RECIFE", -8.05, -34.88),
    ("DAKAR", 14.72, -17.47),
    ("ACCRA", 5.60, -0.19),
    ("ADDIS ABABA", 9.03, 38.74),
    ("CAPE TOWN", -33.92, 18.42),
    ("CASABLANCA", 33.57, -7.59),
    ("ALGIERS", 36.75, 3.06),
    ("ROME", 41.90, 12.50),
    ("BERLIN", 52.52, 13.40),
    ("STOCKHOLM", 59.33, 18.07),
    ("REYKJAVIK", 64.15, -21.94),
    ("ATHENS", 37.98, 23.73),
    ("KYIV", 50.45, 30.52),
    ("DUBAI", 25.20, 55.27),
    ("TASHKENT", 41.30, 69.24),
    ("NOVOSIBIRSK", 55.01, 82.93),
    ("IRKUTSK", 52.29, 104.30),
    ("YAKUTSK", 62.03, 129.73),
    ("VLADIVOSTOK", 43.12, 131.89),
    ("ULAANBAATAR", 47.89, 106.91),
    ("KATHMANDU", 27.72, 85.32),
    ("COLOMBO", 6.93, 79.86),
    ("YANGON", 16.84, 96.17),
    ("TAIPEI", 25.03, 121.57),
    ("DARWIN", -12.46, 130.84),
    ("PORT MORESBY", -9.44, 147.18),
    ("SUVA", -18.14, 178.44),
    ("NOUMEA", -22.27, 166.46),
    ("ANTANANARIVO", -18.88, 47.51),
    ("MAPUTO", -25.97, 32.57),
];

/// Regions the feeds are counted in: name, centre, radius (degrees).
pub const REGIONS: [(&str, f64, f64, f64); 14] = [
    ("EUROPE", 49.0, 9.0, 15.0),
    ("NORTH AMERICA", 38.0, -92.0, 20.0),
    ("EAST ASIA", 33.0, 118.0, 15.0),
    ("SOUTH ASIA", 22.0, 79.0, 13.0),
    ("THE GULF", 26.0, 50.0, 11.0),
    ("SOUTHEAST ASIA", 8.0, 108.0, 15.0),
    ("SOUTH AMERICA", -17.0, -55.0, 20.0),
    ("CENTRAL AFRICA", 2.0, 22.0, 20.0),
    ("SOUTHERN AFRICA", -20.0, 27.0, 13.0),
    ("WEST AFRICA", 11.0, -2.0, 12.0),
    ("AUSTRALIA", -26.0, 136.0, 18.0),
    ("THE NORTH ATLANTIC", 50.0, -35.0, 13.0),
    ("SIBERIA", 60.0, 105.0, 20.0),
    ("CENTRAL AMERICA", 16.0, -88.0, 10.0),
];

/// Great-circle distance, km.
pub fn km(a: (f64, f64), b: (f64, f64)) -> f64 {
    let c = sky::dir(a.0, a.1).dot(sky::dir(b.0, b.1)).clamp(-1.0, 1.0);
    c.acos() * 6371.0
}

/// The nearest city to (lat, lon), and how far, km.
pub fn nearest(lat: f64, lon: f64) -> (&'static str, f64) {
    CITIES
        .iter()
        .map(|&(n, la, lo)| (n, km((lat, lon), (la, lo))))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or(("", 0.0))
}

/// Is (lat, lon) inside region `r`?
pub fn inside(r: &(&str, f64, f64, f64), lat: f64, lon: f64) -> bool {
    km((lat, lon), (r.1, r.2)) < r.3 * 111.2
}

/// The regions by how many of `points` (lat, lon) fall in each, most first.
pub fn busiest(points: impl Iterator<Item = (f64, f64)> + Clone) -> Vec<(usize, usize)> {
    let mut counts: Vec<(usize, usize)> = REGIONS
        .iter()
        .enumerate()
        .map(|(i, r)| (i, points.clone().filter(|&(la, lo)| inside(r, la, lo)).count()))
        .collect();
    counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    counts
}

/// Cities where the Sun is rising (or setting) at `unix`: the Sun within
/// a degree of the horizon, climbing (or sinking).
pub fn on_the_line(unix: f64, rising: bool) -> Vec<&'static str> {
    let mut v: Vec<(&str, f64)> = CITIES
        .iter()
        .filter_map(|&(n, la, lo)| {
            let h = sky::sun_height(unix, la, lo);
            let later = sky::sun_height(unix + 120.0, la, lo);
            (h.abs() < 2.5 && (later > h) == rising).then_some((n, h.abs()))
        })
        .collect();
    v.sort_by(|a, b| a.1.total_cmp(&b.1));
    v.into_iter().map(|(n, _)| n).collect()
}

/// The city lights summed in one-degree cells (from the DMSP image),
/// rows from the north.
pub struct Lights {
    cells: Vec<f32>,
}

impl Lights {
    pub fn new(img: &engine::data::Image) -> Lights {
        let [w, h] = [img.size[0] as usize, img.size[1] as usize];
        let mut cells = vec![0.0f32; 360 * 180];
        for y in 0..h {
            let row = y * 180 / h.max(1);
            let lat = 90.0 - (y as f64 + 0.5) * 180.0 / h as f64;
            let area = lat.to_radians().cos() as f32;
            for x in 0..w {
                let i = (y * w + x) * 4;
                let Some(px) = img.pixels.get(i..i + 3) else { continue };
                let l = px.iter().map(|&c| f32::from(c) / 255.0).sum::<f32>() / 3.0;
                if let Some(c) = cells.get_mut(row * 360 + x * 360 / w.max(1)) {
                    *c += l * l * area;
                }
            }
        }
        Lights { cells }
    }

    /// The share of the world's city light where the Sun is more than six
    /// degrees down (past civil twilight) at `unix`.
    pub fn in_the_dark(&self, unix: f64) -> f64 {
        let sun = sky::sun_dir(unix);
        let limit = (-6.0f64).to_radians().sin();
        let (mut all, mut dark) = (0.0f64, 0.0f64);
        for (i, &c) in self.cells.iter().enumerate() {
            if c <= 0.0 {
                continue;
            }
            let lat = 89.5 - (i / 360) as f64;
            let lon = -179.5 + (i % 360) as f64;
            all += f64::from(c);
            if sky::dir(lat, lon).dot(sun) < limit {
                dark += f64::from(c);
            }
        }
        if all > 0.0 { dark / all } else { 0.0 }
    }

    /// The region with the most city light in the dark at `unix`.
    pub fn darkest_bright_region(&self, unix: f64) -> usize {
        let sun = sky::sun_dir(unix);
        let mut best = (0, 0.0f64);
        for (k, r) in REGIONS.iter().enumerate() {
            let mut sum = 0.0f64;
            for (i, &c) in self.cells.iter().enumerate() {
                let lat = 89.5 - (i / 360) as f64;
                let lon = -179.5 + (i % 360) as f64;
                if c > 0.0 && inside(r, lat, lon) && sky::dir(lat, lon).dot(sun) < -0.1 {
                    sum += f64::from(c);
                }
            }
            if sum > best.1 {
                best = (k, sum);
            }
        }
        best.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_found() {
        let (n, d) = nearest(51.0, 0.0);
        assert_eq!(n, "LONDON");
        assert!(d < 70.0);
        assert!((km((0.0, 0.0), (0.0, 90.0)) - 10_007.5).abs() < 1.0);
        let pts = [(50.0, 10.0), (50.0, 11.0), (40.0, -90.0)];
        let b = busiest(pts.iter().copied());
        assert_eq!(b.first(), Some(&(0, 2)));
    }
}
