//! The showcase shots, each a [`Shot`] written as data, and the searches
//! that find their places in a world.

use crate::sets::land::sky::Hour;
use crate::sets::land::world::Terrain;
use crate::sets::land::{Camera, Effect, Find, Kind, Land, Place, Prop, Shot, Weather, dice, v};
use glam::{Vec2, Vec3};

/// The broadest low dry ground near `near`: where the heights around a point spread least.
pub fn broadest(t: &Terrain, near: Vec2) -> Vec2 {
    // Candidate centres sit every 2 grid steps (1400 m) with a ±3 step (700 m) window.
    const HALF: i32 = 23;
    const SIDE: usize = (2 * HALF + 1) as usize;
    let mut grid = Vec::with_capacity(SIDE * SIDE);
    for gy in -HALF..=HALF {
        for gx in -HALF..=HALF {
            grid.push(t.raw(near.x + gx as f32 * 700.0, near.y + gy as f32 * 700.0));
        }
    }
    let mut best = (f32::MAX, near);
    for i in -10..=10 {
        for j in -10..=10 {
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for a in -3..=3 {
                let gx = (i * 2 + a + HALF) as usize;
                for b in -3..=3 {
                    let gy = (j * 2 + b + HALF) as usize;
                    let h = grid.get(gy * SIDE + gx).copied().unwrap_or(0.0);
                    lo = lo.min(h);
                    hi = hi.max(h);
                }
            }
            if lo > 15.0 && hi - lo < best.0 {
                best = (hi - lo, near + Vec2::new(i as f32, j as f32) * 1400.0);
            }
        }
    }
    best.1
}

/// A valley floor near `near`: dry, level, and as far under the hills a
/// mile and a half round it as can be found.
pub fn valley(t: &Terrain, near: Vec2) -> Vec2 {
    let mut best = (f32::MIN, near);
    for i in -8..=8 {
        for j in -8..=8 {
            let c = near + Vec2::new(i as f32, j as f32) * 1000.0;
            let h = t.raw(c.x, c.y);
            if h < 40.0 {
                continue;
            }
            let level = (0..4).all(|k| {
                let a = k as f32 * std::f32::consts::FRAC_PI_2;
                (t.raw(c.x + a.cos() * 160.0, c.y + a.sin() * 160.0) - h).abs() < 14.0
            });
            if !level {
                continue;
            }
            let ring: f32 = (0..12)
                .map(|k| {
                    let a = k as f32 / 12.0 * std::f32::consts::TAU;
                    t.raw(c.x + a.cos() * 1500.0, c.y + a.sin() * 1500.0)
                })
                .sum::<f32>()
                / 12.0;
            let depth = (ring - h).min(380.0);
            if depth > best.0 {
                best = (depth, c);
            }
        }
    }
    best.1
}

/// The valley town everything starts and ends in: seed 2, its church on
/// the valley floor, seen from the hills across.
pub fn valley_place() -> Place {
    Place {
        seed: 2,
        find: Find::Valley,
        relief: 0.75,
        town: Some((Vec2::ZERO, 11, 3)),
        snow: [0.0, 1400.0, 0.4],
        trees: 1.0,
        ..Place::default()
    }
}

/// The valley's two frames, wide and nearer (eye, at): 1939 cranes in
/// from one to the other, 1945 draws back the same way out.
const VALLEY_WIDE: (Vec3, Vec3) = (Vec3::new(-140.0, 150.0, -1500.0), Vec3::new(-30.0, 150.0, 0.0));
const VALLEY_NEAR: (Vec3, Vec3) = (Vec3::new(-70.0, 110.0, -1400.0), Vec3::new(0.0, 110.0, 0.0));

