//! Climate and plant cover, settled on the finished land.
//!
//! Rain comes from the Smith and Barstad linear model of air forced over the
//! terrain. Tree line and snow line are not constants: they are where the
//! growing season gets too cold and where snowfall outlasts melt. Each plant
//! form has its own tolerances, so zones blend and follow the land.

use crate::borrego_world::bake::{Grid, WORLD_SIZE, blurred, rows};
use crate::borrego_world::geology;
use crate::borrego_world::layered;
use seed::num::smoothstep;
use std::f32::consts::PI;

/// Per bake cell, four bytes per map.
pub struct Cover {
    /// Tree cover, shrub cover, herb cover, and `sqrt(depth / SOIL_RANGE)` of
    /// the loose ground over bedrock.
    pub plants: Vec<u8>,
    /// The two tree forms here (`first << 4 | second`), the first's share,
    /// moisture as `(ln M + 2) / 4.5`, and lasting snow.
    pub site: Vec<u8>,
    /// What desert ground lies on top: `sqrt(depth / SAND_RANGE)` of wind-blown
    /// sand, the bed of a dry wash, the clay of a dry lake, and desert pavement.
    pub ground: Vec<u8>,
    /// Unit vector the prevailing wind blows towards: the way dunes face.
    pub wind: [f32; 2],
}

/// Deepest wind-blown sand the ground map can record, in metres.
pub const SAND_RANGE: f32 = 20.0;

/// Deepest loose ground the cover map can record, in metres.
pub const SOIL_RANGE: f32 = 60.0;

const LAPSE: f32 = 0.0060;
const YEAR_RANGE_COAST: f32 = 6.0;
const YEAR_RANGE_INLAND: f32 = 8.0;
const RANGE_FETCH: f32 = 8_000.0;
/// Rain over the open sea around the island, mm a year: the showers that
/// fall with no hill to force them.
const BASE_RAIN: f32 = 520.0;
/// How much forced descent, in mm a year of the linear model's negative rain,
/// takes the open sea's showers down by a factor of e.
const LEE_DRYING: f32 = 2_600.0;
/// The least rain anywhere on the island, mm a year: the driest deserts on
/// a coast still get a few storms.
const DRIEST: f32 = 70.0;
/// What a mild climate's air could draw back from wet ground, mm a year.
const POTENTIAL_EVAPORATION: f32 = 750.0;
/// How much floods outgrow runoff as the climate dries: the exponent on the
/// runoff share that gives the flood share.
const FLASHINESS: f32 = 0.3;
/// How readily a catchment's ground and plants hand rain back to the air.
const FU_W: f32 = 2.6;
const WET_SECONDS: f32 = 900.0 * 3600.0;
const USABLE_RAIN: f32 = 0.6;
const WIND_SPEED: f32 = 12.0;
const UPLIFT_SENSITIVITY: f32 = 0.0106 * 0.75;
const MOIST_LAYER: f32 = 2_500.0;
const CLOUD_TIME: f32 = 1_000.0;
const FALL_TIME: f32 = 1_000.0;
const STABILITY: f32 = 0.005;
/// How much warmer the deepest rain shadow is, from air that sank down the
/// lee warming as it went (degrees).
const FOEHN_WARMING: f32 = 5.0;
/// How much wider the year swings under the clear skies of the deepest rain
/// shadow (degrees).
const CLEAR_SKY_RANGE: f32 = 5.0;
/// Water a spring gives the ground around it, mm a year.
const SPRING_WATER: f32 = 1_500.0;
/// The `ln` of the drainage area, m², over which a desert channel becomes a
/// wash of flood-laid sand and gravel.
const WASH_FLOW: (f32, f32) = (13.5, 15.5);
/// Half width of a wash draining a square kilometre, and of the widest, m.
const WASH_WIDTH: f32 = 14.0;
const WASH_WIDEST: f32 = 110.0;
/// How much sand bare desert wind can carry, and what share of what it
/// could still take a wash or dry lake gives it per cell (both in metres of
/// sand a cell, per unit of the bake's time).
const SAND_CAPACITY: f32 = 3.0;
const SAND_SUPPLY: f32 = 1.0;
/// How far around a basin the wind feels the land, in cells, and how far
/// below that land a basin must lie to be fully sheltered, metres.
const SHELTER_REACH: usize = 48;
const SHELTER_DEPTH: f32 = 120.0;
/// Share of the sand beyond what the wind can carry that falls in a cell.
const SAND_SETTLING: f32 = 0.15;
/// Metres of sand laid per metre the wind dropped: the ages it has blown.
const SAND_YEARS: f32 = 150.0;
/// Towards the sun at midday, as in the scene's light, with its height.
const SUN: [f32; 3] = [0.45, 0.70, 0.54];

