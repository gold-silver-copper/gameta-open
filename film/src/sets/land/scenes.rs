//! Ten later shots, 1941 to 1945, each a [`Shot`] written as data: the
//! battleship in her fjord, a U-boat going out, paratroops over an island,
//! the great tank battle, the invasion fleet from a bunker, the winter
//! forest, a rocket rising, the trek over the ice, the last bridge over
//! the Rhine, the Elbe at evening.

use crate::sets::land::extras::{AURORA, BATTLESHIP, BRIDGE, BROKEN, BUNKER, CHUTE, LAMPS, ROCKET, UBOAT};
use crate::sets::land::sky::Hour;
use crate::sets::land::{Camera, Effect, Find, Kind, Land, Place, Prop, Shot, Weather, dice, v};
use glam::{Vec2, Vec3};

type Scene = Box<dyn crate::stage::Scene>;

fn play(shot: Shot) -> Scene {
    Box::new(Land::new(shot))
}

/// A prop of extras.rs's, standing still at `at` and facing along `ahead`.
fn fixed(n: u8, at: Vec3, ahead: Vec3) -> Prop {
    let mut p = Prop::new(Kind::Extra(n), vec![at, at + ahead]);
    p.ground = false;
    p
}

/// The long fjord of seed 3, its water at 906 m: `turn` radians round from its own heading.
fn fjord(turn: f32) -> Place {
    let g = Vec2::new(-0.866, 0.5);
    let facing = Vec2::from_angle(turn).rotate(g);
    Place {
        seed: 3,
        at: Vec2::new(22200.0, -13800.0) - g * 1500.0,
        facing,
        find: Find::At,
        sea: Some(906.0),
        open_water: true,
        snow: [0.15, 260.0, 0.8],
        ..Place::default()
    }
}

/// 1944: the battleship moored under the fjord's walls at night, an aurora
/// over the mountains, the smoke screen drifting low on the water.
pub fn tirpitz() -> Scene {
    let mut effects = Vec::new();
    for i in 0..5u32 {
        let x = -500.0 + i as f32 * 260.0 + dice(i, 1) * 80.0;
        effects.push(Effect::Smoke { at: v(x, -60.0, 650.0 + dice(i, 2) * 300.0), size: 2.5 + dice(i, 3) * 1.5 });
    }
    let shot = Shot {
        place: Place { snow: [0.9, 0.0, 0.6], ..fjord(0.0) },
        hour: Hour::Night,
        light: 2.6,
        weather: Weather { fog: Some(0.00022), wind: Some(Vec2::new(2.0, 0.3)), ..Weather::default() },
        props: vec![
            Prop::new(Kind::Extra(BATTLESHIP), vec![v(-40.0, 0.0, 520.0), v(60.0, 0.0, 560.0)]).id(1),
            Prop::new(Kind::Destroyer, vec![v(240.0, 0.0, 900.0), v(300.0, 0.0, 960.0)]).id(2),
            fixed(AURORA, v(0.0, 0.0, 5000.0), Vec3::Z),
        ],
        effects,
        camera: Camera::new(v(140.0, 10.0, -140.0), v(0.0, 40.0, 540.0)).to(v(60.0, 16.0, 40.0), v(-20.0, 70.0, 560.0)).fov(0.7),
        exposure: 1.5,
        grade: [0.8, 0.02],
        ..Shot::default()
    };
    play(shot)
}

/// 1941: a U-boat slips out past the harbour mouth in grey dawn sleet, two escorts behind.
pub fn uboat_dawn() -> Scene {
    let shot = Shot {
        place: Place { snow: [0.4, 300.0, 0.7], ..fjord(0.5) },
        hour: Hour::Grey,
        light: 1.2,
        weather: Weather { storm: Some(0.35), fog: Some(0.0011), haze: [0.0006, 900.0], wind: Some(Vec2::new(-3.0, 6.0)) },
        props: vec![
            Prop::new(Kind::Extra(UBOAT), vec![v(-60.0, 0.0, 60.0), v(-40.0, 0.0, 400.0), v(60.0, 0.0, 3000.0)]).speed(4.0).start(30.0).id(1),
            Prop::new(Kind::Destroyer, vec![v(-160.0, 0.0, -300.0), v(-90.0, 0.0, 300.0), v(40.0, 0.0, 3000.0)]).speed(4.0).start(80.0).id(2),
            Prop::new(Kind::Destroyer, vec![v(80.0, 0.0, -500.0), v(110.0, 0.0, 200.0), v(200.0, 0.0, 3000.0)]).speed(4.0).start(80.0).id(3),
        ],
        effects: vec![Effect::Smoke { at: v(-500.0, 0.0, 300.0), size: 3.0 }],
        camera: Camera::new(v(30.0, 9.0, -20.0), v(-50.0, 4.0, 160.0)).to(v(10.0, 11.0, 20.0), v(-40.0, 4.0, 330.0)).fov(0.62),
        exposure: 1.0,
        grade: [0.55, 0.03],
        ..Shot::default()
    };
    play(shot)
}