/// Summer 1939: the valley town at dusk, its windows coming on, the
/// camera craning slowly down out of the trees toward it.
pub fn valley_1939() -> Box<dyn crate::stage::Scene> {
    let shot = Shot {
        place: valley_place(),
        hour: Hour::Dusk,
        light: 0.35,
        weather: Weather { fog: Some(0.00006), haze: [0.00012, 2500.0], ..Weather::default() },
        props: vec![],
        effects: vec![Effect::Smoke { at: v(-60.0, 10.0, 40.0), size: 1.2 }, Effect::Smoke { at: v(90.0, 10.0, -50.0), size: 1.0 }],
        camera: Camera::new(VALLEY_WIDE.0, VALLEY_WIDE.1).to(VALLEY_NEAR.0, VALLEY_NEAR.1).fov(0.44).grounded(),
        exposure: 0.95,
        grade: [1.0, 0.0],
        ..Shot::default()
    };
    Box::new(Land::new(shot))
}

/// May 1945, the end: the same valley, grey and still, the camera
/// drawing slowly back and up and away.
pub fn valley_1945() -> Box<dyn crate::stage::Scene> {
    let shot = Shot {
        place: valley_place(),
        hour: Hour::Grey,
        light: 0.35,
        weather: Weather { storm: Some(0.0), fog: Some(0.00018), haze: [0.0003, 1500.0], wind: Some(Vec2::new(0.6, 0.2)) },
        props: vec![],
        effects: vec![
            Effect::Smoke { at: v(20.0, 0.0, 30.0), size: 5.0 },
            Effect::Smoke { at: v(-110.0, 0.0, 90.0), size: 3.5 },
            Effect::Smoke { at: v(120.0, 0.0, -40.0), size: 2.5 },
        ],
        camera: Camera::new(VALLEY_WIDE.0, VALLEY_WIDE.1).to(VALLEY_NEAR.0, VALLEY_NEAR.1).fov(0.44).grounded(),
        exposure: 1.0,
        grade: [0.35, 0.03],
        ..Shot::default()
    };
    Box::new(Land::new(shot))
}

/// Winter 1942: a vast snowfield in a blizzard, a column of men and carts
/// walking away; the camera low behind the last of them, so the column
/// leads the eye to the far white line.
pub fn ostfront() -> Box<dyn crate::stage::Scene> {
    let mut props = Vec::new();
    let mut back = 0.0f32;
    for i in 0..90u32 {
        let lane = if i % 2 == 0 { -0.9 } else { 0.9 } + (dice(i, 1) - 0.5) * 0.8;
        let path = vec![v(lane, 0.0, -60.0), v(lane + 6.0, 0.0, 600.0), v(lane - 20.0, 0.0, 1800.0), v(lane + 40.0, 0.0, 5000.0)];
        if i % 11 == 6 {
            back += 3.0;
            props.push(Prop::new(Kind::Cart, path.clone()).speed(0.9).start(260.0 - back).id(i));
            back += 5.0;
            continue;
        }
        back += 1.0 + dice(i, 2) * 1.6 + if dice(i, 3) > 0.75 { 3.0 } else { 0.0 };
        props.push(Prop::new(Kind::Man, path).speed(0.8 + dice(i, 4) * 0.12).start(260.0 - back).id(i));
    }
    // left by the way: a lorry and a tank, dead in the snow
    props.push(Prop::new(Kind::Truck, vec![v(12.0, -0.3, 30.0), v(13.0, -0.3, 35.0)]).tint(Vec3::splat(0.55)));
    props.push(Prop::new(Kind::Tank, vec![v(-16.0, -0.4, 180.0), v(-19.0, -0.4, 184.0)]).tint(Vec3::splat(0.5)));
    let shot = Shot {
        place: Place {
            seed: 5,
            facing: Vec2::new(0.6, -0.8),
            find: Find::Plain,
            relief: 0.7,
            plain: [3500.0, 11000.0],
            snow: [1.0, 0.0, 0.0],
            trees: 0.25,
            ..Place::default()
        },
        hour: Hour::Grey,
        light: 0.9,
        weather: Weather { storm: Some(0.7), fog: Some(0.0026), haze: [0.0008, 400.0], wind: Some(Vec2::new(7.0, 9.0)) },
        props,
        effects: vec![],
        camera: Camera::new(v(-9.0, 1.6, -95.0), v(4.0, 2.0, 900.0)).to(v(-6.0, 2.0, -80.0), v(8.0, 1.6, 1100.0)).fov(0.55).grounded(),
        exposure: 1.0,
        grade: [0.6, 0.0],
        ..Shot::default()
    };
    Box::new(Land::new(shot))
}

