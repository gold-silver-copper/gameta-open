//! How the ice moves, on the same grid and tiles as the heights: for each
//! sample the largest stretching rate of the surface (per year, from the
//! gradients of ITS_LIVE's velocity mosaic), the direction it stretches in,
//! and whether the ice there is afloat (an ice shelf). Ice stretched faster
//! than about a hundredth a year cracks: crevasses, across the stretch.
//!
//! A flow file sits beside the height tile of the same level and place,
//! under `flow/` (`flow/500m/17_25.flow`); places with no moving ice have none.

use crate::tiles::{Level, Reader};

/// Stretching rates below this (per year) are stored as none.
pub const LEAST: f32 = 1e-4;
/// The largest stored (per year).
pub const MOST: f32 = 1.0;

/// A stretching rate (per year) as stored: 0 for none or less than [`LEAST`],
/// else 1 to 255 on a log scale from [`LEAST`] to [`MOST`].
pub fn quantise(rate: f32) -> u8 {
    if !rate.is_finite() || rate < LEAST {
        return 0;
    }
    let t = (rate.log10() - LEAST.log10()) / (MOST.log10() - LEAST.log10());
    (1.0 + t.clamp(0.0, 1.0) * 254.0).round() as u8
}

/// A stored stretching rate back in per year (0 for none).
pub fn rate_of(q: u8) -> f32 {
    if q == 0 {
        return 0.0;
    }
    let t = f32::from(q - 1) / 254.0;
    10f32.powf(LEAST.log10() + t * (MOST.log10() - LEAST.log10()))
}

/// A direction (radians, any) as stored: 0 to 255 over half a turn (a
/// stretch along a line has no sign).
pub fn quantise_angle(a: f32) -> u8 {
    let half = std::f32::consts::PI;
    ((a.rem_euclid(half) / half) * 256.0)
        .floor()
        .clamp(0.0, 255.0) as u8
}

/// A stored direction back in radians, 0 to pi, counterclockwise from map east.
pub fn angle_of(q: u8) -> f32 {
    (f32::from(q) + 0.5) / 256.0 * std::f32::consts::PI
}

/// One level's flow over one tile, `samples()` squared values of each kind,
/// rows from the south.
#[derive(Clone, Debug, PartialEq)]
pub struct Flow {
    pub level: Level,
    pub tx: i32,
    pub ty: i32,
    /// Largest stretching rate, [`quantise`]d.
    pub stretch: Vec<u8>,
    /// Its direction, [`quantise_angle`]d.
    pub angle: Vec<u8>,
    /// 1 where the ice floats, else 0.
    pub floating: Vec<u8>,
}

/// What the flow is at one point.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct At {
    /// Per year.
    pub stretch: f32,
    /// Radians, 0 to pi, counterclockwise from map east.
    pub angle: f32,
    pub floating: bool,
}

const MAGIC: &[u8; 4] = b"ANTF";
const VERSION: u8 = 1;

impl Flow {
    /// No moving ice anywhere in the tile.
    pub fn still(level: Level, tx: i32, ty: i32) -> Flow {
        let n = level.samples() * level.samples();
        Flow {
            level,
            tx,
            ty,
            stretch: vec![0; n],
            angle: vec![0; n],
            floating: vec![0; n],
        }
    }

    /// The flow file's path under the data folder.
    pub fn file(level: Level, tx: i32, ty: i32) -> String {
        format!("flow/{}/{tx:02}_{ty:02}.flow", level.dir())
    }

    /// The flow at `x`, `y`, blended between the four samples around it
    /// so it runs on without a step from one sample to the next: the
    /// stretching rate straight, its direction as the doubled angle (a
    /// stretch along a line has no sign), each sample's way counted by how
    /// fast it stretches; afloat as at the nearest sample. `None` outside
    /// the tile.
    pub fn at(&self, x: f64, y: f64) -> Option<At> {
        let (x0, y0) = self.level.corner(self.tx, self.ty);
        let c = self.level.cell();
        let n = self.level.samples();
        let (fu, fv) = ((x - x0) / c, (y - y0) / c);
        let last = (n - 1) as f64;
        if !(0.0..=last).contains(&fu) || !(0.0..=last).contains(&fv) {
            return None;
        }
        let (u0, v0) = (fu.floor().min(last - 1.0), fv.floor().min(last - 1.0));
        let (a, b) = ((fu - u0) as f32, (fv - v0) as f32);
        let (mut stretch, mut way) = (0.0f32, [0.0f32; 2]);
        for (du, dv, w) in [
            (0, 0, (1.0 - a) * (1.0 - b)),
            (1, 0, a * (1.0 - b)),
            (0, 1, (1.0 - a) * b),
            (1, 1, a * b),
        ] {
            let k = (v0 as usize + dv) * n + u0 as usize + du;
            let rate = rate_of(*self.stretch.get(k)?);
            let (s2, c2) = (2.0 * angle_of(*self.angle.get(k)?)).sin_cos();
            stretch += w * rate;
            way = [way[0] + w * rate * c2, way[1] + w * rate * s2];
        }
        let near = (fv.round() as usize) * n + fu.round() as usize;
        Some(At {
            stretch,
            angle: (0.5 * way[1].atan2(way[0])).rem_euclid(std::f32::consts::PI),
            floating: *self.floating.get(near)? != 0,
        })
    }

