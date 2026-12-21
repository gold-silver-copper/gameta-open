//! Purpose-built Fortified Alpine Checkpoint & Signal Bunker ("Outpost Kestrel")
//! constructed through `gunfight-sim`'s real `voxphys` builder, doors, navmesh,
//! loadouts, and tactical AI bots.
//!
//! Single source of truth for all outpost architectural coordinates (`+Y up`,
//! `-Z north` in world space; mapped via `SectorFrame::centered_on(Vec2::ZERO)`
//! where `sim_x = world_x`, `sim_y = -world_z`, `sim_z = world_y`).
//!
//! Note: `gunfight-sim`'s 2D heightfield `nav` treats the highest `voxphys`
//! voxel in a column as the column's height, so overhead roofs and portal
//! lintels over walkable floors are rendered as shadow-casting architectural
//! slabs in `voxmesh::Mesh::outpost_dressing` while all walls, barricades,
//! windows, cover, and props live in live destructible `voxphys`.

use glam::{Vec3, vec2, vec3};
use gunfight_sim::{
    Content, LampKind, World as CombatWorld,
    content::plan::DoorStyle,
    doors::Doorway,
    map::{
        build,
        dice::Rng,
        layout::{Bounds, Form, Laid, Piece, Prop, Site, Spot},
    },
};
use std::sync::Arc;
use voxphys::{Owner, Physics};

/// South checkpoint gate line in world Z (`+Z` south).
pub const GATE_Z: f32 = 20.0;
/// South facade of the reinforced concrete Command Bunker in world Z.
pub const BUNKER_FRONT_Z: f32 = -8.0;
/// North rear wall of the Command Bunker in world Z.
pub const BUNKER_BACK_Z: f32 = -18.5;
/// Center of the recessed in-world CRT monitor inside the Command Bunker (world XYZ).
pub const CRT_WORLD_POS: Vec3 = vec3(0.0, 1.48, -16.15);
/// Base of the steel communications lattice mast on top of the Command Bunker roof.
pub const MAST_BASE_WORLD: Vec3 = vec3(5.6, 3.62, -11.6);
/// World position of the warm amber floodlight at the checkpoint guard booth.
pub const LIGHT_GATE_POS: Vec3 = vec3(-4.1, 4.35, 19.2);
/// World position of the east watchtower sodium worklight.
pub const LIGHT_TOWER_POS: Vec3 = vec3(9.6, 5.15, 14.8);
/// World position of the Command Bunker interior overhead tungsten fixture.
pub const LIGHT_BUNKER_POS: Vec3 = vec3(0.0, 2.85, -13.4);

/// Helper to place an axis-aligned box specified in **world** `(x, z)` coordinates
/// into `gunfight-sim`'s `Z-up` `(sim_x = x, sim_y = -z)` `Laid` space.
#[allow(clippy::too_many_arguments)]
fn piece_world(
    pieces: &mut Vec<Piece>,
    x0: f32,
    x1: f32,
    z_north: f32,
    z_south: f32,
    y0: f32,
    y1: f32,
    material: &str,
) {
    let min_x = x0.min(x1);
    let max_x = x0.max(x1);
    let min_sim_y = (-z_south).min(-z_north);
    let max_sim_y = (-z_south).max(-z_north);
    pieces.push(Piece {
        bounds: Bounds {
            min: vec2(min_x, min_sim_y),
            max: vec2(max_x, max_sim_y),
        },
        z: (y0, y1),
        material: material.to_owned(),
        form: Form::Solid,
    });
}

fn prop_world(props: &mut Vec<Prop>, kind: &str, world_x: f32, world_z: f32, turn: u8) {
    props.push(Prop {
        kind: kind.to_owned(),
        at: vec2(world_x, -world_z),
        turn,
    });
}

fn spot_world(world_x: f32, world_z: f32, look_x: f32, look_z: f32) -> Spot {
    Spot {
        at: vec2(world_x, -world_z),
        looks: vec2(look_x, -look_z),
    }
}