#[derive(Clone, Copy, Default)]
struct Complex(f32, f32);

impl Complex {
    fn mul(self, o: Self) -> Self {
        Self(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
    fn div(self, o: Self) -> Self {
        let d = o.0 * o.0 + o.1 * o.1;
        Self(
            (self.0 * o.0 + self.1 * o.1) / d,
            (self.1 * o.0 - self.0 * o.1) / d,
        )
    }
}

/// In-place radix-2 FFT of a slice with a power-of-two length.
fn fft(a: &mut [Complex], twiddles: &[Complex]) {
    let n = a.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            a.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        for chunk in a.chunks_exact_mut(len) {
            let (low, high) = chunk.split_at_mut(len / 2);
            for ((u, v), w) in low
                .iter_mut()
                .zip(high)
                .zip(twiddles.iter().step_by(n / len))
            {
                let t = v.mul(*w);
                (*u, *v) = (Complex(u.0 + t.0, u.1 + t.1), Complex(u.0 - t.0, u.1 - t.1));
            }
        }
        len *= 2;
    }
}

fn transposed(a: &[Complex], n: usize) -> Vec<Complex> {
    let mut out = vec![Complex::default(); n * n];
    rows(&mut out, n, |z, row| {
        for (x, cell) in row.iter_mut().enumerate() {
            *cell = a.get(x * n + z).copied().unwrap_or_default();
        }
    });
    out
}

/// 2D FFT; the inverse is scaled, so a round trip gives back the input.
fn fft2(a: Vec<Complex>, n: usize, inverse: bool) -> Vec<Complex> {
    let sign = if inverse { 1.0 } else { -1.0 };
    let twiddles: Vec<Complex> = (0..n / 2)
        .map(|k| {
            let t = sign * 2.0 * PI * k as f32 / n as f32;
            Complex(t.cos(), t.sin())
        })
        .collect();
    let mut a = a;
    for _ in 0..2 {
        rows(&mut a, n, |_, row| fft(row, &twiddles));
        a = transposed(&a, n);
    }
    if inverse {
        let scale = 1.0 / (n * n) as f32;
        for v in &mut a {
            *v = Complex(v.0 * scale, v.1 * scale);
        }
    }
    a
}

/// Rain forced by the hills, mm a year, on an `m` grid of cell size `dx` from terrain averaged to
/// that grid, summed over three winds around the prevailing `wind` angle.
fn rainfall(terrain: &[f32], m: usize, dx: f32, wind: f32) -> Vec<f32> {
    let pad = m * 2;
    let offset = m / 2;
    let mut padded = vec![Complex::default(); pad * pad];
    for (z, row) in terrain.chunks_exact(m).enumerate() {
        let start = (z + offset) * pad + offset;
        if let Some(slots) = padded.get_mut(start..start + m) {
            for (slot, h) in slots.iter_mut().zip(row) {
                *slot = Complex(*h, 0.0);
            }
        }
    }
    let spectrum = fft2(padded, pad, false);
    let mut rain = vec![0.0f32; m * m];
    let frequency = |i: usize| {
        let f = if i <= pad / 2 {
            i as f32
        } else {
            i as f32 - pad as f32
        };
        2.0 * PI * f / (pad as f32 * dx)
    };
    for (turn, share) in [(0.0, 0.55), (0.61, 0.30), (-0.61, 0.15)] {
        let (u, v) = (
            WIND_SPEED * (wind + turn).cos(),
            WIND_SPEED * (wind + turn).sin(),
        );
        let mut filtered = spectrum.clone();
        rows(&mut filtered, pad, |j, row| {
            let l = frequency(j);
            for (i, c) in row.iter_mut().enumerate() {
                let k = frequency(i);
                let sigma = u * k + v * l;
                if sigma.abs() < 1e-9 {
                    *c = Complex::default();
                    continue;
                }
                let m2 =
                    (STABILITY * STABILITY - sigma * sigma) / (sigma * sigma) * (k * k + l * l);
                let airflow = if m2 >= 0.0 {
                    Complex(1.0, -sigma.signum() * m2.sqrt() * MOIST_LAYER)
                } else {
                    Complex(1.0 + (-m2).sqrt() * MOIST_LAYER, 0.0)
                };
                let delay = airflow
                    .mul(Complex(1.0, sigma * CLOUD_TIME))
                    .mul(Complex(1.0, sigma * FALL_TIME));
                *c = Complex(0.0, UPLIFT_SENSITIVITY * sigma).mul(*c).div(delay);
            }
        });
        let field = fft2(filtered, pad, true);
        for (z, row) in rain.chunks_exact_mut(m).enumerate() {
            let start = (z + offset) * pad + offset;
            for (r, c) in row
                .iter_mut()
                .zip(field.get(start..start + m).unwrap_or(&[]))
            {
                *r += share * c.0;
            }
        }
    }
    for r in &mut rain {
        *r *= WET_SECONDS;
    }
    rain
}

/// Annual rain from the open sea's showers and `forced`, the linear model's
/// rain from air forced up the hills. Air forced down the lee warms and dries,
/// and evaporates the cloud and rain it carries: the same model's negative
/// values, which take away the open sea's showers too.
fn year_of_rain(forced: f32) -> f32 {
    let open_sea = BASE_RAIN * (forced.min(0.0) / LEE_DRYING).exp();
    (open_sea + forced.max(0.0)).max(DRIEST)
}

/// The climate the land makes for itself: the year's rain on each cell, and
/// the prevailing wind it comes on.
pub struct Weather {
    /// Annual rain in mm, per cell of the land's grid.
    pub rain: Grid,
    /// Unit vector the prevailing wind blows towards, in x and z.
    pub wind: [f32; 2],
}

impl Weather {
    /// The share of a metre of rain's runoff that a cell sheds, at most all
    /// of it: what the ground and plants do not hand back to the air, by Fu's
    /// form of Budyko's curve. A desert sheds almost none. The rivers' cutting
    /// and their widths were measured on wet land, so wetter ground than that
    /// counts as wet, not as more.
    pub fn runoff(&self, i: usize) -> f32 {
        (shed(self.rain.index(i)) / shed(1_000.0)).min(1.0)
    }

