//! One survey for the land, the moving air and the renderer. Sample the
//! actual still ground upwind, never trees or weather (which depend on us).
//! A direct-mapped cache per worker avoids locks and is bounded even over a
//! long flight. The GPU sees a moving window of the very same lattice.
use crate::{
    provinces::Province,
    range::{Range, WIND},
    west,
};
use glam::{FloatExt, IVec2, Vec2, Vec4, vec2, vec4};
use std::cell::RefCell;

pub const SIDE: u32 = 128;
const STEP: f32 = 384.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Climate {
    pub rain: f32,
    pub warmth: f32,
    pub stone: f32,
}

/// Moisture drops across a ridge, recovers over open water and rises
/// where wind is being forced uphill. Use the highest intervening barrier,
/// not the sum of all the slopes on the way to the site.
fn moisture(base: f32, ground: f32, upwind: [f32; 5]) -> f32 {
    let [near, ..] = upwind;
    let rise = ((ground - near) / 550.).clamp(-1., 1.);
    let mut barrier = 0_f32;
    let mut fetch = 0.;
    for (h, weight) in upwind.into_iter().zip([1., 0.92, 0.78, 0.63, 0.45]) {
        barrier = barrier.max((h - ground) * weight);
        if h <= 0. {
            fetch += weight * 0.065;
        }
    }
    (base + 0.24 * rise + fetch - 0.43 * barrier.smoothstep(60., 1050.)).clamp(0.035, 1.)
}

fn survey(r: Range, cell: IVec2) -> Vec4 {
    let p = cell.as_vec2() * STEP;
    let level = |q: Vec2| {
        let s = r.lattice(q.round());
        s.bed.max(s.water_y)
    };
    let upwind = [450., 980., 1900., 3550., 6600.].map(|d| level(p - WIND.normalize() * d));
    let base =
        0.32 + 0.43 * r.scatter(vec2(744., 15.)) + 0.46 * (r.noise(p * 0.000135 - 91.) - 0.5);
    let mut rain = moisture(base, level(p), upwind);
    let latitude = (0.51 + p.y / 81000. + 0.38 * (r.scatter(vec2(744., 22.)) - 0.5)).clamp(0., 1.);
    let mut heat = (latitude + 0.28 * (r.noise(p * 0.000083 + 15.) - 0.5)).clamp(0., 1.);
    if let Some(world) = r.profile() {
        rain = (rain + 0.87 * (world.moisture - base) + (r.noise(p * 0.00012 + 51.) - 0.5) * 0.44)
            .clamp(0.015, 1.);
        heat =
            (world.warmth + p.y / 79000. + 0.27 * (r.noise(p * 0.00012 - 33.) - 0.5)).clamp(0., 1.);
        return vec4(world.stone(r, p), rain, heat, 0.);
    }
    let island = Province::Islands.weight(p);
    let desert = Province::Labyrinth.weight(p);
    let polar = Province::Fjords.weight(p);
    rain = rain.lerp(0.95, island * 0.83).lerp(0.08, desert * 0.91);
    heat = heat.lerp(0.99, island).lerp(0.82, desert).lerp(0.22, polar);
    if let Some(c) = west::climate(r, p) {
        rain = rain.lerp(c.rain, c.influence * 0.79);
        heat = heat.lerp(c.warmth, c.influence);
    }
    let stone = r.vale.map_or(0., |v| v.crust.stone(r, p));
    vec4(stone, rain, heat, west::weight(p))
}

#[derive(Clone, Copy)]
struct Entry {
    generated: bool,
    seed: u32,
    cell: IVec2,
    value: Vec4,
}
thread_local! {
    static CACHE: RefCell<Vec<Option<Entry>>> = RefCell::new(vec![None; (SIDE * SIDE) as usize]);
}
fn sample(r: Range, cell: IVec2) -> Vec4 {
    let slot = |x: i32| (x as u32 % SIDE) as usize;
    let i = slot(cell.x) + SIDE as usize * slot(cell.y);
    CACHE
        .try_with(|cache| {
            let mut table = cache.try_borrow_mut().ok()?;
            let entry = table.get_mut(i)?;
            if let Some(e) = entry
                && e.seed == r.seed
                && e.generated == r.profile().is_some()
                && e.cell == cell
            {
                return Some(e.value);
            }
            let value = survey(r, cell);
            *entry = Some(Entry {
                seed: r.seed,
                generated: r.profile().is_some(),
                cell,
                value,
            });
            Some(value)
        })
        .ok()
        .flatten()
        .unwrap_or_else(|| survey(r, cell))
}

