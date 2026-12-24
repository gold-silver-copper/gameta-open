//! How the ice stretches, from ITS_LIVE's 120 m velocity mosaic: for each
//! sample of a tile the surface's largest principal strain rate, its
//! direction, and whether the ice floats.
//!
//! The velocity is first smoothed over the level's cell where that is wider
//! than the mosaic's pixel (so a pixel's noise doesn't read as strain), then
//! differenced across the sample: over the level's spacing, or over two
//! pixels where the level is finer than the mosaic.

use std::path::PathBuf;

use antarctica::tiles::Level;
use antarctica::tiles::flow::{Flow, quantise, quantise_angle};

use antarctica::bake::geotiff::Raster;

pub const VX: &str = "its_live/ITS_LIVE_velocity_120m_RGI19A_0000_v02_vx.tif";
pub const VY: &str = "its_live/ITS_LIVE_velocity_120m_RGI19A_0000_v02_vy.tif";
pub const FLOATING: &str = "its_live/ITS_LIVE_velocity_120m_RGI19A_0000_v02_floatingice.tif";

/// The velocity (metres a year along map x and y) and the floating-ice
/// mask (1 afloat) over some ground.
pub struct Ground {
    pub vx: Raster,
    pub vy: Raster,
    pub floating: Raster,
}

/// The velocity's x and y files and the floating-ice mask.
pub type Paths = (PathBuf, PathBuf, PathBuf);

/// Sub-points along each side of the box a velocity is smoothed over.
const SUB: usize = 5;

impl Ground {
    /// The ground under tile `tx`, `ty` of `level` and as far around it as
    /// its strain reads.
    pub fn under(paths: &Paths, level: Level, tx: i32, ty: i32) -> Result<Ground, String> {
        let (x0, y0) = level.corner(tx, ty);
        // Wide enough for the coarsest reach (a level's cell) and its smoothing.
        let m = 2.0 * level.cell().max(PIXEL);
        Ground::over(
            paths,
            (x0 - m, x0 + level.span() + m),
            (y0 - m, y0 + level.span() + m),
        )
    }

    /// The ground from `x.0` to `x.1` east and `y.0` to `y.1` north (metres).
    pub fn over(
        (vx, vy, floating): &Paths,
        x: (f64, f64),
        y: (f64, f64),
    ) -> Result<Ground, String> {
        Ok(Ground {
            vx: Raster::open_window(vx, x, y)?,
            vy: Raster::open_window(vy, x, y)?,
            floating: Raster::open_window(floating, x, y)?,
        })
    }

    /// The mosaic's own velocity (m a year east and north) at `x`, `y`.
    pub fn raw(&self, x: f64, y: f64) -> Option<(f32, f32)> {
        Some((self.vx.at(x, y)?, self.vy.at(x, y)?))
    }

    fn pixel(&self) -> f64 {
        self.vx.dx.abs()
    }

    /// The velocity at `x`, `y`, the mean over a square of side `side` when
    /// that is wider than a pixel; `None` where under half of it has data.
    fn velocity(&self, x: f64, y: f64, side: f64) -> Option<(f64, f64)> {
        let v = |x, y| Some((f64::from(self.vx.at(x, y)?), f64::from(self.vy.at(x, y)?)));
        if side <= self.pixel() {
            return v(x, y);
        }
        let off = |k: usize| ((k as f64 + 0.5) / SUB as f64 - 0.5) * side;
        let (mut sx, mut sy, mut n) = (0.0, 0.0, 0usize);
        for a in 0..SUB {
            for b in 0..SUB {
                if let Some((vx, vy)) = v(x + off(a), y + off(b)) {
                    sx += vx;
                    sy += vy;
                    n += 1;
                }
            }
        }
        (n * 2 > SUB * SUB).then_some((sx / n as f64, sy / n as f64))
    }

    /// Whether the ice at `x`, `y` floats (the mask's nearest pixel).
    fn floats(&self, x: f64, y: f64) -> bool {
        let (u, v) = self.floating.uv(x, y);
        self.floating.get(u.round() as i64, v.round() as i64) == Some(1.0)
    }

    /// One sample's stretch, direction and floating, as stored: no stretch
    /// where the velocity has no data; floating from the mask everywhere.
    pub fn sample(&self, level: Level, x: f64, y: f64) -> (u8, u8, u8) {
        let side = level.cell();
        // Differenced across the sample: one cell each way, at least one pixel.
        let h = side.max(self.pixel());
        let floating = u8::from(self.floats(x, y));
        if self.velocity(x, y, side).is_none() {
            return (0, 0, floating);
        }
        let around = (
            self.velocity(x + h, y, side),
            self.velocity(x - h, y, side),
            self.velocity(x, y + h, side),
            self.velocity(x, y - h, side),
        );
        let (Some(e), Some(w), Some(n), Some(s)) = around else {
            return (0, 0, floating);
        };
        let (rate, angle) = stretch(
            (e.0 - w.0) / (2.0 * h),
            (n.0 - s.0) / (2.0 * h),
            (e.1 - w.1) / (2.0 * h),
            (n.1 - s.1) / (2.0 * h),
        );
        match quantise(rate as f32) {
            0 => (0, 0, floating),
            q => (q, quantise_angle(angle as f32), floating),
        }
    }

