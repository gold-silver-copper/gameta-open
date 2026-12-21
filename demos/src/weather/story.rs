//! What the pictures and the score agree on: when each scene starts, the
//! date each moment of the hurricane shows, Ian's best track as the score
//! reads it, and when lightning strikes over Manhattan.

/// Scene starts (seconds) and the end.
pub const TITLE: f64 = 0.0;
pub const JET: f64 = 12.0;
pub const TRADES: f64 = 34.0;
pub const RAIN: f64 = 50.0;
pub const IAN: f64 = 66.0;
pub const EYE: f64 = 96.0;
pub const LANDFALL: f64 = 116.0;
pub const CITY: f64 = 132.0;
pub const FLASHES: f64 = 166.0;
pub const WHOLE: f64 = 184.0;
pub const OUTRO: f64 = 202.0;
pub const END: f64 = 218.0;

/// In the eye: the wall's roar cuts to silence, the silence, and the
/// back wall coming.
pub const SILENCE: (f64, f64) = (99.5, 104.5);
/// The moment of landfall at Cayo Costa (19:05 UTC), and the key change.
pub const ASHORE: f64 = 120.0;

/// Ian's hours since 23 September 00 UTC at demo time `t`, through the
/// storm's scenes: five and a half days from orbit, an hour in the eye,
/// then landfall and inland.
pub fn ian_hours(t: f64) -> f64 {
    let keys = [
        (IAN, 0.0),
        (EYE - 4.0, 132.0),
        (EYE, 136.0),
        (LANDFALL, 138.5),
        (ASHORE, 139.0 + 5.0 / 60.0),
        (CITY, 143.0),
    ];
    let mut last = keys[0];
    for k in keys {
        if t <= k.0 {
            let u = ((t - last.0) / (k.0 - last.0).max(1e-9)).clamp(0.0, 1.0);
            // The orbit's days ease in: the storm is born slowly.
            let u = if last.0 == IAN { u.powf(1.25) } else { u };
            return last.1 + (k.1 - last.1) * u;
        }
        last = k;
    }
    last.1
}

/// Ian's best track (IBTrACS v04r01, USA agency), every three hours from
/// 23 September 00 UTC: hours, maximum wind (kt), central pressure (hPa).
/// The score reads it here so it plays without the data loaded; a test
/// checks it against the file.
pub const IAN_TRACK: [(f64, f64, f64); 27] = [
    (0.0, 30.0, 1006.0),
    (12.0, 30.0, 1006.0),
    (24.0, 35.0, 1005.0),
    (36.0, 40.0, 1003.0),
    (48.0, 40.0, 1003.0),
    (60.0, 40.0, 1003.0),
    (69.0, 45.0, 997.0),
    (72.0, 50.0, 991.0),
    (78.0, 65.0, 985.0),
    (84.0, 70.0, 981.0),
    (90.0, 80.0, 976.0),
    (96.0, 85.0, 965.0),
    (102.0, 100.0, 956.0),
    (104.5, 110.0, 947.0),
    (108.0, 100.0, 963.0),
    (114.0, 105.0, 951.0),
    (120.0, 105.0, 947.0),
    (126.0, 120.0, 945.0),
    (132.0, 140.0, 937.0),
    (135.0, 138.0, 938.0),
    (138.0, 135.0, 938.0),
    (139.083, 130.0, 941.0),
    (141.0, 122.0, 947.0),
    (144.0, 100.0, 960.0),
    (147.0, 83.0, 973.0),
    (150.0, 65.0, 985.0),
    (156.0, 60.0, 987.0),
];

/// Ian's wind (kt) and pressure (hPa) at `hours`, from [`IAN_TRACK`].
pub fn ian_at(hours: f64) -> (f64, f64) {
    let mut prev = IAN_TRACK[0];
    for f in IAN_TRACK {
        if hours <= f.0 {
            let u = ((hours - prev.0) / (f.0 - prev.0).max(1e-9)).clamp(0.0, 1.0);
            return (prev.1 + (f.1 - prev.1) * u, prev.2 + (f.2 - prev.2) * u);
        }
        prev = f;
    }
    (prev.1, prev.2)
}

/// A lightning strike over Manhattan: when the thunder arrives (seconds,
/// on the score's downbeats), how far away it struck (m) and where (x
/// east, z south of the city's origin, metres).
#[derive(Clone, Copy, Debug)]
pub struct Strike {
    pub thunder: f64,
    pub dist: f64,
    pub x: f64,
    pub z: f64,
}

/// Sound travels 343 m a second: the flash comes first.
pub const SOUND: f64 = 343.0;

impl Strike {
    pub fn flash(&self) -> f64 {
        self.thunder - self.dist / SOUND
    }
}

/// The storm's strikes, on the score's bar lines (filled in from the
/// score's own bars, so they land on them).
pub fn strikes() -> Vec<Strike> {
    // Bars of the city's 6/8 (from the score), the distance and bearing
    // of each strike.
    let plan: [(usize, f64, f64); 9] = [
        (3, 1300.0, 0.4),
        (5, 2200.0, -0.6),
        (7, 900.0, 0.9),
        (9, 3200.0, 2.4),
        (11, 1200.0, -1.2),
        (13, 700.0, 0.2),
        (15, 1900.0, 1.7),
        (17, 1000.0, -0.3),
        (19, 2400.0, 2.9),
    ];
    let bars = crate::weather::music::city_bars();
    plan.iter()
        .filter_map(|&(bar, dist, bearing)| {
            let thunder = *bars.get(bar)?;
            Some(Strike {
                thunder,
                dist,
                x: -1100.0 + dist * bearing.sin(),
                z: 500.0 - dist * bearing.cos(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_are_in_order() {
        let s = [TITLE, JET, TRADES, RAIN, IAN, EYE, LANDFALL, CITY, FLASHES, WHOLE, OUTRO, END];
        assert!(s.windows(2).all(|w| w[0] < w[1]));
        assert!((150.0..=240.0).contains(&END), "2.5 to 4 minutes");
        assert!(SILENCE.0 > EYE && SILENCE.1 < LANDFALL);
        const { assert!(ASHORE > LANDFALL && ASHORE < CITY); }
    }

    #[test]
    fn the_storm_dates_run_forward() {
        let mut last = -1.0;
        let mut t = IAN;
        while t < CITY {
            let h = ian_hours(t);
            assert!(h >= last, "{t}: {h}");
            last = h;
            t += 0.25;
        }
        assert!((ian_hours(ASHORE) - 139.083).abs() < 0.01, "landfall at 19:05 UTC");
        assert_eq!(ian_at(132.0), (140.0, 937.0), "the peak");
        let (w, p) = ian_at(0.0);
        assert_eq!((w, p), (30.0, 1006.0));
    }

    #[test]
    fn flashes_come_before_their_thunder() {
        let s = strikes();
        assert_eq!(s.len(), 9);
        for k in &s {
            assert!(k.flash() < k.thunder && k.flash() > CITY && k.thunder < FLASHES, "{k:?}");
        }
    }
}
