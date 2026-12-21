//! What the GPU reads, laid out as the shader declares it
//! (`assets/shaders/bricks.wesl`): a chunk column's record in the pool of
//! words (its chunks' masks, its bricks' occupancy, palettes and indices,
//! its voxel columns' heights, each voxel's entry its owner, material and
//! tone), the frame's view and the things' paints.

use bytemuck::{Pod, Zeroable};

use crate::constants::{R_SKY, R_VTOP};
use crate::map::{COLUMNS, Column};

/// A record's fixed words before its variable part.
const FIXED: usize = 80;

/// Bytes laid four to a word from word `at`.
fn put_bytes(out: &mut [u32], at: usize, bytes: &[u8]) {
    for (w, four) in out.iter_mut().skip(at).zip(bytes.chunks(4)) {
        *w |= four.iter().rev().fold(0, |w, b| w << 8 | u32::from(*b));
    }
}

fn lo(x: u64) -> u32 {
    x as u32
}

fn hi(x: u64) -> u32 {
    (x >> 32) as u32
}

/// A chunk column's record into `out` (emptied first): its header (its
/// top and chunks, its bricks; where its chunks, bricks, palettes and
/// indices begin, words 10 to 13; no sky, words 14 and 15 nought), its
/// heights, its chunks, bricks, palettes and indices.
pub fn record(map: &Column, out: &mut Vec<u32>) {
    let chunks = FIXED;
    let bricks = chunks + 3 * map.chunks.len();
    let pal = bricks + 4 * map.bricks.len();
    let idx = pal + map.pal.len();
    let sky = idx + 2 * map.idx.len();
    let sky_layers = if map.sky.is_empty() { 0 } else { u32::from(map.sky_layers) };
    out.clear();
    out.extend([
        u32::from(map.top) | (map.chunks.len() as u32) << 16,
        map.bricks.len() as u32,
    ]);
    out.resize(10, 0);
    out.extend([chunks, bricks, pal, idx].map(|at| at as u32));
    out.resize(FIXED, 0);
    if sky_layers > 0 {
        if let Some(slot) = out.get_mut(R_SKY as usize) {
            *slot = sky as u32;
        }
        if let Some(slot) = out.get_mut(R_SKY as usize + 1) {
            *slot = sky_layers;
        }
    }
    put_bytes(out, 2, &map.btop);
    if let Some(vtop) = map.vtop.get(..COLUMNS) {
        put_bytes(out, R_VTOP as usize, vtop);
    }
    for c in &map.chunks {
        out.extend_from_slice(&[lo(c.mask), hi(c.mask), c.first]);
    }
    for b in &map.bricks {
        let info = b.pal | u32::from(b.pal_len) << 24 | u32::from(b.clear) << 31;
        out.extend_from_slice(&[lo(b.occ), hi(b.occ), info, b.idx]);
    }
    out.extend_from_slice(&map.pal);
    for w in &map.idx {
        out.extend_from_slice(&[lo(*w), hi(*w)]);
    }
    if sky_layers > 0 {
        let words = map.sky.len().div_ceil(4);
        let start = out.len();
        out.resize(start + words, 0);
        put_bytes(out, start, &map.sky);
    }
}