/// January 1945: people and carts on a snowy road coming toward us, the
/// camera rising slowly over them as they pass.
pub fn trek() -> Box<dyn crate::stage::Scene> {
    let mut props = Vec::new();
    let mut back = 0.0f32;
    for i in 0..60u32 {
        let lane = (dice(i, 1) - 0.5) * 3.0;
        let path = vec![v(lane + 30.0, 0.0, 1500.0), v(lane - 10.0, 0.0, 400.0), v(lane, 0.0, 60.0), v(lane + 4.0, 0.0, -200.0)];
        if i % 7 == 3 {
            back += 4.0;
            props.push(Prop::new(Kind::Cart, path).speed(0.75).start(1350.0 - back).id(i));
            back += 6.0;
            continue;
        }
        back += 1.2 + dice(i, 2) * 2.0 + if dice(i, 3) > 0.8 { 5.0 } else { 0.0 };
        props.push(Prop::new(Kind::Man, path).speed(0.7 + dice(i, 4) * 0.12).start(1350.0 - back).id(i + 1));
    }
    props.push(Prop::new(Kind::Cart, vec![v(-6.0, -0.2, 70.0), v(-6.5, -0.2, 72.0)]).tint(Vec3::splat(0.6)));
    let shot = Shot {
        place: Place {
            seed: 5,
            at: Vec2::new(9000.0, 4000.0),
            facing: Vec2::new(-0.6, 0.8),
            find: Find::Plain,
            relief: 0.8,
            plain: [2500.0, 9000.0],
            snow: [1.0, 0.0, 0.0],
            trees: 0.6,
            ..Place::default()
        },
        hour: Hour::Grey,
        light: 2.2,
        weather: Weather { storm: Some(0.3), fog: Some(0.0014), haze: [0.0005, 700.0], wind: Some(Vec2::new(-3.0, 2.0)) },
        props,
        effects: vec![Effect::Smoke { at: v(-900.0, 0.0, 2600.0), size: 12.0 }],
        camera: Camera::new(v(5.0, 1.6, 20.0), v(-2.0, 1.8, 200.0)).to(v(9.0, 9.0, -6.0), v(4.0, 0.0, 260.0)).fov(0.55).grounded(),
        exposure: 1.0,
        grade: [0.45, 0.02],
        ..Shot::default()
    };
    Box::new(Land::new(shot))
}

/// Night, 1943: the valley town burning, seen from the ridge; the bombers
/// cross the middle of the frame low over the fires, searchlights and flak.
pub fn town_burning() -> Box<dyn crate::stage::Scene> {
    let mut props = Vec::new();
    for i in 0..9u32 {
        let z = -700.0 + i as f32 * 110.0 + dice(i, 1) * 60.0;
        let y = 150.0 + dice(i, 2) * 80.0;
        props.push(Prop::new(Kind::Bomber, vec![v(-2600.0, y, z), v(2600.0, y + 30.0, z + 250.0)]).speed(62.0).start(2000.0 + dice(i, 3) * 200.0 - i as f32 * 140.0).id(i));
    }
    let mut effects = Vec::new();
    for i in 0..14u32 {
        let r = 30.0 + dice(i, 5) * 190.0;
        let a = dice(i, 6) * std::f32::consts::TAU;
        effects.push(Effect::Fire { at: v(a.cos() * r, 0.0, a.sin() * r), size: 10.0 + dice(i, 7) * 14.0 });
    }
    for (x, z, ax) in [(-420.0f32, -300.0f32, 0.3f32), (380.0, -200.0, -0.4), (-250.0, 380.0, 0.5), (450.0, 300.0, -0.2)] {
        effects.push(Effect::Searchlight { at: v(x, 0.0, z), aim: Vec3::new(ax, 1.6, -0.4), sweep: 0.5 });
        props.push(Prop::new(Kind::Searchlight, vec![v(x, 0.0, z), v(x, 0.0, z + 1.0)]));
    }
    effects.push(Effect::Flak { at: v(0.0, 420.0, -200.0), spread: Vec3::new(900.0, 140.0, 500.0), rate: 3.0 });
    let shot = Shot {
        place: valley_place(),
        hour: Hour::Night,
        light: 2.4,
        weather: Weather { fog: Some(0.0003), ..Weather::default() },
        props,
        effects,
        camera: Camera::new(v(-60.0, 40.0, -1700.0), v(0.0, 170.0, 0.0)).to(v(60.0, 30.0, -1520.0), v(30.0, 120.0, 0.0)).fov(0.62).grounded(),
        exposure: 1.3,
        grade: [0.9, 0.0],
        ..Shot::default()
    };
    Box::new(Land::new(shot))
}