/// Build the complete `Laid` architectural plan for Outpost Kestrel.
pub fn layout() -> Laid {
    let mut pieces = Vec::new();
    let mut props = Vec::new();
    let mut zones = Vec::new();
    let mut doorways = Vec::new();

    // Ground zones (courtyard asphalt + bunker poured concrete slab)
    zones.push((
        Bounds {
            min: vec2(-22.0, -21.0),
            max: vec2(22.0, 8.2),
        },
        "asphalt".to_owned(),
    ));
    zones.push((
        Bounds {
            min: vec2(-7.8, 7.8),
            max: vec2(7.8, 19.0),
        },
        "concrete".to_owned(),
    ));

    // =========================================================================
    // 1. South Fortified Checkpoint Perimeter (`z = 20.0`)
    // =========================================================================
    piece_world(&mut pieces, -21.5, -4.1, 19.65, 20.25, 0.0, 2.9, "concrete");
    piece_world(&mut pieces, 4.1, 21.5, 19.65, 20.25, 0.0, 2.9, "concrete");
    // Concrete gate pillars framing the road entry
    piece_world(&mut pieces, -4.55, -3.85, 19.35, 20.55, 0.0, 3.35, "concrete");
    piece_world(&mut pieces, 3.85, 4.55, 19.35, 20.55, 0.0, 3.35, "concrete");

    // Destructible Checkpoint Roadblock Barricade across the highway (`x = -3.8..+3.8`)
    // Thin timber slats + sandbag flank wings so the recon vehicle punches a clean,
    // grounded vehicle-sized breach without obliterating surrounding masonry.
    piece_world(&mut pieces, -3.75, 3.75, 19.88, 20.14, 0.0, 1.18, "wood");
    piece_world(&mut pieces, -3.8, -2.5, 20.22, 20.78, 0.0, 0.88, "sand");
    piece_world(&mut pieces, 2.5, 3.8, 20.22, 20.78, 0.0, 0.88, "sand");

    // Perimeter east & west courtyard flank walls (`x = ±21.5`) with rhythmic pilasters
    piece_world(&mut pieces, -21.6, -21.0, -12.0, 20.2, 0.0, 2.75, "concrete");
    piece_world(&mut pieces, 21.0, 21.6, -12.0, 20.2, 0.0, 2.75, "concrete");
    for z in [-10.0f32, -2.0, 6.0, 14.0] {
        piece_world(
            &mut pieces,
            -21.8,
            -20.7,
            z - 0.35,
            z + 0.35,
            0.0,
            3.05,
            "concrete",
        );
        piece_world(
            &mut pieces,
            20.7,
            21.8,
            z - 0.35,
            z + 0.35,
            0.0,
            3.05,
            "concrete",
        );
    }
    // North retaining wing walls tying the bunker flanks to the perimeter walls
    piece_world(&mut pieces, -21.5, -7.4, -12.3, -11.7, 0.0, 2.9, "concrete");
    piece_world(&mut pieces, 7.4, 21.5, -12.3, -11.7, 0.0, 2.9, "concrete");

    // =========================================================================
    // 2. Checkpoint Guard Booth (`x = -8.4..-4.4, z = 16.4..19.7`)
    // =========================================================================
    piece_world(&mut pieces, -8.4, -4.4, 16.4, 16.75, 0.0, 2.75, "concrete");
    // West wall with hinged doorway gap (`z = 17.1..18.7`, clean 1.6m nav clearance)
    piece_world(&mut pieces, -8.4, -8.05, 16.4, 17.1, 0.0, 2.75, "concrete");
    piece_world(&mut pieces, -8.4, -8.05, 18.7, 19.7, 0.0, 2.75, "concrete");
    // East wall facing road gate with glass observation window
    piece_world(&mut pieces, -4.75, -4.4, 16.4, 19.7, 0.0, 1.15, "concrete");
    piece_world(&mut pieces, -4.75, -4.4, 16.4, 17.0, 1.15, 2.75, "concrete");
    piece_world(&mut pieces, -4.75, -4.4, 19.1, 19.7, 1.15, 2.75, "concrete");
    piece_world(&mut pieces, -4.62, -4.52, 17.0, 19.1, 1.15, 2.25, "glass");
    piece_world(&mut pieces, -4.75, -4.4, 16.4, 19.7, 2.25, 2.75, "concrete");

    doorways.push(Doorway {
        at: vec2(-8.22, -17.90),
        along: vec2(0.0, 1.0),
        width: 1.15,
        style: DoorStyle::Hinged,
    });

    // =========================================================================
    // 3. East Watchtower (`x = +9.4..+13.4, z = 13.6..17.6`)
    // =========================================================================
    for (cx, cz) in [(9.6, 13.8), (13.2, 13.8), (9.6, 17.4), (13.2, 17.4)] {
        piece_world(
            &mut pieces,
            cx - 0.28,
            cx + 0.28,
            cz - 0.28,
            cz + 0.28,
            0.0,
            3.6,
            "concrete",
        );
    }
    piece_world(&mut pieces, 9.2, 13.6, 13.4, 17.8, 3.55, 3.8, "wood");
    piece_world(&mut pieces, 9.2, 13.6, 17.45, 17.8, 3.8, 4.75, "sand");
    piece_world(&mut pieces, 9.2, 9.55, 13.4, 17.8, 3.8, 4.75, "sand");
    piece_world(&mut pieces, 13.25, 13.6, 13.4, 17.8, 3.8, 4.75, "wood");
    piece_world(&mut pieces, 9.2, 13.6, 13.4, 13.75, 3.8, 4.75, "wood");

    // =========================================================================
    // 4. Tactical Courtyard Cover & Grounded Props (`z = -7..+17`)
    // =========================================================================
    piece_world(&mut pieces, -7.2, -4.0, 7.6, 8.25, 0.0, 1.05, "sand");
    prop_world(&mut props, "crate", -7.8, 7.8, 0);
    prop_world(&mut props, "barrel", -3.4, 7.9, 0);

    prop_world(&mut props, "barrier", 4.6, 6.2, 0);
    prop_world(&mut props, "crate", 6.8, 5.4, 1);
    prop_world(&mut props, "drum", 7.8, 6.4, 0);

    piece_world(&mut pieces, -6.2, -3.4, -1.8, -1.2, 0.0, 1.08, "sand");
    piece_world(&mut pieces, 3.4, 6.4, -2.4, -1.8, 0.0, 1.08, "sand");
    prop_world(&mut props, "barrier", -8.8, 1.8, 1);
    prop_world(&mut props, "crate", 9.6, 0.5, 0);
    prop_world(&mut props, "crate", 10.8, 0.8, 2);

    prop_world(&mut props, "lorry", -15.5, 3.5, 0);

    // =========================================================================
    // 5. Spatially Continuous Reinforced Concrete Command Bunker (`z = -8..-18.5`)
    // =========================================================================
    // Left facade segment (`x = -7.6..-1.75`) with horizontal glass viewport
    piece_world(&mut pieces, -7.6, -1.75, -8.45, -7.9, 0.0, 1.42, "concrete");
    piece_world(&mut pieces, -7.6, -5.6, -8.45, -7.9, 1.42, 2.08, "concrete");
    piece_world(&mut pieces, -5.6, -2.8, -8.25, -8.12, 1.42, 2.08, "glass");
    piece_world(&mut pieces, -2.8, -1.75, -8.45, -7.9, 1.42, 2.08, "concrete");
    piece_world(&mut pieces, -7.6, -1.75, -8.45, -7.9, 2.08, 3.55, "concrete");
    // Right facade segment (`x = +1.75..+7.6`) with horizontal glass viewport
    piece_world(&mut pieces, 1.75, 7.6, -8.45, -7.9, 0.0, 1.42, "concrete");
    piece_world(&mut pieces, 1.75, 2.8, -8.45, -7.9, 1.42, 2.08, "concrete");
    piece_world(&mut pieces, 2.8, 5.6, -8.25, -8.12, 1.42, 2.08, "glass");
    piece_world(&mut pieces, 5.6, 7.6, -8.45, -7.9, 1.42, 2.08, "concrete");
    piece_world(&mut pieces, 1.75, 7.6, -8.45, -7.9, 2.08, 3.55, "concrete");
    // Protruding concrete blast-portal cheeks framing the open doorway (`x = -1.75..+1.75`)
    piece_world(&mut pieces, -2.25, -1.75, -7.9, -6.9, 0.0, 3.15, "concrete");
    piece_world(&mut pieces, 1.75, 2.25, -7.9, -6.9, 0.0, 3.15, "concrete");

    // Solid side walls, rear north wall, and interior blast baffles
    // (Roof slab and doorway lintel are rendered in `voxmesh::Mesh::outpost_dressing`
    // so `gunfight-sim`'s 2D heightfield nav keeps the doorway and interior walkable.)
    piece_world(&mut pieces, -7.6, -7.05, -18.5, -8.45, 0.0, 3.55, "concrete");
    piece_world(&mut pieces, 7.05, 7.6, -18.5, -8.45, 0.0, 3.55, "concrete");
    piece_world(&mut pieces, -7.6, 7.6, -18.85, -18.25, 0.0, 3.55, "concrete");
    piece_world(&mut pieces, -7.05, -3.8, -12.6, -12.2, 0.0, 3.22, "concrete");
    piece_world(&mut pieces, 3.8, 7.05, -12.6, -12.2, 0.0, 3.22, "concrete");

    // Interior furnishings
    prop_world(&mut props, "desk", -4.8, -15.4, 0);
    prop_world(&mut props, "desk", 4.8, -15.4, 0);
    prop_world(&mut props, "crate", -5.6, -10.2, 0);
    prop_world(&mut props, "crate", 5.6, -10.2, 1);

    // =========================================================================
    // 6. Tactical Site & OPFOR Guard Spots
    // =========================================================================
    // Anchored inside the concrete Guard Booth (`world(-6.4, 0, +18.2)` -> `sim(-6.4, -18.2)`)
    // so `nav.reachable` walks out the west doorway into the full courtyard & bunker while
    // the Guard Booth's solid 2.75m north wall guarantees `!seen_from(start, spot)` for all
    // courtyard defenders during `bots::place`.
    let start = vec2(-6.4, -18.2);
    let site = Site {
        bounds: Bounds {
            min: vec2(-18.0, -18.0),
            max: vec2(18.0, 17.5),
        },
        entry: vec2(0.0, -14.0),
        entries: vec![vec2(0.0, -14.0), vec2(0.0, 8.0)],
        theme: "compound".to_owned(),
        spots: vec![
            // Left-center courtyard guard beside sandbag breastwork (clearly visible from gate)
            spot_world(-2.5, 5.4, 0.0, 16.0),
            // Right-center courtyard guard beside concrete barrier
            spot_world(2.8, 2.6, 0.0, 16.0),
            // Bunker entrance apron sentinel framed by warm doorway light
            spot_world(-1.2, -5.2, 0.0, 10.0),
            // East bunker flank defender
            spot_world(4.6, -3.4, 0.0, 10.0),
            // West-mid flank defender
            spot_world(-5.4, 5.8, 0.0, 16.0),
            // Inner bunker guard
            spot_world(-2.6, -10.8, 0.0, -6.0),
        ],
        beats: vec![
            (vec2(-5.2, -6.2), vec2(4.8, -4.4)),
            (vec2(-4.6, 3.4), vec2(4.8, 3.8)),
        ],
    };

    Laid {
        half: vec2(26.0, 26.0),
        start,
        pieces,
        props,
        zones,
        sites: vec![site],
        doorways,
    }
}