/// 1941: transports cross an island's mountain coast in the morning, and
/// behind each a stick of parachutes opens and drifts down.
pub fn crete() -> Scene {
    let mut props = Vec::new();
    for i in 0..7u32 {
        let x = -420.0 + i as f32 * 120.0 + dice(i, 1) * 50.0;
        let y = 120.0 + dice(i, 2) * 40.0;
        let z = 90.0 + dice(i, 3) * 200.0;
        props.push(Prop::new(Kind::Twin, vec![v(x - 2500.0, y, z), v(x + 2500.0, y + 20.0, z + 200.0)]).speed(55.0).start(2050.0 + dice(i, 4) * 150.0).tint(Vec3::new(0.9, 0.9, 0.85)).id(i));
        // the stick: men out one after another, each lower by the time he has fallen
        for k in 0..10u32 {
            let drop = x - 300.0 + k as f32 * 32.0;
            let fall = 25.0 + (10 - k) as f32 * 8.0 + dice(i, k + 9) * 8.0;
            let mut chute = Prop::new(Kind::Extra(CHUTE), vec![v(drop, y - fall, z + dice(k, i) * 30.0), v(drop + 120.0, -10.0, z + 40.0)]).speed(4.5).id(i * 16 + k);
            chute.ground = false;
            props.push(chute);
        }
    }
    let shot = Shot {
        place: Place { snow: [0.0, 4000.0, 0.85], trees: 0.3, relief: 1.0, ..fjord(-0.4) },
        hour: Hour::Dawn,
        light: 1.1,
        weather: Weather { fog: Some(0.00012), wind: Some(Vec2::new(3.0, 0.0)), ..Weather::default() },
        props,
        effects: vec![Effect::Smoke { at: v(-300.0, 0.0, 2600.0), size: 9.0 }, Effect::Flak { at: v(0.0, 180.0, 700.0), spread: Vec3::new(700.0, 60.0, 200.0), rate: 0.5 }],
        camera: Camera::new(v(-40.0, 20.0, -120.0), v(-200.0, 90.0, 300.0)).to(v(-10.0, 24.0, -90.0), v(40.0, 70.0, 300.0)).fov(0.62),
        exposure: 1.0,
        grade: [0.85, 0.0],
        ..Shot::default()
    };
    play(shot)
}

