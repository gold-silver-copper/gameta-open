//! The satellite view round the camera: the newest geostationary image of
//! a box round the view, every 10 minutes, from NASA GIBS (no key, open
//! use; NOAA/NESDIS and CIRA's GeoColor): GOES-East and GOES-West
//! GeoColor (true colour by day, infrared with city lights by night), and
//! Himawari's visible band by day or infrared by night over Asia and the
//! West Pacific. The satellite chosen is the one that sees the view most
//! squarely.
//!
//! GIBS skips some 10-minute slots and is 20 to 60 minutes behind, so the
//! image is asked for by time, newest slot first, stepping back over
//! empty answers: its time is then known.

use crate::geo::{LatLon, wrap_lon};
use crate::imagery::{GIBS_WMS, Rgba};

/// A geostationary satellite GIBS serves: its longitude and its layers by
/// day and by night (the same for GeoColor).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bird {
    pub name: &'static str,
    pub lon: f64,
    pub day: &'static str,
    pub night: &'static str,
}

pub const BIRDS: [Bird; 3] = [
    Bird {
        name: "GOES-East",
        lon: -75.2,
        day: "GOES-East_ABI_GeoColor",
        night: "GOES-East_ABI_GeoColor",
    },
    Bird {
        name: "GOES-West",
        lon: -137.2,
        day: "GOES-West_ABI_GeoColor",
        night: "GOES-West_ABI_GeoColor",
    },
    Bird {
        name: "Himawari",
        lon: 140.7,
        day: "Himawari_AHI_Band3_Red_Visible_1km",
        night: "Himawari_AHI_Band13_Clean_Infrared",
    },
];

/// The satellite that sees `p` best, if one sees it at all (within 70
/// degrees of longitude, below 70 degrees of latitude).
pub fn bird_for(p: LatLon) -> Option<Bird> {
    if p.lat.abs() > 70.0 {
        return None;
    }
    BIRDS
        .iter()
        .map(|b| (*b, wrap_lon(p.lon - b.lon).abs()))
        .filter(|(_, d)| *d < 70.0)
        .min_by(|x, y| x.1.total_cmp(&y.1))
        .map(|(b, _)| b)
}

/// The layer for `p` at `t`: the day one while the sun is 5 degrees up.
pub fn layer_for(bird: Bird, p: LatLon, t: f64) -> &'static str {
    if crate::astro::sun_height(t, p) > 5.0 {
        bird.day
    } else {
        bird.night
    }
}

/// A box round `centre`, `radius_km` each way (south, west, north, east).
pub fn view_box(centre: LatLon, radius_km: f64) -> (f64, f64, f64, f64) {
    let dlat = radius_km / 111.2;
    let dlon = dlat / centre.lat.to_radians().cos().max(0.1);
    (
        (centre.lat - dlat).max(-89.0),
        centre.lon - dlon,
        (centre.lat + dlat).min(89.0),
        centre.lon + dlon,
    )
}

/// The slots to try, newest first: every 10 minutes from 20 minutes ago
/// back to 90.
pub fn slots(now: f64) -> Vec<f64> {
    let last = ((now - 1200.0) / 600.0).floor() * 600.0;
    (0..8).map(|k| last - f64::from(k) * 600.0).collect()
}

/// "2026-11-15T06:20:00Z".
pub fn iso(t: f64) -> String {
    format!("{}T{}Z", ymd(t), crate::astro::clock(t))
}

