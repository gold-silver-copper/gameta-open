//! Laws of the renderer's parts that need no GPU: the shaders are valid,
//! the meshes are sound, poses are finite and repeat, and what the player
//! chooses changes what is drawn.

use super::avatar::{self, Mode, Pose};
use super::draw::{Item, Pen, Shape, Vis, lin, two_bone};
use super::{bots, fx, gear, mesh, voxel};
use crate::api::{Avatar, Block, Body, Bot, Fx, FxKind, Gear, Mat};
use glam::{Mat4, Quat, Vec3};

fn finite(items: &[Item]) -> bool {
    let whole = |i: &Item| {
        bytemuck::cast_slice::<_, f32>(bytemuck::bytes_of(&i.inst))
            .iter()
            .all(|f| f.is_finite())
    };
    !items.is_empty() && items.iter().all(whole)
}

fn bytes(items: &[Item]) -> Vec<u8> {
    items
        .iter()
        .flat_map(|i| bytemuck::bytes_of(&i.inst).to_vec())
        .collect()
}

fn figure(body: &Body, mode: Mode, cam: Option<(Vec3, f32, f32)>) -> Vec<Item> {
    let mut out = Vec::new();
    let av = Avatar {
        height: 1.8,
        build: 0.5,
        jacket: 2,
        pack: true,
        hat: 2,
        glasses: true,
        ..Default::default()
    };
    let pose = Pose {
        cam,
        air: 0.3,
        time: 2.0,
        mode,
        terrain: None,
        gait: avatar::Gait::default(),
    };
    let mut cloth = super::tailor::Cloth::default();
    avatar::draw(&mut cloth, &mut out, &av, &Gear::default(), body, &pose);
    assert!(!cloth.indices.is_empty());
    assert!(
        cloth
            .indices
            .iter()
            .all(|&i| (i as usize) < cloth.vertices.len())
    );
    for v in &cloth.vertices {
        assert!(Vec3::from_array(v.pos).is_finite());
        assert!(Vec3::from_array(v.normal).is_normalized());
    }
    out
}

fn device(g: &Gear) -> Vec<Item> {
    let mut out = Vec::new();
    let mut pen = Pen {
        out: &mut out,
        base: Mat4::IDENTITY,
        vis: Vis::Both,
        flag: 1.0,
    };
    gear::draw(&mut pen, g, 1.0, 0.5);
    out
}

#[test]
fn shaders_are_valid_wgsl() {
    for part in [super::SCENE, super::SHADOW, super::POST] {
        assert_eq!(gpu::wgsl::check(&gpu::wgsl::join(&[part])), Ok(()));
    }
}

#[test]
fn globals_are_the_size_the_shader_declares() {
    // Four matrices, eight vectors, lamps with panels, and 32 mask vectors.
    assert_eq!(
        size_of::<super::Globals>(),
        4 * 64 + 8 * 16 + 32 * (32 + 4 * 48) + 32 * 16
    );
    assert_eq!(size_of::<super::draw::Inst>(), 6 * 16);
}

#[test]
fn visible_points_keep_their_geometry_and_lamps_in_a_shifted_view() {
    use super::visibility::{BINS, Bounds, Frustum, light_bins};
    let cam = super::Cam {
        eye: Vec3::ZERO,
        fwd: Vec3::NEG_Z,
        rot: Quat::IDENTITY,
        fov: 1.0,
        aspect: 1.5,
        view_proj: Mat4::from_translation(Vec3::X * 0.4)
            * gpu::depth::projection(1.0, 1.5, super::NEAR),
    };
    let frustum = Frustum::new(cam.view_proj);
    let visible = |center| {
        let b = Block {
            center,
            half: Vec3::splat(0.1),
            ..Block::default()
        };
        frustum.sees(&Bounds::new(&super::draw::block(&b, 0.0), Shape::Cube))
    };
    assert!(!visible(Vec3::Z));
    for p in [Vec3::new(-1.8, 0.9, -2.0), Vec3::new(32.0, -40.0, -96.0)] {
        assert!(visible(p));
        let ndc = cam.view_proj.project_point3(p);
        let bin = |s: f32| ((s + 1.0) * 0.5 * BINS as f32) as usize;
        for delta in [Vec3::X, -Vec3::Y, Vec3::Z] {
            let lamp = crate::api::Light {
                pos: p + delta * 1.29,
                radius: 0.5, // independent 1.3 m fixture glow
                ..Default::default()
            };
            let masks = light_bins(&cam, &[lamp; super::MAX_LIGHTS]);
            let band = (p.length() as usize / 2).min(BINS - 1);
            let mask = masks[bin(ndc.x)][0] & masks[bin(-ndc.y)][1] & masks[band][2];
            assert_eq!(mask, u32::MAX);
        }
    }
}

