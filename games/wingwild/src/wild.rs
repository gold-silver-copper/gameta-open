use crate::{
    flight::Bird,
    kettle::Kettle,
    plumage::{Mesh, tint},
    range::{Range, point},
};
use glam::{Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use std::f32::consts::TAU;

/// Burrows and bushes occur on a grid of plots this many metres wide.
const PLOT: f32 = 9.;
/// A vole never strays farther than this from its burrow.
const HOME: f32 = 5.;
/// Fleeing speed (m/s); calmer scurries are slower.
const DASH: f32 = 1.4;
// A flush leaves a longer pause than ordinary foraging (at most 7.8 s).
// Voles turn back towards home in its first half.
const HIDE: f32 = 16.;
const FRESH: f32 = HIDE / 2.;
/// The seeded habitat at a plot: its centre and whether it is a berry bush.
fn plot(land: Range, cell: Vec2) -> Option<(Vec2, bool)> {
    if land.scatter(cell) > 0.45 {
        return None;
    }
    let pos = (cell + vec2(land.scatter(cell + Vec2::X), land.scatter(cell - Vec2::X))) * PLOT;
    // Dry slopes support fewer plots. Berries follow the forest's rain
    // shadow, while voles take the more open, leeward ground.
    let climate = crate::climate::at(land, pos);
    if climate.is_some_and(|c| land.scatter(cell + 81.) > 0.22 + 0.78 * c.rain) {
        return None;
    }
    let threshold = climate.map_or(0.5, |c| 0.84 - 0.68 * c.rain);
    Some((pos, land.scatter((cell / 5.).floor() + Vec2::Y) > threshold))
}
fn site(land: Range, cell: Vec2) -> Option<(Vec2, bool)> {
    let (pos, berry) = plot(land, cell)?;
    let surface = land.surface(pos);
    (surface.bed > surface.water_y + 0.4).then_some((pos, berry))
}
/// Burrow of the vole living in a plot, if that plot has one.
#[cfg(test)]
pub fn meadow_vole(land: Range, cell: Vec2) -> Option<Vec2> {
    site(land, cell)
        .filter(|&(_, berry)| !berry)
        .map(|(pos, _)| pos)
}
struct Patch {
    plot: Vec2,
    pos: Vec2,
    berry: bool,
    home: Vec2,
    /// Ground height under `pos`.
    y: f32,
    /// Movement this step; zero while still, blocked.
    vel: Vec2,
    next: f32,
    n: u32,
}
impl Patch {
    fn new(plot: Vec2, pos: Vec2, berry: bool, land: Range) -> Self {
        Self {
            plot,
            pos,
            berry,
            home: pos,
            y: land.bed(pos),
            vel: Vec2::ZERO,
            next: 0.,
            n: 0,
        }
    }
    fn flushed(&self, t: f32) -> bool {
        let remaining = self.next - t;
        !self.berry && remaining > HIDE - FRESH && remaining <= HIDE
    }
    /// Short seeded scurries between pauses, or a dash from a close moving
    /// bird; quiet birds get closer. Only dry, gentle ground near home.
    fn scurry(&mut self, b: &Bird, land: Range, dt: f32, t: f32) {
        let alarm = (b.kind.quiet() + b.effort).min(1.);
        let near = b.pos.distance(point(self.pos, self.y)) < 1. + 1.5 * alarm;
        let hiding = self.flushed(t);
        let startled = b.speed > 1.2 && near;
        let flush = !hiding && startled;
        let burrow = self.home - self.pos;
        if hiding {
            // Caught at the entrance: finish a short bolt before doubling back.
            if self.vel != Vec2::ZERO && (self.vel.dot(burrow) >= 0. || burrow.length() > 0.6) {
                self.vel = if burrow.length() < 0.08 {
                    Vec2::ZERO
                } else {
                    burrow.normalize() * DASH
                };
            }
        } else if startled {
            let away = self.pos - b.pos.xz();
            let dir = if flush && burrow.length() > 0.1 {
                burrow
            } else {
                away
            };
            self.vel = dir.normalize_or_zero() * DASH;
            self.next = t + 0.5;
        } else if t >= self.next {
            self.n = self.n.wrapping_add(1);
            let roll = |k| land.scatter(self.plot * 1031. + vec2((self.n % 1024) as f32, k));
            if self.vel == Vec2::ZERO {
                let dir = Vec2::from_angle(roll(1.) * TAU) + (self.home - self.pos) * 0.3;
                self.vel = dir.normalize_or_zero() * DASH * (0.35 + 0.35 * roll(2.));
                self.next = t + 0.25 + 0.6 * roll(3.);
            } else {
                self.vel = Vec2::ZERO;
                // Keep ordinary pauses below HIDE - FRESH: only a real
                // alarm can send this animal down its burrow.
                self.next = t + (1.5 + 5. * roll(4.));
            }
        }
        if self.vel != Vec2::ZERO {
            let run = self.vel.length() * dt;
            let q = self.pos + self.vel * dt;
            let s = land.surface(q);
            if run > 0.
                && q != self.pos
                && s.bed > s.water_y + 0.2
                && (s.bed - self.y).abs() <= run * 1.2
                && q.distance(self.home) < HOME
            {
                self.pos = q;
                self.y = s.bed;
                if flush {
                    self.next = t + HIDE;
                }
            } else {
                self.vel = Vec2::ZERO;
            }
        }
    }
}
#[derive(Default)]
pub struct Wild {
    patches: Vec<Patch>,
    /// Plot under the bird when the patches around it were last gathered.
    plot: Option<Vec2>,
    thermals: Vec<(Vec2, Kettle)>,
    tile: Option<Vec2>,
}
pub const KETTLE_HEIGHT: f32 = 120.;
impl Wild {
    // Both a new flight and a resumed one render before their first tick.
    pub fn new(b: Bird, land: Range, time: f32) -> Self {
        let mut wild = Self::default();
        wild.populate(b, land, time);
        wild
    }
    fn populate(&mut self, b: Bird, land: Range, t: f32) {
        let p = b.pos.xz();
        let tile = Range::tile(p);
        if Some(tile) != self.tile {
            self.tile = Some(tile);
            // Keep each resident through tile crossings. A site outside
            // this neighbourhood is beyond the flock visibility radius.
            self.thermals
                .retain(|(foot, _)| (Range::tile(*foot) - tile).abs().max_element() <= 1.);
            for i in 0..9 {
                let near = tile + vec2((i % 3 - 1) as f32, (i / 3 - 1) as f32);
                if let Some(foot) = land.anchor(near, |_| true)
                    && !self.thermals.iter().any(|(c, _)| *c == foot)
                {
                    let ground = land.floor(foot);
                    self.thermals.push((foot, Kettle::new(land, foot, ground)));
                }
            }
        }
        if b.clearance(land) < 28. {
            let plot = (p / PLOT).floor();
            if Some(plot) != self.plot {
                self.plot = Some(plot);
                self.patches
                    .retain(|m| m.flushed(t) || m.pos.distance(p) < 42.);
                for i in 0..81 {
                    let cell = plot + vec2((i % 9 - 4) as f32, (i / 9 - 4) as f32);
                    if self.patches.iter().any(|m| m.plot == cell) {
                        continue;
                    }
                    if let Some((pos, berry)) = site(land, cell) {
                        self.patches.push(Patch::new(cell, pos, berry, land));
                    }
                }
            }
        }
    }
    pub fn update(&mut self, b: Bird, land: Range, dt: f32, t: f32) {
        self.populate(b, land, t);
        for (_, k) in &mut self.thermals {
            k.step(land, b, t, dt);
        }
        for m in &mut self.patches {
            if !m.berry {
                if m.next == 0. {
                    m.next = t + 1.7 * land.scatter(m.plot + vec2(17., 241.));
                }
                m.scurry(&b, land, dt, t);
            }
        }
    }
    /// The two loudest voles actually moving this step, at their world
    /// position, with strength in (0, 1] falling off with distance.
    pub fn rustles(&self, ear: Vec3) -> [Option<(Vec3, f32)>; 2] {
        let radius = 7.;
        let [mut first, mut second]: [Option<(Vec3, f32)>; 2] = [None; 2];
        for m in &self.patches {
            if m.berry || m.vel == Vec2::ZERO {
                continue;
            }
            let at = point(m.pos, m.y + 0.05);
            let r2 = at.distance_squared(ear) / (radius * radius);
            if r2 >= 1. {
                continue;
            }
            let s = (m.vel.length() / DASH).min(1.) * (1. - r2);
            if first.is_none_or(|(_, a)| s > a) {
                second = first;
                first = Some((at, s));
            } else if second.is_none_or(|(_, a)| s > a) {
                second = Some((at, s));
            }
        }
        [first, second]
    }
    pub fn draw(&self, mesh: &mut Mesh, b: Bird, land: Range, t: f32, blend: f32, eye: Vec3) {
        if land.ocean {
            return;
        }
        for (foot, k) in &self.thermals {
            let vis = ((650. - foot.distance(b.pos.xz())) / 100.).clamp(0., 1.)
                * ((land.heat() - 0.12) * 4.).clamp(0., 1.);
            if vis > 0. {
                for (i, hawk) in k.poses(blend).enumerate() {
                    let fade = ((580. - hawk.pos.distance(b.pos)) / 80.).clamp(0., 1.);
                    // Kettle seats are fixed even as the hawks trade altitude.
                    let morph = land.scatter(foot.floor() + vec2(31. * i as f32 + 7., 197.));
                    crate::raptor::draw(mesh, hawk, eye, t, vis * fade, morph);
                }
            }
        }
        if b.clearance(land) >= 28. {
            return;
        }
        for m in &self.patches {
            if b.pos.xz().distance(m.pos) > 28. {
                continue;
            }
            let base = point(m.pos, land.floor(m.pos));
            if m.berry {
                mesh.oval(base, vec3(0.14, 0.11, 0.14), tint(0x367438));
                for x in [-0.06, 0., 0.06] {
                    mesh.oval(base + vec3(x, 0.11, x), Vec3::splat(0.036), tint(0xd83045));
                }
            } else {
                vole(mesh, base, eye);
            }
        }
    }
}

fn vole(mesh: &mut Mesh, base: Vec3, eye: Vec3) {
    mesh.oval(
        base + Vec3::Y * 0.056,
        vec3(0.061, 0.075, 0.12),
        tint(0x63351b),
    );
    let mut part = |at, radii, colour| mesh.oval(base + at, radii, tint(colour));
    for x in [-0.032, 0.032] {
        part(vec3(x, 0.104, -0.058), vec3(0.018, 0.021, 0.012), 0x94513a);
    }
    if eye.distance_squared(base) < 16. {
        // Short muzzle, pale chin and a blunt tail just above the litter.
        part(vec3(0., 0.048, -0.09), vec3(0.046, 0.044, 0.052), 0x89532e);
        part(vec3(0., 0.034, -0.119), vec3(0.029, 0.021, 0.029), 0xb79268);
        part(vec3(0., 0.046, -0.144), Vec3::splat(0.009), 0x332327);
        part(vec3(0., 0.029, 0.132), vec3(0.009, 0.009, 0.048), 0x81523e);
        for x in [-0.036, 0.036] {
            part(vec3(x, 0.068, -0.106), Vec3::splat(0.009), 0x100c0a);
            part(vec3(x, 0.018, 0.058), vec3(0.018, 0.012, 0.038), 0x9d6744);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn voles_pause_and_scurry_on_dry_ground_near_home() {
        let land = Range::new(47);
        let home = (0..400)
            .find_map(|i| meadow_vole(land, vec2((i % 20 - 10) as f32, (i / 20 - 10) as f32)))
            .expect("a meadow vole near the start");
        let mut b = Bird::new(land);
        let stand = home + vec2(3., 0.);
        b.walking = true;
        b.pos = point(stand, land.floor(stand) + 0.2);
        b.v = Vec3::ZERO;
        b.speed = 0.;
        let mut wild = Wild::new(b, land, 0.);
        assert!(wild.patches.iter().any(|m| m.home == home));
        assert!(wild.tile == Some(Range::tile(b.pos.xz())));
        let (mut moving, steps) = (0, 2400);
        for i in 0..steps {
            wild.update(b, land, 1. / 120., i as f32 / 120.);
            for m in wild.patches.iter().filter(|m| !m.berry) {
                let s = land.surface(m.pos);
                assert!(m.pos.distance(m.home) < HOME && s.bed > s.water_y + 0.2);
            }
            let vole = wild
                .patches
                .iter()
                .find(|m| m.home == home)
                .expect("spawned");
            moving += usize::from(vole.vel != Vec2::ZERO);
            let [first, second] = wild.rustles(b.pos);
            assert!(second.is_none_or(|(_, s)| first.is_some_and(|(_, f)| f >= s)));
            for (at, s) in [first, second].into_iter().flatten() {
                assert!(s > 0. && s <= 1.);
                let live = |m: &Patch| m.vel != Vec2::ZERO && point(m.pos, m.y + 0.05) == at;
                assert!(wild.patches.iter().any(live));
            }
        }
        assert!(moving > 0 && moving < steps / 2);
    }
}