    /// Whether any sample moves (a still tile need not be written).
    pub fn any(&self) -> bool {
        self.stretch.iter().any(|&q| q != 0) || self.floating.iter().any(|&f| f != 0)
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = crate::tiles::header(MAGIC, VERSION, self.level, self.tx, self.ty);
        for part in [&self.stretch, &self.angle, &self.floating] {
            crate::tiles::pack(&mut out, part);
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Flow, String> {
        let (mut r, level, tx, ty) = Reader::open(bytes, MAGIC, VERSION, "flow file")?;
        let n = level.samples() * level.samples();
        Ok(Flow {
            level,
            tx,
            ty,
            stretch: r.whole(n, "stretch")?,
            angle: r.whole(n, "angle")?,
            floating: r.whole(n, "floating")?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flow_blends_between_samples_without_a_step() -> Result<(), String> {
        // Two samples side by side: one stretching at 0.02 a year along 1
        // degree, the next at 0.04 along 179 (two degrees from it across
        // the wrap); everything else still.
        let mut f = Flow::still(Level::Coarse, 30, 20);
        let n = Level::Coarse.samples();
        let (i, j) = (10, 10);
        let (a, b) = (j * n + i, j * n + i + 1);
        for (k, rate, deg) in [(a, 0.02f32, 1.0f32), (b, 0.04, 179.0)] {
            *f.stretch.get_mut(k).ok_or("k")? = quantise(rate);
            *f.angle.get_mut(k).ok_or("k")? = quantise_angle(deg.to_radians());
        }
        let (x0, y0) = Level::Coarse.corner(30, 20);
        let c = Level::Coarse.cell();
        let at = |t: f64| f.at(x0 + (i as f64 + t) * c, y0 + j as f64 * c);
        // At the samples, their own values; half way, the rate's middle
        // and a way by the wrap, not across the half turn.
        let (p, q, mid) = (
            at(0.0).ok_or("p")?,
            at(1.0).ok_or("q")?,
            at(0.5).ok_or("mid")?,
        );
        assert!((p.stretch - rate_of(quantise(0.02))).abs() < 1e-6);
        assert!((q.stretch - rate_of(quantise(0.04))).abs() < 1e-6);
        assert!((mid.stretch - (p.stretch + q.stretch) / 2.0).abs() < 1e-6);
        let off_east = mid.angle.min(std::f32::consts::PI - mid.angle).to_degrees();
        assert!(off_east < 3.0, "{}", mid.angle.to_degrees());
        // Along the way, no step bigger than its share of the change.
        let mut last = p.stretch;
        for k in 1..=100 {
            let s = at(f64::from(k) / 100.0).ok_or("s")?.stretch;
            assert!(
                (s - last).abs() <= (q.stretch - p.stretch).abs() / 50.0,
                "{k}: {last} {s}"
            );
            last = s;
        }
        Ok(())
    }

    #[test]
    fn a_flow_file_reads_back_as_written() -> Result<(), String> {
        let mut f = Flow::still(Level::Coarse, 30, 20);
        for (k, s) in f.stretch.iter_mut().enumerate() {
            *s = (k % 256) as u8;
        }
        for (k, a) in f.angle.iter_mut().enumerate() {
            *a = (k * 7 % 256) as u8;
        }
        if let Some(fl) = f.floating.get_mut(5) {
            *fl = 1;
        }
        assert_eq!(Flow::decode(&f.encode())?, f);
        Ok(())
    }

    #[test]
    fn rates_and_directions_keep_what_crevasses_need() {
        // A hundredth a year, where ice begins to crack, comes back within 5 %.
        for r in [2e-4f32, 0.01, 0.02, 0.3] {
            let back = rate_of(quantise(r));
            assert!((back / r - 1.0).abs() < 0.05, "{r} {back}");
        }
        assert_eq!(quantise(0.0), 0);
        assert_eq!(rate_of(0), 0.0);
        // A direction and the opposite one are the same stretch.
        let a = 0.7f32;
        assert_eq!(quantise_angle(a), quantise_angle(a + std::f32::consts::PI));
        assert!((angle_of(quantise_angle(a)) - a).abs() < 0.01);
    }
}
