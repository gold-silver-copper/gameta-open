use crate::drainage::Vale;
use crate::flight::{Bird, HZ, Kind, Stick};
use crate::range::{Perch, Range, TREE_CELL, point};
use glam::{Vec2, Vec3, Vec3Swizzles, vec2};
use std::f32::consts::TAU;

const REJECT: f32 = f32::NEG_INFINITY;

fn grid(p: Vec2, step: f32, r: i32) -> impl Iterator<Item = Vec2> {
    (-r..=r).flat_map(move |z| (-r..=r).map(move |x| p + step * vec2(x as f32, z as f32)))
}

fn best<T>(items: impl Iterator<Item = T>, score: impl Fn(T) -> f32) -> Option<(T, f32)>
where
    T: Copy,
{
    items
        .map(|p| (p, score(p)))
        .filter(|&(_, s)| s.is_finite())
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

fn footing(land: Range, p: Vec2) -> f32 {
    let h = land.bed(p);
    if h < 5. {
        return REJECT;
    }
    let (mut low, mut high) = (h, h);
    // Use the same metre vertices as the near terrain mesh, including diagonals.
    for q in grid(p, 1., 1).filter(|&q| q != p) {
        let y = land.bed(q);
        if (y - h).abs() > 0.48 * q.distance(p) {
            return REJECT;
        }
        low = low.min(y);
        high = high.max(y);
    }
    let relief = high - low;
    if relief > 0.75 {
        REJECT
    } else {
        h - 50. * relief
    }
}

fn corridor(land: Range, p: Vec2, h: f32, yaw: f32) -> f32 {
    let (s, c) = yaw.sin_cos();
    let (ahead, side) = (vec2(s, -c), vec2(c, s));
    // Leave room for the largest bird’s first wingbeats.
    let half = Kind::Eagle.span() * 0.5;
    for d in [2., 4., 6., 8., 10., 12., 16., 20., 24., 28.] {
        for w in [-half, 0., half] {
            if land.bed((p + ahead * d + side * w).round()) > h + 0.26 - 0.32 * (d - 2.) {
                return REJECT;
            }
        }
    }
    // A terrain-clear run can still start inside a crown. Reserve a
    // canopy-free lane for the camera, folded bird and first wingbeats.
    if h < 265. {
        let center = ((p + ahead * 4.) / TREE_CELL).floor();
        for tree in grid(center, 1., 3).filter_map(|cell| land.tree(cell)) {
            let offset = tree.base.xz() - p;
            let nearest = ahead * offset.dot(ahead).clamp(-4., 12.);
            if tree.base.y + tree.height >= h - 1.
                && offset.distance(nearest) < 0.28 * tree.height + half
            {
                return REJECT;
            }
        }
    }
    // Face into the wind when possible: a tailwind robs the first stroke of airspeed.
    let mut score = -100. * ahead.dot(crate::range::WIND);
    // At eye height even a small rise can hide the entire valley.
    for d in [1., 2.] {
        let lip = land.bed(p + ahead * d);
        score += (h - lip).clamp(-1., 0.55) * 175.;
    }
    for w in [-0.24, 0., 0.24] {
        let ray = ahead + side * w;
        let mut skyline = -1.;
        for d in [6., 12., 24., 48., 96., 192., 384., 768., 1536.] {
            let y = land.floor(p + ray * d);
            let incline = (y - h - 1.3) / d;
            // A nearer ridge hides any terrain below its apparent elevation.
            if d >= 48. && incline >= skyline {
                score += (h - y).clamp(0., 300.) * 0.019;
            }
            skyline = f32::max(skyline, incline);
            score -= (incline + 0.3).max(0.) * if d <= 48. { 42. } else { 12. };
        }
        for d in [8., 16., 32.] {
            score += (h - land.floor(p + ray * d)).clamp(-30., d) * 1.4;
        }
    }
    score
}

fn heading(land: Range, p: Vec2) -> Option<(f32, f32)> {
    let h = land.bed(p);
    best((0..24).map(|i| i as f32 * TAU / 24.), |yaw| {
        corridor(land, p, h, yaw)
    })
}

/// Find a dry summit shoulder and an outward heading, measured clockwise from -Z.
fn summit(land: Range) -> (Vec2, f32) {
    let mut peaks = [(Vec2::ZERO, REJECT); 12];
    // Keep one coarse contender per region so a single crest can't fill the shortlist.
    for center in grid(Vec2::ZERO, 480., 3) {
        if let Some(mut peak) = best(grid(center, 96., 2), |p| land.bed(p)) {
            for slot in &mut peaks {
                if peak.1 > slot.1 {
                    std::mem::swap(slot, &mut peak);
                }
            }
        }
    }
    let (mut result, mut score) = (None, REJECT);
    for (p, _) in peaks {
        let Some((crest, _)) = best(grid(p, 24., 2), |q| land.bed(q)) else {
            continue;
        };
        let Some((pad, _)) = best(grid(crest, 3., 12), |q| footing(land, q)) else {
            continue;
        };
        let Some((pad, ground)) = best(grid(pad, 1., 2), |q| footing(land, q)) else {
            continue;
        };
        if let Some((yaw, view)) = heading(land, pad)
            && ground + view > score
        {
            result = Some((pad, yaw));
            score = ground + view;
        }
    }
    // A wooded crest can hide the only open shoulder. Search adjacent
    // pads before giving up on elevation and using the valley shelf.
    if result.is_none() {
        for (peak, _) in peaks {
            for pad in grid(peak, 4., 18) {
                let ground = footing(land, pad);
                if ground.is_finite()
                    && let Some((yaw, view)) = heading(land, pad)
                    && ground + view > score
                {
                    result = Some((pad, yaw));
                    score = ground + view;
                }
            }
        }
    }
    // The terrain generator already guarantees a dry shelf at the origin.
    result.unwrap_or_else(|| {
        (
            Vec2::ZERO,
            heading(land, Vec2::ZERO).map_or(0., |(yaw, _)| yaw),
        )
    })
}

// Actual water surfaces and the generated elder, not the map labels or
// the airborne starts. A missing crown cannot count as a sighting.
fn water_target(land: Range, p: Vec2) -> Option<Vec3> {
    let s = land.surface(p);
    s.wet().then_some(point(p, s.water_y))
}

fn invitations(land: Range, vale: Vale) -> [Option<Vec3>; 4] {
    let water = |p| water_target(land, p);
    let crown = land.elder_cell.and_then(|cell| land.tree(cell));
    [
        water(vale.river(-448.)),
        crown.map(|tree| tree.base + Vec3::Y * tree.height),
        water(vale.river(0.)),
        water(vale.fork(213.)),
    ]
}

const HALF_VIEW: f32 = 0.68;

// Approximate resting eye. Resolve the lip at half metres, then the
// intervening shoulders every four metres on local (<1.28 km) rays.
fn sightline(land: Range, bird: Bird, target: Vec3) -> Option<f32> {
    let eye = bird.pos + Vec3::Y * (0.1 * bird.kind.span());
    let delta = target - eye;
    let distance = delta.xz().length();
    let ray = delta.xz().try_normalize()?;
    let ahead = bird.forward().xz();
    let angle = ahead.perp_dot(ray).atan2(ahead.dot(ray));
    if distance > 1280. || angle.abs() > HALF_VIEW || delta.y.atan2(distance).abs() > 0.52 {
        return None;
    }
    let mut d = 0.5;
    while d < distance {
        if land.floor(eye.xz() + ray * d) >= eye.y + delta.y * (d / distance) {
            return None;
        }
        d += if d < 8. { 0.5 } else { 4. };
    }
    Some(angle)
}

// Power the first 3/4 second, then watch the unassisted transition.
// A stall that clears before the end still disqualifies this heading.
const DEPARTURE_TICKS: u32 = 6 * HZ;

fn departure(land: Range, mut bird: Bird) -> Option<(Bird, f32)> {
    let dt = 1. / HZ as f32;
    let mut flying = 0;
    // Budget the stance separately. Only the initial, committed ground
    // stroke may touch the pad; still trial six full seconds in the air.
    for i in 1..=DEPARTURE_TICKS + HZ / 2 {
        let input = Stick {
            beat: flying < 3 * HZ / 4,
            ..Stick::default()
        };
        let elapsed = i as f32 * dt;
        let hit = bird.tick(land, land.sea_time + elapsed, input, dt);
        if flying == 0 && bird.push.is_some() && bird.walking && !bird.stalled {
            continue;
        }
        if hit || bird.stalled || bird.walking || bird.perch.is_some() {
            return None;
        }
        flying += 1;
        if flying == DEPARTURE_TICKS {
            return Some((bird, elapsed));
        }
    }
    None
}

// Hold a ground track by spending part of the horizontal airspeed on crosswind.
fn progress(speed: f32, ray: Vec2, wind: Vec2) -> Option<f32> {
    let along = speed * speed - ray.perp_dot(wind).powi(2);
    if along <= 0. {
        return None;
    }
    let ground = along.sqrt() + ray.dot(wind);
    (ground > 0.).then_some(ground)
}

// Reach the air above the invitation with room to turn, not a landing
// forecast. Pay for acceleration and a bank into the route; ignore surplus
// launch speed and positive lift. Keep downdrafts, shear and gusts.
fn glide(land: Range, (bird, mut elapsed): (Bird, f32), target: Vec3) -> Option<(f32, f32)> {
    let leg = target.xz() - bird.pos.xz();
    let ray = leg.try_normalize()?;
    let kind = bird.kind;
    let trim = kind.trim();
    let (profile, induced) = kind.polar();
    // Neutral trim, wings level: CD/CL = profile/CL + induced*CL.
    let slope = profile / 0.55 + induced * 0.55;
    let horizontal = trim / (1. + slope * slope).sqrt();
    let sink = horizontal * slope;
    let air = bird.v - land.wind(bird.pos, land.sea_time + elapsed);
    let deficit = (trim * trim - air.length_squared()).max(0.) / (2. * 9.81);
    let turn = air.xz().try_normalize()?.dot(ray).clamp(-1., 1.).acos();
    // Approximate 30 degree bank (rate g*tan(bank)/speed), charging
    // the entire turn as extra flight rather than assuming a free pivot.
    let turn_time = turn * trim / (9.81 * 0.577);
    let mut height = bird.pos.y - deficit - 1.34 * turn_time * sink;
    elapsed += turn_time;
    let half = ray.perp() * (0.5 * kind.span());
    let steps = (leg.length() / 8.).ceil() as u32;
    if !(1..=160).contains(&steps) {
        return None;
    }
    let step = leg / steps as f32;
    for i in 1..=steps {
        let p = bird.pos.xz() + step * i as f32;
        let wind = land.wind(point(p - step * 0.5, height), land.sea_time + elapsed);
        let dt = step.length() / progress(horizontal, ray, wind.xz())?;
        height -= (sink - wind.y.min(0.)) * dt;
        elapsed += dt;
        if elapsed > 180.
            || [p - half, p, p + half]
                .into_iter()
                .any(|q| height <= land.floor(q) + 2. * kind.span())
        {
            return None;
        }
    }
    let reserve = height - target.y;
    (reserve >= 12.).then_some((elapsed, reserve))
}

// Prefer a visible low route over any number of unreachable vistas.
// Two visibly separated bearings, one reachable, end the search.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
struct Outlook {
    launched: bool,
    low: bool,
    choice: bool,
}

fn outlook(land: Range, bird: Bird, targets: [Option<Vec3>; 4]) -> Outlook {
    let Some(flying) = departure(land, bird) else {
        return Outlook::default();
    };
    let mut left = f32::INFINITY;
    let mut right = REJECT;
    let mut low_left = f32::INFINITY;
    let mut low_right = REJECT;
    let mut choice = false;
    for target in targets.into_iter().flatten() {
        if let Some(angle) = sightline(land, bird, target) {
            left = left.min(angle);
            right = right.max(angle);
            if bird.pos.y - target.y >= 60. && glide(land, flying, target).is_some() {
                low_left = low_left.min(angle);
                low_right = low_right.max(angle);
            }
            choice = (right - low_left).max(low_right - left) >= 0.18;
            if choice {
                break;
            }
        }
    }
    Outlook {
        launched: true,
        low: low_left.is_finite(),
        choice,
    }
}

fn high_ridge(land: Range, vale: Vale) -> Bird {
    // The treeless crest and the elder's inbound gap both reference zero.
    // Follow the actual downhill aspect, allowing for drift over the lip.
    // Fit both northern landmarks in the survey cone. If the crown is
    // missing, frame the river instead (it still has to pass sightline).
    let targets = invitations(land, vale);
    let [_, crown, ..] = targets;
    let bearing = |p: Vec2| p.x.atan2(-p.y);
    let falls = bearing(vale.river(-448.));
    let grove = bearing(crown.map_or_else(|| vale.river(0.), |p| p.xz()));
    let middle = (falls + grove) * 0.5;
    let margin = (HALF_VIEW - 0.02 - (falls - grove).abs() * 0.5).max(0.);
    let downhill = bearing(-land.slope(Vec2::ZERO)) + crate::drainage::YAW;
    let preferred = middle + (downhill - middle).clamp(-margin, margin);
    let mut bird = grounded(land, Vec2::ZERO, preferred, Kind::Eagle);
    let mut best = Outlook::default();
    // Keep the preferred aspect on ties. Try the landmarks and then
    // fill gaps across the view if none of those launches is clean.
    let bearings = [preferred, middle, grove, falls];
    let gaps = [-1., 1., -0.5, 0.5].map(|side| middle + side * margin);
    for yaw in bearings.into_iter().chain(gaps) {
        let mut candidate = bird;
        candidate.yaw = yaw;
        let view = outlook(land, candidate, targets);
        if view > best {
            bird = candidate;
            best = view;
            if view.low && view.choice {
                break;
            }
        }
    }
    bird
}

// Each survey runs across a particular landform, not around a fixed spawn.
// The fine transects catch narrow treads on the red wall and cedar moraine.
#[derive(Clone, Copy)]
enum Shoulder {
    Headwater,
    Narrows,
    Canyon,
    Delta,
    Moraine,
}

impl Shoulder {
    fn survey(self, land: Range, v: Vale) -> Option<Bird> {
        let roll = land.scatter(vec2(443., 8.));
        let side = if roll < 0.5 { -1. } else { 1. };
        let target = match self {
            Self::Headwater => v.river(-1080. + 240. * roll),
            Self::Narrows => v.river(20. + 260. * roll),
            Self::Delta => v.river(v.gate.x - 850. + 210. * roll),
            Self::Moraine => v.river(-437.),
            Self::Canyon => {
                // Look along the channel, stopping short of the next arch.
                let z = 285. + side * 325.;
                vec2(v.gorge_axis(z), z)
            }
        };
        let target = water_target(land, target)?;
        let mut pads = Vec::new();
        for row in -14..=14 {
            let t = row as f32;
            let (start, step) = match self {
                Self::Headwater => (v.river(-825. + 24. * t) - Vec2::Y * 260., -Vec2::Y * 19.),
                Self::Narrows => (
                    v.river(705. + 21. * t) + Vec2::Y * side * 85.,
                    Vec2::Y * side * 8.,
                ),
                Self::Delta => (v.gate + vec2(-180., t * 26.), -Vec2::X * 10.),
                Self::Moraine => (v.lookout() + vec2(-16., t), Vec2::X),
                Self::Canyon => {
                    let z = 285. - side * 153. + t * 10.;
                    (vec2(v.gorge_axis(z) + 53., z), Vec2::X)
                }
            };
            for col in 0..32 {
                let p = (start + step * col as f32).round();
                let leg = target.xz() - p;
                let distance = leg.length();
                let h = land.bed(p);
                let drop = h - target.y;
                if drop < 60. || !(0.16..0.55).contains(&(drop / distance)) {
                    continue;
                }
                // Integer samples cost one vertex each. Require the foreground
                // to fall away faster than the line to the water before doing
                // the full eye ray, tree queries or any physics ticks.
                let ray = leg / distance;
                let margin = |d: f32| h - land.bed((p + ray * d).round()) - drop * d / distance;
                let near = margin(12.);
                if near < -0.4 || margin(48.) < 1. || margin(96.) < 1. {
                    continue;
                }
                let ground = footing(land, p);
                if !ground.is_finite() || land.surface(p).wet() {
                    continue;
                }
                let score = near.min(15.) + 0.04 * drop - 0.12 * (h - ground);
                pads.push((score, p, ray));
            }
        }
        pads.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        for (_, p, ray) in pads.into_iter().take(32) {
            // Keep the route in frame while turning into the breeze. On the
            // canyon tread this also sends the first stroke out over the cut.
            let ahead = (ray - crate::range::WIND * 0.1).normalize();
            let yaw = ahead.x.atan2(-ahead.y);
            let bird = grounded(land, p, yaw, Kind::Eagle);
            if sightline(land, bird, target).is_none() || !open_lane(land, bird) {
                continue;
            }
            // At most one six-second trial per landform. Move to another
            // drainage rather than repeatedly testing the same bad aspect.
            let flying = departure(land, bird)?;
            glide(land, flying, target)?;
            return Some(bird);
        }
        None
    }
}

fn open_lane(land: Range, bird: Bird) -> bool {
    let p = bird.pos.xz();
    let ahead = bird.forward().xz();
    let half = bird.kind.span() * 0.5;
    for d in [2., 4., 8., 16., 32.] {
        for w in [-half, 0., half] {
            let q = p + ahead * d + ahead.perp() * w;
            if land.floor(q) > bird.pos.y + 0.2 - 0.17 * d {
                return false;
            }
        }
    }
    // Vale trees can grow well above the old 265 m treeline. Include
    // overhanging boughs behind the chase boom as well as the first beat.
    let cell = (p / TREE_CELL).floor();
    for tree in grid(cell, 1., 5).filter_map(|c| land.tree(c)) {
        let offset = tree.base.xz() - p;
        let nearest = ahead * offset.dot(ahead).clamp(-8., 14.);
        let reach = crate::range::BOUGH_REACH.max(0.3 * tree.height);
        if tree.base.y + tree.height >= bird.pos.y - 2. && offset.distance(nearest) < reach + half {
            return false;
        }
    }
    true
}

pub fn perched(land: Range) -> Bird {
    let Some(vale) = land.vale else {
        let (p, yaw) = summit(land);
        return grounded(land, p, yaw, Kind::Eagle);
    };
    // Rank districts independently of altitude so the highest snowfield
    // doesn't win every seed. The old ridge remains a start in its own right.
    if land.scatter(vec2(443., 0.)) >= 0.16 {
        use Shoulder::*;
        let mut order = [Headwater, Narrows, Canyon, Delta, Moraine];
        order.sort_by_key(|s| land.scatter(vec2(443., 1. + *s as u8 as f32)).to_bits());
        if let Some(bird) = order.into_iter().find_map(|s| s.survey(land, vale)) {
            return bird;
        }
    }
    high_ridge(land, vale)
}

/// Survey real foraging plots, not a planted animal. Keep a clear lane
/// between the low listening spot and the meadow beyond it.
pub fn meadow(land: Range) -> crate::flight::Bird {
    let ahead = -crate::range::WIND.normalize();
    let yaw = ahead.x.atan2(-ahead.y);
    let sites = grid(Vec2::ZERO, 1., 22).filter_map(|cell| crate::wild::meadow_vole(land, cell));
    let choice = best(sites, |vole| {
        let pad = vole - ahead * 8.;
        let h = land.bed(pad);
        if !(1. ..220.).contains(&h) || land.slope(pad).length() > 0.16 {
            return REJECT;
        }
        let mut relief = 0_f32;
        for i in -2..=10 {
            let p = pad + ahead * (i as f32 * 2.);
            let y = land.bed(p);
            if y < 0.4 || y > h + 1.2 {
                return REJECT;
            }
            relief = relief.max((y - h).abs());
        }
        let center = (vole / TREE_CELL).floor();
        for tree in grid(center, 1., 3).filter_map(|cell| land.tree(cell)) {
            let d = tree.base.xz() - pad;
            if d.distance(ahead * d.dot(ahead).clamp(-4., 16.)) < 1. + 0.28 * tree.height {
                return REJECT;
            }
        }
        -relief - 0.002 * pad.length()
    });
    let pad = choice.map_or(Vec2::ZERO, |(vole, _)| vole - ahead * 8.);
    grounded(land, pad, yaw, Kind::Owl)
}

fn grounded(land: Range, p: Vec2, yaw: f32, kind: Kind) -> crate::flight::Bird {
    let mut b = crate::flight::Bird::new(land);
    b.kind = kind;
    b.pos = crate::range::point(p, b.kind.contact_height(&land.surface(p)));
    b.yaw = yaw;
    b.walking = true;
    b.fold = 1.;
    b.v = glam::Vec3::ZERO;
    b.speed = 0.;
    b
}

/// Start near the tip with the branch visible over one shoulder. Pick
/// the more open side so an immediate launch has room to clear the limb.
pub fn grove(land: Range) -> crate::flight::Bird {
    let mut b = crate::flight::Bird::new(land);
    b.kind = Kind::Jay;
    let mut candidates = practice(land, b)
        .into_iter()
        .chain(grid(Vec2::ZERO, 1., 80).filter_map(|cell| land.tree(cell)?.perch));
    candidates
        .find_map(|p| grove_start(land, b, p))
        .unwrap_or(b)
}

fn grove_start(land: Range, mut b: crate::flight::Bird, p: Perch) -> Option<crate::flight::Bird> {
    let axis = (p.tip - p.joint).xz().normalize_or_zero();
    b.pos = p.joint.lerp(p.tip, 0.78) + Vec3::Y * (p.radius + 0.133 * b.kind.span());
    let views = [-1., 1.].into_iter().flat_map(|side: f32| {
        [0.43, 0., -0.43].map(|bias| (axis.perp() * side - axis * bias).normalize_or_zero())
    });
    let open = |dir: Vec2| {
        let end = b.pos + crate::range::point(dir * 13., 3.);
        // Check the rising launch as well as the direct sight line. The
        // longer, faster eagle launch can meet a trunk over the first gap.
        if [end, end + Vec3::Y * 4.]
            .into_iter()
            .any(|q| crate::wood::hit(land, b.pos + Vec3::Y, q, 0.68).is_some())
        {
            return REJECT;
        }
        (end.y - land.floor(end.xz())).min(6.) - dir.dot(crate::range::WIND) - 3. * axis.dot(dir)
    };
    let (dir, _) = best(views, open)?;
    b.yaw = dir.x.atan2(-dir.y);
    b.walking = true;
    b.fold = 1.;
    b.v = Vec3::ZERO;
    b.speed = 0.;
    b.perch = Some(p);
    // A clear sightline above the arm can still hide wood at foot level.
    let mut eagle = b;
    eagle.kind = Kind::Eagle;
    eagle.pos.y = p.joint.y + p.radius + 0.133 * eagle.kind.span();
    (b.fits_perch(land, p) && eagle.fits_perch(land, p)).then_some(b)
}

pub fn eagle(land: Range) -> Bird {
    let mut b = grove(land);
    let p = b.perch.expect("surveyed grip");
    b.kind = Kind::Eagle;
    b.pos.y = p.joint.y + p.radius + 0.133 * b.kind.span();
    b
}

/// Prefer a broadside approach with room to leave the branch. This is
/// only a landmark for the log; any generated bough can catch a bird.
pub fn practice(land: Range, bird: crate::flight::Bird) -> Option<Perch> {
    let origin = bird.pos.xz();
    let forward = bird.forward().xz();
    let mut choice = None;
    let mut best = f32::INFINITY;
    for distance in [120., 300., 510., 780., 1120., 1510.] {
        // Sample the flanks too: the central sightline may run over open water.
        let cells = [0., -0.64, 0.64].into_iter().flat_map(|angle| {
            let ray = Vec2::from_angle(angle).rotate(forward);
            grid(((origin + ray * distance) / TREE_CELL).floor(), 1., 19)
        });
        for cell in cells {
            let Some(grip) = land.tree(cell).and_then(|t| t.perch) else {
                continue;
            };
            let top = grip.joint.lerp(grip.tip, 0.5) + Vec3::Y * grip.radius;
            let delta = top.xz() - origin;
            let approach = delta.normalize_or_zero();
            let axis = (grip.tip - grip.joint).xz().normalize_or_zero();
            if approach.dot(forward) < 0.65 || approach.dot(axis).abs() > 0.55 {
                continue;
            }
            let score = delta.length() + 2. * delta.perp_dot(forward).abs();
            if score >= best {
                continue;
            }
            if [-18., -12., -6., 6., 12., 18.]
                .into_iter()
                .all(|d| land.floor(top.xz() + approach * d) + 2. < top.y)
            {
                best = score;
                choice = Some(grip);
            }
        }
        if choice.is_some() {
            break;
        }
    }
    choice
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crosswind_costs_range_and_can_prevent_a_crossing() {
        let speed = Kind::Eagle.trim();
        let ground = |wind| progress(speed, Vec2::X, wind);
        assert!(ground(Vec2::Y * speed).is_none());
        assert!(ground(-Vec2::X * speed).is_none());
        let crab = ground(Vec2::Y * (0.6 * speed));
        assert!(crab.is_some_and(|v| (v - 0.8 * speed).abs() < 0.001));
        assert!(ground(Vec2::X).is_some_and(|v| v > speed));
    }

    #[test]
    fn high_ridge_varies_the_rock_and_keeps_both_landmarks_in_view() -> Result<(), &'static str> {
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(REJECT);
        for seed in 0..12 {
            let land = Range::highlands(seed);
            let bird = high_ridge(land, land.vale.ok_or("missing valley")?);
            let p = bird.pos.xz();
            assert!(bird.walking && footing(land, p).is_finite() && !bird.support(land).wet());
            assert!(bird.clearance(land).abs() < 0.001);
            let [falls, crown, ..] = invitations(land, land.vale.ok_or("missing valley")?);
            for target in [falls, crown] {
                let landmark = target.ok_or("missing landmark")?;
                assert!(sightline(land, bird, landmark).is_some(), "seed {seed}");
            }
            assert!(departure(land, bird).is_some(), "seed {seed}");
            // Fixed world transect, independent of camera angle and altitude.
            let drop = land.bed(p) - land.bed(p - Vec2::Y * 48.);
            let profile = Vec3::new(bird.pos.y, drop, bird.yaw);
            min = min.min(profile);
            max = max.max(profile);
        }
        let spread = max - min;
        assert!(spread.x > 35. && spread.y > 12. && spread.z > 0.25);
        Ok(())
    }

    #[test]
    fn default_perches_span_landforms_and_repeat_clean_departures() {
        let mut overlooks = Vec::<Vec2>::new();
        for seed in (0..8).chain(44..52) {
            let land = Range::highlands(seed);
            let bird = perched(land);
            let repeat = perched(Range::highlands(seed));
            assert_eq!(bird.pos, repeat.pos, "seed {seed}");
            assert_eq!(bird.yaw, repeat.yaw, "seed {seed}");
            assert!(bird.walking && !bird.support(land).wet(), "seed {seed}");
            assert!(bird.clearance(land).abs() < 0.001, "seed {seed}");
            assert!(departure(land, bird).is_some(), "seed {seed}");

            // Count only kilometre-scale moves, not new bearings or nearby ledges.
            let p = bird.pos.xz();
            if overlooks.iter().all(|q| p.distance(*q) >= 1000.) {
                overlooks.push(p);
            }
        }
        assert!(overlooks.len() >= 3, "separated overlooks: {overlooks:?}");
    }

    #[test]
    fn dry_footing_and_room_to_launch_in_each_habitat() {
        for seed in 0..6 {
            let land = Range::new(seed);
            let b = perched(land);
            assert!(b.walking && b.pos.y > 0. && b.clearance(land).abs() < 0.001);
            for kind in Kind::ALL {
                let mut bird = b;
                bird.kind = kind;
                bird.pos.y = kind.contact_height(&land.surface(bird.pos.xz()));
                let mut flying = 0;
                for i in 0..360 + HZ / 2 {
                    let input = Stick {
                        beat: flying < 90,
                        ..Stick::default()
                    };
                    bird.tick(land, i as f32 / 120., input, 1. / 120.);
                    if flying == 0 && bird.push.is_some() {
                        continue;
                    }
                    assert!(!bird.walking, "{kind:?} grounded on {seed} at {i}");
                    flying += 1;
                    if flying == 360 {
                        break;
                    }
                }
                assert_eq!(flying, 360);
                assert!(bird.clearance(land) > 1.);
            }
        }
    }
}
