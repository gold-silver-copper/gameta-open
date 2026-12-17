//! Standing streamers: snow and seed shed by fixed places in the
//! world and carried by `Range::wind`. Only the window that decides which
//! places are worth simulating follows the bird; the places never do.
use super::{Kind, roll};
use crate::plumage::{Mesh, tint};
use crate::range::{Range, WIND, gust, point};
use glam::{IVec2, Vec2, Vec3, Vec3Swizzles, ivec2, vec2};

const SITES: usize = 16;
const PER_SITE: usize = 16;
/// Hard cap: 256 streaks, two triangles each, 1536 vertices a frame.
const PUFFS: usize = SITES * PER_SITE;
/// Each step refreshes one streak in 64: four wind samples at 120 Hz.
const STAGGER: usize = 64;
/// One candidate lip per world cell; a 9 x 9 window reaches about 1.4 km.
const CELL: f32 = 320.;
const WINDOW: i32 = 9;
const CELLS: i32 = WINDOW * WINDOW;
const SPAN: f32 = 24.;
const FAR: f32 = 1800.;

#[derive(Clone, Copy, PartialEq)]
struct Site {
    key: IVec2,
    at: Vec3,
    kind: Kind,
}

/// The most exposed convex crest in a cell that the wind climbs to reach:
/// a ridge, a shoulder or the sill of a gap. A pure function of the world.
fn lip(land: Range, cell: IVec2) -> Option<Site> {
    if land.ocean {
        return None;
    }
    let dir = WIND.normalize_or_zero() * SPAN;
    let c = cell.as_vec2();
    let mut best = None;
    let mut top = 2.5;
    for i in 0..6 {
        let k = c * 4. + vec2(i as f32, 0.);
        let p = (c + vec2(land.scatter(k), land.scatter(k + Vec2::Y))) * CELL;
        let (here, up) = (land.bed(p), land.bed(p - dir));
        let crest = here - 0.5 * (up + land.bed(p + dir));
        if crest > top && here > up {
            top = crest;
            best = Some((p, here));
        }
    }
    let (p, bed) = best?;
    if bed < 5. || land.surface(p).wet() {
        return None;
    }
    let kind = if !land.canyon && bed > 300. {
        Kind::Snow
    } else {
        Kind::Seed
    };
    let at = point(p, bed);
    Some(Site {
        key: cell,
        at,
        kind,
    })
}

// Fall speed, lifetime, launch speed.
fn habit(kind: Kind) -> (f32, f32, f32) {
    match kind {
        Kind::Snow => (0.35, 9., 0.6),
        Kind::Spray => (0.5, 6., 2.5),
        Kind::Seed | Kind::Insect => (0.25, 12., 0.4),
    }
}

#[derive(Clone, Copy, Default)]
struct Puff {
    pos: Vec3,
    vel: Vec3,
    wind: Vec3,
    age: f32,
    life: f32,
    kind: Kind,
}

pub struct Plumes {
    sites: [Option<Site>; SITES],
    puffs: Vec<Puff>,
    rng: u32,
    tick: usize,
    scan: i32,
}

