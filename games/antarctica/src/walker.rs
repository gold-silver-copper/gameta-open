//! Crossing the same ground on foot or on skis.

use crate::chunks::scale_at;
use crate::terrain::Land;
mod ski;
pub use ski::Ski;

/// Eye height above the feet, metres.
pub const EYE: f64 = 1.65;
/// Ground metres a second.
pub const WALK: f64 = 1.4;
pub const RUN: f64 = 3.6;
const GRAVITY: f64 = 9.81;
const JUMP: f64 = 2.6;
/// Steeper than this (rise over run) can't be walked up.
const STEEPEST: f64 = 0.78;
/// The finest mesh's vertex spacing: the feet stand on the ground it shows.
pub const FOOTING: f32 = 3.125;
/// How far ahead a step judges the slope, metres (a stride's reach, not the
/// few millimetres one small step of the clock moves).
const REACH: f64 = 0.5;

/// How far down a cliff's face the sea at its foot is looked for, metres:
/// ground too steep to stand on whose fall line reaches the sea within this
/// (an ice front's face) is never stepped, slid or fallen onto from above,
/// where any other steep slope down goes.
const CLIFF: f64 = 40.0;
/// The wind a person standing braced holds against, ground m/s of push
/// (a 20 m/s wind pushes 1.26: they stand; walking, they lean and are pushed).
const BRACED: f64 = 1.5;

/// The walker: `walk`'s, on the map (its x east, and its z south: map y is -z), and which way
/// its head is tilted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walker {
    pub on: walk::Walker,
    pub pitch: f32,
    pub skis: bool,
    pub ski: Ski,
}

/// What the player asks of the walker this step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    /// -1..1 forward and to the right.
    pub forward: f32,
    pub right: f32,
    pub run: bool,
    pub jump: bool,
    pub lean: f32,
    pub fore: f32,
    pub plant: bool,
    /// Wind velocity in ground m/s (east, north) and drifting snow fraction.
    pub wind: [f64; 2],
    pub drift: f32,
    /// Mapped blue ice under the skis.
    pub blue: bool,
    /// The wind's push, ground metres a second along the map (east, north).
    pub push: [f64; 2],
}

/// A person on foot here, `k` map metres to the ground metre: its speeds in map metres.
fn body(k: f64) -> walk::Body {
    walk::Body {
        // (Nothing here but the ground to meet.)
        radius: 0.0,
        height: EYE + 0.1,
        // Ground that falls away more than this in a step is an edge: off it, falling.
        step: 0.25,
        feet: 0.0,
        walk: WALK / k,
        run: RUN / k,
        gravity: GRAVITY,
        jump: JUMP,
        // The legs go where they are asked at once, on the ground and in the air.
        grip: f64::INFINITY,
        air: f64::INFINITY,
        follow: f64::INFINITY,
        steepest: 1.0 / STEEPEST.hypot(1.0),
        slide: 2.0,
        braced: BRACED / k,
    }
}

/// The land as the walker meets it: its height, its slope over a stride, and where a foot may
/// be set (not open sea, nor a cliff's face over it).
struct On<'a, L: Land> {
    land: &'a mut L,
    k: f64,
}

impl<L: Land> walk::Ground for On<'_, L> {
    fn ground(&mut self, x: f64, z: f64, low: f64, top: f64) -> Option<walk::Foot> {
        let (mx, my) = (x, -z);
        let h = f64::from(self.land.ground(mx, my, FOOTING).h);
        if !(h.is_finite() && (low..=top).contains(&h)) {
            return None;
        }
        // Rising east and north: up the map's x, down its z.
        let (gx, gy, _) = slope(self.land, mx, my, self.k);
        Some(walk::Foot {
            y: h,
            up: glam::DVec3::new(-gx, 1.0, gy).normalize_or(glam::DVec3::Y),
        })
    }
    fn stands(&mut self, x: f64, z: f64) -> bool {
        !self.land.blocked(x, -z)
            && !self.land.ground(x, -z, FOOTING).sea
            && !over_sea(self.land, x, -z, self.k)
    }
}

