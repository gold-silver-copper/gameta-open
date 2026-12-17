//! An arch is a row of convex rock slices. Corresponding edges of successive
//! octagons are parallel, so each connecting quad is a single support plane.
use crate::{canyon::center, plumage::Mesh, range::Range};
use glam::{Vec3, vec2, vec3};

pub const SITES: [f32; 2] = [-224., -1000.];
const END: i32 = 18;
const STEP: f32 = 6.;
pub(crate) const HALF_WIDTH: f32 = END as f32 * STEP;
pub(crate) const SEA: glam::Vec2 = vec2(408., -346.);
// Axis warp + half thickness + weathering <= 1.7 + 7.5 + 2.7.
const HALF_DEPTH: f32 = 12.;
// Includes the lean of the whole blade, joint offset and broken edges.
const WINDOW_DEPTH: f32 = 72.;
type Ring = [Vec3; 8];

#[derive(Clone, Copy)]
enum Profile {
    // Keep the original signed station as the procedural identity.
    Bridge(f32),
    Window,
}

#[derive(Clone, Copy)]
struct Site {
    profile: Profile,
    origin: Vec3,
}

fn world_z(land: Range, station: f32) -> f32 {
    station + if land.vale.is_some() { 896. } else { 0. }
}

// Axis excursion <= 48 m, rock half-width 108 m. Cull the whole bird
// before rotating its wings; a full span covers both tip sweep radii.
pub fn near(land: Range, a: Vec3, b: Vec3, span: f32) -> bool {
    if land.profile().is_some() {
        return false;
    }
    let width = HALF_WIDTH + 48. + span;
    land.canyon
        || Site::sea(land).is_some_and(|s| s.overlaps(a, b, span, HALF_DEPTH))
        || Site::window(land).is_some_and(|s| s.overlaps(a, b, span, WINDOW_DEPTH))
        || (land.vale.is_some()
            && a.x.min(b.x) <= 1442. + width
            && a.x.max(b.x) >= 1442. - width
            && SITES.into_iter().any(|station| {
                let z = world_z(land, station);
                a.z.min(b.z) <= z + HALF_DEPTH + span && a.z.max(b.z) >= z - HALF_DEPTH - span
            }))
}

impl Site {
    fn overlaps(self, a: Vec3, b: Vec3, span: f32, depth: f32) -> bool {
        let p = self.origin;
        a.x.min(b.x) <= p.x + HALF_WIDTH + span
            && a.x.max(b.x) >= p.x - HALF_WIDTH - span
            && a.z.min(b.z) <= p.z + depth + span
            && a.z.max(b.z) >= p.z - depth - span
    }

    fn window(land: Range) -> Option<Self> {
        Some(Self {
            profile: Profile::Window,
            origin: crate::range::point(land.vale?.window(), 210.),
        })
    }

    fn sea(land: Range) -> Option<Self> {
        Some(Self {
            profile: Profile::Bridge(SEA.y),
            origin: crate::range::point(land.vale?.gate + SEA, 0.),
        })
    }

    // Reject before evaluating the meander or generating any slices.
    fn sites(land: Range, min_z: f32, max_z: f32) -> impl Iterator<Item = Self> {
        let overlaps = move |z| min_z <= z + HALF_DEPTH && max_z >= z - HALF_DEPTH;
        SITES
            .into_iter()
            .filter(move |&s| overlaps(world_z(land, s)))
            .filter_map(move |s| Self::locate(land, s))
            .chain(Self::sea(land).filter(|site| overlaps(site.origin.z)))
            .chain(Self::window(land).filter(move |site| {
                min_z <= site.origin.z + WINDOW_DEPTH && max_z >= site.origin.z - WINDOW_DEPTH
            }))
    }

    fn locate(land: Range, station: f32) -> Option<Self> {
        let origin = if let Some(v) = land.vale {
            let z = world_z(land, station);
            vec3(v.gorge_axis(z), v.gorge_stage(z), z)
        } else if land.canyon {
            vec3(center(land, station), 0., station)
        } else {
            return None;
        };
        Some(Self {
            profile: Profile::Bridge(station),
            origin,
        })
    }

    fn ring(self, land: Range, i: i32) -> Ring {
        let p = self.origin;
        match self.profile {
            Profile::Bridge(z) => ring(land, p.x, z, i).map(|v| v + vec3(0., p.y, p.z - z)),
            Profile::Window => window(land, i).map(|v| p + v),
        }
    }

