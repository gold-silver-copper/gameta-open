//! The authored models seen with no fight: on a clear patch of a seeded
//! map (`gunfight_sim::map::world`, no player: no fog), people of both sides at
//! fixed transforms in the pose the sim will give them (`gunfight_draw::Figure`),
//! holding each gun, walking, down, and every model alone.
//!
//! `cargo run --example lineup -- <folder> [SEED]` writes
//! overhead studies and `operator.png` and `hostile.png` at eye height; `$ASSETS` names another copy
//! of the assets.

use std::{error::Error, path::PathBuf, sync::Arc};

use glam::{Affine3A, Quat, Vec2, Vec3, vec2, vec3};
use gunfight_draw::{Figure, FirstPerson, Frame, Models, PARTS, Prop, Renderer, View};
use gunfight_sim::body::rig::{Stand, pose};
use gunfight_sim::content::items::Category;
use gunfight_sim::content::people::RigDef;
use voxphys::Owner;

// How far the chest turns from the gun, shouldered.
const TWIST: f32 = -20.0_f32.to_radians();

#[derive(Clone, Copy)]
enum Hold {
    Empty,
    Shoulder,
    TwoHands,
}

/// A person at `at` facing `yaw`, posed by the sim (`rig::pose`), and its
/// gun's frame: held as `hold`, the other hand at `support` (m, its frame);
/// at phase `stride` of a walk (0: standing).
fn rig(
    r: &RigDef,
    (at, yaw): (Vec3, f32),
    hold: Hold,
    support: Vec3,
    stride: f32,
) -> ([Affine3A; PARTS], Affine3A) {
    let face = Quat::from_rotation_z(yaw);
    let gun_at = at
        + face
            * match hold {
                Hold::Shoulder => vec3(0.34, -0.15, 1.36),
                Hold::TwoHands => vec3(0.5, -0.02, 1.3),
                Hold::Empty => vec3(0.1, -0.2, 0.9),
            };
    let gun = Affine3A::from_rotation_translation(face, gun_at);
    let held = !matches!(hold, Hold::Empty);
    let stand = Stand {
        crawl: 0.0,
        at,
        facing: yaw,
        chest: yaw
            + if matches!(hold, Hold::Shoulder) {
                TWIST
            } else {
                0.0
            },
        speed: if stride == 0.0 { 0.0 } else { 3.0 },
        way: if stride == 0.0 {
            Vec3::ZERO
        } else {
            face * Vec3::X
        },
        stride,
        drop: 0.0,
        lean: 0.0,
        feet: [yaw; 2],
        lift: [0.0; 2],
        left: held.then(|| gun_at + face * support),
        right: held.then_some(gun_at),
    };
    (pose(r, &stand).parts, gun)
}

/// A person standing or walking.
struct Who<'a> {
    at: Vec2,
    yaw: f32,
    look: &'a str,
    gun: Option<(&'a str, Hold)>,
    stride: f32,
    down: bool,
}

fn figure(r: &RigDef, models: &Models, n: u64, w: &Who) -> Option<Figure> {
    let look = models.look(w.look)?;
    let gun = w.gun.and_then(|(g, h)| Some((models.id(g)?, h)));
    let support = gun
        .and_then(|(g, _)| models.get(g)?.points.get("support").copied())
        .unwrap_or(Vec3::ZERO);
    let hold = gun.map_or(Hold::Empty, |(_, h)| h);
    let at = w.at.extend(0.0);
    let (mut parts, gun_at) = rig(r, (at, w.yaw), hold, support, w.stride);
    let mut gun_at = gun_at;
    if w.down {
        // Felled onto its back, about its feet.
        let fall = Affine3A::from_translation(at + Vec3::Z * 0.14)
            * Affine3A::from_rotation_y(-90.0_f32.to_radians())
            * Affine3A::from_translation(-at);
        for p in &mut parts {
            *p = fall * *p;
        }
        gun_at = fall * gun_at;
    }
    let held = if w.down {
        None
    } else {
        gun.map(|(g, _)| (g, gun_at))
    };
    // What each kit wears (`kits.ron`).
    let worn = match w.look {
        "look.operator" => &[Category::Rig, Category::Soft, Category::Helmet][..],
        "look.heavy" => &[Category::Rig, Category::Carrier, Category::Helmet][..],
        _ => &[Category::Rig][..],
    }
    .iter()
    .filter_map(|c| models.worn(*c).map(|(_, m, p)| (m, p)))
    .collect();
    Some(Figure {
        key: n,
        owner: 1 << 16 | n as u32,
        parts,
        look,
        held,
        attached: Vec::new(),
        worn,
    })
}

