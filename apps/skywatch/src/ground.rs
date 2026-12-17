//! Where an aircraft is drawn in height. The 3D ground (the terrain and
//! the airport's surfaces) stands at its true height above sea level, so
//! the aircraft must too:
//!
//! - on the ground, its wheels sit on the ground under it;
//! - in the air, its reported (pressure) altitude is turned into height
//!   above sea level with the nearest airport's altimeter setting (QNH),
//!   and it is never drawn below the ground under it.
//!
//! The ground's height comes from the same elevation tiles the 3D terrain
//! and the airport are built from (Terrarium), fetched in the background.

use skyfeeds::geo::LatLon;
use std::collections::HashMap;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

/// Metres of height for each hPa the pressure at sea level is above the
/// standard 1013.25 (near the ground: about 27 ft).
pub const M_PER_HPA: f64 = 8.3;
/// The standard atmosphere's sea-level pressure, hPa.
pub const STANDARD_HPA: f64 = 1013.25;

/// The height to draw an aircraft at, metres above sea level: its
/// reported altitude `reported_m`, corrected by `qnh_hpa` when it is a
/// pressure altitude, on the ground at `ground_m` (its wheels `wheels_m`
/// under its origin) when it says it is on the ground, and never lower
/// than that in the air.
pub fn drawn_m(
    reported_m: f64,
    on_ground: bool,
    pressure: bool,
    qnh_hpa: Option<f64>,
    ground_m: f64,
    wheels_m: f64,
) -> f64 {
    let floor = ground_m + wheels_m;
    if on_ground {
        return floor;
    }
    let qnh = qnh_hpa
        .filter(|_| pressure)
        .map_or(0.0, |q| (q - STANDARD_HPA) * M_PER_HPA);
    (reported_m + qnh).max(floor)
}

/// Terrarium's zoom used: about 10 m a pixel at San Diego's latitude.
const Z: u32 = 13;
/// The most tiles kept (each 256 KB).
const MAX: usize = 96;

enum Tile {
    Asked,
    Have(Arc<Vec<f32>>),
    /// When it failed: asked for again a minute later (offline for a
    /// while is not "no ground here").
    Failed(std::time::Instant),
}

/// How long a failed tile waits before it is asked for again.
const RETRY: std::time::Duration = std::time::Duration::from_secs(60);

/// The tiles by (x, y), each with when it was last used.
type Tiles = Arc<Mutex<HashMap<(u32, u32), (Tile, u64)>>>;

/// The ground's height anywhere, once its tile is in.
pub struct Heights {
    tiles: Tiles,
    ask: Sender<(u32, u32)>,
    /// A counter for "last used".
    tick: Mutex<u64>,
}

impl Default for Heights {
    fn default() -> Self {
        Heights::new()
    }
}

impl Heights {
    pub fn new() -> Heights {
        let tiles: Tiles = Arc::default();
        let (ask, rx) = channel::<(u32, u32)>();
        let t = tiles.clone();
        // The thread ends when the sender (this struct) is dropped.
        let spawned = std::thread::Builder::new()
            .name("skywatch heights".into())
            .spawn(move || {
                for (x, y) in rx {
                    let tile = match engine::assets::elevation(Z, x, y, 1, 1) {
                        Ok(v) if v.len() == 256 * 256 => Tile::Have(Arc::new(v)),
                        Ok(_) | Err(_) => Tile::Failed(std::time::Instant::now()),
                    };
                    if let Ok(mut m) = t.lock()
                        && let Some(e) = m.get_mut(&(x, y))
                    {
                        e.0 = tile;
                    }
                }
            });
        if let Err(e) = spawned {
            eprintln!("skywatch: no ground heights: {e}");
        }
        Heights {
            tiles,
            ask,
            tick: Mutex::new(0),
        }
    }

    /// The ground's height at `p`, metres above sea level; none until its
    /// tile is in (it is asked for).
    pub fn at(&self, p: LatLon) -> Option<f64> {
        let (mx, my) = engine::geo::tiles::merc(p.lat, p.lon, Z);
        let n = f64::from(1u32 << Z);
        if !(0.0..n).contains(&mx) || !(0.0..n).contains(&my) {
            return None;
        }
        let key = (mx as u32, my as u32);
        let tick = self.tick.lock().map(|mut t| {
            *t += 1;
            *t
        });
        let tick = tick.unwrap_or(0);
        let mut m = self.tiles.lock().ok()?;
        match m.get_mut(&key) {
            Some((Tile::Have(v), used)) => {
                *used = tick;
                let (fx, fy) = ((mx - mx.floor()) * 255.0, (my - my.floor()) * 255.0);
                let (x0, y0) = (fx as usize, fy as usize);
                let (x1, y1) = ((x0 + 1).min(255), (y0 + 1).min(255));
                let (kx, ky) = (fx - x0 as f64, fy - y0 as f64);
                let h = |x: usize, y: usize| f64::from(v.get(y * 256 + x).copied().unwrap_or(0.0));
                let top = h(x0, y0) * (1.0 - kx) + h(x1, y0) * kx;
                let bottom = h(x0, y1) * (1.0 - kx) + h(x1, y1) * kx;
                Some(top * (1.0 - ky) + bottom * ky)
            }
            Some((Tile::Failed(when), used)) if when.elapsed() > RETRY => {
                *used = tick;
                m.insert(key, (Tile::Asked, tick));
                let _ = self.ask.send(key);
                None
            }
            Some(_) => None,
            None => {
                if m.len() >= MAX {
                    // Forget the least recently used quarter.
                    let mut used: Vec<u64> = m.values().map(|e| e.1).collect();
                    used.sort_unstable();
                    let cut = used.get(MAX / 4).copied().unwrap_or(0);
                    m.retain(|_, e| e.1 > cut || matches!(e.0, Tile::Asked));
                }
                m.insert(key, (Tile::Asked, tick));
                let _ = self.ask.send(key);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plane_on_the_runway_stands_on_it() {
        // KSAN's runway is about 5 m up; a 737's wheels 3.6 m under it.
        assert_eq!(drawn_m(0.0, true, true, Some(1020.0), 5.0, 3.6), 8.6);
        // A reported 100 m on the ground is still on the ground.
        assert_eq!(drawn_m(100.0, true, true, None, 5.0, 3.6), 8.6);
    }

    #[test]
    fn a_plane_in_the_air_is_corrected_and_never_under_the_ground() {
        // High pressure: a pressure altitude of 300 m is higher in truth.
        let h = drawn_m(300.0, false, true, Some(1023.25), 5.0, 3.6);
        assert!((h - 383.0).abs() < 1e-9, "{h}");
        // Low pressure on the take-off roll: never below the runway.
        assert_eq!(drawn_m(10.0, false, true, Some(1000.0), 5.0, 3.6), 8.6);
        // A geometric altitude is not corrected by the pressure.
        assert_eq!(drawn_m(300.0, false, false, Some(1023.25), 5.0, 3.6), 300.0);
        // Over a mountain: above the ground under it.
        assert_eq!(drawn_m(1500.0, false, true, None, 1800.0, 1.5), 1801.5);
    }
}