/// July 1943: the plain under smoke, armour across it to the horizon,
/// many burning; the barrage walking through them.
pub fn kursk() -> Scene {
    let mut props = Vec::new();
    let mut effects = Vec::new();
    for i in 0..48u32 {
        let x = -260.0 + dice(i, 1) * 520.0;
        let z = 30.0 + dice(i, 2).powf(1.3) * 520.0;
        let burning = dice(i, 3) < 0.35;
        let head = (dice(i, 4) - 0.5) * 0.6;
        let ahead = Vec3::new(head.sin(), 0.0, -head.cos());
        if burning {
            props.push(Prop::new(Kind::Tank, vec![v(x, 0.0, z), v(x, 0.0, z) + ahead]).tint(Vec3::splat(0.35)).id(i));
            effects.push(Effect::Fire { at: v(x, 1.0, z), size: 4.0 + dice(i, 5) * 3.0 });
        } else {
            props.push(Prop::new(Kind::Tank, vec![v(x, 0.0, z), v(x, 0.0, z) + ahead * 2000.0]).speed(3.0 + dice(i, 6)).dust(0.9).id(i));
        }
    }
    // the near ground: tanks rolling past the camera, one burning close by
    for (i, (x, z, burning)) in [(-130.0f32, 12.0f32, false), (-40.0, 30.0, true), (25.0, 16.0, false), (110.0, 40.0, false)].into_iter().enumerate() {
        let i = i as u32 + 100;
        if burning {
            props.push(Prop::new(Kind::Tank, vec![v(x, 0.0, z), v(x + 0.4, 0.0, z - 1.0)]).tint(Vec3::splat(0.3)).id(i));
            effects.push(Effect::Fire { at: v(x, 1.5, z), size: 6.0 });
            effects.push(Effect::Smoke { at: v(x, 3.0, z), size: 5.0 });
        } else {
            props.push(Prop::new(Kind::Tank, vec![v(x, 0.0, z), v(x + 30.0, 0.0, z + 2000.0)]).speed(3.2).dust(1.0).id(i));
        }
    }
    // the burning field: a column of smoke over each wreck to the horizon
    for i in 0..18u32 {
        let x = -2400.0 + dice(i, 11) * 4800.0;
        let z = 600.0 + dice(i, 12).powf(0.7) * 6000.0;
        effects.push(Effect::Fire { at: v(x, 1.0, z), size: 8.0 + dice(i, 13) * 8.0 });
        effects.push(Effect::Smoke { at: v(x, 0.0, z), size: 10.0 + dice(i, 10) * 14.0 });
    }
    effects.push(Effect::Shells { at: v(0.0, 0.0, 300.0), spread: Vec3::new(300.0, 0.0, 250.0), rate: 1.4 });
    let shot = Shot {
        place: Place { seed: 6, facing: Vec2::new(0.3, 0.95), find: Find::Plain, relief: 0.5, plain: [3000.0, 10000.0], snow: [0.0, 4000.0, 0.35], trees: 0.0, ..Place::default() },
        hour: Hour::Dusk,
        light: 0.7,
        weather: Weather { fog: Some(0.0006), haze: [0.0005, 1800.0], wind: Some(Vec2::new(5.0, 1.0)), ..Weather::default() },
        props,
        effects,
        camera: Camera::new(v(-90.0, 3.0, -25.0), v(-60.0, 12.0, 250.0)).to(v(40.0, 4.0, -20.0), v(80.0, 12.0, 280.0)).fov(0.7).grounded(),
        exposure: 1.0,
        grade: [0.6, 0.02],
        ..Shot::default()
    };
    play(shot)
}

/// 6 June 1944: looking out of a bunker's slit on the cliff at dawn: the
/// sea filling with ships to the horizon.
pub fn atlantic_wall() -> Scene {
    let eye = v(0.0, 50.0, -60.0);
    let mut props = vec![fixed(BUNKER, eye, Vec3::Z)];
    for i in 0..44u32 {
        let x = -900.0 + dice(i, 1) * 1800.0;
        let z = 250.0 + dice(i, 2).powf(0.8) * 2600.0;
        let kind = if dice(i, 3) < 0.4 { Kind::Destroyer } else { Kind::Freighter };
        props.push(Prop::new(kind, vec![v(x, 0.0, z), v(x - 60.0, 0.0, z - 3000.0)]).speed(1.5 + dice(i, 4)).id(i));
    }
    let shot = Shot {
        place: Place { snow: [0.0, 4000.0, 0.7], trees: 0.2, ..fjord(0.0) },
        hour: Hour::Dawn,
        light: -0.3,
        weather: Weather { fog: Some(0.0003), haze: [0.0003, 2500.0], ..Weather::default() },
        props,
        effects: vec![Effect::Shells { at: v(0.0, 0.0, 700.0), spread: Vec3::new(700.0, 0.0, 300.0), rate: 0.3 }],
        camera: Camera::new(eye + v(0.0, 0.6, -2.5), v(0.0, 0.0, 1500.0)).to(eye + v(0.0, 0.6, 1.5), v(0.0, -10.0, 1500.0)).fov(0.75),
        exposure: 1.0,
        grade: [0.7, 0.0],
        ..Shot::default()
    };
    play(shot)
}

