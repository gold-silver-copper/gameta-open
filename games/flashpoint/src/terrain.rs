//! Continuous theater heightfield and constructive destructible compound.
//!
//! One solid representation drives line-of-sight, ballistic penetration,
//! structural chipping/breaching, movement collision, shadow maps and rendering.

use glam::{Vec2, Vec3, vec3};

pub const PLAY_EXTENT: f32 = 220.0;
pub const COMMS_POS: Vec3 = vec3(0.0, 1.3, -14.2);
pub const DISH_POS: Vec3 = vec3(0.0, 7.8, -12.0);
pub const TECH_POS: Vec3 = vec3(32.0, 0.0, -6.0);

pub const COL_CONCRETE: u32 = 0x8a877d;
pub const COL_WALL_TRIM: u32 = 0x6f6c64;
pub const COL_SANDBAG: u32 = 0x9b8967;
pub const COL_HESCO: u32 = 0x8e7f63;
pub const COL_TIMBER: u32 = 0x6b4d31;
pub const COL_STEEL: u32 = 0x454e52;
pub const COL_GLASS: u32 = 0x7a969c;
pub const COL_ARMOR: u32 = 0x46513a;
pub const COL_COMMS: u32 = 0xd2cab4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Material {
    Concrete,
    Sandbag,
    Timber,
    Steel,
    Glass,
    Armor,
    Comms,
}

impl Material {
    /// Stopping energy per metre of solid thickness (J/m), calibrated so
    /// 5.56 M855 (~1750 J) punches through thin timber (~0.18 m) and shatters glass,
    /// 7.62 M80 (~3250 J) punches timber & degrades sandbags, while thick concrete
    /// and armor plate stop rifle fire and require 81 mm mortar / C4 to breach.
    pub fn stop_j_per_m(self) -> f32 {
        match self {
            Self::Concrete => 32_000.0,
            Self::Sandbag => 13_500.0,
            Self::Timber => 6_200.0,
            Self::Steel => 52_000.0,
            Self::Glass => 250.0,
            Self::Armor => 44_000.0,
            Self::Comms => 4_200.0,
        }
    }

    pub fn ricochet_hardness(self) -> f32 {
        match self {
            Self::Steel | Self::Armor => 0.82,
            Self::Concrete => 0.55,
            Self::Comms => 0.4,
            Self::Timber | Self::Sandbag | Self::Glass => 0.05,
        }
    }

    pub fn destructible(self) -> bool {
        !matches!(self, Self::Steel)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BlockRole {
    Fixed,
    Cover,
    Window,
    Comms,
    Vehicle,
}

#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub lo: Vec3,
    pub hi: Vec3,
    pub colour: u32,
    pub mat: Material,
    pub role: BlockRole,
}

impl Block {
    pub fn new(centre: Vec3, size: Vec3, colour: u32, mat: Material, role: BlockRole) -> Self {
        let half = size * 0.5;
        Self {
            lo: centre - half,
            hi: centre + half,
            colour,
            mat,
            role,
        }
    }

    pub fn centre(&self) -> Vec3 {
        (self.lo + self.hi) * 0.5
    }

    pub fn size(&self) -> Vec3 {
        self.hi - self.lo
    }

    /// Slab raycast returning `(t_enter, t_exit, normal)` for `t_enter >= 0`.
    pub fn hit(&self, p: Vec3, d: Vec3) -> Option<(f32, f32, Vec3)> {
        let mut t0 = 0.0f32;
        let mut t1 = f32::INFINITY;
        let mut n = Vec3::Y;
        let axes = [
            (p.x, d.x, self.lo.x, self.hi.x, Vec3::X),
            (p.y, d.y, self.lo.y, self.hi.y, Vec3::Y),
            (p.z, d.z, self.lo.z, self.hi.z, Vec3::Z),
        ];
        for (o, v, lo, hi, axis) in axes {
            if v.abs() < 1e-7 {
                if o < lo || o > hi {
                    return None;
                }
                continue;
            }
            let inv = 1.0 / v;
            let mut a = (lo - o) * inv;
            let mut b = (hi - o) * inv;
            let mut sign = -1.0f32;
            if a > b {
                std::mem::swap(&mut a, &mut b);
                sign = 1.0;
            }
            if a > t0 {
                t0 = a;
                n = axis * sign;
            }
            t1 = t1.min(b);
            if t0 > t1 {
                return None;
            }
        }
        Some((t0, t1, n))
    }