/// May 1945, dawn: the valley town after the fire, smoke still standing;
/// people in the street below the camera clearing what is left.
pub fn ruins() -> Box<dyn crate::stage::Scene> {
    let mut props = Vec::new();
    for i in 0..16u32 {
        let x = -120.0 + dice(i, 1) * 240.0;
        let z = -330.0 + dice(i, 2) * 90.0;
        let dx = (dice(i, 3) - 0.5) * 8.0;
        props.push(Prop::new(Kind::Man, vec![v(x, 0.0, z), v(x + dx, 0.0, z + 3.0), v(x, 0.0, z + 6.0), v(x - dx, 0.0, z + 3.0), v(x, 0.0, z)]).speed(0.35 + dice(i, 4) * 0.2).start(dice(i, 5) * 10.0).id(i * 3 + 1));
    }
    props.push(Prop::new(Kind::Cart, vec![v(30.0, 0.0, -380.0), v(10.0, 0.0, -300.0), v(0.0, 0.0, -200.0)]).speed(0.5).id(40));
    props.push(Prop::new(Kind::Truck, vec![v(-70.0, -0.4, -260.0), v(-72.0, -0.4, -256.0)]).tint(Vec3::splat(0.4)));
    let mut effects = Vec::new();
    for i in 0..7u32 {
        let r = 30.0 + dice(i, 8) * 160.0;
        let a = dice(i, 9) * std::f32::consts::TAU;
        effects.push(Effect::Smoke { at: v(a.cos() * r, 0.0, a.sin() * r), size: 5.0 + dice(i, 10) * 8.0 });
    }
    effects.push(Effect::Fire { at: v(-40.0, 0.0, -150.0), size: 3.0 });
    let shot = Shot {
        place: Place { snow: [0.0, 1400.0, 0.8], trees: 0.5, ..valley_place() },
        hour: Hour::Dawn,
        light: 0.8,
        weather: Weather { fog: Some(0.0007), haze: [0.0008, 500.0], ..Weather::default() },
        props,
        effects,
        camera: Camera::new(v(-30.0, 2.2, -440.0), v(0.0, 30.0, 0.0)).to(v(20.0, 3.0, -410.0), v(10.0, 45.0, 0.0)).fov(0.6).grounded(),
        exposure: 1.0,
        grade: [0.5, 0.02],
        ..Shot::default()
    };
    Box::new(Land::new(shot))
}

fn fjord_place() -> Place {
    let g = Vec2::new(-0.866, 0.5);
    Place {
        seed: 3,
        at: Vec2::new(22200.0, -13800.0) - g * 1500.0,
        facing: g,
        find: Find::At,
        sea: Some(906.0),
        open_water: true,
        snow: [0.15, 260.0, 0.8],
        ..Place::default()
    }
}