/// The nearest patch to the map's start clear of anything standing, `w`
/// by `h` m.
fn clear_spot(world: &gunfight_sim::World, start: Vec2, w: f32, h: f32) -> Option<Vec2> {
    let still = world.physics.scene().object(Owner::Still)?;
    let clear = |c: Vec2| {
        (0..=(w as i32 * 2)).all(|i| {
            (0..=(h as i32 * 2)).all(|j| {
                let p = c + vec2(i as f32 * 0.5 - w / 2.0, j as f32 * 0.5 - h / 2.0);
                [0.3, 1.0, 1.6]
                    .iter()
                    .all(|z| still.get(still.voxel_at(p.extend(*z))).is_none())
            })
        })
    };
    (0..120).find_map(|r| {
        (0..48).find_map(|k| {
            let a = k as f32 / 48.0 * std::f32::consts::TAU;
            let c = start + Vec2::from_angle(a) * r as f32;
            clear(c).then_some(c)
        })
    })
}

const CLASSES: [&str; 16] = [
    "pistol",
    "revolver",
    "smg",
    "carbine",
    "bullpup",
    "rifle",
    "battle",
    "dmr",
    "bolt",
    "bolt_scoped",
    "shotgun",
    "sawn_off",
    "lmg",
    "belt_lmg",
    "medical",
    "grenade",
];
const PIECES: [&str; 9] = [
    "head",
    "torso",
    "pelvis",
    "upper_arm",
    "forearm",
    "hand",
    "thigh",
    "shin",
    "foot",
];
const WORN: [&str; 15] = [
    "helmet",
    "helmet_highcut",
    "helmet_riot",
    "cap",
    "boonie",
    "beanie",
    "hardhat",
    "mask",
    "goggles",
    "faceshield",
    "soft_vest",
    "plate_carrier",
    "pack",
    "rig",
    "scope",
];

fn shots() -> [(&'static str, Vec2, Vec<Who<'static>>); 3] {
    use Hold::{Shoulder, TwoHands};
    let held = |class: &'static str| {
        if matches!(
            class,
            "pistol" | "revolver" | "sawn_off" | "medical" | "grenade"
        ) {
            TwoHands
        } else {
            Shoulder
        }
    };
    let person = |at: Vec2, yaw: f32, look: &'static str, gun: Option<(&'static str, Hold)>| Who {
        at,
        yaw,
        look,
        gun,
        stride: 0.0,
        down: false,
    };
    // Both sides as they meet.
    let group = || {
        vec![
            person(
                vec2(-3.0, 1.2),
                0.0,
                "look.operator",
                Some(("carbine", Shoulder)),
            ),
            person(
                vec2(-3.4, -0.8),
                0.15,
                "look.operator",
                Some(("rifle", Shoulder)),
            ),
            Who {
                stride: 0.45,
                ..person(
                    vec2(-1.5, 2.2),
                    -0.3,
                    "look.operator",
                    Some(("smg", Shoulder)),
                )
            },
            person(
                vec2(2.2, 1.6),
                3.0,
                "look.rifleman",
                Some(("rifle", Shoulder)),
            ),
            Who {
                stride: 0.5,
                ..person(
                    vec2(1.0, -0.6),
                    2.9,
                    "look.pistol_rusher",
                    Some(("pistol", TwoHands)),
                )
            },
            person(vec2(3.0, -1.6), 3.4, "look.heavy", Some(("lmg", Shoulder))),
            Who {
                down: true,
                ..person(
                    vec2(0.5, 3.4),
                    1.0,
                    "look.rifleman",
                    Some(("rifle", Shoulder)),
                )
            },
        ]
    };
    // Each gun held by each side.
    let guns = CLASSES
        .iter()
        .enumerate()
        .flat_map(|(i, c)| {
            let x = i as f32 * 1.3 - 9.75;
            [
                person(vec2(x, 1.4), 0.0, "look.operator", Some((*c, held(c)))),
                person(vec2(x, -1.4), 0.0, "look.rifleman", Some((*c, held(c)))),
            ]
        })
        .collect();
    [
        ("group", Vec2::new(-3.0, 0.2), group()),
        ("hostiles", Vec2::new(2.4, 0.0), group()),
        ("guns", Vec2::ZERO, guns),
    ]
}