    /// The share of a wet climate's floods a cell's rain makes. A desert's
    /// little runoff comes all at once in storms, so its floods are larger
    /// than its runoff alone would say.
    pub fn floods(&self, i: usize) -> f32 {
        self.runoff(i).powf(FLASHINESS)
    }

    /// How fully plants hold the ground here, 0 on bare desert to 1: roots
    /// that bind soil against floods and, with burrows, stir it into creep.
    pub fn plant_hold(&self, i: usize) -> f32 {
        smoothstep(150.0, 700.0, self.rain.index(i))
    }

    /// How much drier than the open sea's rain a cell is, 0 to 1: the
    /// strength of the rain shadow over it.
    pub fn drying(&self, i: usize) -> f32 {
        ((BASE_RAIN - self.rain.index(i)) / (BASE_RAIN - DRIEST)).clamp(0.0, 1.0)
    }
}

/// Metres a year a metre of rain runs off: the unit of `Weather::runoff`.
pub fn metre_runoff() -> f32 {
    shed(1_000.0) / 1_000.0
}

/// Runoff in mm a year from `rain` mm, with the evaporation a mild climate
/// could draw (Fu 1981, w = 2.6).
fn shed(rain: f32) -> f32 {
    let dryness = POTENTIAL_EVAPORATION / rain.max(1.0);
    let lost = 1.0 + dryness - (1.0 + dryness.powf(FU_W)).powf(1.0 / FU_W);
    rain * (1.0 - lost).max(0.0)
}

/// The weather over `height`, a land grid of any power-of-two size.
pub fn weather(height: &Grid, seed: u32) -> Weather {
    let n = height.size;
    let cell = WORLD_SIZE / n as f32;
    let wind = seed::unit(seed::cell(u64::from(seed), 5, 2, 0)) * 2.0 * PI;
    // Rain is worked out on a grid a quarter as fine, as fine as the airflow
    // needs, and spread back over the cells.
    let factor = 4;
    let m = n / factor;
    let mut terrain = vec![0.0f32; m * m];
    for (i, t) in terrain.iter_mut().enumerate() {
        let (cx, cz) = ((i % m) * factor, (i / m) * factor);
        let mut sum = 0.0;
        for b in 0..factor {
            for a in 0..factor {
                sum += height.at((cx + a) as i64, (cz + b) as i64).max(0.0);
            }
        }
        *t = sum / (factor * factor) as f32;
    }
    let coarse = Grid {
        size: m,
        data: rainfall(&terrain, m, cell * factor as f32, wind),
    };
    let mut rain = Grid::new(n);
    rows(&mut rain.data, n, |z, row| {
        for (x, r) in row.iter_mut().enumerate() {
            let (fx, fz) = (
                x as f32 / factor as f32 - 0.5,
                z as f32 / factor as f32 - 0.5,
            );
            let (rx, rz) = (fx.floor() as i64, fz.floor() as i64);
            let (tx, tz) = (fx - fx.floor(), fz - fz.floor());
            let top = coarse.at(rx, rz) * (1.0 - tx) + coarse.at(rx + 1, rz) * tx;
            let low = coarse.at(rx, rz + 1) * (1.0 - tx) + coarse.at(rx + 1, rz + 1) * tx;
            *r = year_of_rain(top * (1.0 - tz) + low * tz);
        }
    });
    Weather {
        rain,
        wind: [wind.cos(), wind.sin()],
    }
}

/// Distance to the nearest cell where `source` holds, in metres, by two sweeps.
fn distance(source: impl Fn(usize) -> bool, n: usize, cell: f32) -> Grid {
    let mut d = Grid::new(n);
    for i in 0..n * n {
        d.put(i, if source(i) { 0.0 } else { 1e9 });
    }
    let ni = n as i64;
    let sweep = |d: &mut Grid, x: i64, z: i64, sign: i64| {
        let near = d
            .at(x - sign, z)
            .min(d.at(x, z - sign))
            .min(d.at(x - sign, z - sign) + cell * 0.41)
            .min(d.at(x + sign, z - sign) + cell * 0.41);
        let here = d.at(x, z).min(near + cell);
        d.put((z * ni + x) as usize, here);
    };
    for z in 0..ni {
        for x in 0..ni {
            sweep(&mut d, x, z, 1);
        }
    }
    for z in (0..ni).rev() {
        for x in (0..ni).rev() {
            sweep(&mut d, x, z, -1);
        }
    }
    d
}

fn gauss(centre: f32, width: f32, x: f32) -> f32 {
    let d = (x - centre) / width;
    (-0.5 * d * d).exp()
}

/// The highest tree form id. Shrubs come after (see `plants::Form`).
pub const LAST_FORM: u8 = 8;

/// What each tree form tolerates: mean temperature and ln moisture, each as
/// a centre and a width, and whether it is a desert plant, which wants the dry
/// air of a rain shadow, where the forest's trees wilt. The order is the form
/// id `plants::Form` reads.
const FORMS: [(f32, f32, f32, f32, bool); 9] = [
    (9.5, 1.7, -0.2, 0.5, false),   // rounded evergreen
    (7.0, 2.0, 0.45, 0.55, false),  // tall beech dome
    (6.0, 3.0, -0.15, 0.65, false), // flat-topped pine
    (4.6, 1.5, 0.35, 0.7, false),   // spruce and fir spire
    (9.5, 1.7, -0.65, 0.35, false), // cypress column
    (12.0, 5.0, 0.3, 0.6, true),    // fan palm, at springs
    (12.0, 5.0, -0.45, 0.4, true),  // smoke tree and palo verde, in washes
    (12.0, 5.0, -0.95, 0.4, true),  // ocotillo, on rocky slopes
    (12.0, 5.0, -0.8, 0.4, true),   // cholla, on fans and flats
];
const PALM: usize = 5;
const WASH_TREE: usize = 6;
const OCOTILLO: usize = 7;
const CHOLLA: usize = 8;

/// What the bake leaves for the climate to settle on, per cell.
pub struct Terrain<'a> {
    pub height: &'a Grid,
    /// `ln` of the drainage area, m².
    pub flow: &'a Grid,
    /// Loose ground over bedrock, metres.
    pub sediment: &'a Grid,
    /// The bedrock id at the surface.
    pub rock: &'a [u8],
    /// Lakes the climate let dry out to clay.
    pub playa: &'a [bool],
    /// Groundwater forced up to the surface, 0 to 1.
    pub spring: &'a Grid,
}