/// April 1940, dawn over a long fjord: a destroyer close by, swinging
/// across the frame, bombers low over the water passing over the camera.
pub fn fjord_dawn() -> Box<dyn crate::stage::Scene> {
    let props = vec![
        Prop::new(Kind::Destroyer, vec![v(-160.0, 0.0, 150.0), v(-40.0, 0.0, 260.0), v(200.0, 0.0, 600.0), v(400.0, 0.0, 3000.0)]).speed(7.0).id(1),
        Prop::new(Kind::Destroyer, vec![v(150.0, 0.0, 950.0), v(190.0, 0.0, 3000.0)]).speed(5.0).id(2),
        Prop::new(Kind::Freighter, vec![v(-260.0, 0.0, 700.0), v(-250.0, 0.0, 1400.0)]).speed(1.0).id(3),
        Prop::new(Kind::Freighter, vec![v(230.0, 0.0, 1450.0), v(220.0, 0.0, 2400.0)]).speed(0.8).id(4),
        Prop::new(Kind::Twin, vec![v(-40.0, 30.0, -700.0), v(-10.0, 34.0, 400.0), v(120.0, 120.0, 5000.0)]).speed(70.0).start(0.0).id(5),
        Prop::new(Kind::Twin, vec![v(-5.0, 38.0, -760.0), v(25.0, 42.0, 340.0), v(165.0, 130.0, 4940.0)]).speed(70.0).start(-15.0).id(6),
        Prop::new(Kind::Twin, vec![v(-80.0, 36.0, -780.0), v(-50.0, 40.0, 320.0), v(80.0, 126.0, 4920.0)]).speed(70.0).start(-25.0).id(7),
        Prop::new(Kind::Fighter, vec![v(20.0, 60.0, -900.0), v(60.0, 70.0, 300.0), v(300.0, 220.0, 5000.0)]).speed(95.0).start(-120.0).id(8),
    ];
    let shot = Shot {
        place: fjord_place(),
        hour: Hour::Dawn,
        light: 0.35,
        weather: Weather { fog: Some(0.00016), ..Weather::default() },
        props,
        effects: vec![Effect::Smoke { at: v(230.0, 8.0, 1452.0), size: 5.0 }],
        camera: Camera::new(v(-60.0, 7.0, -30.0), v(-130.0, 10.0, 220.0)).to(v(-40.0, 12.0, 20.0), v(40.0, 16.0, 480.0)).fov(0.62),
        exposure: 1.0,
        grade: [0.9, 0.0],
        ..Shot::default()
    };
    Box::new(Land::new(shot))
}

/// 1943, a moonlit reservoir: heavy bombers skimming the water toward the
/// camera, flak reaching for them, and over it, low.
pub fn reservoir() -> Box<dyn crate::stage::Scene> {
    let mut props = Vec::new();
    for i in 0..3u32 {
        let x = -30.0 + i as f32 * 25.0;
        props.push(Prop::new(Kind::Bomber, vec![v(x - 60.0, 22.0, 3200.0), v(x, 20.0, 600.0), v(x + 10.0, 30.0, -400.0), v(x + 40.0, 160.0, -2000.0)]).speed(70.0).start(2700.0 - i as f32 * 300.0).id(i));
    }
    // the dam wall across the far end, its towers against the hills
    let mut dam = Prop::new(Kind::Extra(crate::sets::land::extras::DAM), vec![v(0.0, 0.0, 1300.0), v(0.0, 0.0, 1301.0)]);
    dam.ground = false;
    props.push(dam);
    let shot = Shot {
        place: Place { facing: Vec2::new(0.866, -0.5), snow: [0.0, 600.0, 0.6], ..fjord_place() },
        hour: Hour::Night,
        light: 0.3,
        weather: Weather { fog: Some(0.00012), ..Weather::default() },
        props,
        effects: vec![
            Effect::Flak { at: v(0.0, 60.0, 900.0), spread: Vec3::new(400.0, 40.0, 500.0), rate: 2.5 },
            Effect::Searchlight { at: v(-500.0, 0.0, 1500.0), aim: Vec3::new(0.4, 0.5, -0.6), sweep: 0.35 },
            Effect::Searchlight { at: v(450.0, 0.0, 1300.0), aim: Vec3::new(-0.4, 0.6, -0.5), sweep: 0.3 },
        ],
        camera: Camera::new(v(10.0, 5.0, -60.0), v(0.0, 18.0, 1000.0)).to(v(-5.0, 6.0, -90.0), v(0.0, 30.0, 400.0)).fov(0.6),
        exposure: 1.4,
        grade: [0.75, 0.0],
        ..Shot::default()
    };
    Box::new(Land::new(shot))
}