impl Plumes {
    pub fn new(land: Range) -> Self {
        Self {
            sites: [None; SITES],
            puffs: vec![Puff::default(); PUFFS],
            rng: land.seed ^ 0x51ed_270b,
            tick: 0,
            scan: 0,
        }
    }
    /// Examine one cell. A nearer place displaces the
    /// farthest held one; streaks already aloft from it finish their drift.
    fn probe(&mut self, land: Range, focus: Vec2) {
        self.scan = (self.scan + 1) % CELLS;
        let key = (focus / CELL).floor().as_ivec2() + ivec2(self.scan % WINDOW, self.scan / WINDOW)
            - IVec2::splat(WINDOW / 2);
        if self.sites.iter().flatten().any(|s| s.key == key) {
            return;
        }
        let Some(new) = lip(land, key) else {
            return;
        };
        let rank =
            |s: &Option<Site>| s.map_or(f32::INFINITY, |s| s.at.xz().distance_squared(focus));
        let far = self
            .sites
            .iter_mut()
            .max_by(|a, b| rank(a).total_cmp(&rank(b)));
        if let Some(slot) = far
            && rank(slot) > 1.5 * rank(&Some(new))
        {
            *slot = Some(new);
        }
    }
    pub fn step(&mut self, land: Range, focus: Vec3, time: f32, dt: f32) {
        self.tick = (self.tick + 1) % STAGGER;
        if self.tick.is_multiple_of(2) {
            self.probe(land, focus.xz());
        }
        let (sites, rng, tick) = (&self.sites, &mut self.rng, self.tick);
        for (i, m) in self.puffs.iter_mut().enumerate() {
            if i % STAGGER == tick {
                let site = sites.get(i / PER_SITE).copied().flatten();
                if m.age < m.life {
                    m.wind = land.wind(m.pos, time);
                    if m.pos.y < land.floor(m.pos.xz()) + 0.1 {
                        // Settle and fade over a second instead of popping.
                        m.wind = Vec3::Y * habit(m.kind).0;
                        m.life = m.life.min(m.age + 1.);
                    }
                } else if let Some(s) = site
                    && s.at.distance_squared(focus) < FAR * FAR
                {
                    // Sheltered lips barely shed; exposed ones pulse with
                    // the same travelling gust that `Range::wind` carries.
                    let air = land.wind(s.at + Vec3::Y * 8., time);
                    // Small bursts of spindrift, brightest in lift. Sample
                    // above the surface layer, like the eagle's own wing.
                    let lift = land.wind(s.at + Vec3::Y * 35., time).y;
                    let keen = ((air.xz().length() - 1.) / 1.5).clamp(0., 1.)
                        * (0.68 + 0.32 * gust(s.at.xz(), time))
                        * (0.95 + 0.25 * lift.clamp(-2., 3.));
                    if roll(rng) < 0.5 * keen * keen {
                        let (_, life, launch) = habit(s.kind);
                        let off = vec2(roll(rng) - 0.5, roll(rng) - 0.5) * 5.;
                        *m = Puff {
                            pos: s.at + point(off, 1. + 6. * roll(rng)),
                            vel: air * 0.5 + Vec3::Y * (launch * roll(rng)),
                            wind: air,
                            age: 0.,
                            life: life * (0.6 + 0.4 * roll(rng)),
                            kind: s.kind,
                        };
                    }
                }
            }
            if m.age < m.life {
                m.age += dt;
                let carried = m.wind - Vec3::Y * habit(m.kind).0;
                m.vel += (carried - m.vel) * (1.5 * dt).min(1.);
                m.pos += m.vel * dt;
            }
        }
    }
    pub fn draw(&self, mesh: &mut Mesh, eye: Vec3, blend: f32) {
        for m in self.puffs.iter().filter(|m| m.age < m.life) {
            let p = m.pos - m.vel * ((1. - blend) / 120.);
            let to = p - eye;
            let dist = to.length();
            // Hold a little over a pixel out to the far sites; vanish at
            // the lens and at both ends of a streak's life.
            let fade = (m.age * 1.2).min(1.) * (m.life - m.age).min(1.);
            let near = ((dist - 2.) / 6.).clamp(0., 1.);
            let w = 0.052 * fade * near * (1. + 0.025 * dist.min(900.));
            if dist > FAR || w < 0.004 {
                continue;
            }
            let speed = m.vel.length();
            let along = m.vel / speed.max(0.01) * (w * (4. + 1.25 * speed.min(8.)));
            let side = along.cross(to).normalize_or(Vec3::X) * w;
            let c = tint(m.kind.traits().5);
            mesh.tri(p - along, p + side, p + along, c, 0.);
            mesh.tri(p - along, p + along, p - side, c * 0.9, 0.);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lips(land: Range) -> impl Iterator<Item = Site> {
        let cells = (-12..12).flat_map(|z| (-12..12).map(move |x| ivec2(x, z)));
        cells.filter_map(move |c| lip(land, c))
    }

    #[test]
    fn sites_belong_to_the_terrain_whichever_way_the_observer_arrives() {
        let land = Range::new(47);
        let known: Vec<Site> = lips(land).collect();
        assert!(!known.is_empty());
        for start in [Vec3::Y * 400., Vec3::new(700., 400., -500.)] {
            let mut plumes = Plumes::new(land);
            for i in 0..1200 {
                let at = start + Vec3::X * (0.12 * i as f32);
                plumes.step(land, at, i as f32 / 120., 1. / 120.);
            }
            assert!(plumes.sites.iter().flatten().all(|s| known.contains(s)));
            assert_eq!(plumes.puffs.len(), PUFFS);
        }
    }

    #[test]
    fn streamers_trail_downwind_of_fixed_sites_no_faster_than_the_air() {
        let land = Range::new(47);
        let site = lips(land).next().expect("a windward lip");
        let mut plumes = Plumes::new(land);
        for i in 0..3000 {
            plumes.step(land, site.at + Vec3::Y * 60., i as f32 / 120., 1. / 120.);
        }
        assert!(plumes.sites.contains(&Some(site)));
        let mut live = 0;
        for (i, m) in plumes.puffs.iter().enumerate() {
            if m.age < m.life {
                let owner = plumes.sites.get(i / PER_SITE).copied().flatten();
                let from = owner.expect("an owning site").at;
                let run = (m.pos - from).xz().dot(WIND.normalize());
                assert!(m.pos.is_finite() && run > -4. && run < 4. + 4.6 * m.age);
                live += 1;
            }
        }
        assert!(live > 0 && live * 6 <= 1536);
    }
}
