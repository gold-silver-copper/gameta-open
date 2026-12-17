//! Light that is not straight from the sun or a flame: a grid of probes
//! through the region, each of which has looked round itself once (rays
//! on the CPU, trace.rs) and remembers how much of the sky it sees (and
//! through what glass), which flames it sees, and sixteen places on the
//! stone round it. Whenever the sun moves, the GPU asks each of those
//! places whether the sun now reaches it (light.rs), and that is the
//! light that bounces: a nave fills with the colour that came through its
//! glass, a closed room has only its candles.

use super::pixel;
use super::trace::{Tracer, Tri};
use crate::world::{Drawn, Piece};
use glam::Vec3;
use gothic::stone::Light;
use gpu::pack::half;
use std::sync::Arc;

/// Rays a probe sends out.
pub const RAYS: usize = 16;
/// Metres between probes. The grid's corner is always a whole number of
/// these, so a probe that was there before the grid moved is in the same
/// place after, and sees the same.
pub const CELL: f32 = 4.0;
/// Probes along x, up, and along z: 256 m each way round the walker, 64 m up.
pub const DIMS: [u32; 3] = [64, 16, 64];
/// How far a probe looks for stone, and for open sky.
const REACH: f32 = 48.0;

/// What the probes are baked from: the parts of the world near the
/// grid, as they are drawn, and the flames. Owned, so it can go to
/// another thread.
pub struct Region {
    /// The grid's low corner.
    pub lo: Vec3,
    pub dims: [u32; 3],
    pub parts: Vec<Arc<Drawn>>,
    pub lights: Vec<Light>,
}

/// The probes of a region, as the GPU takes them.
pub struct Probes {
    /// The grid's low corner.
    pub lo: Vec3,
    /// Probes along x, up, along z.
    pub dims: [u32; 3],
    /// `RAYS + 2` sheets of `dims[0]` by `dims[2] * dims[1]` (level after
    /// level), four 16-bit floats a probe: for each ray, where it met
    /// stone, from the probe (and 1, or all 0 where it met none); then the
    /// sky each probe sees, coloured by the glass it sees it through (and
    /// how much, plain); then the light of the flames it sees.
    pub sheets: Vec<Vec<u16>>,
    /// How long the bake took, ms, and how many triangles it looked at.
    pub ms: f32,
    pub triangles: usize,
}

/// A flame's light `far` metres away, of a light that reaches `radius`
/// (the same in light.wgsl).
pub fn falloff(far: f32, radius: f32) -> f32 {
    let reach = (1.0 - far / radius.max(0.01)).max(0.0);
    reach * reach / (1.0 + far * far * 0.1)
}

/// The colour a window lets through, taken as a whole (glass.wgsl's
/// `pane` says whose colours a window has).
pub fn glass_tint(mat: [u8; 4], tint: [u8; 4]) -> Vec3 {
    // (Clear quarries let nearly all of it through.)
    if tint[..3] != [255; 3] {
        return Vec3::splat(0.8);
    }
    let (ground, accent) = pixel::scheme(mat[1]);
    let of = |ramp: u8| Vec3::from(pixel::linear(ramp * 8 + 5));
    (of(ground) * 2.0 + of(accent)) / 3.0 * 0.85 + Vec3::splat(0.04)
}

/// Every third way a probe looks is one of the `RAYS` whose place on the
/// stone it remembers; all of them look for the sky.
const SIGHTS: usize = RAYS * 3;
/// Daylight that comes in through glass counts for this much more than
/// its share of the sky, as the patch a window throws does (maps.wgsl): a
/// nave by day is lit by its windows before its candles.
const GLASS_GAIN: f32 = 2.5;

fn directions() -> [Vec3; SIGHTS] {
    std::array::from_fn(|i| {
        let y = 1.0 - (i as f32 + 0.5) * 2.0 / SIGHTS as f32;
        let turn = i as f32 * 2.399_963;
        let r = (1.0 - y * y).max(0.0).sqrt();
        Vec3::new(r * turn.cos(), y, r * turn.sin())
    })
}