/// Settles climate, soil and plants on the land.
pub fn settle(land: &Terrain, weather: &Weather, seed: u32) -> Cover {
    let Terrain {
        height,
        flow,
        sediment,
        rock,
        playa,
        spring,
    } = *land;
    let n = height.size;
    let cell = WORLD_SIZE / n as f32;
    let dice = |i: i32| seed::unit(seed::cell(u64::from(seed), 5, i, 0));
    let sea_level_mean = 6.6 + 0.8 * dice(1);

    let coast = distance(|i| height.index(i) <= 0.0, n, cell);

    let mut cells = vec![[0u8; 11]; n * n];
    rows(&mut cells, n, |z, row| {
        for (x, out) in row.iter_mut().enumerate() {
            let i = z * n + x;
            let h = height.index(i);
            if h <= 0.0 {
                continue;
            }
            let (xi, zi) = (x as i64, z as i64);
            let dx = (height.at(xi + 1, zi) - height.at(xi - 1, zi)) / (2.0 * cell);
            let dz = (height.at(xi, zi + 1) - height.at(xi, zi - 1)) / (2.0 * cell);
            let slope = (dx * dx + dz * dz).sqrt();
            let lift = (1.0 + slope * slope).sqrt();
            let sun = ((SUN[1] - dx * SUN[0] - dz * SUN[2]) / lift).max(0.0) / SUN[1];

            let wet_year = weather.rain.index(i);
            // Air that came down the lee warmed as it sank, and clear dry
            // skies let the summer sun bake and the winter nights freeze.
            let drying = weather.drying(i);
            let arid = smoothstep(0.35, 0.7, drying);

            // A sine-shaped year, in closed form: the growing season, the
            // warmth plants and melting snow feel, and how long it freezes.
            let shore = coast.index(i);
            let amp = YEAR_RANGE_COAST
                + (YEAR_RANGE_INLAND - YEAR_RANGE_COAST) * (1.0 - (-shore / RANGE_FETCH).exp())
                + CLEAR_SKY_RANGE * drying;
            let tm = sea_level_mean - LAPSE * h + 3.0 * (sun - 1.0) + FOEHN_WARMING * drying;
            let season = ((0.9 - tm) / amp).clamp(-1.0, 1.0).acos().max(1e-3);
            let days = 365.0 * season / PI;
            let warmth = tm + amp * season.sin() / season;
            let thaw = (-tm / amp).clamp(-1.0, 1.0).acos();
            let bio = (tm * thaw + amp * thaw.sin()) / PI;

            let snowfall = wet_year * (1.0 - thaw / PI);
            let melt = 4.0 * 365.0 * bio * (0.7 + 0.3 * sun);
            let snow = smoothstep(0.75, 1.25, snowfall / melt.max(1.0));

            // Soil: thin on steep ground, deeper on soft rock and in hollows.
            let id = rock.get(i).copied().unwrap_or(0) as u32;
            let lith = 0.8 + 0.25 * geology::erodibility(id).min(2.5);
            let wetness = flow.index(i) - cell.ln() - slope.max(0.002).ln();
            let soil =
                (1.1 * lith * (-slope / 0.45).exp() * (1.0 + 0.5 * smoothstep(8.0, 13.0, wetness)))
                    .min(2.5);
            let loose = sediment.index(i);
            // Scree holds no soil worth the name until the slope eases.
            let earth = soil + loose.min(3.0) * (1.0 - smoothstep(0.35, 0.6, slope));
            let depth = soil + loose;

            let fog = smoothstep(500.0, 800.0, h)
                * (1.0 - smoothstep(1200.0, 1500.0, h))
                * smoothstep(1100.0, 1700.0, wet_year);
            let demand = (58.93 * bio * (0.7 + 0.3 * sun)).max(120.0);
            // Soil keeps water for the dry season, but only what rain fills.
            let stored = (earth.min(2.5) * 140.0 * lith.min(1.2)).min(USABLE_RAIN * wet_year);
            let welling = spring.index(i);
            let moisture = (USABLE_RAIN * wet_year
                + stored
                + 250.0 * fog
                + 350.0 * smoothstep(9.0, 13.0, wetness)
                + SPRING_WATER * welling)
                / demand;
            let salt = (-shore / 200.0).exp();

            // Fires, storms and grazing open the forest in patches.
            let (wx, wz) = (x as f32 * cell, z as f32 * cell);
            // Woods keep to damp hollows longest, so clearings follow the land.
            let patch = layered(u64::from(seed), 61, 6, wx / 1500.0, wz / 1500.0);
            let open = smoothstep(-0.2, -0.04, patch + 0.14 * smoothstep(9.0, 13.0, wetness));
            let tree = smoothstep(5.8, 7.2, warmth)
                * smoothstep(70.0, 100.0, days)
                * smoothstep(0.03, 0.2, earth)
                * (1.0 - smoothstep(1.0, 1.4, slope))
                * smoothstep(0.45, 0.8, moisture)
                * (1.0 - smoothstep(0.25, 0.7, salt))
                * open;
            let shrub = smoothstep(3.8, 5.8, warmth)
                * smoothstep(0.04, 0.2, earth)
                * smoothstep(0.3, 0.6, moisture)
                * (1.0 - smoothstep(1.0, 1.3, slope))
                * (1.0 - 0.85 * tree)
                * (1.0 - 0.8 * smoothstep(7.0, 8.5, warmth) * smoothstep(0.7, 1.1, moisture));
            let herb = smoothstep(1.2, 3.2, warmth)
                * smoothstep(0.01, 0.1, earth)
                * (1.0 - smoothstep(1.1, 1.4, slope))
                * (1.0 - 0.5 * tree)
                * (1.0 - 0.5 * shrub);

            // The desert: what floods leave in washes and lakes leave dry, and
            // the plants that live far apart on what little water there is.
            let dry_lake = if playa.get(i).copied().unwrap_or(false) {
                1.0
            } else {
                0.0
            };
            // Where floods may lay a wash: dry ground that is not a dry lake.
            // `washes` widens it to the beds once every cell is known.
            let dry_ground = arid * (1.0 - dry_lake);
            // Old fan gravel the floods have left alone: wind takes the fine
            // grains and the stones settle into a varnished mosaic.
            let pavement = arid
                * arid
                * smoothstep(2.0, 6.0, loose)
                * smoothstep(0.01, 0.03, slope)
                * (1.0 - smoothstep(0.06, 0.12, slope))
                * (1.0 - smoothstep(WASH_FLOW.0 - 3.0, WASH_FLOW.0 - 1.0, flow.index(i)))
                * (1.0 - dry_lake);
            let runon = smoothstep(9.0, 13.0, wetness);
            let scrub = arid
                * (0.05 + 0.3 * runon + 0.9 * welling)
                * (1.0 - smoothstep(0.9, 1.3, slope))
                * (1.0 - dry_lake);
            let creosote = arid
                * 0.3
                * smoothstep(0.03, 0.3, earth)
                * (1.0 - smoothstep(0.8, 1.2, slope))
                * (1.0 - dry_lake);
            let tree = (tree * (1.0 - arid).powi(3)).max(scrub);
            let shrub = (shrub * (1.0 - arid).powi(3)).max(creosote);
            let herb = herb * (1.0 - 0.85 * arid) * (1.0 - dry_lake);

            let ln_m = moisture.max(0.05).ln();
            let (mut first, mut second) = ((0, 0.0f32), (0, 0.0f32));
            for (form, &(t, tw, w, ww, desert)) in FORMS.iter().enumerate() {
                // The forest's trees give out before the desert's plants take
                // over, so the two never share a basin.
                let air = if desert { arid } else { (1.0 - arid).powi(3) };
                let mut score = gauss(t, tw, tm) * gauss(w, ww, ln_m) * air;
                // Palms drink from water at the surface, and smoke trees
                // and palo verde from the floods that soak into washes.
                if form == PALM {
                    score *= welling;
                }
                if form == WASH_TREE {
                    score *= 0.2 + runon;
                }
                // Ocotillo roots in cracks of rocky slopes; cholla wants a
                // little soil between its joints.
                if form == OCOTILLO {
                    score *= 1.0 + 1.5 * (1.0 - smoothstep(0.2, 0.9, earth)) + slope;
                }
                if form == CHOLLA {
                    score *= smoothstep(0.02, 0.3, earth);
                }
                if form == 2 || form == 4 {
                    score *= 1.0 + 1.2 * (1.0 - smoothstep(0.2, 0.9, earth));
                }
                if form == 2 {
                    score *= 0.6 + 0.8 * smoothstep(0.95, 1.2, sun);
                }
                if score > first.1 {
                    second = first;
                    first = (form, score);
                } else if score > second.1 {
                    second = (form, score);
                }
            }
            let share = first.1 / (first.1 + second.1).max(1e-6);
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
            *out = [
                byte(tree),
                byte(shrub),
                byte(herb),
                byte((depth / SOIL_RANGE).sqrt()),
                ((first.0 << 4) | second.0) as u8,
                byte(share),
                byte((ln_m + 2.0) / 4.5),
                byte(snow),
                byte(dry_ground),
                byte(dry_lake),
                byte(pavement),
            ];
        }
    });
    // Rock, river lines and slopes change cell by cell, but roots, water and
    // drifts reach further than that, so cover must not show the grid.
    let channel = |index: usize| {
        let data = cells
            .iter()
            .map(|c| c.get(index).copied().unwrap_or(0) as f32)
            .collect();
        blurred(&Grid { size: n, data })
    };
    let (tree, shrub, herb) = (channel(0), channel(1), channel(2));
    let (moist, drift) = (channel(6), channel(7));
    let (dry_lake, pavement) = (channel(9), channel(10));
    let wash = blurred(&washes(flow, &cells));
    // Floods scour the beds of washes clear of shrubs and herbs.
    let scoured = |grid: &Grid| Grid {
        size: n,
        data: grid
            .data
            .iter()
            .zip(&wash.data)
            .map(|(v, w)| v * (1.0 - w / 255.0))
            .collect(),
    };
    let (shrub, herb) = (scoured(&shrub), scoured(&herb));
    let sand = blurred(&blown_sand(
        height, weather, &wash, &dry_lake, &tree, &shrub,
    ));
    let mut plants = Vec::with_capacity(n * n * 4);
    let mut site = Vec::with_capacity(n * n * 4);
    let mut ground = Vec::with_capacity(n * n * 4);
    for (i, cell) in cells.iter().enumerate() {
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
        ground.extend_from_slice(&[
            byte((sand.index(i) / SAND_RANGE).sqrt()),
            wash.index(i) as u8,
            dry_lake.index(i) as u8,
            pavement.index(i) as u8,
        ]);
        let (_, b) = cell.split_at(3);
        plants.extend_from_slice(&[
            tree.index(i) as u8,
            shrub.index(i) as u8,
            herb.index(i) as u8,
        ]);
        plants.extend_from_slice(b.get(..1).unwrap_or(&[0]));
        site.extend_from_slice(b.get(1..3).unwrap_or(&[0, 0]));
        site.extend_from_slice(&[moist.index(i) as u8, drift.index(i) as u8]);
    }
    Cover {
        plants,
        site,
        ground,
        wind: weather.wind,
    }
}

