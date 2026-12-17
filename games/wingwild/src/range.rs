use crate::watershed::Reach;
use glam::{FloatExt, Vec2, Vec3, Vec3Swizzles, vec2, vec3};

#[path = "air.rs"]
mod air;
#[path = "divide.rs"]
mod divide;
pub use air::Sky;

#[derive(Clone, Copy)]
pub struct Range {
    pub seed: u32,
    pub canyon: bool,
    pub ocean: bool,
    pub sea_time: f32,
    pub reach: Option<Reach>,
    pub vale: Option<crate::drainage::Vale>,
    pub(crate) elder_cell: Option<Vec2>,
    heat: f32,
    pub(crate) mountain: f32,
    // Derived from the day on every step, so never saved.
    pub(crate) sky: Sky,
}

impl Range {
    // Moving train of cold fronts. Fade the envelope at the wrap.
    pub(crate) fn weather_line(self, p: Vec2, t: f32) -> Option<[f32; 4]> {
        let c = crate::climate::at(self, p)?;
        let dir = WIND.normalize();
        let d =
            (p.dot(dir) - t * 9.5 + 5400. * self.scatter(vec2(82., 9.))).rem_euclid(7200.) - 3600.;
        let strength = c.rain * (1. - d.abs().smoothstep(2350., 3500.)) * t.smoothstep(0., 45.);
        (strength > 0.).then_some([dir.x, dir.y, d, strength])
    }
    // The rainy wake is three times as wide and a third as strong as
    // the leading updraft, balancing vertical transport at equal height.
    fn bands(self, p: Vec2, t: f32) -> (f32, f32) {
        let Some([_, _, d, strength]) = self.weather_line(p, t) else {
            return (0., 0.);
        };
        let bell = |x: f32| strength * (1. - x * x).max(0.).powi(3);
        (bell(d / 60.), bell((d + 240.) / 180.))
    }
}

pub const CLOUD_BASE: f32 = 1150.;
pub const TREE_CELL: f32 = 6.;
pub const BOUGH_REACH: f32 = 8.;