/// Construct the live `gunfight_sim::World` for Outpost Kestrel.
pub fn build_world(content: Arc<Content>, seed: u32) -> Result<CombatWorld, String> {
    let laid = layout();
    let mut materials = content.materials.clone();
    let still = build::still(&laid, &mut materials, &content)?;
    let physics = Physics::new(materials, content.surfaces.clone(), (Owner::Still, still));
    let mut world = CombatWorld::new(content.clone(), physics);
    world.seed = seed;
    world.settlement.arrival = laid.start;
    world.external_motion = true;

    gunfight_sim::doors::hang(&mut world, &laid.doorways)?;

    let player = gunfight_sim::body::spawn(
        &mut world,
        laid.start.extend(0.0),
        std::f32::consts::FRAC_PI_2,
    );
    world.player = Some(player);
    if let Some(p) = world.people.get_mut(player) {
        p.intent.aim = laid.start + vec2(0.0, 12.0);
    }
    let kit = content.plan.loadout.player_kit.clone();
    gunfight_sim::loadout::issue(&mut world, player, &kit, seed ^ 0x9e37_79b9)?;
    gunfight_sim::atlas::issue(&mut world, player)?;
    gunfight_sim::needs::stock(&mut world, player)?;

    let mut dice = Rng::new(u64::from(seed));
    gunfight_sim::bots::place(&mut world, &laid, &mut dice)?;
    gunfight_sim::run::plan(&mut world, &laid)?;

    world.populate_lamps(LampKind::Warm);
    gunfight_sim::body::walk::place(&mut world);
    world.physics.make_wholes();
    Ok(world)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outpost_kestrel_builds_navigable_courtyard_bunker_and_hostiles() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../gunfight/assets/data");
        let content = Arc::new(Content::load(&dir).expect("load gunfight data"));
        let world = build_world(content, 11).expect("build outpost kestrel");
        let hostiles = world
            .people
            .iter()
            .filter(|&(pid, p)| Some(pid) != world.player && p.health.alive())
            .count();
        assert!(
            hostiles >= 3,
            "Outpost Kestrel must garrison at least 3 OPFOR guards (got {hostiles})"
        );
        let reach = world.nav.reachable(vec2(0.0, -12.0));
        let bunker_idx = world.nav.index(vec2(0.0, 11.0));
        assert!(
            reach.get(bunker_idx).copied().unwrap_or(false),
            "courtyard must connect seamlessly into the Command Bunker interior"
        );
    }
}