pub fn at(r: Range, p: Vec2) -> Option<Climate> {
    r.vale?;
    let q = p / STEP;
    let cell = q.floor().as_ivec2();
    let f = q - q.floor();
    let row = |y| sample(r, cell + y).lerp(sample(r, cell + y + IVec2::X), f.x);
    let v = row(IVec2::ZERO).lerp(row(IVec2::Y), f.y);
    Some(Climate {
        stone: v.x,
        rain: v.y,
        warmth: v.z,
    })
}

pub fn origin(eye: Vec2) -> IVec2 {
    (eye / (STEP * 4.)).round().as_ivec2() * 4 - IVec2::splat(SIDE as i32 / 2)
}

pub fn mapping(eye: Vec2) -> [f32; 4] {
    let min = origin(eye).as_vec2() * STEP;
    [min.x, min.y, STEP, SIDE as f32]
}

pub fn pixels(r: Range, origin: IVec2) -> Vec<u8> {
    let mut chart = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for i in 0..SIDE * SIDE {
        let cell = origin + IVec2::new((i % SIDE) as i32, (i / SIDE) as i32);
        chart.extend(sample(r, cell).to_array().map(|v| (255. * v).round() as u8));
    }
    chart
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upward_flow_wets_a_slope_and_upwind_barriers_dry_it() {
        let flat = moisture(0.58, 250., [250.; 5]);
        let lee = moisture(0.58, 250., [250., 1150., 560., 420., 90.]);
        let face = moisture(0.58, 250., [50.; 5]);
        let sea = moisture(0.58, 250., [0.; 5]);
        assert!(lee < flat && flat < face && face < sea);
    }

    #[test]
    fn cache_replacement_does_not_change_weather_or_cross_worlds() {
        let mut a = Range::highlands(47);
        let b = Range::highlands(179);
        for p in [
            vec2(150., -750.),
            vec2(-39200., -899.),
            vec2(20400., 12050.),
        ] {
            let first = at(a, p).unwrap();
            let shift = Vec2::splat(STEP * SIDE as f32);
            at(a, p + shift);
            at(b, p);
            a.sea_time += 102.;
            a.weather(true, 45.);
            assert_eq!(first, at(a, p).unwrap());
            assert_eq!(
                first,
                std::thread::spawn(move || at(a, p).unwrap())
                    .join()
                    .unwrap()
            );
        }
        assert!(at(Range::ocean(47), Vec2::ZERO).is_none());
    }

    #[test]
    fn moving_field_stays_aligned_with_ground_and_shader() {
        let r = Range::highlands(11);
        for eye in [vec2(-4000., 190.), vec2(355., -24.), vec2(19817., 12250.)] {
            let [x, z, step, n] = mapping(eye);
            let min = vec2(x, z);
            let chart = pixels(r, origin(eye));
            for dir in [Vec2::ZERO, Vec2::X, Vec2::NEG_Y, Vec2::NEG_X, Vec2::Y] {
                let cell = ((eye + dir * 22200. - min) / step).floor();
                assert!(cell.min_element() >= 0. && cell.max_element() < n - 1.);
                let p = min + cell * step;
                let c = at(r, p).unwrap();
                let offset = 4 * (cell.y * n + cell.x) as usize;
                for (v, channel) in [c.stone, c.rain, c.warmth]
                    .into_iter()
                    .zip(&chart[offset..])
                {
                    assert!((0. ..=1.).contains(&v));
                    assert!((v - f32::from(*channel) / 255.).abs() <= 0.002);
                }
            }
        }
    }
}