#[test]
fn every_shape_is_a_sound_mesh() {
    let m = mesh::Meshes::build();
    let count = m.vertices.len() as u32;
    assert!(m.indices.iter().all(|i| *i < count));
    assert_eq!(m.indices.len() % 3, 0);
    for shape in Shape::ALL {
        let (_, n) = m.range(shape);
        assert!(n >= 6, "{shape:?} has no triangles");
    }
    for vertex in &m.vertices {
        let (p, n) = (Vec3::from_array(vertex.pos), Vec3::from_array(vertex.nrm));
        assert!(p.is_finite() && p.abs().max_element() <= 1.2);
        assert!((n.length() - 1.0).abs() < 0.02, "normal {n} is not a unit");
    }
}

#[test]
fn a_limb_keeps_its_bones_and_reaches_what_it_can() {
    let root = Vec3::new(0.2, 1.4, 0.0);
    for goal in [
        Vec3::new(0.3, 0.9, -0.3),
        Vec3::new(0.2, 0.2, 0.1),
        Vec3::new(4.0, 9.0, 2.0),
        root,
    ] {
        let (mid, end) = two_bone(root, goal, 0.4, 0.35, Vec3::NEG_Z);
        assert!(mid.is_finite() && end.is_finite());
        assert!((mid.distance(root) - 0.4).abs() < 1e-3);
        assert!((end.distance(mid) - 0.35).abs() < 2e-3);
        if goal.distance(root) < 0.7 && goal != root {
            assert!(end.distance(goal) < 1e-3);
        }
    }
}

#[test]
fn the_figure_is_finite_in_every_stance_and_repeats() {
    let feet = Vec3::new(3.0, 0.0, 4.0);
    for (height, vel, ground) in [
        (1.7, 0.0, true),
        (0.9, 6.0, true),
        (1.7, 14.0, false),
        (0.3, 0.0, true),
    ] {
        let body = Body {
            feet,
            vel: Vec3::new(vel, -2.0, vel),
            yaw: 2.2,
            height,
            stride: 4.0,
            ground,
            kick: 0.7,
            hand: Some(feet + Vec3::new(0.4, 1.0, -0.6)),
            ..Default::default()
        };
        let eye = Some((feet + Vec3::Y * height, 2.2, -1.2));
        for (mode, cam) in [(Mode::First, eye), (Mode::Third, None), (Mode::Ghost, None)] {
            let once = figure(&body, mode, cam);
            assert!(finite(&once));
            assert_eq!(bytes(&once), bytes(&figure(&body, mode, cam)));
        }
    }
}

#[test]
fn the_players_own_head_only_casts_a_shadow() {
    let body = Body {
        height: 1.7,
        ground: true,
        ..Default::default()
    };
    let inside = figure(&body, Mode::First, Some((Vec3::Y * 1.6, 0.0, 0.0)));
    let outside = figure(&body, Mode::Third, None);
    assert!(inside.iter().any(|i| i.vis == Vis::Shade));
    assert!(outside.iter().all(|i| i.vis == Vis::Both));
    assert_eq!(inside.len(), outside.len());
    // Nothing the eye can see is drawn where the eye is.
    let near = |i: &Item| {
        let [_, _, _, [x, y, z, _]] = i.inst.model;
        Vec3::new(x, y, z).distance(Vec3::Y * 1.6) < 0.04
    };
    assert!(!inside.iter().any(|i| i.vis != Vis::Shade && near(i)));
}