/// December 1944: a column of tanks on a road through a snowbound forest
/// in freezing fog, their lamps dimmed to slits.
pub fn ardennes() -> Scene {
    let mut props = Vec::new();
    for i in 0..6u32 {
        let path = vec![v(3.0, 0.0, 700.0), v(0.0, 0.0, 200.0), v(-4.0, 0.0, 0.0), v(-30.0, 0.0, -400.0)];
        let start = 580.0 - i as f32 * 24.0;
        props.push(Prop::new(Kind::Tank, path.clone()).speed(3.2).start(start).tint(Vec3::new(0.85, 0.85, 0.8)).id(i));
        props.push(Prop::new(Kind::Extra(LAMPS), path).speed(3.2).start(start).id(i));
    }
    for i in 0..6u32 {
        props.push(Prop::new(Kind::Man, vec![v(6.0, 0.0, 30.0 + i as f32 * 4.0), v(6.0, 0.0, -400.0)]).speed(1.0).start(dice(i, 1) * 2.0).id(i * 3 + 1));
    }
    let shot = Shot {
        place: Place { seed: 4, facing: Vec2::new(0.2, 0.98), find: Find::Plain, relief: 0.8, plain: [60.0, 900.0], snow: [1.0, 0.0, 0.4], trees: 1.0, ..Place::default() },
        hour: Hour::Grey,
        light: 0.5,
        weather: Weather { storm: Some(0.25), fog: Some(0.003), haze: [0.0015, 160.0], wind: Some(Vec2::new(1.0, 1.0)) },
        props,
        effects: vec![],
        camera: Camera::new(v(10.0, 1.8, -28.0), v(-2.0, 2.0, 120.0)).to(v(12.0, 2.4, -8.0), v(-4.0, 1.5, 20.0)).fov(0.62).grounded(),
        exposure: 1.0,
        grade: [0.4, 0.04],
        ..Shot::default()
    };
    play(shot)
}

/// 1944: a rocket rises from a forest clearing at night on its flame, the
/// trees lit round it.
pub fn v2() -> Scene {
    let mut rocket = Prop::new(Kind::Extra(ROCKET), vec![v(0.0, 0.0, 500.0), v(0.0, 3000.0, 520.0)]).speed(26.0).start(-26.0 * 3.5);
    rocket.ground = false;
    let shot = Shot {
        place: Place { seed: 2, facing: Vec2::new(0.8, 0.6), find: Find::Plain, relief: 0.6, plain: [90.0, 1200.0], snow: [0.0, 4000.0, 0.5], trees: 1.0, ..Place::default() },
        hour: Hour::Night,
        light: 1.9,
        weather: Weather { fog: Some(0.00008), ..Weather::default() },
        props: vec![rocket],
        effects: vec![
            Effect::Fire { at: v(0.0, 0.0, 500.0), size: 16.0 },
            Effect::Fire { at: v(7.0, 0.0, 505.0), size: 10.0 },
            Effect::Fire { at: v(-6.0, 0.0, 496.0), size: 9.0 },
            Effect::Smoke { at: v(0.0, 0.0, 500.0), size: 9.0 },
            Effect::Smoke { at: v(12.0, 0.0, 510.0), size: 6.0 },
        ],
        camera: Camera::new(v(-22.0, 2.0, 440.0), v(0.0, 14.0, 500.0)).to(v(-26.0, 2.0, 436.0), v(0.0, 60.0, 505.0)).fov(0.7).grounded(),
        exposure: 1.2,
        grade: [0.8, 0.0],
        ..Shot::default()
    };
    play(shot)
}

/// January 1945: a trek of carts and people crossing the frozen lagoon
/// under a low sky, the far shore a thin line.
pub fn haff() -> Scene {
    let mut props = Vec::new();
    let mut back = 0.0f32;
    for i in 0..80u32 {
        let lane = (dice(i, 1) - 0.5) * 6.0;
        let path = vec![v(-1500.0, 0.0, 70.0 + lane), v(1500.0, 0.0, 110.0 + lane)];
        if i % 4 == 1 {
            back += 6.0;
            props.push(Prop::new(Kind::Cart, path).speed(0.9).start(1650.0 - back).id(i));
            back += 4.0;
            continue;
        }
        back += 1.5 + dice(i, 2) * 2.0;
        props.push(Prop::new(Kind::Man, path).speed(0.9 + dice(i, 4) * 0.1).start(1650.0 - back).id(i * 3 + 1).tint(Vec3::splat(0.85 + dice(i, 5) * 0.3)));
    }
    props.push(Prop::new(Kind::Cart, vec![v(20.0, -0.6, 40.0), v(22.0, -0.6, 44.0)]).tint(Vec3::splat(0.6)).id(500));
    let shot = Shot {
        place: Place { seed: 1, facing: Vec2::new(0.0, 1.0), find: Find::Plain, relief: 0.6, plain: [9000.0, 16000.0], snow: [1.0, 0.0, 0.2], trees: 0.0, ..Place::default() },
        hour: Hour::Grey,
        light: 0.3,
        weather: Weather { storm: Some(0.1), fog: Some(0.0007), haze: [0.0003, 1500.0], wind: Some(Vec2::new(8.0, 2.0)) },
        props,
        effects: vec![],
        camera: Camera::new(v(-30.0, 2.2, -10.0), v(0.0, 3.0, 300.0)).to(v(-10.0, 2.6, 10.0), v(40.0, 3.0, 300.0)).fov(0.6).grounded(),
        exposure: 1.0,
        grade: [0.35, 0.03],
        ..Shot::default()
    };
    play(shot)
}

