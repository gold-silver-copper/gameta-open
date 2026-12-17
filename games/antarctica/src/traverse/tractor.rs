//! Snowcat suspension, drive and steering.
use super::*;

mod drive;

impl Cat {
    pub(super) fn at(&self) -> DVec2 {
        DVec2::new(self.x, self.y)
    }

    /// Horizontal offset in drawing axes, shared by the hull and the
    /// shadow it casts onto the actual terrain.
    pub fn offset(&self, x: f64, y: f64) -> DVec2 {
        let d = (self.at() - DVec2::new(x, y)) * scale_at(x, y);
        DVec2::new(d.x, -d.y)
    }

    /// Two contact patches per track. Reject a site before moving into it;
    /// the cat operates under a loaded traverse limit, not a roll simulator.
    pub(super) fn contact(
        &mut self,
        s: &mut impl Land,
        stations: &Stations,
        k: f64,
    ) -> Result<(), Limit> {
        if stations
            .fixed(self.x, self.y, 5.0)
            .any(|b| b.covers(self.x, self.y, (2.8 / k) as f32))
        {
            return Err(Limit::Station);
        }
        let fore = heading(self.yaw) * (2.1 / k);
        let right = -fore.perp() * (1.1 / 2.1);
        let mut patch = |at: DVec2| {
            let g = s.ground(at.x, at.y, FOOTING);
            if g.sea { Err(Limit::Sea) } else { Ok(g) }
        };
        let p = self.at();
        let fl = patch(p + fore - right)?;
        let fr = patch(p + fore + right)?;
        let bl = patch(p - fore - right)?;
        let br = patch(p - fore + right)?;
        self.rock = DVec2::new(f64::from(fl.rock + bl.rock), f64::from(fr.rock + br.rock)) * 0.5;
        let [fl, fr, bl, br] = [fl, fr, bl, br].map(|g| f64::from(g.h));
        self.h = (fl + fr + bl + br) * 0.25;
        if stations.overlaps(crate::cockpit::Cab::Cat, self.x, self.y, self.yaw, self.h) {
            return Err(Limit::Station);
        }
        self.pitch = ((fl - bl + fr - br) / 8.4).atan();
        self.roll = ((fr - fl + br - bl) / 4.4).atan();
        if self.pitch.abs() > 0.34 || self.roll.abs() > 0.26 || (fl + br - fr - bl).abs() > 0.8 {
            return Err(Limit::Grade);
        }
        Ok(())
    }

    /// Look over the next few vehicle lengths, not single sastrugi. The
    /// approach to an unsafe slope applies the brake; keep the last safe
    /// footing even if there wasn't enough room to stop. Reverse can back out.
    fn ahead(&self, s: &mut impl Land, dir: DVec2, k: f64) -> Limit {
        let p = self.at() + dir * (18.0 / k);
        let g = s.ground(p.x, p.y, FOOTING);
        if g.sea {
            Limit::Sea
        } else if (f64::from(g.h) - self.h).abs() > 18.0 * GRADE_LIMIT {
            Limit::Grade
        } else {
            Limit::Clear
        }
    }

    pub(super) fn step(
        &mut self,
        s: &mut impl Land,
        stations: &Stations,
        input: Intent,
        brake: bool,
        dt: f64,
    ) {
        let k = scale_at(self.x, self.y);
        let dir = if self.v.length() > PARK_SPEED {
            self.v.normalize_or_zero()
        } else {
            heading(self.yaw) * if input.forward < 0.0 { -1.0 } else { 1.0 }
        };
        self.limit = self.ahead(s, dir, k);
        // A loaded downhill stop takes several vehicle lengths. Start
        // braking while the running gear is still on the gentle approach.
        let stop = self.v.length_squared() / if input.blue { 3.0 } else { 8.0 };
        if self.limit == Limit::Clear && stop > 1.0 {
            let mut probe = *self;
            probe.x += dir.x * stop / k;
            probe.y += dir.y * stop / k;
            probe.h = f64::from(s.ground(probe.x, probe.y, FOOTING).h);
            self.limit = probe.ahead(s, dir, k);
        }
        let mut next = *self;
        next.forces(input, brake || self.limit != Limit::Clear, dt);
        if self.limit != Limit::Clear && next.v.length() < PARK_SPEED {
            next.v = DVec2::ZERO;
        }
        let delta = next.v * dt;
        next.x += delta.x / k;
        next.y += delta.y / k;
        match next.contact(s, stations, k) {
            Ok(()) => *self = next,
            Err(limit) => self.collide(limit),
        }
    }