fn ymd(t: f64) -> String {
    let (y, m, d) = crate::astro::civil((t / 86_400.0).floor() as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The WMS request for `layer` over the box at `time`.
pub fn url(layer: &str, b: (f64, f64, f64, f64), width: u32, height: u32, time: f64) -> String {
    let (s, w, n, e) = b;
    format!(
        "{GIBS_WMS}?SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS={layer}&CRS=EPSG:4326&BBOX={s:.4},{w:.4},{n:.4},{e:.4}&WIDTH={width}&HEIGHT={height}&FORMAT=image/png&TRANSPARENT=TRUE&TIME={}",
        iso(time)
    )
}

/// GIBS answers a time it has no image for with a transparent one.
pub fn is_blank(img: &Rgba) -> bool {
    img.pixels.iter().skip(3).step_by(4).all(|a| *a == 0)
}

/// The newest image of a view box, and what it is.
#[derive(Clone, Debug, PartialEq)]
pub struct SatView {
    pub satellite: &'static str,
    pub layer: &'static str,
    /// The scan time (Unix).
    pub time: f64,
    /// South, west, north, east: the image covers it, equirectangular,
    /// north up.
    pub bounds: (f64, f64, f64, f64),
    pub image: Rgba,
}

impl SatView {
    /// Whether this image still serves a view at `centre`: inside its box,
    /// away from the edges.
    pub fn covers(&self, centre: LatLon) -> bool {
        let (s, w, n, e) = self.bounds;
        let (mlat, mlon) = ((n - s) / 4.0, (e - w) / 4.0);
        centre.lat > s + mlat
            && centre.lat < n - mlat
            && wrap_lon(centre.lon - (w + mlon)) > 0.0
            && wrap_lon(centre.lon - (e - mlon)) < 0.0
    }

    /// The pixel at `p`, if inside.
    pub fn at(&self, p: LatLon) -> Option<[u8; 4]> {
        let (s, w, n, e) = self.bounds;
        let x = (wrap_lon(p.lon - w) / (e - w) * f64::from(self.image.width)).floor();
        let y = ((n - p.lat) / (n - s) * f64::from(self.image.height)).floor();
        if x < 0.0
            || y < 0.0
            || x >= f64::from(self.image.width)
            || y >= f64::from(self.image.height)
        {
            return None;
        }
        self.image.pixel(x as u32, y as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_right_bird_and_layer() {
        assert_eq!(
            bird_for(crate::geo::SAN_DIEGO).map(|b| b.name),
            Some("GOES-West")
        );
        assert_eq!(
            bird_for(LatLon::new(40.7, -74.0)).map(|b| b.name),
            Some("GOES-East")
        );
        assert_eq!(
            bird_for(LatLon::new(35.7, 139.7)).map(|b| b.name),
            Some("Himawari")
        );
        assert_eq!(
            bird_for(LatLon::new(51.5, 0.0)),
            None,
            "only Meteosat sees London"
        );
        let h = BIRDS[2];
        // 2026-11-15 03:00 UTC is noon in Tokyo.
        let noon = crate::astro::iso_unix("2026-11-15T03:00:00Z").unwrap();
        assert_eq!(layer_for(h, LatLon::new(35.7, 139.7), noon), h.day);
        assert_eq!(
            layer_for(h, LatLon::new(35.7, 139.7), noon + 12.0 * 3600.0),
            h.night
        );
    }

    #[test]
    fn slots_and_urls() {
        let now = crate::astro::iso_unix("2026-11-15T07:03:00Z").unwrap();
        let s = slots(now);
        assert_eq!(iso(*s.first().unwrap()), "2026-11-15T06:40:00Z");
        assert!(s.windows(2).all(|w| w[0] - w[1] == 600.0));
        let b = view_box(crate::geo::SAN_DIEGO, 200.0);
        let u = url(BIRDS[1].day, b, 1024, 1024, s[0]);
        assert!(
            u.contains("LAYERS=GOES-West_ABI_GeoColor") && u.contains("TIME=2026-11-15T06:40:00Z")
        );
    }

    #[test]
    fn a_real_image_is_not_blank() {
        let img =
            crate::imagery::decode_png(include_bytes!("../samples/gibs_geocolor.png")).unwrap();
        assert!(!is_blank(&img));
        assert!(is_blank(&Rgba::new(4, 4)));
        let v = SatView {
            satellite: "GOES-West",
            layer: BIRDS[1].day,
            time: 0.0,
            bounds: (31.0, -119.0, 34.0, -115.0),
            image: img,
        };
        assert!(v.covers(crate::geo::SAN_DIEGO));
        assert!(!v.covers(LatLon::new(31.1, -117.0)), "too near the edge");
        assert!(v.at(crate::geo::SAN_DIEGO).is_some());
        assert!(v.at(LatLon::new(40.0, -117.0)).is_none());
    }
}