/// March 1945: the long steel bridge over the wide river, smoke on the far
/// bank, a single tank crossing.
pub fn remagen() -> Scene {
    let at = v(0.0, 0.0, 420.0);
    let mut props = vec![
        fixed(BRIDGE, at + v(-340.0, 0.0, 0.0), Vec3::X),
        fixed(BRIDGE, at, Vec3::X),
        fixed(BRIDGE, at + v(340.0, 0.0, 0.0), Vec3::X),
    ];
    let mut tank = Prop::new(Kind::Tank, vec![at + v(-500.0, 18.6, 0.0), at + v(500.0, 18.6, 0.0)]).speed(3.0).start(80.0);
    tank.ground = false;
    props.push(tank);
    let shot = Shot {
        place: Place { snow: [0.1, 500.0, 0.6], trees: 0.8, ..fjord(1.2) },
        hour: Hour::Grey,
        light: -0.8,
        weather: Weather { fog: Some(0.0005), haze: [0.0003, 2000.0], wind: Some(Vec2::new(3.0, 1.0)), ..Weather::default() },
        props,
        effects: vec![
            Effect::Smoke { at: v(-400.0, 0.0, 1700.0), size: 12.0 },
            Effect::Smoke { at: v(500.0, 0.0, 2000.0), size: 15.0 },
            Effect::Fire { at: v(100.0, 0.0, 1900.0), size: 10.0 },
            Effect::Shells { at: v(0.0, 0.0, 420.0), spread: Vec3::new(600.0, 0.0, 200.0), rate: 0.25 },
        ],
        camera: Camera::new(v(-200.0, 24.0, -60.0), v(-60.0, 20.0, 420.0)).to(v(-110.0, 30.0, 0.0), v(60.0, 22.0, 420.0)).fov(0.62),
        exposure: 1.0,
        grade: [0.6, 0.02],
        ..Shot::default()
    };
    play(shot)
}

/// April 1945: the wide river quiet at evening, a broken bridge, soldiers
/// small on the bank: the war ending.
pub fn elbe() -> Scene {
    let at = v(0.0, 0.0, 900.0);
    let mut props = vec![fixed(BROKEN, at + v(-170.0, 0.0, 0.0), Vec3::X), fixed(BROKEN, at + v(170.0, 0.0, 0.0), Vec3::X)];
    for i in 0..9u32 {
        let x = -30.0 + dice(i, 1) * 50.0;
        let z = 40.0 + dice(i, 2) * 30.0;
        props.push(Prop::new(Kind::Man, vec![v(x, 0.0, z), v(x + 1.0, 0.0, z + 0.3)]).id(i * 3 + 1));
    }
    for i in 0..5u32 {
        let z = 80.0 + i as f32 * 3.0;
        props.push(Prop::new(Kind::Man, vec![v(-80.0, 0.0, z), v(40.0, 0.0, z + 10.0)]).speed(0.7).start(i as f32 * 3.0).id(i * 3 + 2));
    }
    let shot = Shot {
        place: Place { snow: [0.0, 4000.0, 0.3], trees: 0.9, relief: 0.8, ..fjord(2.4) },
        hour: Hour::Dusk,
        light: 0.2,
        weather: Weather { fog: Some(0.00025), ..Weather::default() },
        props,
        effects: vec![Effect::Smoke { at: v(600.0, 0.0, 2600.0), size: 5.0 }],
        camera: Camera::new(v(-40.0, 6.0, -60.0), v(0.0, 10.0, 900.0)).to(v(-20.0, 14.0, -20.0), v(20.0, 14.0, 900.0)).fov(0.66).grounded(),
        exposure: 1.0,
        grade: [0.75, 0.0],
        ..Shot::default()
    };
    play(shot)
}