/// What one probe found.
struct Seen {
    hits: [[f32; 4]; RAYS],
    sky: [f32; 4],
    flames: [f32; 4],
    /// Inside the stone: most of what it sees, it sees from behind.
    buried: bool,
}

fn look(tracer: &Tracer, lights: &[Light], at: Vec3, stack: &mut Vec<u32>) -> Seen {
    let mut seen = Seen {
        hits: [[0.0; 4]; RAYS],
        sky: [0.0; 4],
        flames: [0.0; 4],
        buried: false,
    };
    let (mut backs, mut sky, mut open) = (0, Vec3::ZERO, 0.0);
    for (i, dir) in directions().into_iter().enumerate() {
        let (mut from, mut tint, mut gone) = (at, Vec3::ONE, 0.0);
        // Through up to three panes of glass.
        for _ in 0..4 {
            match tracer.hit(from, dir, REACH - gone, stack) {
                // Out to the sky: straight up, or sideways through a
                // window or down a street (not down through ground that is not there).
                None if dir.y > -0.25 => {
                    if tint == Vec3::ONE {
                        open += 1.0;
                    } else {
                        sky += tint * GLASS_GAIN;
                    }
                }
                None => {}
                Some(h) => {
                    gone += h.far + 0.02;
                    if let Some(glass) = h.tint {
                        tint *= glass;
                        from = at + dir * gone;
                        continue;
                    }
                    if h.back {
                        backs += 1;
                    } else if let (0, Some(slot)) = (i % 3, seen.hits.get_mut(i / 3)) {
                        let p = dir * (gone - 0.12);
                        *slot = [p.x, p.y, p.z, 1.0];
                    }
                }
            }
            break;
        }
    }
    seen.buried = backs * 2 >= SIGHTS;
    // (Open ground sees the sky with the upper half of its ways: that is 1.)
    let whole = SIGHTS as f32 * 0.5;
    let open = (open / whole).min(1.0);
    let sky = (sky / whole).min(Vec3::splat(1.5)) + open;
    seen.sky = [sky.x, sky.y, sky.z, open];
    let mut flames = Vec3::ZERO;
    for l in lights {
        let to = l.pos - at;
        let far = to.length();
        if far >= l.radius || far < 1e-3 {
            continue;
        }
        let hidden = tracer
            .hit(at, to / far, far - 0.3, stack)
            .is_some_and(|h| h.tint.is_none());
        if !hidden {
            flames += l.colour * falloff(far, l.radius);
        }
    }
    seen.flames = [flames.x, flames.y, flames.z, 0.0];
    seen
}

/// The triangles of `pieces` of a part that come near the box `lo..hi`.
fn triangles<'a>(
    part: &'a Drawn,
    pieces: &'a [Piece],
    (lo, hi): (Vec3, Vec3),
    glass: bool,
) -> impl Iterator<Item = Tri> + 'a {
    pieces
        .iter()
        .filter(move |p| p.centre.distance(p.centre.clamp(lo, hi)) <= p.radius)
        .flat_map(move |p| {
            let indices = part
                .indices
                .get(p.indices.start as usize..p.indices.end as usize)
                .unwrap_or(&[]);
            indices.as_chunks::<3>().0.iter().filter_map(move |t| {
                let v = |i: u32| part.vertices.get((p.base + i as i32) as usize);
                let (a, b, c) = (v(t[0])?, v(t[1])?, v(t[2])?);
                // (What glows is light, not a body: it stops no ray.)
                if a.mat[0] == gothic::stone::mat::GLOW {
                    return None;
                }
                Some(Tri::new(
                    [a.pos.into(), b.pos.into(), c.pos.into()],
                    glass.then(|| glass_tint(a.mat, a.tint)),
                ))
            })
        })
}