    /// Constructive axis-aligned subtraction: splits `self` into at most 6 non-overlapping
    /// surviving slabs around `cut`, dropping slivers thinner than 5 cm.
    pub fn subtract(self, cut: Block, out: &mut Vec<Block>) {
        if self.hi.x <= cut.lo.x
            || self.lo.x >= cut.hi.x
            || self.hi.y <= cut.lo.y
            || self.lo.y >= cut.hi.y
            || self.hi.z <= cut.lo.z
            || self.lo.z >= cut.hi.z
        {
            out.push(self);
            return;
        }
        let mut rem = self;
        let mut emit = |lo: Vec3, hi: Vec3| {
            let s = hi - lo;
            if s.x > 0.05 && s.y > 0.05 && s.z > 0.05 {
                out.push(Block { lo, hi, ..self });
            }
        };
        if cut.lo.x > rem.lo.x {
            emit(rem.lo, vec3(cut.lo.x, rem.hi.y, rem.hi.z));
            rem.lo.x = cut.lo.x;
        }
        if cut.hi.x < rem.hi.x {
            emit(vec3(cut.hi.x, rem.lo.y, rem.lo.z), rem.hi);
            rem.hi.x = cut.hi.x;
        }
        if cut.lo.y > rem.lo.y {
            emit(rem.lo, vec3(rem.hi.x, cut.lo.y, rem.hi.z));
            rem.lo.y = cut.lo.y;
        }
        if cut.hi.y < rem.hi.y {
            emit(vec3(rem.lo.x, cut.hi.y, rem.lo.z), rem.hi);
            rem.hi.y = cut.hi.y;
        }
        if cut.lo.z > rem.lo.z {
            emit(rem.lo, vec3(rem.hi.x, rem.hi.y, cut.lo.z));
            rem.lo.z = cut.lo.z;
        }
        if cut.hi.z < rem.hi.z {
            emit(vec3(rem.lo.x, rem.lo.y, cut.hi.z), rem.hi);
        }
    }
}

/// Smoothstep helper.
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Continuous theater heightfield (metres).
///
/// - Compound basin around `(0, -6)` is flat (`y ≈ 0.0`) so buildings, roadblock,
///   bunkers, and technical sit cleanly on graded earth.
/// - South Overwatch Ridge (`z ≈ +95..+170`) rises to `y ≈ 13..22 m`, giving
///   real 80–200 m tactical sightlines down into the compound.
/// - East/West wooded spurs offer defilade flanking routes.
/// - North escarpment (`z < -58`) forms a commanding mountain backdrop.
pub fn height(x: f32, z: f32) -> f32 {
    // Graded flat basin for the compound and crossroads.
    let basin_x = smooth(34.0, 62.0, x.abs());
    let basin_z = smooth(36.0, 66.0, (z - 4.0).abs());
    let basin = (basin_x + basin_z).clamp(0.0, 1.0);

    // South Overwatch Ridge: BLUFOR insertion high ground.
    let south_ridge = 14.8 * smooth(48.0, 118.0, z) * (1.0 - 0.35 * smooth(55.0, 145.0, x.abs()));
    let south_back_crest = 9.0 * smooth(122.0, 195.0, z);

    // North mountain escarpment behind the outpost.
    let north_wall = 34.0
        * smooth(-42.0, -145.0, z)
        * (0.75 + 0.25 * (x * 0.035).cos() + 0.15 * (x * 0.08 + z * 0.04).sin());

    // Flanking spurs (west pine ridge & east rocky rise) with defilade folds.
    let west_spur = 11.5 * smooth(-42.0, -110.0, x) * (0.65 + 0.35 * (z * 0.04).cos());
    let east_spur = 9.5 * smooth(44.0, 115.0, x) * (0.6 + 0.4 * (z * 0.045 + 0.8).sin());

    // Tactical micro-undulations (shell-scrape folds and rolling meadow).
    let undulation = (x * 0.055).sin() * 1.45
        + (z * 0.072).cos() * 1.15
        + (x * 0.13 + z * 0.09).sin() * 0.48
        + (x * 0.24 - z * 0.19).cos() * 0.18;

    // Slight shallow cut for the east-west road at z ≈ 42.
    let road_cut = 1.0 - 0.65 * (1.0 - smooth(3.5, 11.0, (z - 42.0).abs()));

    let raw =
        south_ridge + south_back_crest + north_wall + west_spur + east_spur + undulation * basin;

    // Keep road corridor graded gently.
    raw * road_cut * basin.max(smooth(45.0, 90.0, z))
}

pub fn normal(x: f32, z: f32) -> Vec3 {
    let e = 0.35;
    let dx = height(x + e, z) - height(x - e, z);
    let dz = height(x, z + e) - height(x, z - e);
    vec3(-dx, 2.0 * e, -dz).normalize_or(Vec3::Y)
}

/// Returns true if `(x, z)` lies on the main east-west asphalt road or north compound spur.
pub fn is_road(x: f32, z: f32) -> bool {
    let ew_center = 42.0 + 3.2 * (x * 0.032).sin();
    let on_ew = (z - ew_center).abs() < 3.6;
    let on_spur = x.abs() < 2.8 && (-8.0..=45.0).contains(&z);
    on_ew || on_spur
}

#[derive(Clone, Copy, Debug)]
pub struct RayHit {
    pub t: f32,
    pub point: Vec3,
    pub normal: Vec3,
    pub mat: Option<Material>,
    pub block: Option<usize>,
    pub thickness: f32,
}

#[derive(Clone, Default)]
pub struct Fortress {
    pub blocks: Vec<Block>,
    pub comms_hp: f32,
    pub tech_hp: f32,
    pub edits: u32,
}

impl Fortress {
    pub fn build() -> Self {
        let mut f = Self {
            blocks: Vec::new(),
            comms_hp: 100.0,
            tech_hp: 100.0,
            edits: 0,
        };
        let mut put = |x: f32, y: f32, z: f32, w: f32, h: f32, d: f32, col: u32, mat, role| {
            f.blocks
                .push(Block::new(vec3(x, y, z), vec3(w, h, d), col, mat, role));
        };

        // =====================================================================
        // 1. SOUTH OVERWATCH RIDGE COVER (BLUFOR start at z ≈ 106 m)
        // =====================================================================
        let ridge_z = 99.5;
        for &rx in &[-7.5f32, -2.5, 2.5, 7.5] {
            let gy = height(rx, ridge_z);
            put(
                rx,
                gy + 0.52,
                ridge_z,
                3.6,
                1.04,
                0.65,
                COL_SANDBAG,
                Material::Sandbag,
                BlockRole::Cover,
            );
        }

        // =====================================================================
        // 2. ROADBLOCK & CHECKPOINT (z ≈ +38 m, 67 m north of overwatch)
        // =====================================================================
        for &bx in &[-10.5f32, -5.8, 5.8, 10.5] {
            let gy = height(bx, 37.5);
            put(
                bx,
                gy + 0.55,
                37.5,
                3.2,
                1.1,
                0.7,
                COL_CONCRETE,
                Material::Concrete,
                BlockRole::Cover,
            );
        }
        // Center staggered jersey barriers on the road.
        put(
            -1.4,
            height(-1.4, 35.0) + 0.52,
            35.0,
            2.6,
            1.04,
            0.65,
            COL_CONCRETE,
            Material::Concrete,
            BlockRole::Cover,
        );
        put(
            1.8,
            height(1.8, 39.5) + 0.52,
            39.5,
            2.6,
            1.04,
            0.65,
            COL_CONCRETE,
            Material::Concrete,
            BlockRole::Cover,
        );
        // Guard shack east of roadblock (timber walls — 7.62 punches through!).
        let gsx = 13.5;
        let gsz = 34.5;
        let gsy = height(gsx, gsz);
        put(
            gsx,
            gsy + 0.08,
            gsz,
            3.6,
            0.16,
            3.2,
            COL_CONCRETE,
            Material::Concrete,
            BlockRole::Fixed,
        );
        put(
            gsx,
            gsy + 1.3,
            gsz - 1.5,
            3.6,
            2.4,
            0.16,
            COL_TIMBER,
            Material::Timber,
            BlockRole::Cover,
        );
        put(
            gsx + 1.7,
            gsy + 1.3,
            gsz,
            0.16,
            2.4,
            3.2,
            COL_TIMBER,
            Material::Timber,
            BlockRole::Cover,
        );
        put(
            gsx - 1.7,
            gsy + 1.3,
            gsz - 0.6,
            0.16,
            2.4,
            1.8,
            COL_TIMBER,
            Material::Timber,
            BlockRole::Cover,
        );
        put(
            gsx,
            gsy + 0.55,
            gsz + 1.5,
            3.6,
            1.0,
            0.16,
            COL_TIMBER,
            Material::Timber,
            BlockRole::Cover,
        );
        put(
            gsx,
            gsy + 1.65,
            gsz + 1.5,
            2.4,
            0.95,
            0.04,
            COL_GLASS,
            Material::Glass,
            BlockRole::Window,
        );
        put(
            gsx,
            gsy + 2.6,
            gsz,
            4.0,
            0.18,
            3.6,
            COL_STEEL,
            Material::Steel,
            BlockRole::Fixed,
        );

        // =====================================================================
        // 3. WEST & EAST SANDBAG MG BUNKERS (z ≈ +15 m, flanking the compound)
        // =====================================================================
        for &(bx, bz) in &[(-21.0f32, 16.0f32), (24.0f32, 14.0f32)] {
            let gy = height(bx, bz);
            // Floor pad
            put(
                bx,
                gy + 0.08,
                bz,
                5.4,
                0.16,
                4.6,
                COL_CONCRETE,
                Material::Concrete,
                BlockRole::Fixed,
            );
            // Front sandbag parapet with firing embrasure gap (y = 1.15..1.85)
            put(
                bx,
                gy + 0.62,
                bz + 2.0,
                5.4,
                1.1,
                0.72,
                COL_SANDBAG,
                Material::Sandbag,
                BlockRole::Cover,
            );
            put(
                bx - 2.05,
                gy + 1.55,
                bz + 2.0,
                1.3,
                0.85,
                0.72,
                COL_SANDBAG,
                Material::Sandbag,
                BlockRole::Cover,
            );
            put(
                bx + 2.05,
                gy + 1.55,
                bz + 2.0,
                1.3,
                0.85,
                0.72,
                COL_SANDBAG,
                Material::Sandbag,
                BlockRole::Cover,
            );
            put(
                bx,
                gy + 2.15,
                bz + 2.0,
                5.4,
                0.45,
                0.72,
                COL_TIMBER,
                Material::Timber,
                BlockRole::Cover,
            );
            // Side Hesco / sandbag walls
            put(
                bx - 2.45,
                gy + 1.25,
                bz,
                0.65,
                2.35,
                4.4,
                COL_HESCO,
                Material::Sandbag,
                BlockRole::Cover,
            );
            put(
                bx + 2.45,
                gy + 1.25,
                bz,
                0.65,
                2.35,
                4.4,
                COL_HESCO,
                Material::Sandbag,
                BlockRole::Cover,
            );
            // Overhead timber & corrugated roof
            put(
                bx,
                gy + 2.52,
                bz,
                5.8,
                0.24,
                5.0,
                COL_TIMBER,
                Material::Timber,
                BlockRole::Cover,
            );
            put(
                bx,
                gy + 2.74,
                bz,
                5.2,
                0.2,
                4.4,
                COL_SANDBAG,
                Material::Sandbag,
                BlockRole::Cover,
            );
        }

        // Hesco perimeter walls tying bunkers toward the compound flanks.
        for &hx in &[-13.0f32, -8.5, 9.0, 14.0, 18.5] {
            let hz = 15.0;
            let gy = height(hx, hz);
            put(
                hx,
                gy + 1.05,
                hz,
                3.8,
                2.1,
                1.05,
                COL_HESCO,
                Material::Sandbag,
                BlockRole::Cover,
            );
        }

        // =====================================================================
        // 4. TWO-STORY CONCRETE COMMAND HQ & COMMS ARRAY (x = 0, z = -12 m)
        // =====================================================================
        let hx = 0.0;
        let hz = -12.0;
        let hy = height(hx, hz);
        // Ground slab, 2nd floor slab (with stairwell opening at x > 3.2), roof slab
        put(
            hx,
            hy + 0.1,
            hz,
            12.0,
            0.2,
            8.8,
            COL_CONCRETE,
            Material::Concrete,
            BlockRole::Fixed,
        );
        put(
            hx - 1.3,
            hy + 3.2,
            hz,
            9.4,
            0.24,
            8.8,
            COL_CONCRETE,
            Material::Concrete,
            BlockRole::Fixed,
        );
        put(
            hx + 4.5,
            hy + 3.2,
            hz + 2.6,
            2.6,
            0.24,
            3.6,
            COL_CONCRETE,
            Material::Concrete,
            BlockRole::Fixed,
        );
        put(
            hx,
            hy + 6.4,
            hz,
            12.6,
            0.26,
            9.4,
            COL_CONCRETE,
            Material::Concrete,
            BlockRole::Fixed,
        );

        // Roof low parapet walls for elevated firing positions
        put(
            hx,
            hy + 6.95,
            hz + 4.45,
            12.4,
            0.9,
            0.3,
            COL_WALL_TRIM,
            Material::Concrete,
            BlockRole::Cover,
        );
        put(
            hx,
            hy + 6.95,
            hz - 4.45,
            12.4,
            0.9,
            0.3,
            COL_WALL_TRIM,
            Material::Concrete,
            BlockRole::Cover,
        );
        put(
            hx - 6.05,
            hy + 6.95,
            hz,
            0.3,
            0.9,
            8.8,
            COL_WALL_TRIM,
            Material::Concrete,
            BlockRole::Cover,
        );
        put(
            hx + 6.05,
            hy + 6.95,
            hz,
            0.3,
            0.9,
            8.8,
            COL_WALL_TRIM,
            Material::Concrete,
            BlockRole::Cover,
        );

        // Ground-floor front wall (z = hz + 4.3) with center doorway & flanking windows
        let fz = hz + 4.3;
        put(
            hx - 4.1,
            hy + 1.6,
            fz,
            3.8,
            3.0,
            0.32,
            COL_CONCRETE,
            Material::Concrete,
            BlockRole::Cover,
        );
        put(
            hx + 4.1,
            hy + 1.6,
            fz,
            3.8,
            3.0,
            0.32,
            COL_CONCRETE,
            Material::Concrete,
            BlockRole::Cover,
        );
        put(
            hx,
            hy + 2.65,
            fz,
            4.4,
            0.9,
            0.32,
            COL_CONCRETE,
            Material::Concrete,
            BlockRole::Cover,
        );
        // Ground-floor rear wall (solid concrete)
        put(
            hx,
            hy + 1.6,
            hz - 4.3,
            12.0,
            3.0,
            0.32,
            COL_CONCRETE,
            Material::Concrete,
            BlockRole::Cover,
        );
        // Side walls (ground + 2nd floor)
        for &sx in &[-5.85f32, 5.85] {
            put(
                hx + sx,
                hy + 3.25,
                hz,
                0.32,
                6.3,
                8.8,
                COL_CONCRETE,
                Material::Concrete,
                BlockRole::Cover,
            );
        }
        // 2nd-floor front wall with wide tactical firing windows + glass
        put(
            hx,
            hy + 3.85,
            fz,
            12.0,
            1.1,
            0.3,
            COL_CONCRETE,
            Material::Concrete,
            BlockRole::Cover,
        );
        put(
            hx,
            hy + 5.85,
            fz,
            12.0,
            0.9,
            0.3,
            COL_CONCRETE,
            Material::Concrete,
            BlockRole::Cover,
        );
        for &px in &[-5.2f32, -1.8, 1.8, 5.2] {
            put(
                hx + px,
                hy + 4.9,
                fz,
                1.2,
                1.1,
                0.3,
                COL_CONCRETE,
                Material::Concrete,
                BlockRole::Cover,
            );
        }
        for &wx in &[-3.5f32, 0.0, 3.5] {
            put(
                hx + wx,
                hy + 4.9,
                fz,
                2.2,
                1.05,
                0.05,
                COL_GLASS,
                Material::Glass,
                BlockRole::Window,
            );
        }
        // 2nd-floor rear wall
        put(
            hx,
            hy + 4.8,
            hz - 4.3,
            12.0,
            3.0,
            0.3,
            COL_CONCRETE,
            Material::Concrete,
            BlockRole::Cover,
        );

        // Interior staircase (east side x ≈ 4.4, climbing north from z = +0.5 to z = -3.8)
        for step in 0..10 {
            let t = step as f32 / 10.0;
            put(
                hx + 4.45,
                hy + 0.3 + t * 2.9,
                hz + 0.6 - t * 4.1,
                1.9,
                0.22,
                0.52,
                COL_WALL_TRIM,
                Material::Concrete,
                BlockRole::Fixed,
            );
        }

        // PRIMARY OBJECTIVE: Interior Comms Rack + Roof Radar Dish & Mast
        put(
            COMMS_POS.x,
            hy + 1.1,
            COMMS_POS.z,
            2.2,
            1.9,
            0.85,
            COL_COMMS,
            Material::Comms,
            BlockRole::Comms,
        );
        // Roof mast & dish
        put(
            DISH_POS.x,
            hy + 8.6,
            DISH_POS.z,
            0.35,
            4.4,
            0.35,
            COL_STEEL,
            Material::Steel,
            BlockRole::Comms,
        );
        put(
            DISH_POS.x,
            hy + 10.2,
            DISH_POS.z + 0.4,
            2.8,
            2.2,
            0.28,
            COL_COMMS,
            Material::Comms,
            BlockRole::Comms,
        );

        // =====================================================================
        // 5. CONCRETE WATCHTOWER (x = -32, z = -22 — OPFOR Sniper Nest)
        // =====================================================================
        let tx = -32.0;
        let tz = -22.0;
        let ty = height(tx, tz);
        for &dx in &[-1.6f32, 1.6] {
            for &dz in &[-1.6f32, 1.6] {
                put(
                    tx + dx,
                    ty + 4.0,
                    tz + dz,
                    0.38,
                    8.0,
                    0.38,
                    COL_CONCRETE,
                    Material::Concrete,
                    BlockRole::Fixed,
                );
            }
        }
        // Platform deck at y + 7.9
        put(
            tx,
            ty + 7.9,
            tz,
            4.2,
            0.28,
            4.2,
            COL_CONCRETE,
            Material::Concrete,
            BlockRole::Fixed,
        );
        // Waist-high sandbag/timber parapet on tower
        put(
            tx,
            ty + 8.55,
            tz + 1.95,
            4.2,
            1.05,
            0.35,
            COL_SANDBAG,
            Material::Sandbag,
            BlockRole::Cover,
        );
        put(
            tx,
            ty + 8.55,
            tz - 1.95,
            4.2,
            1.05,
            0.35,
            COL_TIMBER,
            Material::Timber,
            BlockRole::Cover,
        );
        put(
            tx - 1.95,
            ty + 8.55,
            tz,
            0.35,
            1.05,
            3.6,
            COL_TIMBER,
            Material::Timber,
            BlockRole::Cover,
        );
        put(
            tx + 1.95,
            ty + 8.55,
            tz,
            0.35,
            1.05,
            3.6,
            COL_TIMBER,
            Material::Timber,
            BlockRole::Cover,
        );
        // Tower canopy roof
        put(
            tx,
            ty + 10.6,
            tz,
            4.6,
            0.2,
            4.6,
            COL_STEEL,
            Material::Steel,
            BlockRole::Fixed,
        );

        // =====================================================================
        // 6. OPFOR ARMORED TECHNICAL / GUN TRUCK (x = +32, z = -6)
        // =====================================================================
        let vx = TECH_POS.x;
        let vz = TECH_POS.z;
        let vy = height(vx, vz);
        // Hull & chassis
        put(
            vx,
            vy + 0.85,
            vz,
            2.35,
            0.85,
            5.4,
            COL_ARMOR,
            Material::Armor,
            BlockRole::Vehicle,
        );
        // Armored cab + engine hood
        put(
            vx,
            vy + 1.55,
            vz + 1.5,
            2.2,
            0.65,
            2.0,
            COL_ARMOR,
            Material::Armor,
            BlockRole::Vehicle,
        );
        put(
            vx,
            vy + 1.85,
            vz + 0.1,
            2.15,
            1.15,
            1.5,
            COL_ARMOR,
            Material::Armor,
            BlockRole::Vehicle,
        );
        // Rear gun shield & DShK mount
        put(
            vx,
            vy + 1.85,
            vz - 1.4,
            1.45,
            0.95,
            0.16,
            COL_STEEL,
            Material::Steel,
            BlockRole::Vehicle,
        );
        // Four dark armored tires
        for &wx in &[-1.15f32, 1.15] {
            for &wz in &[-1.7f32, 1.7] {
                put(
                    vx + wx,
                    vy + 0.45,
                    vz + wz,
                    0.36,
                    0.9,
                    0.9,
                    0x202224,
                    Material::Armor,
                    BlockRole::Vehicle,
                );
            }
        }
        // Hesco supply crates near technical
        put(
            vx + 4.8,
            vy + 0.85,
            vz - 3.0,
            2.4,
            1.7,
            2.2,
            COL_TIMBER,
            Material::Timber,
            BlockRole::Cover,
        );
        put(
            vx + 4.8,
            vy + 0.85,
            vz + 1.5,
            2.2,
            1.5,
            2.0,
            COL_HESCO,
            Material::Sandbag,
            BlockRole::Cover,
        );

        // =====================================================================
        // 7. VALLEY FLANKING COVER (low stone walls & boulders on approaches)
        // =====================================================================
        for &(cx, cz, w, d) in &[
            (-26.0f32, 58.0f32, 6.0f32, 0.8f32),
            (24.0, 62.0, 6.4, 0.8),
            (-12.0, 68.0, 4.6, 0.8),
            (14.0, 74.0, 4.8, 0.8),
            (-36.0, 28.0, 1.0, 6.5),
            (38.0, 24.0, 1.0, 6.5),
        ] {
            let gy = height(cx, cz);
            put(
                cx,
                gy + 0.55,
                cz,
                w,
                1.1,
                d,
                COL_WALL_TRIM,
                Material::Concrete,
                BlockRole::Cover,
            );
        }

        f
    }