/// Every model alone, in rows: the guns, the worn pieces and the parts.
fn props(models: &Models, centre: Vec2, n0: u64) -> Vec<Prop> {
    let look = models.look("look.operator").unwrap_or(0);
    let row = |names: &[&str], y: f32, z: f32, gap: f32, n0: u64| -> Vec<Prop> {
        names
            .iter()
            .enumerate()
            .filter_map(|(i, name)| {
                let x = (i as f32 - (names.len() - 1) as f32 / 2.0) * gap;
                let at = centre + vec2(x, y);
                Some(Prop {
                    key: n0 + i as u64,
                    model: models.id(name)?,
                    at: Affine3A::from_translation(at.extend(z)),
                    look,
                })
            })
            .collect()
    };
    let mut all = row(&CLASSES[..8], 1.6, 0.1, 1.45, n0);
    all.extend(row(&CLASSES[8..], 0.8, 0.1, 1.45, n0 + 10));
    all.extend(row(&WORN, -0.2, 0.05, 0.75, n0 + 20));
    all.extend(row(&PIECES, -1.3, 0.3, 0.75, n0 + 40));
    all
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().ok_or("usage: lineup <folder> [SEED]")?);
    let seed: u32 = args.next().map_or(Ok(6), |s| s.parse())?;
    let assets = std::env::var_os("ASSETS").map_or_else(
        || {
            PathBuf::from(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets"
            ))
        },
        PathBuf::from,
    );
    let content = Arc::new(gunfight_sim::Content::load(&assets.join("data"))?);
    let rules = content.clone();
    let mut world = gunfight_sim::map::world(content, seed, None)?;
    let start = world.me().map_or(Vec2::ZERO, |p| p.at.truncate());
    world.player = None;
    let centre = clear_spot(&world, start, 24.0, 12.0).ok_or("no clear patch on this map")?;
    println!("seed {seed}: the lineup at {centre}");
    let mut renderer = Renderer::headless([1280, 800])?;
    let scenes = shots();
    for (name, look_at, people) in &scenes {
        let figures: Vec<Figure> = people
            .iter()
            .enumerate()
            .filter_map(|(n, w)| {
                let at = centre + w.at;
                figure(
                    &rules.people.rig,
                    renderer.models(),
                    n as u64,
                    &Who { at, ..*w },
                )
            })
            .collect();
        renderer.lineup(figures, Vec::new());
        pictures(&mut renderer, &world, (centre, name, *look_at), &out)?;
        if *name == "group" {
            // See the same rig and equipment at conversation distance from both sides.
            for (file, offset, forward) in [
                ("operator.png", vec2(-1.4, 0.7), vec3(-1.0, 0.31, -0.18)),
                ("hostile.png", vec2(0.6, 1.1), vec3(1.0, 0.31, -0.18)),
            ] {
                let eye = (centre + offset).extend(1.56);
                renderer.first_person(Some(FirstPerson {
                    eye,
                    forward: forward.normalize(),
                    vertical_fov: 46.0_f32.to_radians(),
                }));
                let frame = Frame {
                    world: &world,
                    blend: 1.0,
                    view: View { centre: eye.truncate(), pixels_per_m: 64.0 },
                    quads: &[],
                    sky: None,
                    outline: None,
                };
                renderer.picture(&frame, &out.join(file))?;
            }
            renderer.first_person(None);
        }
    }
    let props = props(renderer.models(), centre, 1000);
    renderer.lineup(Vec::new(), props);
    pictures(&mut renderer, &world, (centre, "models", Vec2::ZERO), &out)?;
    println!("pictures in {}", out.display());
    Ok(())
}

/// The scene drawn at zooms 3 and 4.
fn pictures(
    renderer: &mut Renderer,
    world: &gunfight_sim::World,
    (centre, name, close): (Vec2, &str, Vec2),
    out: &std::path::Path,
) -> Result<(), Box<dyn Error>> {
    for z in [2u32, 3, 4, 8] {
        let at = if z == 8 { centre + close } else { centre };
        let view = View {
            centre: at,
            pixels_per_m: 32.0 * z as f32,
        };
        let frame = Frame {
            world,
            blend: 1.0,
            view,
            quads: &[],
            sky: None,
            outline: None,
        };
        renderer.picture(&frame, &out.join(format!("{name}-z{z}.png")))?;
    }
    Ok(())
}