/// The frame's view (the shader's `View`).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Pod, Zeroable)]
pub struct ViewGpu {
    pub origin_x: i32,
    pub origin_y: i32,
    pub size_x: u32,
    pub size_y: u32,
    pub eye_x: f32,
    pub eye_y: f32,
    pub hv: f32,
    pub zcap: f32,
    pub d: f32,
    pub tallest_s: u32,
    pub tallest_d: u32,
    pub sg_x: i32,
    pub sg_y: i32,
    pub sg_w: u32,
    pub sg_h: u32,
    pub dg_x: i32,
    pub dg_y: i32,
    pub dg_w: u32,
    pub dg_h: u32,
    pub pt_x: i32,
    pub pt_y: i32,
    pub pt_w: u32,
    pub pt_h: u32,
    /// 1: the ground wet (the rain's: a step darker, its material's).
    pub flags: u32,
    /// The frame's paints (`GpuFrame::paints`).
    pub n_paints: u32,
    /// The player's eyes (`scene::SightView`): whether there are any, where
    /// (voxels, snapped to quarters), what they reach (`game_core::sight::View`,
    /// every pair of eyes' own: which way they face, unit across the
    /// ground; the near circle's radius, m; the cone's half-angle, rad; the
    /// reach, m; the soft edge's width a metre off, rad, and its least, m;
    /// how far the cone's sides curve into the circle, m; the least
    /// contrast), how many rays the sight pass sends round them, a band of
    /// its volume's height (voxels), and the player's own number (+ 1).
    pub has_eye: u32,
    pub sight_x: f32,
    pub sight_y: f32,
    pub sight_z: f32,
    pub face_x: f32,
    pub face_y: f32,
    pub v_near: f32,
    pub v_half: f32,
    pub v_range: f32,
    pub v_edge: f32,
    pub v_fade: f32,
    pub v_join: f32,
    pub v_least: f32,
    pub sight_rays: u32,
    pub sight_band: f32,
    pub player_owner: u32,
    /// The world pixel the cursor is over (the camera's, as `draw_pixel`
    /// is given; `i32::MIN` none): what it shows is picked.
    pub pick_i: i32,
    pub pick_j: i32,
    /// The sight's cell (voxel columns a side: the drawing's pixel); its
    /// region (`sr_*`) is in cells.
    pub sight_cell: u32,
    pub s_lamp: f32,
    /// The air's blocks held (`game_core::air`; none, no smoke or dust).
    pub n_clouds: u32,
    pub n_lamps: u32,
    pub n_flashes: u32,
    /// The lights that are not the weather's (`game_core::sight::light`'s
    /// model): a flash's intensity a unit of its size, a tracer's, the
    /// nearest a light is reckoned from (m), the least light traced, the
    /// eyes' exposure, and how many tracers' streaks lie among the lights.
    pub s_flash: f32,
    pub s_tracer: f32,
    pub s_near: f32,
    pub s_cull: f32,
    pub exposure: f32,
    pub n_streaks: u32,
    /// How far over a point the sky's light is reckoned through the smoke
    /// (m), and where a lamp's beam is gone (a share of its half-angle).
    pub s_sky_up: f32,
    pub s_beam_edge: f32,
    /// How far a face lit `l` is seen: `s_reach · l^s_power` (m:
    /// `LightNeed::reach`).
    pub s_reach: f32,
    pub s_power: f32,
    /// Toward the sun (unit, z up), how strongly it lights, and the way
    /// its rays climb: voxels across per voxel up.
    pub sun_x: f32,
    pub sun_y: f32,
    pub sun_z: f32,
    pub sun: f32,
    pub climb_x: f32,
    pub climb_y: f32,
    /// The sky's strength (the weather's), the eyes' white (the light that
    /// shows a face's own colour, adapted to the weather's), the tone
    /// curve's knee, how much brighter light shows a face at most, and the
    /// sky's lattice's cell (voxels; 0: not baked, the sky open).
    pub sky: f32,
    pub white: f32,
    pub knee: f32,
    pub shoulder: f32,
    pub sky_cell: u32,
    /// The world voxels a pixel of the image stands for across (2 in the
    /// far view: every other ray), the marks' table's size (entries) and
    /// how many owners there are.
    pub stride: i32,
    pub n_marks: u32,
    pub n_owners: u32,
    /// The voxel columns the sight pass looks over (`sight.wesl`): the
    /// first, and how many across and along.
    pub sr_x: i32,
    pub sr_y: i32,
    pub sr_w: u32,
    pub sr_h: u32,
    /// The air (`air.wesl`): its cells this frame (the first, cells from
    /// the world's origin, and how many across, along and up; none: no
    /// air), a cell's side (m); the weather's haze (per m, and its colour,
    /// linear sRGB); and the time (s).
    pub air_x: i32,
    pub air_y: i32,
    pub air_w: u32,
    pub air_h: u32,
    pub air_n: u32,
    pub air_m: f32,
    pub haze: f32,
    pub haze_r: f32,
    pub haze_g: f32,
    pub haze_b: f32,
    pub time: f32,
    /// The dimmed world (`voxels.ron`'s `fog`): the band its lightness is
    /// laid into, its chroma at most, how much cooler, a wall's top edge how
    /// much lighter.
    pub dim_dark: f32,
    pub dim_light: f32,
    pub dim_chroma: f32,
    pub dim_cool: f32,
    pub dim_edge: f32,
    /// The lights' colours (linear sRGB): the sun's, the sky's, a lamp's,
    /// a flash's (and a tracer's).
    pub sun_c: [f32; 3],
    pub sky_c: [f32; 3],
    pub lamp_c: [f32; 3],
    pub flash_c: [f32; 3],
    /// How much of its look the world hidden only behind a person keeps
    /// (`voxels.ron`'s `fog.behind`).
    pub dim_behind: f32,
    /// Display-space sky and turf colours, then precipitation over exposed ground.
    pub daylight: [f32; 3],
    pub turf: [f32; 3],
    pub rain: f32,
    pub snow: f32,
    pub fall_tick: u32,
    pub fall_seed: u32,
    pub outline_owner: u32,
    pub dir_x: f32,
    pub dir_y: f32,
    pub dir_z: f32,
    pub half_tan: f32,
    pub far_m: f32,
}

/// A thing's paint (the shader's `Paint`; none drawn yet: the moving things are toned as the still voxels are): its tone's code, whether
/// it glows, and its owner's number + 1 (0 none): a light's holder's own
/// voxels stand in no way of its light.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct PaintGpu {
    pub tone: u32,
    pub glow: u32,
    pub owner: u32,
    /// Sight passes it: an effect's (drawn, no matter).
    pub passes: u32,
}
