//! A gothic town and its great church, built on `gothic::church` and
//! `cathedra::kinds`: a grid of 64 m cells, the church on two of them at the
//! middle, blocks of houses round it, a tower, a chapel and a town hall among
//! them. Windows and stained glass glow at night as if lit within.

use crate::sets::cathedra::geom::{Mesh as CathedraMesh, Vertex, mat};
use crate::sets::cathedra::kinds::{self, Built, District, Kind, Lot, Place};
use crate::sets::land::props::{Mesh, lin};
use glam::{Vec2, Vec3};
use seed::Rng;
use std::f32::consts::FRAC_PI_2;

/// A cell of the town grid.
pub const CELL: f32 = 64.0;

fn base(m: u8) -> u32 {
    match m {
        mat::STONE | mat::RIB | mat::ROCK => 0xb0a48c,
        mat::FLOOR | mat::PAVING => 0x8a8072,
        mat::GRASS | mat::LEAF => 0x4a5a30,
        mat::WOOD => 0x5e4430,
        mat::ROOF => 0x4a4e5a,
        mat::TILE => 0x9a4a32,
        mat::PLASTER | mat::CLOTH | mat::WAX => 0xd8ccb0,
        mat::GOLD => 0xc89a40,
        mat::WATER => 0x203040,
        mat::IRON => 0x4a5a4a,
        mat::WINDOW => 0x2a2c34,
        mat::DIRT => 0x5a4a38,
        mat::BRICK => 0x8a4a38,
        _ => 0xa09880,
    }
}

fn hash(p: Vec3) -> f32 {
    let h = (p.x * 12.9898 + p.y * 78.233 + p.z * 37.719).sin() * 43758.547;
    h - h.floor()
}

fn emit_opaque(mesh: &CathedraMesh, out: &mut Mesh) {
    for tri in mesh.indices.as_chunks::<3>().0 {
        let Some(a) = mesh.vertices.get(tri[0] as usize) else {
            continue;
        };
        let Some(bb) = mesh.vertices.get(tri[1] as usize) else {
            continue;
        };
        let Some(c) = mesh.vertices.get(tri[2] as usize) else {
            continue;
        };
        let kind = a.mat[0];
        let pa = Vec3::from(a.pos);
        let glow = match kind {
            mat::GLOW => 6.0,
            mat::WINDOW if hash((pa / 3.0).floor()) < 0.5 => 1.4,
            _ => 0.0,
        };
        let tint = |v: &Vertex| {
            let t = lin(
                (u32::from(v.tint[0]) << 16) | (u32::from(v.tint[1]) << 8) | u32::from(v.tint[2]),
            );
            if glow > 0.0 {
                lin(0xffc070)
            } else {
                lin(base(kind)) * t * 1.4
            }
        };
        let k = out.v.len() as u32;
        for v in [a, bb, c] {
            let n = Vec3::new(
                f32::from(v.normal[0]),
                f32::from(v.normal[1]),
                f32::from(v.normal[2]),
            ) / 127.0;
            out.vertex(Vec3::from(v.pos), n, tint(v), glow);
        }
        out.i.extend([k, k + 1, k + 2]);
    }
}

fn emit_glass(mesh: &CathedraMesh, out: &mut Mesh) {
    const HUE: [u32; 6] = [
        0xb04030, 0x3050b0, 0xd0a040, 0x40a050, 0x8040a0, 0xd0c8b0,
    ];
    for tri in mesh.indices.as_chunks::<3>().0 {
        let k = out.v.len() as u32;
        for &i in tri {
            let Some(v) = mesh.vertices.get(i as usize) else {
                continue;
            };
            let n = Vec3::new(
                f32::from(v.normal[0]),
                f32::from(v.normal[1]),
                f32::from(v.normal[2]),
            ) / 127.0;
            let c = HUE
                .get(usize::from(v.tint[0]) % HUE.len())
                .copied()
                .unwrap_or(0xd0a040);
            out.vertex(Vec3::from(v.pos), n, lin(c) * 0.25, 2.2);
        }
        if out.v.len() as u32 == k + 3 {
            out.i.extend([k, k + 1, k + 2]);
        } else {
            out.v.truncate(k as usize);
        }
    }
}