    pub(super) fn collide(&mut self, limit: Limit) {
        self.impact = crate::yard::shock(self.v.length() as f32);
        self.stop();
        self.limit = limit;
    }

    /// While aboard, the listener, streaming and weather all follow the
    /// vehicle rather than an independently stepped pedestrian.
    pub(super) fn seat(&self, w: &mut Walker) {
        let k = scale_at(self.x, self.y);
        w.on.pos = glam::DVec3::new(self.x, self.h, -self.y);
        w.on.vel = glam::DVec3::new(self.v.x / k, 0.0, -self.v.y / k);
        w.on.yaw = self.yaw.rem_euclid(TAU);
        w.on.grounded = true;
        w.pitch = 0.0;
        w.skis = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_rotation_loads_the_engine_and_scrubs_speed_on_the_move() {
        let mut cat = Cat::new(0., 0., 0.);
        let turn = Intent {
            right: 1.,
            ..Default::default()
        };
        let mut straight = cat;
        let mut corner = cat;
        for _ in 0..150 {
            cat.forces(turn, true, 0.01);
            straight.forces(
                Intent {
                    forward: 1.,
                    ..Default::default()
                },
                false,
                0.01,
            );
            corner.forces(
                Intent {
                    forward: 1.,
                    ..turn
                },
                false,
                0.01,
            );
        }
        assert!(cat.yaw > 0.5 && cat.v.length() < 0.01 && cat.throttle > 0.);
        let [left, right] = cat.belts();
        assert!(left > 0. && right < 0. && (left + right).abs() < 0.01);
        assert!(cat.belt_travel(-1.) > 0. && cat.belt_travel(1.) < 0.);
        assert!(cat.slip() > 0. && cat.load() > 0.);
        assert!(corner.v.length() < straight.v.length() && corner.yaw > 0.5);
        let start = cat.yaw;
        for _ in 0..80 {
            cat.forces(Intent::default(), true, 0.01);
        }
        assert!((cat.yaw - start).abs() < 0.12 && cat.throttle < 0.01);
    }

    #[test]
    fn a_spinning_track_is_not_a_heading_command() {
        let mut snow = Cat::new(0., 0., 0.);
        let mut ice = snow;
        let mut left = snow;
        let turn = Intent {
            right: 1.,
            ..Default::default()
        };
        for _ in 0..50 {
            snow.forces(turn, true, 0.01);
            ice.forces(Intent { blue: true, ..turn }, true, 0.01);
            left.forces(Intent { right: -1., ..turn }, true, 0.01);
        }
        assert!(ice.belts.x > snow.belts.x && ice.yaw < snow.yaw);
        assert!((left.yaw + snow.yaw).abs() < 1e-6);
        assert!((left.travel.y - snow.travel.x).abs() < 1e-6);
    }

    #[test]
    fn a_loaded_climb_costs_speed_and_ice_can_defeat_the_brakes() {
        let mut level = Cat::new(0., 0., 0.);
        let mut hill = level;
        hill.pitch = 0.27;
        let mut held = hill;
        let mut sliding = hill;
        let go = Intent {
            forward: 1.,
            ..Default::default()
        };
        for _ in 0..300 {
            level.forces(go, false, 0.01);
            hill.forces(go, false, 0.01);
            held.forces(Intent::default(), true, 0.01);
            sliding.forces(
                Intent {
                    blue: true,
                    ..Default::default()
                },
                true,
                0.01,
            );
        }
        assert!(level.v.y > hill.v.y && hill.v.y > 0.);
        assert!(held.v.length() < 1e-6 && sliding.v.y < -0.1);
    }
}