/// The mean of `grid` over a square `reach` cells out each way, by running
/// sums along rows and then columns.
fn box_mean(grid: &Grid, reach: usize) -> Grid {
    let n = grid.size;
    let pass = |source: &Grid, along_rows: bool| {
        let mut out = Grid::new(n);
        for line in 0..n {
            let at = |k: usize| {
                if along_rows {
                    line * n + k
                } else {
                    k * n + line
                }
            };
            let mut sum = 0.0f64;
            let mut count = 0usize;
            for k in 0..n + reach {
                if k < n {
                    sum += source.index(at(k)) as f64;
                    count += 1;
                }
                if k > 2 * reach {
                    sum -= source.index(at(k - 2 * reach - 1)) as f64;
                    count -= 1;
                }
                if k >= reach {
                    out.put(at(k - reach), (sum / count.max(1) as f64) as f32);
                }
            }
        }
        out
    };
    pass(&pass(grid, true), false)
}

/// Wash beds, in bytes: flood channels of the desert, as wide as their
/// floods spread them. `cells` carries each cell's dryness in byte 8.
fn washes(flow: &Grid, cells: &[[u8; 11]]) -> Grid {
    let n = flow.size;
    let cell = WORLD_SIZE / n as f32;
    let mut bed = Grid::new(n);
    for (i, c) in cells.iter().enumerate() {
        let dry = c.get(8).copied().unwrap_or(0) as f32;
        let channel = smoothstep(WASH_FLOW.0, WASH_FLOW.1, flow.index(i));
        if dry * channel < 1.0 {
            continue;
        }
        // Braided washes run wide and shallow: about ten times a perennial
        // river's width for the same catchment.
        let half = (WASH_WIDTH * (flow.index(i).exp() / 1.0e6).powf(0.4)).min(WASH_WIDEST);
        let r = (half / cell).ceil() as i64;
        let (x, z) = ((i % n) as i64, (i / n) as i64);
        for dz in -r..=r {
            for dx in -r..=r {
                let d = ((dx * dx + dz * dz) as f32).sqrt() * cell;
                let (bx, bz) = (x + dx, z + dz);
                if d > half + cell * 0.5 || bx < 0 || bz < 0 || bx >= n as i64 || bz >= n as i64 {
                    continue;
                }
                let j = bz as usize * n + bx as usize;
                let edge = 1.0 - smoothstep(half - cell * 0.5, half + cell * 0.5, d);
                bed.put(j, bed.index(j).max(dry * channel * edge));
            }
        }
    }
    bed
}