#[derive(Clone, Copy, Debug)]
pub struct Tree {
    pub habit: Option<crate::ecology::Habit>,
    pub base: Vec3,
    pub height: f32,
    pub n: f32,
    pub perch: Option<Perch>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Perch {
    pub root: Vec3,
    pub joint: Vec3,
    pub tip: Vec3,
    pub radius: f32,
}

impl Tree {
    pub fn radius(self) -> f32 {
        0.022 * self.height
    }
}

pub struct Surface {
    pub bed: f32,
    pub water_y: f32,
}
impl Surface {
    pub fn wet(&self) -> bool {
        self.water_y > self.bed
    }
}

/// The prevailing wind aloft, in metres per second over the ground.
pub const WIND: Vec2 = vec2(3.7, -1.2);
/// Phase of the travelling front. The shader receives the same time term.
pub fn gust_phase(t: f32) -> f32 {
    t * 0.58
}
pub fn gust(p: Vec2, t: f32) -> f32 {
    (gust_phase(t) + p.y * 0.02).sin()
}
pub const TILE: f32 = 520.;
/// A thermal reaches at most this far from its axis. Sites keep this far
/// from their tile's edges, so neighbouring tiles never overlap or seam.
const REACH: f32 = 180.;

pub fn point(p: Vec2, y: f32) -> Vec3 {
    vec3(p.x, y, p.y)
}

/// Vertical air at distance `d` from a thermal axis, `h` above the ground:
/// a widening core ringed by gentle sink, fading aloft and at its reach.
pub fn updraft(d: f32, h: f32) -> f32 {
    let r = d / (46. + h * 0.07);
    let edge = (1. - (d / REACH).powi(2)).max(0.);
    (5.8 * (-r * r).exp() - 0.65 * (-0.19 * r * r).exp()) * (1. - h / 1050.).max(0.) * edge * edge
}

impl Range {
    pub const fn new(seed: u32) -> Self {
        Self {
            seed,
            canyon: false,
            ocean: false,
            sea_time: 0.,
            reach: None,
            vale: None,
            elder_cell: None,
            heat: 1.,
            mountain: 0.,
            sky: Sky::CALM,
        }
    }
    pub fn generated(seed: u32) -> Self {
        Self {
            vale: Some(crate::drainage::Vale::generated(seed)),
            ..Self::new(seed)
        }
    }
    pub fn profile(self) -> Option<crate::world::Profile> {
        self.vale?.generated
    }
    #[cfg(test)]
    pub fn highlands(seed: u32) -> Self {
        let base = Self::new(seed);
        let vale = crate::drainage::Vale::new(base);
        let mut land = Self {
            vale: Some(vale),
            ..base
        };
        let [stand, ..] = vale.stands();
        land.elder_cell = land.skyline(stand);
        land
    }
    #[cfg(test)]
    pub const fn ocean(seed: u32) -> Self {
        Self {
            ocean: true,
            ..Self::new(seed)
        }
    }
    #[cfg(test)]
    pub const fn canyon(seed: u32) -> Self {
        Self {
            canyon: true,
            ..Self::new(seed)
        }
    }
    pub fn advance(&mut self, day: &mut crate::day::Day, strong: bool, time: f32, dt: f32) {
        self.sea_time = time;
        day.step(dt);
        self.set_heat(day.heat());
        self.sky = day.sky();
        self.weather(strong, dt);
    }
    pub fn rain(self, p: Vec3, t: f32) -> f32 {
        self.bands(p.xz(), t).1 * (1. - p.y.smoothstep(CLOUD_BASE - 12., CLOUD_BASE))
    }
    pub fn heat(self) -> f32 {
        self.heat
    }
    pub fn set_heat(&mut self, strength: f32) {
        self.heat = strength.clamp(0., 1.);
    }
    /// Let a front build or clear over 30 seconds of simulation time.
    pub fn weather(&mut self, strong: bool, dt: f32) {
        let change = if strong { dt } else { -dt };
        self.mountain = (self.mountain + change / 30.).clamp(0., 1.);
    }
    pub fn prevailing(self) -> Vec2 {
        if self.ocean {
            WIND.normalize() * (16. + 4. * self.mountain)
        } else {
            WIND * (1. + 0.85 * self.mountain)
        }
    }
    pub fn lean(self, h: f32) -> Vec2 {
        self.prevailing() * h * 0.14
    }
    #[cfg(test)]
    pub fn survey(self, launch: Vec2) -> Self {
        Self {
            reach: Reach::find(Self::new(self.seed), launch),
            ..self
        }
    }
    /// Fetch is geographic, not a wetness test: it extends over islands.
    pub fn marine(self, p: Vec2) -> f32 {
        if self.ocean {
            1.
        } else {
            self.vale.map_or(0., |v| v.sea_exposure(p))
        }
    }
    pub fn surface(self, p: Vec2) -> Surface {
        let mut s = self.terrain(p);
        let fetch = self.marine(p);
        if fetch > 0. {
            s.water_y = fetch * crate::ocean::swell(self, p).0;
        }
        s
    }
    // Still water for rooted objects and terrain-driven air. A passing
    // crest must not move a grip, seed a thermal or count as a ridge.
    fn terrain(self, p: Vec2) -> Surface {
        if let Some(v) = self.vale {
            return v.surface(self, p);
        }
        if let Some(reach) = self.reach
            && let Some(surface) = reach.surface(self, p)
        {
            return surface;
        }
        Surface {
            bed: self.base_bed(p),
            water_y: 0.,
        }
    }
    /// One-metre lattice sample for vegetation. A reach's four-metre
    /// triangles subdivide on the same diagonal, including the collar.
    pub fn lattice(self, p: Vec2) -> Surface {
        if let Some(v) = self.vale {
            return v.surface(self, p);
        }
        self.reach
            .and_then(|r| r.facet(self, p))
            .unwrap_or_else(|| Surface {
                bed: self.base_bed(p),
                water_y: 0.,
            })
    }
    pub fn bed(self, p: Vec2) -> f32 {
        self.terrain(p).bed
    }
    pub fn scatter(self, p: Vec2) -> f32 {
        let mut k = self.seed
            ^ (p.x as i32 as u32).wrapping_mul(0x9e3779b9)
            ^ (p.y as i32 as u32).wrapping_mul(0x517cc1b7);
        k = (k ^ (k >> 16)).wrapping_mul(0x7feb352d);
        k = (k ^ (k >> 15)).wrapping_mul(0x846ca68b);
        (k ^ (k >> 16)) as f32 / u32::MAX as f32
    }
    pub fn tree_site(self, cell: Vec2) -> (Vec2, f32) {
        let n = self.scatter(cell);
        ((cell + vec2(n, self.scatter(cell * 3.))) * TREE_CELL, n)
    }
    pub fn bears_bough(self, cell: Vec2) -> bool {
        self.elder_cell == Some(cell) || self.scatter(cell + vec2(271., -139.)) < 0.2
    }
    pub fn tree(self, cell: Vec2) -> Option<Tree> {
        if self.canyon || self.ocean {
            return None;
        }
        let (p, n) = self.tree_site(cell);
        if n < 0.27 || (self.profile().is_none() && p.length() < 52.) {
            return None;
        }
        let stand = if let Some(v) = self.vale {
            let stand = v.stand(p);
            if stand < 0.06 {
                return self.woodland(v, cell, p, n);
            }
            if v.bare(p) {
                return None;
            }
            Some(stand)
        } else {
            None
        };
        let ground = self.terrain(p);
        if ground.wet() || !(5.0..245.).contains(&ground.bed) {
            return None;
        }
        let base = point(p, ground.bed - 1.5);
        if let Some(strength) = stand {
            return self.cedar(cell, base, n, strength);
        }
        if (p.x * 0.032 + (p.y * 0.07).sin()).cos() + n < 0.33 {
            return None;
        }
        let height = 6. + 9. * self.scatter(cell * 7.);
        let perch = if self.bears_bough(cell) {
            self.bough(cell, base, height)
        } else {
            None
        };
        Some(Tree {
            habit: None,
            base,
            height,
            n,
            perch,
        })
    }
    pub(crate) fn bough(self, cell: Vec2, base: Vec3, height: f32) -> Option<Perch> {
        let angle = self.scatter(cell + vec2(-83., 157.)) * std::f32::consts::TAU;
        let dir = Vec2::from_angle(angle);
        let root = base + Vec3::Y * (height * 0.58);
        let joint = root + point(dir * 5.1, 0.85);
        let tip = joint + point(dir * 2.35, 0.);
        // Exclude even potential crowns; no recursive tree or neighbour terrain queries.
        let lo = ((joint.xz().min(tip.xz()) - 5.1) / TREE_CELL)
            .floor()
            .as_ivec2();
        let hi = ((joint.xz().max(tip.xz()) + 5.1) / TREE_CELL)
            .floor()
            .as_ivec2();
        for z in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let other = vec2(x as f32, z as f32);
                let (p, n) = self.tree_site(other);
                let near = joint.xz() + dir * (p - joint.xz()).dot(dir).clamp(0., 2.35);
                let clearance = 0.85 + 0.28 * (6. + 9. * self.scatter(other * 7.));
                if other != cell && n >= 0.27 && near.distance_squared(p) < clearance * clearance {
                    return None;
                }
            }
        }
        let radius = 0.13;
        for t in [0., 0.25, 0.5, 0.75, 1.] {
            if joint.y - radius - self.relief(joint.xz().lerp(tip.xz(), t)) < 2.5 {
                return None;
            }
        }
        Some(Perch {
            root,
            joint,
            tip,
            radius,
        })
    }
    pub fn noise(self, p: Vec2) -> f32 {
        let q = p.floor();
        let f = p - q;
        let s = f * f * (3. - 2. * f);
        let row = |a| self.scatter(a) * (1. - s.x) + self.scatter(a + Vec2::X) * s.x;
        row(q) * (1. - s.y) + row(q + Vec2::Y) * s.y
    }
    // Glacial troughs cut through a train of folded ridges. Keep a dry shelf
    // under the initial glide, but vary the shore and skyline with the seed.
    pub(crate) fn base_bed(self, p: Vec2) -> f32 {
        if self.ocean {
            return crate::coast::bed(self, p);
        }
        if self.canyon {
            return crate::canyon::bed(self, p);
        }
        // Around the Stair, regions differ within one seed.
        if self.vale.is_some() {
            return divide::bed(self, p);
        }
        let bend = 520. * (self.noise(p * 0.0009 + Vec2::splat(8.2)) - 0.5);
        let x = (p.x - 240. + bend) * 0.00125;
        let trough = x.sin().abs();
        let relief = (trough + 0.36 * self.noise(p * 0.002) - 0.58).max(0.);
        let mut rock = 0.;
        let mut uv = p * 0.0015;
        for a in [720., 330., 145., 67., 32., 14.] {
            rock += a * (1. - (2. * self.noise(uv) - 1.).abs());
            uv = vec2(1.7 * uv.x + 1.2 * uv.y, 1.7 * uv.y - 1.2 * uv.x);
        }
        let valley = match self.seed % 3 {
            // Broken volcanic cones, drowned down to the shoulders.
            0 => {
                let islands = self.noise(p * 0.0011 + Vec2::splat(0.3));
                (islands - 0.48) * (315. + rock * 0.67) - 14.
            }
            // High moorland with eroded steps and forested ravines.
            1 => {
                let terrace = self.noise(p * 0.0016) * 4.2;
                35. * (terrace.floor() + terrace.fract().smoothstep(0.22, 0.78))
                    + relief * rock * 0.58
                    - 52.
            }
            _ => 112. * trough - 49. + relief * rock,
        } + 51. * self.noise(p * 0.0031)
            + 6. * self.noise(p * 0.023);
        let shelf = (1. - (p / vec2(180., 375.)).length_squared()).clamp(0., 1.);
        valley + (29. + 2. * self.noise(p * 0.016) - valley) * shelf * shelf
    }
    pub fn floor(self, p: Vec2) -> f32 {
        let s = self.surface(p);
        s.bed.max(s.water_y)
    }
    fn relief(self, p: Vec2) -> f32 {
        let s = self.terrain(p);
        s.bed.max(s.water_y)
    }
    pub fn slope(self, p: Vec2) -> Vec2 {
        let rise = |v| (self.floor(p + v) - self.floor(p - v)) * 0.5;
        vec2(rise(Vec2::X), rise(Vec2::Y))
    }
    pub fn tile(p: Vec2) -> Vec2 {
        (p / TILE).floor()
    }
    /// Ground point feeding a tile's thermal: the first dry of a seeded site
    /// and its mirror through the tile centre, since lakes raise no thermals.
    /// `near` lets callers skip terrain lookups for sites out of reach.
    pub fn anchor(self, tile: Vec2, near: impl Fn(Vec2) -> bool) -> Option<Vec2> {
        let a =
            (tile + 0.36 + 0.28 * vec2(self.scatter(tile), self.scatter(tile + Vec2::Y))) * TILE;
        let b = (2. * tile + 1.) * TILE - a;
        let dry = |c| {
            if self.ocean {
                !self.surface(c).wet()
            } else {
                !self.terrain(c).wet()
            }
        };
        match (near(a), near(b)) {
            (true, _) if dry(a) => Some(a),
            (true, true) => dry(b).then_some(b),
            (false, true) if !dry(a) && dry(b) => Some(b),
            _ => None,
        }
    }
    /// A pulse travels up the same inclined shaft as the air. Stagger
    /// neighbouring sites, blending from established columns at departure.
    /// The ground at the foot sets how much of the day's heat it returns.
    pub fn activity(self, foot: Vec2, h: f32, t: f32) -> f32 {
        let phase = self.scatter(Self::tile(foot) + vec2(37., -17.));
        let wave = (std::f32::consts::TAU * ((t - 0.14 * h) / 240. + phase)).cos();
        self.heat() * self.heater(foot) * (1. + t.smoothstep(12., 36.) * (0.58 * wave - 0.12))
    }
    fn air_fetch(self, p: Vec2, bed: f32) -> f32 {
        let shore = self.marine(p);
        if self.vale.is_none() || p.x < 11800. || bed < 6. {
            return shore;
        }
        shore * (1. - p.x.smoothstep(11800., 14000.) * bed.smoothstep(6., 150.))
    }
    pub fn wind(self, pos: Vec3, t: f32) -> Vec3 {
        let p = pos.xz();
        let ground = self.terrain(p);
        // The wave grid still spans the island chain. Air over the dry
        // interiors, however, follows the slopes and forms thermal columns.
        let fetch = self.air_fetch(p, ground.bed);
        let inland = if fetch < 1. {
            self.inland_wind(pos, t, &ground)
        } else {
            Vec3::ZERO
        };
        if fetch <= 0. {
            return inland;
        }
        // Keep horizontal shear steady over water: crossing the gradient
        // has to cost a real climb or dive, not a passing crest.
        let bed = ground.bed;
        let h = (pos.y - bed.max(0.)).max(0.);
        let (edge, rain) = self.bands(p, t);
        let layer = h.smoothstep(6., 36.) * (1. - h.smoothstep(350., 650.));
        let speed = 4. + (12. + 4. * self.mountain) * (1. - (-h / 6.).exp()) + 3. * rain * layer;
        let vertical = layer * (4.5 * edge - 1.5 * rain);
        let mut sea = point(WIND.normalize() * speed, vertical);
        if let Some(vale) = self.vale
            && h > 2.5
            && h < 240.
        {
            // Deflect only the marine share: the inland share already
            // follows relief. Leave the moving water boundary to wave_air.
            let turn = self.cliff_turn(p, vale, bed, h);
            if turn != 0. {
                // Rotate the incident flow (including the front), then
                // dissipate some horizontal speed in the lee.
                let cosine = (1. - turn * turn).sqrt();
                let shelter = 1. - 0.85 * (-turn).max(0.);
                let along = (speed * cosine - vertical * turn) * shelter;
                sea = point(WIND.normalize() * along, speed * turn + vertical * cosine);
            }
        }
        let mut air = if fetch >= 1. {
            sea
        } else {
            inland.lerp(sea, fetch)
        };
        // Wave motion already includes fetch. Advect it with the actual
        // blended horizontal flow, not the open-ocean endpoint.
        air.y += crate::ocean::wave_air(self, pos, bed, air.xz());
        air
    }
    // Signed fraction of incident speed turned vertical. Even at full
    // fetch a cliff can lift air, but submerged relief never does.
    fn cliff_turn(self, p: Vec2, vale: crate::drainage::Vale, bed: f32, h: f32) -> f32 {
        // Most offshore slopes have a drowned apron. At the sheer stacks
        // allow a probe from deep water too, just outside the rock foot.
        let q = (p - vale.gate).abs();
        let stacks = (1. - q.x.smoothstep(720., 820.)) * (1. - q.y.smoothstep(540., 650.));
        let dist = p.distance_squared(vale.rookery_anchor());
        let sail = 1. - dist.smoothstep(220. * 220., 280. * 280.);
        let near = bed.smoothstep(-49., -8.).max(stacks).max(sail);
        if near <= 0. {
            return 0.;
        }
        let span = 19. + 0.14 * h;
        let step = WIND.normalize() * span;
        let rise = self.relief(p + step) - self.relief(p - step);
        let face = rise.abs().smoothstep(6., 24.);
        let layer = h.smoothstep(2.5, 12.) * (1. - h.smoothstep(35., 240.));
        let grade = rise / (2. * span);
        0.42 * near * face * layer * grade / (1. + grade * grade).sqrt()
    }
    // Two overturning rolls carried along by the wind. Within each cell
    // horizontal convergence below the core feeds ascent, then spreads
    // out above it. The stream function gives paired lift and sink instead
    // of adding an upward bias. Sample at both wingtips as well as the body.
    fn eddies(self, pos: Vec3, t: f32) -> Vec3 {
        // Advect in the background flow: multiplying elapsed time by
        // the *current* weather setting would teleport old cells on M.
        let drift = pos.xz() - WIND * t;
        let cell = |axis: Vec2, scale: f32, phase: f32| {
            let (x, dx) = (drift.dot(axis) * scale + phase).sin_cos();
            let (y, dy) = (pos.y * scale * 1.4 + 0.7 * phase).sin_cos();
            point(axis * (-1.4 * x * dy), dx * y)
        };
        let phase = (self.seed % 997) as f32 * 0.137;
        cell(vec2(0.8, 0.6), 0.082, phase) + 0.42 * cell(vec2(-0.6, 0.8), 0.37, phase + 1.9)
    }
    fn inland_wind(self, pos: Vec3, t: f32, ground: &Surface) -> Vec3 {
        let p = pos.xz();
        let h = (pos.y - ground.bed.max(ground.water_y)).max(0.);
        let gust = vec2(0.65 * gust(p, t), 0.);
        let shear = 1. - 0.86 * (-h / 9.).exp();
        // The extra wind clears a shallow sheltered layer. A slope measured
        // over bird-sized bumps should not steer a glider a hundred metres up.
        let exposed = h.smoothstep(6., 36.);
        let mix = self.mountain * exposed;
        let mut breeze = (WIND.lerp(self.prevailing(), exposed) + gust) * shear;
        let (edge, rain) = self.bands(p, t);
        let layer = exposed * (1. - h.smoothstep(350., 650.));
        let mut dir = WIND.normalize();
        // Gust lines stay modest in settled air and bite once a front builds.
        let (surge, convergence) = self.gust_line(p, t);
        breeze += dir * (3. * rain * layer + (0.5 + 2.6 * self.mountain) * surge * exposed);
        let mut local_flow = (WIND + gust) * shear;
        if self.canyon {
            // Below the rim, shelter crosswind and steer the throughflow
            // along the valley tangent. Above it, return to the open wind.
            let center = |z| crate::canyon::center(self, z);
            let dx = (center(p.y - 8.) - center(p.y + 8.)) / 16.;
            let axis = vec2(dx, -1.).normalize();
            let lee = (1. - pos.y.smoothstep(90., 225.))
                * (1. - (p.x - center(p.y)).abs().smoothstep(45., 140.));
            breeze = breeze.lerp(axis * (0.52 * breeze.length()), lee * 0.94);
            local_flow = breeze;
        } else if let Some(v) = self.vale
            && pos.y < 260.
            && p.y > -550.
            && p.y < 1020.
        {
            // The tributary walls open into the lake and end behind the
            // head pool. Measure shelter above the channel, not the bank.
            let weight = v.gorge_strength(p);
            if weight > 0. {
                let z = p.y;
                let walls = z.smoothstep(-550., -345.) * (1. - z.smoothstep(865., 1020.));
                let side = (p.x - v.gorge_axis(z)).abs();
                let rim = (pos.y - v.gorge_stage(z)).smoothstep(85., 215.);
                let lee = 0.94 * weight * walls * (1. - side.smoothstep(40., 115.)) * (1. - rim);
                let dx = (v.gorge_axis(z - 8.) - v.gorge_axis(z + 8.)) / 16.;
                let axis = vec2(dx, -1.).normalize();
                let steer = |flow: Vec2| flow.lerp(axis * (0.52 * flow.length()), lee);
                breeze = steer(breeze);
                local_flow = steer(local_flow);
                dir = dir.lerp(axis, lee).normalize();
            }
        }
        let mut ridge = 0.;
        if mix < 1. {
            let rise = |v| (self.relief(p + v) - self.relief(p - v)) * 0.5;
            let local = vec2(rise(Vec2::X), rise(Vec2::Y)).dot(local_flow);
            ridge = (1. - mix) * local.clamp(-2., 4.) * (-h / 92.).exp();
        }
        if mix > 0. && ground.water_y - ground.bed < 4. {
            // Average the along-wind slope across a wider footprint higher up.
            let span = 18. + 0.55 * h;
            let step = dir * span;
            let grade = (self.relief(p + step) - self.relief(p - step)) / (2. * span);
            let w = breeze.dot(dir) * grade;
            let shore = 1. - (ground.water_y - ground.bed).smoothstep(0., 4.);
            // Project onto the incline rather than extrapolating a linear
            // slope to cliffs. Both faces decay at the same rate.
            ridge += mix * shore * w / (1. + grade * grade).sqrt() * (-h / 310.).exp();
        }
        breeze = air::aloft(breeze, h);
        let base = p - self.lean(h);
        let lift = if self.heat() > 0. {
            // The columns draw down the air between them: none of that
            // sink in a core, all of it beyond a column's reach.
            let (core, clear) = self
                .anchor(Self::tile(base), |c| c.distance(base) < REACH)
                .map_or((0., 1.), |c| {
                    let d = c.distance(base);
                    (self.activity(c, h, t) * updraft(d, h), air::clear(d))
                });
            core - self.heat() * air::subsidence(h) * clear
        } else {
            0.
        };
        let (wave, rotor) = self.lee_wave(p, h, ground.bed.max(ground.water_y));
        let front = layer * (4.5 * edge - 1.5 * rain)
            + layer * (0.15 + 0.45 * self.mountain) * convergence
            + wave;
        let calm = point(breeze, ridge + lift + front) + self.slope_wind(p, h);
        if self.vale.is_some() {
            // Solar heating stirs the mixed layer. Strong wind tumbling off
            // a ridge adds shorter, harder gusts on its descending side,
            // and a rotor churns under the first crest of the lee wave.
            let lee = (-ridge).clamp(0., 3.) * mix;
            let strength = layer * (0.28 * self.heat() + 0.22 * lee + 0.45 * rain) + rotor;
            return calm + strength * self.eddies(pos, t);
        }
        let stir = if rotor > 0. {
            rotor * self.eddies(pos, t)
        } else {
            Vec3::ZERO
        };
        calm + stir + Vec3::Y * (0.18 * (t * 1.65 + p.x * 0.11).sin())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flight::{Bird, Stick};

    #[test]
    fn pulses_travel_up_the_column_and_respect_darkness() {
        let mut land = Range::new(47);
        let foot = (0..25)
            .find_map(|i| land.anchor(vec2((i % 5 - 2) as f32, (i / 5 - 2) as f32), |_| true))
            .expect("a dry site");
        let axis = foot + land.lean(100.);
        let pos = point(axis, land.floor(axis) + 100.);
        let mut dark = land;
        dark.set_heat(0.);
        let mut low = 1f32;
        let mut high = 1f32;
        for t in 40..280 {
            let a = land.activity(foot, 100., t as f32);
            assert!((a - land.activity(foot, 300., t as f32 + 28.)).abs() < 1e-5);
            let lift = land.wind(pos, t as f32).y - dark.wind(pos, t as f32).y;
            assert!((lift - a * updraft(0., 100.)).abs() < 0.001);
            low = low.min(a);
            high = high.max(a);
        }
        assert!(low > 0. && low < 0.5 && high > 1.2 && high < 1.5);
        land.set_heat(0.);
        assert_eq!(land.activity(foot, 100., 80.), 0.);
    }

    #[test]
    fn cooling_weakens_the_column_without_moving_the_site() {
        let mut land = Range::new(47);
        let foot = (0..25)
            .find_map(|i| land.anchor(vec2((i % 5 - 2) as f32, (i / 5 - 2) as f32), |_| true))
            .expect("a dry site");
        let p = point(foot, land.floor(foot) + 30.);
        let noon = land.wind(p, 0.);
        land.set_heat(0.5);
        let late = land.wind(p, 0.);
        land.set_heat(0.);
        let night = land.wind(p, 0.);
        assert!(noon.y > late.y && late.y > night.y);
        assert!((late - noon.lerp(night, 0.5)).length() < 1e-5);
        assert_eq!(noon.xz(), night.xz());
    }

    #[test]
    fn mountain_wind_builds_aloft_but_leaves_the_launch_sheltered() {
        let mut land = Range::new(47);
        land.set_heat(0.);
        let start = land;
        let foot = Vec2::ZERO;
        let low = point(foot, land.floor(foot) + 3.);
        let high = low + Vec3::Y * 100.;
        for _ in 0..31 {
            land.weather(true, 1.);
        }
        assert!(land.wind(low, 0.).distance(start.wind(low, 0.)) < 0.001);
        assert!(land.wind(high, 0.).xz().length() > start.wind(high, 0.).xz().length());
        assert!(land.lean(100.).length() > start.lean(100.).length());
        for _ in 0..31 {
            land.weather(false, 1.);
        }
        assert!(land.wind(high, 0.).distance(start.wind(high, 0.)) < 0.001);
    }

    #[test]
    fn strong_flow_rises_on_broad_windward_faces_and_sinks_in_the_lee() {
        let mut land = Range::new(47);
        land.set_heat(0.);
        land.weather(true, 30.);
        let offset = WIND.normalize() * 62.;
        let mut faces = (false, false);
        for i in -80..=80 {
            let p = vec2(i as f32 * 25., 0.);
            let ground = land.floor(p);
            let rise = land.floor(p + offset) - land.floor(p - offset);
            if ground > 1. && rise.abs() > 40. {
                let air = land.wind(point(p, ground + 80.), 0.);
                assert!(air.y * rise > 0.);
                faces.0 |= rise > 0.;
                faces.1 |= rise < 0.;
            }
        }
        assert!(faces.0 && faces.1);
    }

    #[test]
    fn offshore_rock_turns_wind_without_adding_speed() {
        for seed in [0, 47, u32::MAX] {
            let land = Range::highlands(seed);
            let vale = land.vale.expect("highlands");
            let sail = vale.rookery_anchor() + vec2(104., 41.);
            let open = point(vale.gate + vec2(1200., 0.), 35.);
            let speed = land.wind(open, 0.).xz().length();
            let mut faces = (false, false);
            for i in -25..=25 {
                let p = sail + WIND.normalize() * (4. * i as f32);
                let bed = land.bed(p);
                let pos = point(p, bed.max(0.) + open.y);
                let air = land.wind(pos, 0.);
                let w = air.y - crate::ocean::wave_air(land, pos, bed, air.xz());
                assert!(point(air.xz(), w).length() <= speed + 0.001);
                let rise = land.relief(p + WIND * 5.) - land.relief(p - WIND * 5.);
                faces.0 |= rise > 30. && w > 2.;
                faces.1 |= rise < -30. && w < -2. && air.xz().length() < 0.9 * speed;
            }
            assert!(
                faces.0 && faces.1,
                "missing windward lift or lee at {sail:?}"
            );
        }
    }

    #[test]
    fn thermals_join_tiles_without_seams() {
        for seed in 0..4 {
            let mut land = Range::new(seed);
            land.weather(seed % 2 == 1, 30.);
            let at = |x: f32| {
                let p = vec2(x, 130. * seed as f32 - 200.);
                land.wind(point(p, land.floor(p) + 400.), 3.).y
            };
            let mut last = at(-1600.);
            for i in 1..12800 {
                let next = at(-1600. + i as f32 * 0.25);
                assert!((next - last).abs() < 0.1, "seed {seed} jumps at step {i}");
                last = next;
            }
        }
    }

    #[test]
    fn every_seed_offers_a_thermal_that_lifts_a_circling_hawk() {
        for seed in 0..9 {
            let land = Range::new(seed);
            let near = (0..25)
                .find_map(|i| land.anchor(vec2((i % 5 - 2) as f32, (i / 5 - 2) as f32), |_| true));
            let Some(foot) = near else {
                panic!("seed {seed} has no dry thermal near the start");
            };
            let axis = foot + land.lean(120.);
            let mut b = Bird::new(land);
            b.pos = point(axis, land.floor(axis) + 120.);
            b.v = land.wind(b.pos, 0.) + b.forward() * b.kind.trim();
            let start = b.pos.y;
            let circle = Stick {
                roll: 0.5,
                ..Stick::default()
            };
            for i in 0..960 {
                b.tick(land, i as f32 / 120., circle, 1. / 120.);
            }
            assert!(
                b.pos.y > start,
                "seed {seed} sinks circling without flapping"
            );
        }
    }
}