    fn intersects(self, lo: Vec3, hi: Vec3, radius: f32) -> bool {
        // Relative to stage: low >= -180, bridges <= 105+19+25+6+6,
        // window <= 318.
        // The offset planes can meet beyond either endpoint on steep
        // slices. X partition planes themselves remain vertical.
        let a = lo - self.origin;
        let b = hi - self.origin;
        let top = match self.profile {
            Profile::Bridge(_) => 170.,
            Profile::Window => 340.,
        };
        a.x <= HALF_WIDTH
            && b.x >= -HALF_WIDTH
            && a.y <= top + 24. * radius
            && b.y >= -180. - 24. * radius
    }
}

// A captured channel left a high window through an inclined sheet. Block
// falls followed two sets of diagonal joints, leaving a pointed soffit
// below a much older summit with a broken tooth on its eastern shoulder.
// Apply the same shear to every section: corresponding edges must stay
// parallel for the collision support planes to match BOTH triangles.
fn window(land: Range, i: i32) -> Ring {
    let x = i as f32 * STEP;
    let n = |k| land.scatter(vec2(i as f32, k));
    let tip = 9. + 12. * land.scatter(vec2(77., 83.));
    let d = (x - tip).abs();
    let low = (174. - 0.82 * d - 3.4 * (x.abs() - 34.).max(0.) - 9. * n(201.)).max(-64.);
    let edge = (x.abs() - 79.).max(0.);
    let west = 239. - (x + 51.).abs() * 0.59;
    let east = 318. - (x - 42.).abs() * 2.23;
    let broken = west.max(east) - 4.3 * edge - 23. * n(202.);
    // Three adjacent stations on the western shoulder share one unbroken
    // bed. Its flat top is a landing shelf over the former river channel.
    let high = if (x + 48.).abs() <= STEP {
        238. + 8. * land.scatter(vec2(77., 84.))
    } else {
        broken.max(low + 42.)
    };
    let axis = 0.14 * x + 7. * (n(203.) - 0.5);
    let back = axis - 16. - 5. * n(204.);
    let front = axis + 12. + 9. * n(205.);
    let brow = 5. + 6. * n(206.);
    let heel = 6. + 5. * n(207.);
    section(x, vec2(low, high), vec2(back, front), heel, brow)
        .map(|p| p + Vec3::Z * (0.121 * (p.y - 120.)))
}

fn ring(land: Range, x0: f32, z: f32, i: i32) -> Ring {
    let w = i as f32 * STEP;
    let n = |k| land.scatter(vec2(i as f32, z + k)).clamp(0., 1.);
    let phase = land.scatter(vec2(z, 71.)) * 6.;
    let second = z == -1000.;
    let t = (w + if second { 8. } else { -3. }) / 80.;
    let ellipse = (1. - t * t).max(0.).sqrt();
    let lip = if second { 105. } else { 92. };
    let low = if t.abs() < 1. {
        -16. + (lip + 16.) * ellipse + 2.2 * (w * 0.087 + phase).sin() + 2. * n(1.) - 1.
    } else {
        (-24. - (t.abs() - 1.) * 580.).max(-180.)
    };
    // A broken flight of resistant beds on one shoulder; a gradual dip on
    // the other. The upper outline is independent of the arch of the soffit.
    let shoulder = if second { -w } else { w };
    let beds = ((shoulder + 47.) / 18. + 0.35 * n(2.))
        .floor()
        .clamp(0., 5.);
    let high = lip + 19. + 5. * beds - 0.002 * (w - 9.).powi(2)
        + 6. * (phase + w * 0.108).sin()
        + 6. * n(3.);
    // The resistant crown is one broad bedding plane. A level perch
    // here keeps a landing bird's outer wing clear of the broken flanks.
    let crown = lip + 31. + 4. * phase.sin();
    let high = (crown + (high - crown) * ((w.abs() - 6.) / 18.).clamp(0., 1.)).max(low + 14.);
    let x = x0 + w;
    let axis = z + 1.7 * (phase + w * 0.058).sin();
    let back = axis - 7.5 - 2.7 * n(4.);
    let front = axis + 7.5 + 2.7 * n(5.);
    let heel = 1.8 + 1.7 * n(6.);
    let brow = 2.5 + 3.5 * n(7.);
    section(x, vec2(low, high), vec2(back, front), heel, brow)
}