    /// Raycast against both blocks and continuous terrain heightfield up to `max_dist`.
    pub fn raycast(&self, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<RayHit> {
        let mut best: Option<RayHit> = None;

        // 1. Check blocks
        for (i, b) in self.blocks.iter().enumerate() {
            if let Some((t0, t1, n)) = b.hit(origin, dir) {
                if t0 <= max_dist && best.is_none_or(|h| t0 < h.t) {
                    best = Some(RayHit {
                        t: t0,
                        point: origin + dir * t0,
                        normal: n,
                        mat: Some(b.mat),
                        block: Some(i),
                        thickness: (t1 - t0).max(0.02),
                    });
                }
            }
        }

        // 2. Raymarch continuous terrain with binary refinement
        let limit = best.map_or(max_dist, |h| h.t);
        let mut prev_t = 0.0f32;
        let mut prev_above = origin.y - height(origin.x, origin.z);
        if prev_above <= 0.0 {
            return Some(RayHit {
                t: 0.0,
                point: origin,
                normal: normal(origin.x, origin.z),
                mat: None,
                block: None,
                thickness: 999.0,
            });
        }
        let mut t = 0.0f32;
        while t < limit {
            let step = (0.45 + t * 0.015).min(3.5);
            t = (t + step).min(limit);
            let p = origin + dir * t;
            let above = p.y - height(p.x, p.z);
            if above <= 0.0 {
                // Binary search the exact intersection in [prev_t, t]
                let mut lo = prev_t;
                let mut hi = t;
                for _ in 0..8 {
                    let mid = 0.5 * (lo + hi);
                    let mp = origin + dir * mid;
                    if mp.y - height(mp.x, mp.z) > 0.0 {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let hit_t = 0.5 * (lo + hi);
                let hp = origin + dir * hit_t;
                return Some(RayHit {
                    t: hit_t,
                    point: hp,
                    normal: normal(hp.x, hp.z),
                    mat: None,
                    block: None,
                    thickness: 999.0,
                });
            }
            prev_t = t;
            prev_above = above;
        }
        let _ = prev_above;
        best
    }

    /// True if there is unobstructed line-of-sight between `a` and `b`.
    pub fn line_of_sight(&self, a: Vec3, b: Vec3) -> bool {
        let delta = b - a;
        let dist = delta.length();
        if dist < 1e-4 {
            return true;
        }
        let dir = delta / dist;
        // Glass windows do not block visual line-of-sight!
        if let Some(hit) = self.raycast(a, dir, dist - 0.12) {
            if hit.mat == Some(Material::Glass) {
                return self.line_of_sight(hit.point + dir * (hit.thickness + 0.08), b);
            }
            return false;
        }
        true
    }

    /// Apply physical ballistic or explosive destruction to a block or blast sphere.
    /// Returns true if geometry changed.
    pub fn chip_block(
        &mut self,
        block_idx: usize,
        hit_point: Vec3,
        dir: Vec3,
        radius: f32,
        dmg: f32,
    ) -> bool {
        let Some(&b) = self.blocks.get(block_idx) else {
            return false;
        };
        if b.role == BlockRole::Comms {
            self.comms_hp = (self.comms_hp - dmg).max(0.0);
        } else if b.role == BlockRole::Vehicle {
            self.tech_hp = (self.tech_hp - dmg * 0.55).max(0.0);
        }
        if !b.mat.destructible() {
            return false;
        }
        if b.mat == Material::Glass {
            self.blocks.swap_remove(block_idx);
            self.edits = self.edits.saturating_add(1);
            return true;
        }
        // Only chip constructive cover/comms when damage is significant (7.62/HE or sustained)
        if radius < 0.08 {
            return false;
        }
        let cut = Block::new(
            hit_point + dir * (radius * 0.35),
            Vec3::splat(radius * 2.0),
            0,
            Material::Concrete,
            BlockRole::Fixed,
        );
        let removed = self.blocks.swap_remove(block_idx);
        let mut pieces = Vec::new();
        removed.subtract(cut, &mut pieces);
        self.blocks.extend(pieces);
        self.edits = self.edits.saturating_add(1);
        true
    }

    /// High-explosive breach (81 mm mortar / C4): carves a blast volume out of nearby destructible blocks.
    pub fn blast_damage(&mut self, centre: Vec3, breach_radius: f32, dmg: f32) {
        if centre.distance(COMMS_POS) < breach_radius * 2.4
            || centre.distance(DISH_POS) < breach_radius * 2.8
        {
            self.comms_hp = (self.comms_hp - dmg).max(0.0);
        }
        if centre.distance(TECH_POS) < breach_radius * 2.6 {
            self.tech_hp = (self.tech_hp - dmg).max(0.0);
        }
        let cut = Block::new(
            centre,
            Vec3::splat(breach_radius * 2.0),
            0,
            Material::Concrete,
            BlockRole::Fixed,
        );
        let mut next = Vec::with_capacity(self.blocks.len());
        let mut changed = false;
        for b in self.blocks.drain(..) {
            if !b.mat.destructible() || b.role == BlockRole::Fixed {
                next.push(b);
                continue;
            }
            if b.mat == Material::Glass && b.centre().distance(centre) < breach_radius * 3.5 {
                changed = true;
                continue;
            }
            let before = next.len();
            b.subtract(cut, &mut next);
            if next.len() != before + 1 {
                changed = true;
            }
        }
        self.blocks = next;
        if changed {
            self.edits = self.edits.saturating_add(1);
        }
    }

    /// Resolve horizontal movement + step-up on terrain and architectural floors/stairs.
    pub fn move_body(&self, feet: Vec3, delta_xz: Vec2, body_height: f32) -> Vec3 {
        let radius = 0.34;
        let try_pos = |from: Vec3, dx: f32, dz: f32| -> Vec3 {
            let nx = (from.x + dx).clamp(-PLAY_EXTENT, PLAY_EXTENT);
            let nz = (from.z + dz).clamp(-PLAY_EXTENT, PLAY_EXTENT);
            // Highest walkable floor under (nx, nz) within step-up height (+0.62 m)
            let mut floor_y = height(nx, nz);
            for b in &self.blocks {
                if nx + radius > b.lo.x
                    && nx - radius < b.hi.x
                    && nz + radius > b.lo.z
                    && nz - radius < b.hi.z
                    && b.hi.y <= from.y + 0.62
                    && b.hi.y > floor_y
                {
                    floor_y = b.hi.y;
                }
            }
            // Check horizontal collision against solid blocks above step-up clearance
            let blocked = self.blocks.iter().any(|b| {
                nx + radius > b.lo.x
                    && nx - radius < b.hi.x
                    && nz + radius > b.lo.z
                    && nz - radius < b.hi.z
                    && b.hi.y > floor_y + 0.45
                    && b.lo.y < floor_y + body_height
            });
            if blocked { from } else { vec3(nx, floor_y, nz) }
        };
        let p1 = try_pos(feet, delta_xz.x, 0.0);
        try_pos(p1, 0.0, delta_xz.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overwatch_ridge_commands_elevation_over_valley_compound() {
        let ridge_y = height(0.0, 108.0);
        let valley_y = height(0.0, -12.0);
        assert!(
            ridge_y > valley_y + 10.0,
            "overwatch ridge ({ridge_y}) must command >=10m over compound ({valley_y})"
        );
    }

    #[test]
    fn overwatch_has_clear_sightline_to_compound_and_bunkers() {
        let f = Fortress::build();
        let eye = vec3(0.0, height(0.0, 106.0) + 1.65, 106.0);
        assert!(
            f.line_of_sight(eye, vec3(0.0, height(0.0, -12.0) + 4.8, -12.0 + 4.5)),
            "south overwatch must see HQ second-floor windows"
        );
        assert!(
            f.line_of_sight(eye, vec3(-21.0, height(-21.0, 16.0) + 1.6, 18.2)),
            "south overwatch must see West Bunker embrasure"
        );
        assert!(
            f.line_of_sight(eye, vec3(-32.0, height(-32.0, -22.0) + 9.2, -20.0)),
            "south overwatch must see Watchtower sniper nest"
        );
    }

    #[test]
    fn mortar_blast_carves_cover_and_damages_comms() {
        let mut f = Fortress::build();
        let before_hp = f.comms_hp;
        f.blast_damage(COMMS_POS, 2.2, 75.0);
        assert!(
            f.comms_hp < before_hp,
            "mortar near comms must damage objective"
        );
        let bunker_front = vec3(-21.0, height(-21.0, 18.0) + 0.8, 18.0);
        let before_edits = f.edits;
        f.blast_damage(bunker_front, 1.8, 50.0);
        assert!(
            f.edits > before_edits,
            "HE blast must carve destructible sandbags"
        );
    }

    #[test]
    fn hq_staircase_climbs_to_second_floor() {
        let f = Fortress::build();
        let mut pos = vec3(4.45, height(4.45, -10.5) + 0.2, -10.5);
        for _ in 0..90 {
            pos = f.move_body(pos, Vec2::new(0.0, -0.06), 1.65);
        }
        assert!(
            pos.y > height(0.0, -12.0) + 2.8,
            "player must climb HQ stairs onto second floor, got y={}",
            pos.y
        );
    }
}