/// Summer 1941, dusk on the open plain: a tank huge beside the camera,
/// tracked at its side near track height, the wedge spread out ahead and
/// beyond it, the far hills burning.
pub fn steppe_armour() -> Box<dyn crate::stage::Scene> {
    let mut props = Vec::new();
    let wedge = [(0.0f32, 0.0f32), (40.0, 45.0), (75.0, 100.0), (25.0, 140.0), (120.0, 160.0), (70.0, 230.0), (170.0, 250.0), (130.0, 330.0), (230.0, 360.0)];
    for (i, (x, z)) in wedge.into_iter().enumerate() {
        let i = i as u32;
        let wob = if i == 0 { 0.0 } else { (dice(i, 1) - 0.5) * 20.0 };
        props.push(Prop::new(Kind::Tank, vec![v(x, 0.0, z), v(x + wob, 0.0, z + 900.0), v(x - wob, 0.0, z + 4000.0)]).speed(4.6).dust(1.0).id(i));
    }
    for (i, (x, z, k)) in [(70.0f32, -60.0f32, Kind::Halftrack), (130.0, -40.0, Kind::Halftrack), (100.0, -110.0, Kind::Truck), (160.0, -130.0, Kind::Truck)].into_iter().enumerate() {
        let i = i as u32 + 10;
        props.push(Prop::new(k, vec![v(x, 0.0, z), v(x, 0.0, z + 4000.0)]).speed(4.6).dust(0.8).id(i));
    }
    let shot = Shot {
        place: Place {
            seed: 6,
            facing: Vec2::new(-0.7, 0.71),
            find: Find::Plain,
            relief: 0.65,
            plain: [2200.0, 8000.0],
            snow: [0.0, 4000.0, 0.15],
            trees: 0.0,
            ..Place::default()
        },
        hour: Hour::Dusk,
        light: 0.5,
        weather: Weather { fog: Some(0.00018), wind: Some(Vec2::new(4.0, -1.5)), ..Weather::default() },
        props,
        effects: vec![
            Effect::Smoke { at: v(-1800.0, 0.0, 7000.0), size: 14.0 },
            Effect::Smoke { at: v(2600.0, 0.0, 9500.0), size: 18.0 },
            Effect::Shells { at: v(600.0, 0.0, 2600.0), spread: Vec3::new(1400.0, 0.0, 500.0), rate: 0.6 },
        ],
        camera: Camera::new(v(-7.0, 1.4, -14.0), v(40.0, 2.5, 86.0)).to(v(-7.5, 1.7, 64.0), v(55.0, 2.5, 166.0)).fov(0.62).grounded(),
        exposure: 1.0,
        grade: [0.85, 0.0],
        ..Shot::default()
    };
    Box::new(Land::new(shot))
}

/// The way to face so that an eye up to `dist` back along it and `up`
/// over the ground sees `centre` with nothing between, from as near 300 m
/// over it as can be; and how far back that is.
pub fn vantage(t: &Terrain, centre: Vec3, dist: f32, up: f32) -> (Vec2, f32) {
    let mut best = (f32::MIN, Vec2::Y, dist);
    for back in [1.0f32, 0.85, 0.7, 0.55, 0.4] {
        for k in 0..64 {
            let a = k as f32 / 64.0 * std::f32::consts::TAU;
            let d = Vec2::new(a.cos(), a.sin());
            let e = Vec2::new(centre.x, centre.z) - d * dist * back;
            let eye = Vec3::new(e.x, t.height(e.x, e.y) + up, e.y);
            let to = centre + Vec3::Y * 15.0;
            let clear = (1..80).all(|i| {
                let p = eye.lerp(to, i as f32 / 80.0);
                p.y > t.height(p.x, p.z) + 4.0
            });
            let score = -(eye.y - centre.y - 300.0).abs() - if clear { 0.0 } else { 10000.0 } - (1.0 - back) * 200.0;
            if score > best.0 {
                best = (score, d, dist * back);
            }
        }
    }
    eprintln!("land: the vantage {:.0} m back, score {:.0} ({})", best.2, best.0, if best.0 > -5000.0 { "clear" } else { "blocked" });
    (best.1, best.2)
}