fn section(x: f32, y: glam::Vec2, z: glam::Vec2, heel: f32, brow: f32) -> Ring {
    let (low, high) = (y.x, y.y);
    let (back, front) = (z.x, z.y);
    [
        vec3(x, low + heel, back),
        vec3(x, high - brow, back),
        vec3(x, high, back + brow),
        vec3(x, high, front - brow),
        vec3(x, high - brow, front),
        vec3(x, low + heel, front),
        vec3(x, low, front - heel),
        vec3(x, low, back + heel),
    ]
}

fn faces(l: Ring, r: Ring, mut f: impl FnMut(Vec3, Vec3, Vec3, Vec3, Vec3)) {
    let edges = |v: Ring| v.into_iter().zip(v.into_iter().cycle().skip(1));
    for ((a, b), (d, c)) in edges(l).zip(edges(r)) {
        f(a, b, c, d, (b - a).cross(d - a).normalize_or_zero());
    }
}

pub fn draw(mesh: &mut Mesh, land: Range) {
    for site in Site::sites(land, f32::NEG_INFINITY, f32::INFINITY) {
        let mut l = site.ring(land, -END);
        for i in -END..END {
            let r = site.ring(land, i + 1);
            faces(l, r, |a, b, c, d, n| {
                mesh.tri(a, b, c, n, 1.);
                mesh.tri(a, c, d, n, 1.);
            });
            if i == -END || i + 1 == END {
                let (v, n) = if i == -END {
                    (l, -Vec3::X)
                } else {
                    (r, Vec3::X)
                };
                let [pivot, rest @ ..] = &v;
                for pair in rest.windows(2) {
                    if let &[a, b] = pair {
                        if i == -END {
                            mesh.tri(*pivot, b, a, n, 1.);
                        } else {
                            mesh.tri(*pivot, a, b, n, 1.);
                        }
                    }
                }
            }
            l = r;
        }
    }
}

// Clip against radius-offset face planes. Internal end planes partition the
// solid but are not contact surfaces: do not snag a body leaving its slice.
#[derive(Clone, Copy)]
struct Span {
    enter: f32,
    leave: f32,
    normal: Vec3,
}

fn clip(l: Ring, r: Ring, i: i32, a: Vec3, delta: Vec3, radius: f32) -> Option<Span> {
    let (mut enter, mut leave) = (f32::NEG_INFINITY, 1_f32);
    let (mut entry, mut near) = (Vec3::ZERO, Vec3::ZERO);
    let mut closest = f32::NEG_INFINITY;
    let mut plane = |p: Vec3, n: Vec3, exposed: bool| {
        let d = n.dot(a - p) - radius;
        let v = n.dot(delta);
        if exposed && d > closest {
            (closest, near) = (d, n);
        }
        if v < 0. {
            let t = -d / v;
            if t > enter {
                (enter, entry) = (t, n);
            }
        } else if v > 0. {
            leave = leave.min(-d / v);
        } else if d > 0. {
            leave = f32::NEG_INFINITY;
        }
    };
    let [left, ..] = l;
    let [right, ..] = r;
    plane(left, -Vec3::X, i == -END);
    plane(right, Vec3::X, i + 1 == END);
    faces(l, r, |p, _, _, _, n| plane(p, n, true));
    if leave < 0. || enter > leave {
        return None;
    }
    Some(Span {
        enter,
        leave,
        normal: if enter <= 0. { near } else { entry },
    })
}