impl Walker {
    /// Standing on the ground at `x`, `y`, facing `yaw`; `None` on open
    /// water (judged on the ground the feet stand on).
    pub fn set_down(s: &mut impl Land, x: f64, y: f64, yaw: f32) -> Option<Walker> {
        let g = s.ground(x, y, FOOTING);
        if g.sea {
            return None;
        }
        let at = glam::DVec3::new(x, f64::from(g.h), -y);
        Some(Walker {
            on: walk::Walker::new(at, f64::from(yaw)),
            pitch: 0.0,
            skis: false,
            ski: Ski::default(),
        })
    }

    /// Map metres east and north.
    pub fn x(&self) -> f64 {
        self.on.pos.x
    }
    pub fn y(&self) -> f64 {
        -self.on.pos.z
    }
    /// The feet, metres above sea level.
    pub fn h(&self) -> f64 {
        self.on.pos.y
    }
    /// Radians: the way the walker faces, clockwise from map north (+y).
    pub fn yaw(&self) -> f32 {
        self.on.yaw as f32 + if self.skis { self.ski.neck } else { 0. }
    }
    pub fn set_yaw(&mut self, yaw: f32) {
        self.ski.neck = 0.;
        self.on.yaw = f64::from(yaw);
    }
    /// Ground metres the legs have walked since set down (footsteps count them).
    pub fn walked(&self) -> f64 {
        self.on.stride * scale_at(self.x(), self.y())
    }

    pub fn eye(&self) -> f64 {
        self.h() + self.eye_height()
    }

    pub fn eye_height(&self) -> f64 {
        EYE - if self.skis { self.ski.drop() } else { 0. }
    }

    /// Horizontal speed in ground metres per second.
    pub fn speed(&self) -> f64 {
        self.on.vel.x.hypot(self.on.vel.z) * scale_at(self.x(), self.y())
    }

    /// One step of `dt` seconds.
    pub fn step(&mut self, s: &mut impl Land, want: Intent, dt: f64) {
        let k = scale_at(self.x(), self.y());
        if self.skis {
            self.glide(s, want, dt);
            return;
        }
        self.ski = Ski::default();
        let wish = walk::Wish {
            go: glam::DVec2::new(f64::from(want.right), f64::from(want.forward)),
            run: want.run,
            jump: want.jump,
            // East and north, as x and z: north is -z.
            push: glam::DVec2::new(want.push[0], -want.push[1]) / k,
        };
        self.on.step(&body(k), &mut On { land: s, k }, &wish, dt);
    }

    /// The mouse moved by `dx`, `dy` counts at `per` radians a count.
    pub fn look(&mut self, dx: f32, dy: f32, per: f32) {
        if self.skis && (!self.on.grounded || self.speed() > 0.5) {
            self.ski.neck = (self.ski.neck + dx * per).clamp(-1.92, 1.92);
        } else {
            self.set_yaw((self.yaw() + dx * per).rem_euclid(std::f32::consts::TAU));
        }
        self.pitch = (self.pitch - dy * per).clamp(-1.45, 1.45);
    }
}

/// The ground's rise east and north at `x`, `y` (per ground metre, over a
/// stride; `k` map metres a ground metre there) and its steepness.
pub(crate) fn slope(s: &mut impl Land, x: f64, y: f64, k: f64) -> (f64, f64, f64) {
    let d = REACH / k;
    let mut h = |x: f64, y: f64| f64::from(s.ground(x, y, FOOTING).h);
    let gx = (h(x + d, y) - h(x - d, y)) / (2.0 * REACH);
    let gy = (h(x, y + d) - h(x, y - d)) / (2.0 * REACH);
    (gx, gy, gx.hypot(gy))
}

/// Whether the walker can stand at `x`, `y`: land, and not a cliff's face
/// over the sea (where it could neither climb, step down nor slide).
pub fn stands(s: &mut impl Land, x: f64, y: f64) -> bool {
    !s.blocked(x, y) && !s.ground(x, y, FOOTING).sea && !over_sea(s, x, y, scale_at(x, y))
}