#[test]
fn every_choice_of_part_changes_the_device() {
    let base = Gear {
        shell: 0x808890,
        accent: 0xe0632a,
        glow: 0x30e0d0,
        ..Default::default()
    };
    assert!(finite(&device(&base)));
    for pick in 1..6u8 {
        let made = [
            Gear {
                shape: pick,
                ..base
            },
            Gear { core: pick, ..base },
            Gear { fins: pick, ..base },
            Gear {
                decal: pick,
                ..base
            },
        ];
        for g in made {
            assert!(finite(&device(&g)));
            assert_ne!(
                bytes(&device(&g)),
                bytes(&device(&base)),
                "{g:?} draws as the default"
            );
        }
    }
    let worn = Gear {
        wear: 1.0,
        mat: Mat::Metal,
        ..base
    };
    assert_ne!(bytes(&device(&worn)), bytes(&device(&base)));
}

#[test]
fn robots_and_effects_are_finite_standing_and_fallen() {
    for index in 0..3 {
        for (hp, down) in [(1.0, 0.0), (0.2, 0.0), (0.0, 0.3), (0.0, 5.0)] {
            let mut bot = Bot {
                rig: None,
                feet: Vec3::new(1.0, -3.0, 2.0),
                yaw: 1.0,
                vel: Vec3::X * 2.0,
                phase: 2.5,
                hp,
                down,
                charge: 0.8,
                flash: 0.5,
                color: 0xc04030,
            };
            let mut out = Vec::new();
            if hp == 0.0 {
                let space = crate::space::Space::new(&crate::api::Room::default());
                bot.collapse(index, 3.0, &space);
            }
            bots::draw(&mut out, &bot, index, 3.0);
            assert!(finite(&out));
        }
    }
    for kind in [
        FxKind::Beam,
        FxKind::Spark,
        FxKind::Ring,
        FxKind::Orb,
        FxKind::Marker,
    ] {
        let effect = Fx {
            kind,
            a: Vec3::ONE,
            b: Vec3::new(1.0, 1.0, -4.0),
            color: 0x40ffee,
            size: 0.05,
            life: 0.6,
        };
        let mut out = Vec::new();
        fx::draw(&mut out, &effect, Quat::IDENTITY);
        assert!(finite(&out));
        assert!(fx::light(&effect).is_none_or(|l| l.power > 0.0 && l.radius > 0.0));
    }
}

#[test]
fn the_grid_fills_walls_and_knows_indoors_from_out() {
    let slab = |center: Vec3, half: Vec3| Block {
        center,
        half,
        solid: true,
        mat: Mat::Concrete,
        ..Default::default()
    };
    let floor = slab(Vec3::new(0.0, -0.1, 0.0), Vec3::new(8.0, 0.1, 8.0));
    let wall = slab(Vec3::new(2.0, 1.5, 0.0), Vec3::new(0.1, 1.5, 4.0));
    let roof = slab(Vec3::new(-4.0, 3.1, 0.0), Vec3::new(3.0, 0.1, 4.0));
    let glass = Block {
        mat: Mat::Glass,
        ..slab(Vec3::new(5.0, 1.5, 0.0), Vec3::new(0.1, 1.5, 4.0))
    };
    let grid = voxel::Grid::build(&[floor, wall, roof, glass]);
    assert_eq!(grid.data.len() as u32, grid.dim.iter().product::<u32>());
    assert!(grid.filled(Vec3::new(2.0, 1.5, 0.0)), "the wall is filled");
    assert!(!grid.filled(Vec3::new(0.5, 1.5, 0.0)), "the air is not");
    assert!(
        !grid.filled(Vec3::new(5.0, 1.5, 0.0)),
        "glass lets light by"
    );
    assert!(
        !grid.filled(Vec3::new(90.0, 1.0, 0.0)),
        "nor is anything outside"
    );
    assert!(grid.sky(Vec3::new(6.5, 1.0, 0.0)) > grid.sky(Vec3::new(-4.0, 1.0, 0.0)));
}

#[test]
fn colours_decode_in_order() {
    assert_eq!(lin(0x000000), Vec3::ZERO);
    assert!(lin(0xffffff).distance(Vec3::ONE) < 1e-5);
    assert!(lin(0x404040).x < lin(0x808080).x && lin(0x808080).x < lin(0xc0c0c0).x);
}