fn take_built(built: &Built, out: &mut Mesh) {
    emit_opaque(&built.stone, out);
    emit_opaque(&built.trim, out);
    emit_glass(&built.glass, out);
}

fn place_on_cell(built: Built, origin: Vec3, size: Vec2, turn: u8) -> Built {
    let angle = f32::from(turn % 4) * FRAC_PI_2;
    let center = Vec3::new(size.x * 0.5, 0.0, size.y * 0.5);
    built
        .placed(Place::new(0.0, -center))
        .placed(Place::new(angle, origin + center))
}

/// A town of about `rings` cells round its church, at the origin (its
/// ground at y = 0), from `seed`. The church's nave runs along z.
pub fn town(seed: u64, rings: i32) -> Mesh {
    let mut out = Mesh::default();
    let mut rng = Rng::new(seed ^ 0x7a11);
    let lot = |x: i32, z: i32| Vec3::new(x as f32 * CELL, 0.0, z as f32 * CELL);

    // The great church on cells (0, -1) and (0, 0), its nave along z.
    let mut gb = gothic::stone::Builder::default();
    let plan = gothic::church::Plan::cathedral(seed::mix(seed, 0x601c) as u32);
    gothic::church::build(&mut gb, &plan);
    let church = Built {
        stone: CathedraMesh {
            vertices: gb
                .stone
                .vertices
                .into_iter()
                .map(|v| Vertex {
                    pos: v.pos,
                    normal: v.normal,
                    uv: v.uv,
                    mat: v.mat,
                    tint: v.tint,
                })
                .collect(),
            indices: gb.stone.indices,
        },
        trim: CathedraMesh {
            vertices: gb
                .trim
                .vertices
                .into_iter()
                .map(|v| Vertex {
                    pos: v.pos,
                    normal: v.normal,
                    uv: v.uv,
                    mat: v.mat,
                    tint: v.tint,
                })
                .collect(),
            indices: gb.trim.indices,
        },
        glass: CathedraMesh {
            vertices: gb
                .glass
                .vertices
                .into_iter()
                .map(|v| Vertex {
                    pos: v.pos,
                    normal: v.normal,
                    uv: v.uv,
                    mat: v.mat,
                    tint: v.tint,
                })
                .collect(),
            indices: gb.glass.indices,
        },
        ..Built::default()
    };
    let church = church.placed(Place::new(FRAC_PI_2, lot(0, -1)));
    take_built(&church, &mut out);

    for z in -rings - 1..=rings {
        for x in -rings..=rings {
            if x == 0 && (z == 0 || z == -1) {
                continue;
            }
            let d = Vec2::new(x as f32, z as f32 + 0.5).length();
            if d > rings as f32 + 0.4 - rng.range(0.0, 0.9) {
                continue;
            }
            if x == 0 && z == -2 {
                continue;
            }
            let origin = lot(x, z) - Vec3::new(CELL * 0.5, 0.0, 0.0);
            let s = seed::mix(seed, ((x + 64) * 131 + z + 64) as u64);
            let turn = rng.range(0.0, 4.0) as u8;
            let district = if d < 1.8 {
                District::Rich
            } else if d < 2.8 {
                District::Market
            } else {
                District::Poor
            };
            let cell_lot = Lot {
                size: Vec2::splat(60.0),
                seed: s,
                district,
            };
            let roll = rng.range(0.0, 1.0);
            let kind = if roll < 0.08 {
                Kind::Chapel
            } else if roll < 0.13 {
                Kind::Piazza
            } else if roll < 0.17 && d < 2.5 {
                Kind::TownHall
            } else {
                Kind::TownBlock
            };
            let size = if kind == Kind::TownHall {
                kind.need().max
            } else {
                cell_lot.size
            };
            let built = kinds::build(
                kind,
                &Lot {
                    size,
                    seed: s,
                    district,
                },
            );
            let placed = place_on_cell(built, origin + Vec3::new(2.0, 0.0, 2.0), size, turn);
            take_built(&placed, &mut out);
        }
    }
    eprintln!("land: a town of {} triangles", out.i.len() / 3);
    out
}