/// Wind-blown sand, metres deep. Floods leave sand in the washes and dry
/// lakes of the desert, and the wind carries it on as far as it can: it drops
/// what it cannot carry where plants trap it, where it has to climb, and in
/// the still air behind a drop, and builds dunes there. Cells are taken in
/// the order the wind reaches them, each carrying on what its upwind
/// neighbours sent. `wash`, `dry_lake`, `tree` and `shrub` are cover maps in
/// bytes.
fn blown_sand(
    height: &Grid,
    weather: &Weather,
    wash: &Grid,
    dry_lake: &Grid,
    tree: &Grid,
    shrub: &Grid,
) -> Grid {
    let n = height.size;
    let cell = WORLD_SIZE / n as f32;
    let [wx, wz] = weather.wind;
    let reach = |i: u32| (i as usize % n) as f32 * wx + (i as usize / n) as f32 * wz;
    let mut order: Vec<u32> = (0..(n * n) as u32).collect();
    order.sort_unstable_by(|a, b| reach(*a).total_cmp(&reach(*b)));
    let around = box_mean(height, SHELTER_REACH);
    let mut carried = vec![0.0f32; n * n];
    let mut done = vec![false; n * n];
    let mut sand = Grid::new(n);
    for &i in &order {
        let i = i as usize;
        let (x, z) = ((i % n) as i64, (i / n) as i64);
        if let Some(d) = done.get_mut(i) {
            *d = true;
        }
        let here = height.index(i);
        if here <= 0.0 {
            continue;
        }
        // What the cells one step upwind send on, in the share each covers.
        let (fx, fz) = (x as f32 - wx, z as f32 - wz);
        let (ux, uz) = (fx.floor() as i64, fz.floor() as i64);
        let (tx, tz) = (fx - fx.floor(), fz - fz.floor());
        let (mut flux, mut weight) = (0.0, 0.0);
        for (dx, dz, w) in [
            (0, 0, (1.0 - tx) * (1.0 - tz)),
            (1, 0, tx * (1.0 - tz)),
            (0, 1, (1.0 - tx) * tz),
            (1, 1, tx * tz),
        ] {
            let (cx, cz) = (ux + dx, uz + dz);
            if cx < 0 || cz < 0 || cx >= n as i64 || cz >= n as i64 {
                continue;
            }
            let j = cz as usize * n + cx as usize;
            if done.get(j).copied().unwrap_or(false) && j != i {
                flux += w * carried.get(j).copied().unwrap_or(0.0);
                weight += w;
            }
        }
        let mut flux = if weight > 1e-3 { flux / weight } else { 0.0 };
        let ahead = height.at(
            (x as f32 + wx).round() as i64,
            (z as f32 + wz).round() as i64,
        );
        let climb = (ahead - here) / cell;
        let bare = (1.0 - (tree.index(i) + 0.6 * shrub.index(i)) / 255.0).clamp(0.0, 1.0);
        // Wind slows in a basin, below the land around it.
        let sheltered = smoothstep(0.0, SHELTER_DEPTH, around.index(i) - here);
        let capacity = SAND_CAPACITY
            * weather.drying(i).powi(2)
            * bare
            * (1.0 - 0.8 * sheltered)
            * (1.0 - smoothstep(0.03, 0.2, climb))
            * (1.0 - 0.7 * smoothstep(0.05, 0.3, -climb));
        let source = (wash.index(i) + 0.6 * dry_lake.index(i)) / 255.0;
        flux += SAND_SUPPLY * source * (capacity - flux).max(0.0) / SAND_CAPACITY;
        let dropped = (flux - capacity).max(0.0) * SAND_SETTLING;
        flux -= dropped;
        sand.put(i, dropped * SAND_YEARS);
        if let Some(c) = carried.get_mut(i) {
            *c = flux;
        }
    }
    for value in &mut sand.data {
        *value = value.min(SAND_RANGE);
    }
    sand
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ridge across the wind: rain falls on the side the wind comes from
    /// and the far side lies in its shadow, where the desert's plants grow
    /// and the forest's trees do not.
    #[test]
    fn a_ridge_casts_a_rain_shadow_where_desert_grows() {
        let (n, seed) = (256, 7);
        let cell = WORLD_SIZE / n as f32;
        let [wx, wz] = weather(&Grid::new(n), seed).wind;
        let middle = n as f32 / 2.0;
        let mut height = Grid::new(n);
        for i in 0..n * n {
            let (x, z) = ((i % n) as f32 - middle, (i / n) as f32 - middle);
            let downwind = (x * wx + z * wz) * cell;
            height.put(i, 50.0 + 1_800.0 * (-(downwind / 4_000.0).powi(2)).exp());
        }
        let at = |metres: f32| {
            let x = (middle + wx * metres / cell) as usize;
            let z = (middle + wz * metres / cell) as usize;
            z * n + x
        };
        let (windward, lee) = (at(-7_000.0), at(9_000.0));
        let rain = weather(&height, seed);
        let (wet, dry) = (rain.rain.index(windward), rain.rain.index(lee));
        assert!(
            wet > 3.0 * dry && dry < 300.0,
            "{wet} mm windward, {dry} mm lee"
        );

        let flow = Grid {
            size: n,
            data: vec![(cell * cell).ln(); n * n],
        };
        let cover = settle(
            &Terrain {
                height: &height,
                flow: &flow,
                sediment: &Grid::new(n),
                rock: &vec![geology::SANDSTONE as u8; n * n],
                playa: &vec![false; n * n],
                spring: &Grid::new(n),
            },
            &rain,
            seed,
        );
        let form = |i: usize| cover.site.get(i * 4).copied().unwrap_or(0) >> 4;
        assert!(form(windward) < 5, "form {} windward", form(windward));
        assert!(
            (5..=LAST_FORM).contains(&form(lee)),
            "form {} in the lee",
            form(lee)
        );
    }
}