fn parcel(cargo: crate::items::Cargo, condition: f32, count: u8) -> Vec<Item> {
    use crate::items::{Bin, Item as Parcel, Place};
    let place = Place::Grid(Bin::Pack, 0, 0);
    let item = Parcel {
        id: 7,
        cargo,
        place,
        rotated: false,
        condition,
        count,
    };
    let mut out = Vec::new();
    let mut pen = Pen {
        out: &mut out,
        base: Mat4::IDENTITY,
        vis: Vis::Both,
        flag: 1.0,
    };
    super::cargo::draw(&mut pen, &item, 1.0);
    // Framing: every part lies within the distance the eye stands off at zoom 2.
    let (centre, reach, _) = super::cargo::frame(&item);
    let inside = |i: &Item| {
        let [_, _, _, [x, y, z, _]] = i.inst.model;
        Vec3::new(x, y, z).distance(centre) < reach * 0.45
    };
    assert!(out.iter().all(inside), "{cargo:?} reaches past its frame");
    out
}

#[test]
fn every_carried_thing_is_its_own_and_shows_its_state() {
    use crate::items::Cargo;
    let gear = Gear {
        shell: 0x808890,
        glow: 0x30e0d0,
        ..Default::default()
    };
    let kinds = [
        Cargo::Pulse(gear),
        Cargo::Case,
        Cargo::Charge,
        Cargo::Float,
        Cargo::Prism,
    ];
    let drawn = kinds.map(|c| parcel(c, 1.0, 1));
    for (i, a) in drawn.iter().enumerate() {
        assert!(finite(a));
        assert!(drawn.iter().skip(i + 1).all(|b| bytes(a) != bytes(b)));
    }
    assert_eq!(
        bytes(&parcel(Cargo::Pulse(gear), 1.0, 1)),
        bytes(&device_at_rest(&gear))
    );
    for c in [Cargo::Case, Cargo::Charge, Cargo::Float, Cargo::Prism] {
        assert_ne!(
            bytes(&parcel(c, 0.2, 1)),
            bytes(&parcel(c, 1.0, 1)),
            "{c:?} shows no wear"
        );
    }
    assert!(parcel(Cargo::Charge, 1.0, 3).len() > parcel(Cargo::Charge, 1.0, 1).len());
    assert_eq!(
        parcel(Cargo::Case, 1.0, 3).len(),
        parcel(Cargo::Case, 1.0, 1).len()
    );
}

fn device_at_rest(g: &Gear) -> Vec<Item> {
    let mut out = Vec::new();
    let mut pen = Pen {
        out: &mut out,
        base: Mat4::IDENTITY,
        vis: Vis::Both,
        flag: 1.0,
    };
    gear::draw(&mut pen, g, 1.0, 0.0);
    out
}

#[test]
fn lamp_panels_follow_door_pose_and_exclude_glass() {
    use crate::api::{Kind, Light};
    let door = Block {
        half: Vec3::new(0.65, 1.0, 0.04),
        solid: true,
        ..Block::default()
    };
    let lamp = Light {
        pos: Vec3::Z * 0.7,
        radius: 4.0,
        ..Light::default()
    };
    let kind = Kind::Swing(1.5);
    let mut moving = voxel::Moving::default();
    let mut panels = [[glam::Vec4::ZERO; 3]; 4];
    moving.add(
        Block {
            mat: Mat::Glass,
            ..door
        },
        kind,
    );
    assert_eq!(moving.pack(&lamp, &mut panels), 0);
    for yaw in [0.0, 1.5] {
        let rot = Quat::from_rotation_y(yaw);
        let center = rot * Vec3::X * 0.65;
        moving.clear();
        moving.add(
            Block {
                rot,
                center,
                ..door
            },
            kind,
        );
        assert_eq!(moving.pack(&lamp, &mut panels), 1);
        let [axes, ..] = panels;
        for axis in axes {
            let local_center = axis.w + axis.truncate().dot(center - lamp.pos);
            assert!(local_center.abs() < 0.001);
        }
    }
}