/// Whether the ground at `x`, `y` is a cliff's face over the sea: too steep
/// to stand on, its fall line reaching the sea within [`CLIFF`].
fn over_sea(s: &mut impl Land, x: f64, y: f64, k: f64) -> bool {
    let (gx, gy, steep) = slope(s, x, y, k);
    steep > STEEPEST
        && s.ground(
            x - gx / steep * CLIFF / k,
            y - gy / steep * CLIFF / k,
            FOOTING,
        )
        .sea
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::Ground;

    /// Made-up land: a height for every point, sea where `sea` says, the same at every spacing.
    struct Shape<F: Fn(f64, f64) -> f32, S: Fn(f64, f64, f32) -> bool>(F, S);

    impl<F: Fn(f64, f64) -> f32, S: Fn(f64, f64, f32) -> bool> Land for Shape<F, S> {
        fn ground(&mut self, x: f64, y: f64, spacing: f32) -> Ground {
            Ground {
                h: (self.0)(x, y),
                rock: 0.0,
                sea: (self.1)(x, y, spacing),
                wet: 0.0,
                cell: 32.0,
            }
        }
    }

    fn dry(_: f64, _: f64, _: f32) -> bool {
        false
    }

    /// Facing map east (+x).
    const EAST: f32 = std::f32::consts::FRAC_PI_2;

    fn walk(land: &mut impl Land, w: &mut Walker, want: Intent, secs: f64) {
        let dt = 0.01;
        for _ in 0..(secs / dt) as usize {
            w.step(land, want, dt);
        }
    }

    #[test]
    fn skis_skate_coast_carve_and_stop_without_footsteps() -> Result<(), String> {
        let mut flat = Shape(|_, _| 0.0, dry);
        let mut start = Walker::set_down(&mut flat, 0.0, 0.0, 0.0).ok_or("on land")?;
        start.skis = true;
        let coast = Intent::default();
        walk(
            &mut flat,
            &mut start,
            Intent {
                forward: 1.0,
                ..coast
            },
            4.0,
        );
        assert!(start.speed() > RUN && start.y() > 0.0);
        let (mut snow, mut ice, mut stop) = (start, start, start);
        walk(&mut flat, &mut snow, coast, 2.0);
        walk(
            &mut flat,
            &mut ice,
            Intent {
                blue: true,
                ..coast
            },
            2.0,
        );
        walk(
            &mut flat,
            &mut stop,
            Intent {
                forward: -1.0,
                ..coast
            },
            2.0,
        );
        assert!(snow.y() > start.y() && snow.y() < ice.y());
        assert!(snow.speed() > 0.0 && snow.speed() < ice.speed() && ice.speed() < start.speed());
        assert!(stop.speed() < 0.01 && stop.y() < snow.y());
        for right in [-1.0, 1.0] {
            let mut turn = start;
            walk(&mut flat, &mut turn, Intent { right, ..coast }, 0.6);
            assert!(turn.on.vel.x * f64::from(right) > 0.4 * start.speed());
            assert!(turn.speed() > 0.75 * start.speed() && turn.speed() < start.speed());
            assert!(turn.walked() < 0.01);
        }
        Ok(())
    }

    #[test]
    fn skis_run_downhill_without_input_and_brake_to_a_hold() -> Result<(), String> {
        let mut hill = Shape(|x, _| (100.0 - x * 0.25) as f32, dry);
        let mut w = Walker::set_down(&mut hill, 0.0, 0.0, EAST).ok_or("on land")?;
        w.skis = true;
        walk(&mut hill, &mut w, Intent::default(), 5.0);
        assert!(w.h() < 100.0 && w.speed() > RUN);
        assert!(0.5 * w.speed().powi(2) < GRAVITY * (100.0 - w.h()));
        let brake = Intent {
            forward: -1.0,
            ..Intent::default()
        };
        walk(&mut hill, &mut w, brake, 5.0);
        let at = w.x();
        walk(&mut hill, &mut w, brake, 1.0);
        assert!(w.speed() < 0.01 && (w.x() - at).abs() < 0.01);
        Ok(())
    }

    fn sliding(speed: f64) -> Walker {
        let mut w = Walker::set_down(&mut Shape(|_, _| 0., dry), 0., 0., 0.).unwrap();
        w.skis = true;
        w.on.grounded = true;
        w.on.vel.z = -speed / scale_at(0., 0.);
        w
    }

    #[test]
    fn skis_load_the_edge_but_look_and_air_spin_cannot_redirect_momentum() {
        let mut flat = Shape(|_, _| 0., dry);
        let turn = Intent {
            right: 1.,
            ..Default::default()
        };
        let mut snow = sliding(14.);
        let mut ice = snow;
        let mut lean = snow;
        snow.look(1., 0., 1.);
        assert!(snow.yaw() > 0.9 && snow.on.yaw.abs() < 0.001);
        walk(&mut flat, &mut snow, turn, 0.4);
        walk(&mut flat, &mut ice, Intent { blue: true, ..turn }, 0.4);
        walk(
            &mut flat,
            &mut lean,
            Intent {
                lean: 1.,
                fore: 1.,
                ..turn
            },
            0.4,
        );
        assert!(snow.x() > ice.x() && ice.ski.slip.abs() > snow.ski.slip.abs());
        assert!(lean.on.yaw > snow.on.yaw && lean.speed() < 14.);
        let mut jump = sliding(14.);
        jump.step(&mut flat, Intent { jump: true, ..turn }, 0.01);
        walk(&mut flat, &mut jump, turn, 0.37);
        assert!(jump.ski.air > 0.35 && jump.on.yaw > 0.2 && jump.x().abs() < 0.01);
    }

    #[test]
    fn legs_take_a_drop_and_the_skis_release_at_a_crest() {
        let mut hill = Shape(|_, y| -0.6 * (y - 2.).max(0.) as f32, dry);
        let mut w = sliding(18.);
        walk(&mut hill, &mut w, Intent::default(), 0.36);
        assert!(!w.on.grounded && w.ski.air > 0.1, "{w:?}");
        let mut flat = Shape(|_, _| 0., dry);
        let mut stiff = sliding(10.);
        stiff.on.pos.y = 8.;
        stiff.on.grounded = false;
        let mut soft = stiff;
        walk(&mut flat, &mut stiff, Intent::default(), 1.32);
        walk(
            &mut flat,
            &mut soft,
            Intent {
                run: true,
                ..Default::default()
            },
            1.32,
        );
        assert!(soft.on.grounded && stiff.on.grounded);
        assert!(stiff.ski.recovery > 0. && soft.ski.recovery == 0. && soft.speed() > stiff.speed());
        assert!(soft.eye_height() < EYE && soft.eye_height() > 0.8);
    }

    #[test]
    fn poling_has_a_recovery_and_tucking_is_not_a_motor() {
        let mut flat = Shape(|_, _| 0., dry);
        let mut w = sliding(0.);
        let push = Intent {
            plant: true,
            ..Default::default()
        };
        walk(&mut flat, &mut w, push, 0.4);
        let speed = w.speed();
        walk(&mut flat, &mut w, push, 0.24);
        assert!(speed > w.speed() && speed > 1.);
        let mut fast = sliding(24.);
        let mut tuck = fast;
        let mut powder = fast;
        walk(&mut flat, &mut fast, Intent::default(), 1.);
        walk(&mut flat, &mut tuck, Intent { run: true, ..push }, 1.);
        walk(
            &mut flat,
            &mut powder,
            Intent {
                drift: 1.,
                ..Default::default()
            },
            1.,
        );
        assert!(powder.speed() < fast.speed() && fast.speed() < tuck.speed() && tuck.speed() < 24.);
    }

    #[test]
    fn fast_skis_stop_at_water_and_walls() -> Result<(), String> {
        for sea in [false, true] {
            let mut land = Shape(
                |x, _| if !sea && x > 2.0 { 4.0 } else { 0.0 },
                |x, _, _| sea && x > 2.0,
            );
            let mut w = Walker::set_down(&mut land, 0.0, 0.0, EAST).ok_or("on land")?;
            w.skis = true;
            w.on.vel.x = 25.0;
            walk(&mut land, &mut w, Intent::default(), 0.2);
            // The roof in the slope sample can push us back from the wall.
            assert!(w.x() > 1.0 && w.x() <= 2.0 && w.on.vel.x <= 0.01, "{w:?}");
        }
        Ok(())
    }

    #[test]
    fn the_walker_stops_at_a_cliff_over_the_sea_but_goes_down_a_steep_slope() -> Result<(), String>
    {
        // East of x = 20 the ground falls 2 m a metre, 40 m down; east of
        // x = 40, in the first case, sea; in the second, more land.
        let fall = |x: f64, _: f64| (40.0 - ((x - 20.0) * 2.0).clamp(0.0, 40.0)) as f32;
        let want = Intent {
            forward: 1.0,
            ..Intent::default()
        };
        let mut cliff = Shape(fall, |x: f64, _, _| x > 40.0);
        let mut w = Walker::set_down(&mut cliff, 10.0, 0.0, EAST).ok_or("on land")?;
        walk(&mut cliff, &mut w, want, 30.0);
        assert!(
            w.x() < 20.5 && w.h() > 39.0,
            "went over the edge to {} m at x {}",
            w.h(),
            w.x()
        );
        let mut slope = Shape(fall, dry);
        let mut w = Walker::set_down(&mut slope, 10.0, 0.0, EAST).ok_or("on land")?;
        walk(&mut slope, &mut w, want, 30.0);
        assert!(
            w.x() > 40.0 && w.h() < 1.0,
            "stopped at {} m at x {}",
            w.h(),
            w.x()
        );
        Ok(())
    }

    #[test]
    fn the_walker_holds_at_a_cliffs_edge_however_it_comes() -> Result<(), String> {
        // The same cliff over the sea: come at it at a slant, sideways,
        // running, jumping, and backing away after.
        let fall = |x: f64, _: f64| (40.0 - ((x - 20.0) * 2.0).clamp(0.0, 40.0)) as f32;
        let mut cliff = Shape(fall, |x: f64, _, _| x > 40.0);
        let ways = [
            ("at a slant", EAST - 1.2, 1.0, 0.0, false, false),
            ("at a slant, running", EAST - 1.2, 1.0, 0.0, true, false),
            ("sideways", 0.0, 0.0, 1.0, false, false),
            ("forward and sideways", EAST - 0.8, 1.0, 1.0, true, false),
            ("jumping", EAST, 1.0, 0.0, true, true),
            ("jumping at a slant", EAST - 1.0, 1.0, 0.0, true, true),
        ];
        for (how, yaw, forward, right, run, jump) in ways {
            let mut w = Walker::set_down(&mut cliff, 15.0, 0.0, yaw).ok_or("on land")?;
            let want = Intent {
                forward,
                right,
                run,
                jump,
                ..Intent::default()
            };
            walk(&mut cliff, &mut w, want, 40.0);
            assert!(
                w.h() > 39.0 && w.x() < 21.0,
                "{how}: went over the edge to {} m at x {}",
                w.h(),
                w.x()
            );
            // And it can still walk back from the edge.
            let back = Intent {
                forward: -1.0,
                ..Intent::default()
            };
            let x = w.x();
            w.set_yaw(EAST);
            walk(&mut cliff, &mut w, back, 3.0);
            assert!(
                w.x() < x - 3.0,
                "{how}: stuck at the edge, x {} from {x}",
                w.x()
            );
        }
        Ok(())
    }

    #[test]
    fn a_jump_does_not_climb_a_wall_too_steep_to_walk() -> Result<(), String> {
        // A wall rising three metres for each metre east of x = 10.
        let mut land = Shape(|x: f64, _| ((x - 10.0) * 3.0).max(0.0) as f32, dry);
        let mut w = Walker::set_down(&mut land, 9.9, 0.0, EAST).ok_or("on land")?;
        let want = Intent {
            forward: 1.0,
            jump: true,
            ..Intent::default()
        };
        walk(&mut land, &mut w, want, 20.0);
        assert!(w.h() < 0.5, "climbed to {} m at x {}", w.h(), w.x());
        Ok(())
    }

    #[test]
    fn a_small_step_in_the_ground_does_not_stop_the_walker() -> Result<(), String> {
        // Three centimetres up at x = 10: a seam, a drift, nothing to stop for.
        let mut land = Shape(|x: f64, _| if x > 10.0 { 0.03 } else { 0.0 }, dry);
        let mut w = Walker::set_down(&mut land, 9.0, 0.0, EAST).ok_or("on land")?;
        let want = Intent {
            forward: 1.0,
            ..Intent::default()
        };
        walk(&mut land, &mut w, want, 5.0);
        assert!(w.x() > 12.0, "stopped at x {}", w.x());
        Ok(())
    }

    #[test]
    fn a_storm_does_not_slide_a_walker_standing_still() -> Result<(), String> {
        let mut land = Shape(|_, _| 100.0, dry);
        let mut w = Walker::set_down(&mut land, 0.0, 0.0, 0.0).ok_or("on land")?;
        // The push of a 20 m/s wind.
        let want = Intent {
            push: [1.26, 0.0],
            ..Intent::default()
        };
        walk(&mut land, &mut w, want, 10.0);
        assert!(w.x().hypot(w.y()) < 0.01, "slid to {} {}", w.x(), w.y());
        // Walking, the wind still leans on you.
        let go = Intent {
            forward: 1.0,
            push: [1.26, 0.0],
            ..Intent::default()
        };
        walk(&mut land, &mut w, go, 1.0);
        assert!(w.x() > 0.3, "{}", w.x());
        Ok(())
    }

    #[test]
    fn the_walker_crosses_where_the_32_m_data_ends() -> Result<(), String> {
        // Fine tile 34_19 has no fine tile west of it: at x = 200 km the 32 m
        // data meets the 500 m data. Walk east across that line on the real
        // ground, at the first four places where the land there is walkable.
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
        let store = crate::terrain::Store::open(&dir)?;
        let mut s = crate::terrain::Sampler::new(&store);
        let mut crossed = 0;
        for k in 0..60 {
            let y = -1_299_000.0 + f64::from(k) * 1500.0;
            // Gentle land for a hundred metres each side (rock walls stop anyone).
            let h = |s: &mut crate::terrain::Sampler, x: f64| s.ground(x, y, FOOTING);
            let gentle = (-10..10).all(|m| {
                let (a, b) = (
                    h(&mut s, 200_000.0 + f64::from(m) * 10.0),
                    h(&mut s, 200_010.0 + f64::from(m) * 10.0),
                );
                !a.sea && !b.sea && ((b.h - a.h) / 10.0).abs() < 0.3
            });
            if !gentle {
                continue;
            }
            let Some(mut w) = Walker::set_down(&mut s, 199_950.0, y, EAST) else {
                continue;
            };
            let go = Intent {
                forward: 1.0,
                ..Intent::default()
            };
            walk(&mut s, &mut w, go, 80.0);
            assert!(w.x() > 200_050.0, "stopped at x {:.1} (y {y})", w.x());
            crossed += 1;
            if crossed == 4 {
                break;
            }
        }
        assert!(crossed >= 3, "only {crossed} gentle crossings found");
        Ok(())
    }

    #[test]
    fn setting_down_on_water_the_walker_would_stand_in_is_refused() {
        // The coarse data calls it land; the ground the feet stand on is sea.
        let mut land = Shape(|_, _| 0.0, |_, _, spacing| spacing < 250.0);
        assert!(Walker::set_down(&mut land, 0.0, 0.0, 0.0).is_none());
    }
}