    /// Tile `tx`, `ty` of `level`.
    pub fn flow(&self, level: Level, tx: i32, ty: i32) -> Flow {
        let mut f = Flow::still(level, tx, ty);
        let n = level.samples();
        let (x0, y0) = level.corner(tx, ty);
        let parts = f.stretch.iter_mut().zip(&mut f.angle).zip(&mut f.floating);
        for (k, ((s, a), fl)) in parts.enumerate() {
            let x = x0 + (k % n) as f64 * level.cell();
            let y = y0 + (k / n) as f64 * level.cell();
            (*s, *a, *fl) = self.sample(level, x, y);
        }
        f
    }
}

/// ITS_LIVE's pixel, metres.
const PIXEL: f64 = 120.0;

/// The largest principal value of the surface strain-rate tensor (per year;
/// negative where the ice only shortens) and its direction (radians
/// counterclockwise from map east), from the velocity's gradients.
pub fn stretch(dvx_dx: f64, dvx_dy: f64, dvy_dx: f64, dvy_dy: f64) -> (f64, f64) {
    let (xx, yy, xy) = (dvx_dx, dvy_dy, 0.5 * (dvx_dy + dvy_dx));
    let e1 = 0.5 * (xx + yy) + (0.5 * (xx - yy)).hypot(xy);
    (e1, 0.5 * (2.0 * xy).atan2(xx - yy))
}

#[cfg(test)]
mod tests {
    use super::*;
    use antarctica::tiles::flow::{angle_of, rate_of};
    use std::f64::consts::{FRAC_PI_4, PI};

    /// 120 m pixels 60 km around the origin, holding the velocity
    /// `v(x, y)`; `None` is no data.
    fn ground(v: impl Fn(f64, f64) -> Option<(f64, f64)>) -> Ground {
        let n = 501;
        let x0 = -(n as f64 - 1.0) / 2.0 * PIXEL;
        let raster = |part: &dyn Fn((f64, f64)) -> f64| {
            let data = (0..n * n)
                .map(|k| {
                    let (x, y) = (x0 + (k % n) as f64 * PIXEL, -x0 - (k / n) as f64 * PIXEL);
                    v(x, y).map_or(-32767.0, |w| part(w) as f32)
                })
                .collect();
            Raster {
                width: n,
                height: n,
                x0,
                y0: -x0,
                dx: PIXEL,
                dy: -PIXEL,
                data,
                nodata: Some(-32767.0),
            }
        };
        // The mask is everywhere afloat, gaps in the velocity or not.
        let mut floating = raster(&|_| 1.0);
        floating.data.fill(1.0);
        floating.nodata = None;
        Ground {
            vx: raster(&|w| w.0),
            vy: raster(&|w| w.1),
            floating,
        }
    }

    fn near(a: f64, b: f64, by: f64) -> bool {
        (a - b).abs() <= by
    }

    #[test]
    fn a_made_up_flow_stretches_as_it_should() {
        // A pure stretch of 0.02 a year along 0.6 rad (and 400 m a year of
        // drift), and a simple shear: vx = 0.03 y stretches at 0.015 a year
        // along 45 degrees.
        let (r, phi) = (0.02, 0.6f64);
        let along = move |x: f64, y: f64| {
            let s = r * (x * phi.cos() + y * phi.sin());
            Some((400.0 + s * phi.cos(), s * phi.sin()))
        };
        let shear = |_x: f64, y: f64| Some((0.03 * y, 0.0));
        for (v, rate, angle) in [(ground(along), r, phi), (ground(shear), 0.015, FRAC_PI_4)] {
            for level in [Level::Coarse, Level::Fine] {
                let (s, a, f) = v.sample(level, 300.0, -700.0);
                let (back, dir) = (f64::from(rate_of(s)), f64::from(angle_of(a)));
                assert!(near(back / rate, 1.0, 0.05), "{level:?} {back} {rate}");
                assert!(near(dir, angle, PI / 256.0), "{level:?} {dir} {angle}");
                assert_eq!(f, 1);
            }
        }
        // The tensor itself, exactly.
        let (e1, a) = stretch(0.0, 0.03, 0.0, 0.0);
        assert!(near(e1, 0.015, 1e-12) && near(a, FRAC_PI_4, 1e-12));
    }

    #[test]
    fn shortening_and_no_data_store_nothing() {
        // Ice squeezed from both sides stretches nowhere; it still floats.
        let squeeze = ground(|x, y| Some((-0.01 * x, -0.01 * y)));
        assert_eq!(squeeze.sample(Level::Coarse, 0.0, 0.0), (0, 0, 1));
        // West of x = 0 there is no velocity: there, no stretch, but the ice
        // floats where the mask says (south of 82.7 S the Ross Ice Shelf has
        // no velocity, and is afloat all the same); at its edge, no strain.
        let half = ground(|x, y| (x > 0.0).then_some((0.03 * y, 0.0)));
        assert_eq!(half.sample(Level::Fine, -5000.0, 0.0), (0, 0, 1));
        assert_eq!(half.sample(Level::Fine, 100.0, 0.0), (0, 0, 1));
        assert_ne!(half.sample(Level::Fine, 5000.0, 0.0).0, 0);
    }
}