pub fn hit(land: Range, a: Vec3, b: Vec3, radius: f32) -> Option<(f32, Vec3)> {
    if land.profile().is_some() || (!land.canyon && land.vale.is_none()) {
        return None;
    }
    let radius = radius.max(0.);
    let lo = a.min(b) - Vec3::splat(radius);
    let hi = a.max(b) + Vec3::splat(radius);
    let mut best = None;
    for site in Site::sites(land, lo.z - radius, hi.z + radius) {
        if !site.intersects(lo, hi, radius) {
            continue;
        }
        let x = site.origin.x;
        let first = (((lo.x - x) / STEP).ceil() as i32)
            .saturating_sub(1)
            .max(-END);
        let last = (((hi.x - x) / STEP).floor() as i32).min(END - 1);
        if first > last {
            continue;
        }
        let mut l = site.ring(land, first);
        let delta = b - a;
        let empty = Span {
            enter: f32::INFINITY,
            leave: 0.,
            normal: Vec3::ZERO,
        };
        let mut spans = [empty; (2 * END) as usize];
        let mut count = 0;
        for i in first..=last {
            let r = site.ring(land, i + 1);
            if let Some(s) = clip(l, r, i, a, delta, radius)
                && let Some(slot) = spans.get_mut(count)
            {
                *slot = s;
                count += 1;
            }
            l = r;
        }
        // Escape the entire connected occupied interval, not just its first
        // wedge. A later, disconnected shoulder can still stop the sweep.
        let Some(spans) = spans.get_mut(..count) else {
            continue;
        };
        spans.sort_unstable_by(|s, t| s.enter.total_cmp(&t.enter));
        let mut exit = -1_f32;
        for s in spans {
            if s.enter <= 0. && delta != Vec3::ZERO && delta.dot(s.normal) >= 0. {
                exit = exit.max(s.leave);
                continue;
            }
            if s.enter > 0. && s.enter <= exit + 1e-6 {
                exit = exit.max(s.leave);
                continue;
            }
            let t = s.enter.max(0.);
            if best.is_none_or(|(old, _)| t < old) {
                best = Some((t, s.normal));
            }
            break;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falls_window_is_anchored_and_open_below_the_collision_mesh() {
        for seed in [0, 1, 47, u32::MAX] {
            let land = Range::highlands(seed);
            let site = Site::window(land).unwrap();
            for end in [-END, END] {
                for p in site.ring(land, end) {
                    assert!(land.bed(vec2(p.x, p.z)) > p.y);
                }
            }
            let mid = site.origin + Vec3::Y * 77.;
            for dx in [-15., 0., 15.] {
                let lane = mid + Vec3::X * dx;
                let leg = Vec3::Z * 73.;
                assert!(hit(land, lane - leg, lane + leg, 4.).is_none());
                for j in -73..=73 {
                    assert!(land.bed(vec2(lane.x, lane.z + j as f32)) < lane.y - 8.);
                }
            }
            for i in -END..END {
                let [_, _, a, ..] = site.ring(land, i);
                let [_, _, _, b, ..] = site.ring(land, i + 1);
                let top = (a + b) * 0.5;
                assert!(near(land, top, top, 0.));
                let (t, n) = hit(land, top + Vec3::Y, top - Vec3::Y, 0.).unwrap();
                assert!((t - 0.5).abs() < 0.001 && n.y > 0.);
            }
        }
    }

    #[test]
    fn sea_arch_has_a_deep_lane_and_buried_ends() {
        for seed in [0, 33, 47, u32::MAX] {
            let land = Range::highlands(seed);
            let site = Site::sea(land).unwrap();
            let center = land.vale.unwrap().gate + SEA;
            // Check the whole strip of metre triangles, not just a wet
            // centreline: the keel and both sides must clear the shoals.
            for dx in -9..=9 {
                for dz in -81..=81 {
                    let p = center.floor() + vec2(dx as f32, dz as f32);
                    let s = land.surface(p);
                    assert!(s.water_y - s.bed > 4. && land.marine(p) > 0.);
                }
            }
            for end in [-END, END] {
                for p in site.ring(land, end) {
                    assert!(land.bed(vec2(p.x, p.z)) > p.y);
                }
            }
        }
    }

    #[test]
    fn sea_arch_passes_low_and_stops_high_from_either_side() {
        for seed in [0, 33, 47, u32::MAX] {
            let land = Range::highlands(seed);
            let low = Site::sea(land).unwrap().origin + Vec3::Y * 6.;
            let sky = low + Vec3::Y * 200.;
            let (t, down) = hit(land, low, sky, 0.).unwrap();
            let (s, up) = hit(land, sky, low, 0.).unwrap();
            let roof = low.lerp(sky, t);
            let crown = sky.lerp(low, s);
            assert!(down.y < 0. && up.y > 0.99 && roof.y < crown.y);
            let mut bird = crate::flight::Bird::new(land);
            bird.pos = low;
            assert!(bird.support(land).wet());
            bird.pos = sky;
            assert!((bird.support(land).bed - crown.y).abs() < 0.001);
            // Crossing the same line through solid rock must pick the
            // approaching face, not the far face or an internal seam.
            for axis in [Vec3::Z, -Vec3::Z] {
                let run = axis * 80.;
                assert!(hit(land, low - run, low + run, 4.).is_none());
                let mid = roof.lerp(crown, 0.5);
                let (t, n) = hit(land, mid - run, mid + run, 1.).unwrap();
                assert!(t > 0. && t < 0.5 && n.dot(axis) < 0.);
            }
        }
    }

    #[test]
    fn elevated_spans_pass_both_ways_and_absorb_a_descent() {
        use crate::flight::{Bird, HZ, Stick};
        for seed in [0, 33, 47, u32::MAX] {
            let land = Range::highlands(seed);
            for station in SITES {
                let site = Site::locate(land, station).unwrap();
                let p = site.origin;
                let low = p + Vec3::Y * 40.;
                let (a, b) = (low - Vec3::Z * 40., low + Vec3::Z * 40.);
                assert!(hit(land, a, b, 2.).is_none());
                assert!(hit(land, b, a, 2.).is_none());
                let vale = land.vale.unwrap();
                for side in [-1., 1.] {
                    let bank = vec2(p.x + side * HALF_WIDTH, p.z);
                    assert!(land.bed(bank) > p.y + 135.);
                    assert!(vale.bare(bank + vec2(side * crate::range::BOUGH_REACH, 0.)));
                }
                let mut bird = Bird::new(land);
                bird.pos = low;
                assert!(bird.support(land).wet());
                let sky = low + Vec3::Y * 400.;
                let (t, n) = hit(land, sky, low, 0.).unwrap();
                let crown = sky.lerp(low, t);
                bird.pos = sky;
                assert!(n.y > 0.99 && (bird.support(land).bed - crown.y).abs() < 0.001);

                // Short descending casts, not just sky-to-river rays:
                // even the tallest translated shoulder must survive culling.
                for i in -END..END {
                    let [_, _, u, ..] = site.ring(land, i);
                    let [_, _, _, v, ..] = site.ring(land, i + 1);
                    let at = (u + v) * 0.5;
                    let (t, _) = hit(land, at + Vec3::Y, at - Vec3::Y, 0.).unwrap();
                    assert!((t - 0.5).abs() < 0.001);
                    assert!(near(land, at, at, 0.));
                }

                // A rising bird meets the underside, not the deck. A
                // sloping face can retain some upward tangential speed.
                let (t, _) = hit(land, low, sky, 0.).unwrap();
                let roof = low.lerp(sky, t);
                bird.pos = roof - Vec3::Y * 0.25;
                bird.v = Vec3::Y * 35.;
                assert!(bird.tick(land, 0., Stick::default(), 1. / HZ as f32));
                assert!(!bird.walking && bird.pos.y < roof.y && bird.fatigue > 0.);

                // Feet cross before the body or tips. A passive landing on
                // stationary rock must dissipate ground-frame energy.
                let mut bird = Bird::new(land);
                bird.pos = crown + Vec3::Y * 0.23;
                bird.v = Vec3::NEG_Y * 36.;
                let energy = |b: Bird| 9.81 * b.pos.y + 0.5 * b.v.length_squared();
                let before = energy(bird);
                assert!(bird.tick(land, 0., Stick::default(), 1. / HZ as f32));
                assert!(bird.walking && bird.clearance(land).abs() < 0.002);
                assert!(energy(bird) < before && bird.fatigue > 0.);
            }
        }
    }

    #[test]
    fn canyon_arch_sweep_law() {
        for seed in [0, 33, u32::MAX] {
            let land = Range::canyon(seed);
            for z in SITES {
                let x = center(land, z);
                let span = |w, y| (vec3(x + w, y, z + 80.), vec3(x + w, y, z - 80.));
                for w in [-35., 0., 35.] {
                    let (a, b) = span(w, 50.);
                    assert!(hit(land, a, b, 1.).is_none());
                }
                let (a, b) = span(0., 220.);
                assert!(hit(land, a, b, 2.).is_none());
                let foot = vec3(x, 50., z);
                let sky = vec3(x, 220., z);
                let (under, down) = hit(land, foot, sky, 0.).unwrap();
                let (over, up) = hit(land, sky, foot, 0.).unwrap();
                let ceiling = foot.lerp(sky, under).y;
                assert!(down.y < 0. && up.y > 0. && ceiling < sky.lerp(foot, over).y);
                if z == -224. {
                    assert!((86. ..=98.).contains(&ceiling));
                }
                let (a, b) = span(0., ceiling + 8.);
                let (t, n) = hit(land, a, b, 0.).unwrap();
                let (s, m) = hit(land, a, b, 1.).unwrap();
                assert!(0. < s && s < t && t < 1. && n.z > 0. && m.z > 0.);
                assert!((n.length() - 1.).abs() < 1e-4 && (m.length() - 1.).abs() < 1e-4);
                let inside = a.lerp(b, t) - n * 0.1;
                assert!(hit(land, inside, inside, 0.).is_some());
                assert!(hit(land, inside, a, 0.).is_none());
            }
        }
    }
}