/// `look` from each of `count` probes, in order, on this thread and those
/// the process's budget has free (shared with the town's workers, so the
/// bake and the raising together never take the frame's core); a look that
/// panicked is `None`, and the others keep their places.
fn looks<S: Send>(count: usize, look: impl Fn(usize, &mut Vec<u32>) -> S + Sync) -> Vec<Option<S>> {
    thread_local! {
        /// A thread's trace stack, kept between its looks.
        static STACK: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    let probes: Vec<usize> = (0..count).collect();
    work::par_map(&probes, &work::Budget::process(), |&i| {
        STACK.with(|stack| {
            let mut stack = stack.borrow_mut();
            stack.clear();
            look(i, &mut stack)
        })
    })
    .into_iter()
    .map(Result::ok)
    .collect()
}

/// Looks round from every probe of `region`. All on the CPU, on a few
/// threads of its own; nothing here touches the GPU, so it runs on a
/// thread of its own while the game goes on.
pub fn bake(region: &Region) -> Probes {
    let started = std::time::Instant::now();
    let dims = region.dims;
    let size = Vec3::new(dims[0] as f32, dims[1] as f32, dims[2] as f32) * CELL;
    let near = (
        region.lo - Vec3::splat(REACH),
        region.lo + size + Vec3::splat(REACH),
    );
    let tracer = Tracer::new(
        region
            .parts
            .iter()
            .flat_map(|part| {
                triangles(part, &part.stone, near, false).chain(triangles(
                    part,
                    &part.glass,
                    near,
                    true,
                ))
            })
            .collect(),
    );
    let cell = CELL;
    let [nx, ny, nz] = dims.map(|v| v as usize);
    let place = |i: usize| {
        let (x, z, y) = (i % nx, i / nx % nz, i / (nx * nz));
        region.lo + (Vec3::new(x as f32, y as f32, z as f32) + 0.5) * cell
    };
    let count = nx * ny * nz;
    let lights = region.lights.as_slice();
    let mut seen: Vec<Seen> = looks(count, |i, stack| look(&tracer, lights, place(i), stack))
        .into_iter()
        .map(|s| {
            // (A look that failed knows nothing: it is lit as one in the stone.)
            s.unwrap_or(Seen {
                hits: [[0.0; 4]; RAYS],
                sky: [0.0; 4],
                flames: [0.0; 4],
                buried: true,
            })
        })
        .collect();
    // A probe inside the stone knows nothing: it takes what the first
    // neighbour in the open knows (above it, beside it, below it), so walls
    // are lit from the air next to them.
    let step = [nx * nz, 1, nx, 0, 0, 0];
    let back = [0, 0, 0, 1, nx, nx * nz];
    for i in 0..seen.len() {
        if !seen.get(i).is_some_and(|s| s.buried) {
            continue;
        }
        let near = step.iter().zip(back).find_map(|(&up, down)| {
            let j = (i + up).checked_sub(down)?;
            let s = seen.get(j).filter(|s| !s.buried && j != i)?;
            let shift = place(j) - place(i);
            let mut hits = s.hits;
            for h in hits.iter_mut().filter(|h| h[3] > 0.0) {
                *h = [h[0] + shift.x, h[1] + shift.y, h[2] + shift.z, 1.0];
            }
            Some((hits, s.sky, s.flames))
        });
        if let (Some(s), Some((hits, sky, flames))) = (seen.get_mut(i), near) {
            (s.hits, s.sky, s.flames) = (hits, sky, flames);
        }
    }
    // (The grid's rows are x, then z within a level: already the sheets' order.)
    let halves = |of: &dyn Fn(&Seen) -> [f32; 4]| -> Vec<u16> {
        seen.iter().flat_map(|s| of(s).map(half)).collect()
    };
    let mut sheets: Vec<Vec<u16>> = (0..RAYS)
        .map(|r| halves(&|s| s.hits.get(r).copied().unwrap_or_default()))
        .collect();
    sheets.push(halves(&|s| s.sky));
    sheets.push(halves(&|s| s.flames));
    Probes {
        lo: region.lo,
        dims,
        sheets,
        ms: started.elapsed().as_secs_f32() * 1000.0,
        triangles: tracer.triangles(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gothic::stone::Builder;
    use gpu::pack::unhalf;

    /// A probe whose look fails is known to have failed, and every other
    /// probe keeps its own place in the grid.
    #[test]
    fn a_look_that_fails_misplaces_no_other_probe() {
        let count = 1000;
        let seen = looks(count, |i, _| {
            assert_ne!(i, 3, "a look that fails");
            i
        });
        assert_eq!(seen.len(), count, "a probe for every place");
        for (i, s) in seen.iter().enumerate() {
            let want = (i != 3).then_some(i);
            assert_eq!(*s, want, "probe {i} holds what was seen from {i}");
        }
    }

    /// A closed room on open ground, a candle in it: probes outside see
    /// the sky and no flame; a probe in the room sees no sky, sees the
    /// flame, and sees the room's own walls.
    #[test]
    fn a_closed_room_sees_its_candle_and_no_sky() {
        let mut b = Builder::default();
        let slab = |b: &mut Builder, lo: Vec3, hi: Vec3| {
            let base = [
                Vec3::new(lo.x, lo.y, lo.z),
                Vec3::new(hi.x, lo.y, lo.z),
                Vec3::new(hi.x, lo.y, hi.z),
                Vec3::new(lo.x, lo.y, hi.z),
            ];
            b.prism(&base, Vec3::Y * (hi.y - lo.y));
        };
        // Ground, then four walls and a roof round a room 8 m each way.
        slab(
            &mut b,
            Vec3::new(-40.0, -1.0, -40.0),
            Vec3::new(40.0, 0.0, 40.0),
        );
        slab(
            &mut b,
            Vec3::new(-5.0, 0.0, -5.0),
            Vec3::new(-4.0, 9.0, 5.0),
        );
        slab(&mut b, Vec3::new(4.0, 0.0, -5.0), Vec3::new(5.0, 9.0, 5.0));
        slab(
            &mut b,
            Vec3::new(-5.0, 0.0, -5.0),
            Vec3::new(5.0, 9.0, -4.0),
        );
        slab(&mut b, Vec3::new(-5.0, 0.0, 4.0), Vec3::new(5.0, 9.0, 5.0));
        slab(&mut b, Vec3::new(-5.0, 8.0, -5.0), Vec3::new(5.0, 9.0, 5.0));
        let lights = [Light {
            pos: Vec3::new(1.0, 1.5, 1.0),
            colour: Vec3::ONE,
            radius: 12.0,
        }];
        let (lo, hi) = (Vec3::new(-40.0, -1.0, -40.0), Vec3::new(40.0, 9.0, 40.0));
        let part = Drawn {
            stone: vec![Piece {
                indices: 0..b.stone.indices.len() as u32,
                base: 0,
                centre: (lo + hi) * 0.5,
                radius: (hi - lo).length() * 0.5,
            }],
            vertices: b.stone.vertices,
            indices: b.stone.indices,
            glass: Vec::new(),
            lo,
            hi,
        };
        let probes = bake(&Region {
            lo: Vec3::new(-40.0, 0.0, -40.0),
            dims: [20, 4, 20],
            parts: vec![Arc::new(part)],
            lights: lights.to_vec(),
        });
        assert_eq!(probes.sheets.len(), RAYS + 2);
        let at = |p: Vec3| {
            let c = ((p - probes.lo) / CELL).floor();
            (c.x + c.z * 20.0 + c.y * 400.0) as usize
        };
        let sheet = |r: usize, i: usize| -> [f32; 4] {
            let four = probes.sheets.get(r).and_then(|s| s.get(i * 4..i * 4 + 4));
            std::array::from_fn(|k| four.and_then(|f| f.get(k)).map_or(f32::NAN, |&h| unhalf(h)))
        };
        let (inside, outside) = (
            at(Vec3::new(-1.0, 2.0, -1.0)),
            at(Vec3::new(30.0, 2.0, 30.0)),
        );
        let (sky, flames) = (sheet(RAYS, inside), sheet(RAYS + 1, inside));
        assert_eq!(sky, [0.0; 4], "the room sees sky");
        assert!(flames[0] > 0.05, "the room sees no flame");
        assert_eq!(half(1.0), 0x3c00);
        assert_eq!(half(-2.0), 0xc000);
        assert_eq!(half(1e9), 0x7bff);
        let (sky, flames) = (sheet(RAYS, outside), sheet(RAYS + 1, outside));
        assert!(sky[3] > 0.8 && sky[0] == sky[3], "{sky:?}");
        assert_eq!(flames, [0.0; 4], "the flame shines through the wall");
        for r in 0..RAYS {
            let h = sheet(r, inside);
            assert!(h[3] > 0.0, "the room does not see its walls all round");
            assert!(
                h[0].abs() < 6.5 && h[1].abs() < 6.5 && h[2].abs() < 6.5,
                "{h:?}"
            );
        }
    }

    /// In the real town: a probe in the great church's nave sees little of
    /// the sky and sees the church's flames; one on the square before it
    /// sees most of the sky.
    #[test]
    fn the_nave_is_roofed_and_the_square_is_open() -> Result<(), String> {
        use crate::world::{World, raise};
        // The first world whose walker starts before a cathedral.
        let has_cathedral = |world: &World| {
            let start = world.start().unwrap_or_default().0;
            let tile = crate::land::tile_of(glam::Vec2::new(start.x, start.z));
            let plan = world.country.plan(tile);
            plan.stands
                .iter()
                .any(|s| s.kind == crate::kinds::Kind::Cathedral)
        };
        let mut world = (1..=8)
            .map(World::alone)
            .find(has_cathedral)
            .ok_or("no world of the first eight starts before a cathedral")?;
        let start = world.start().unwrap_or_default().0;
        let (mut lights, mut parts) = (Vec::new(), Vec::<Arc<Drawn>>::new());
        // (Again while what came asks for more: the insides of lots reaching near.)
        for _ in 0..4 {
            world.follow(start);
            let wanted: Vec<_> = world.wants().filter(|k| !k.far()).collect();
            for key in wanted {
                let raised = raise(&world.country, key);
                lights.extend(raised.lights.iter().copied());
                world.take(raised);
            }
            parts.extend(world.fresh.drain(..).map(|(_, d)| Arc::new(d)));
        }
        // The cathedral the walker starts before: the middle of its west
        // front, its floor, and the way along its nave.
        let tile = crate::land::tile_of(glam::Vec2::new(start.x, start.z));
        let stand = world
            .country
            .plan(tile)
            .stands
            .iter()
            .find(|s| s.kind == crate::kinds::Kind::Cathedral)
            .copied()
            .ok_or("no cathedral")?;
        let front = stand.at(stand.lot.size.x * 0.5, 0.0);
        let back = stand.axes().1;
        let floor = crate::country::ground_under(&world.country.land, &stand).0;
        let lo = (Vec3::new(front.x - 128.0, floor - 4.0, front.y - 128.0) / CELL).floor() * CELL;
        // The nearest the church's front (the light keeps 255).
        let near = |p: Vec3| p.distance(Vec3::new(front.x, floor, front.y));
        lights.sort_by(|a, b| near(a.pos).total_cmp(&near(b.pos)));
        lights.truncate(255);
        let probes = bake(&Region {
            lo,
            dims: DIMS,
            parts,
            lights,
        });
        eprintln!(
            "baked in {} ms from {} triangles",
            probes.ms, probes.triangles
        );
        let at = |p: Vec3| {
            let c = ((p - lo) / CELL).floor();
            (c.x + c.z * 64.0 + c.y * 4096.0) as usize * 4
        };
        let read = |sheet: usize, p: Vec3, k: usize| {
            probes
                .sheets
                .get(sheet)
                .and_then(|s| s.get(at(p) + k))
                .copied()
                .unwrap_or(0)
        };
        // (16-bit floats of numbers from 0 up order as their bits do.)
        let on = |x: f32| {
            let q = front + back * x;
            Vec3::new(q.x, floor + 6.0, q.y)
        };
        let (nave, square) = (on(30.0), on(-42.0));
        assert!(
            read(RAYS, nave, 3) < half(0.2),
            "the nave is open to the sky"
        );
        assert!(read(RAYS, square, 3) > half(0.6), "the square is roofed");
        assert!(
            read(RAYS + 1, nave, 0) > half(0.01),
            "the nave sees no flame"
        );
        Ok(())
    }
}
