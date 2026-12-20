//! Crystallographic embroidery and tapestry weaving mathematics for RUSHNYK.
//!
//! Generates discrete stitch grids uploaded as GPU textures:
//! - Cell channels: `[color_id, reveal_order, stitch_kind, relief]`
//!   - `color_id`:
//!     - `0` = bare unbleached homespun linen (*polotno*)
//!     - `1` = primary crimson / madder dye
//!     - `2` = secondary charcoal / woad indigo
//!     - `3` = saffron ochre / warm gold dye
//!     - `4` = Carpathian pine green
//!     - `5` = bleached ivory / pearl highlight
//!     - `6` = metallic gold brocade thread
//!   - `reveal_order`: `0..=254` live stitching progression (`255` = bare)
//!   - `stitch_kind`: `0` = cross-stitch X (*khrestyk*), `1` = flat-weave / satin,
//!     `2` = metallic couched highlight, `3` = hemstitch (*merezhka*)
//!   - `relief`: `0..=255` micro-relief height boost

/// Regional Carpathian folk embroidery & tapestry dye palettes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Palette {
    /// Classic Transcarpathian / Carpatho-Rusyn crimson & charcoal-black on warm unbleached linen.
    Transcarpathian,
    /// Lemko deep woad-indigo, saffron-gold, and crimson highlights on pale hemp linen.
    Lemko,
    /// Hutsul vibrant madder-crimson, saffron-ochre, and Carpathian forest pine.
    Hutsul,
    /// Boyko warm vermilion, charcoal, and ivory geometric minimalism.
    Boyko,
}

/// Linear-space calibrated RGB dye swatches for the GPU shader.
#[derive(Clone, Copy, Debug)]
pub struct PaletteColors {
    pub primary: [f32; 3],
    pub secondary: [f32; 3],
    pub ochre: [f32; 3],
    pub pine: [f32; 3],
    pub ivory: [f32; 3],
    pub linen: [f32; 3],
}

impl Palette {
    pub const ALL: [Palette; 4] = [
        Palette::Transcarpathian,
        Palette::Lemko,
        Palette::Hutsul,
        Palette::Boyko,
    ];

    pub fn next(self) -> Palette {
        match self {
            Palette::Transcarpathian => Palette::Lemko,
            Palette::Lemko => Palette::Hutsul,
            Palette::Hutsul => Palette::Boyko,
            Palette::Boyko => Palette::Transcarpathian,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Palette::Transcarpathian => "TRANSCARPATHIAN CRIMSON-BLACK",
            Palette::Lemko => "LEMKO INDIGO-GOLD",
            Palette::Hutsul => "HUTSUL CRIMSON-OCHRE-PINE",
            Palette::Boyko => "BOYKO VERMILION-IVORY",
        }
    }

    /// Linear-space RGB values calibrated for HDR rendering + ACES-like tone mapping.
    pub fn colors(self) -> PaletteColors {
        match self {
            Palette::Transcarpathian => PaletteColors {
                // Deep authentic madder crimson (#b81822 in sRGB -> linear)
                primary: [0.48, 0.015, 0.022],
                // Charcoal black thread (#181518)
                secondary: [0.014, 0.011, 0.014],
                // Warm saffron gold
                ochre: [0.68, 0.30, 0.025],
                // Carpathian fir green
                pine: [0.028, 0.12, 0.045],
                // Bleached ivory pearl thread
                ivory: [0.85, 0.78, 0.64],
                // Unbleached homespun Carpathian hemp/linen
                linen: [0.64, 0.54, 0.39],
            },
            Palette::Lemko => PaletteColors {
                // Deep woad indigo primary
                primary: [0.035, 0.075, 0.32],
                // Rich night navy / charcoal
                secondary: [0.014, 0.018, 0.048],
                // Luminous Carpathian wheat gold
                ochre: [0.76, 0.42, 0.045],
                // Madder berry accent
                pine: [0.42, 0.032, 0.045],
                // Pale bleached flax
                ivory: [0.88, 0.84, 0.74],
                // Sun-bleached natural linen
                linen: [0.68, 0.61, 0.48],
            },
            Palette::Hutsul => PaletteColors {
                // Vibrant Hutsul madder red
                primary: [0.56, 0.024, 0.020],
                // Deep espresso-charcoal
                secondary: [0.022, 0.014, 0.012],
                // Bold marigold-saffron ochre
                ochre: [0.78, 0.34, 0.020],
                // Deep pine / spruce green
                pine: [0.024, 0.17, 0.055],
                // Warm wool ivory
                ivory: [0.86, 0.79, 0.62],
                // Golden-oat homespun cloth
                linen: [0.60, 0.49, 0.34],
            },
            Palette::Boyko => PaletteColors {
                // Bright Boyko cinnabar / vermilion
                primary: [0.62, 0.045, 0.018],
                // Dark iron-gall charcoal
                secondary: [0.016, 0.014, 0.016],
                // Warm amber-honey
                ochre: [0.72, 0.36, 0.04],
                // Slate blue-green
                pine: [0.045, 0.13, 0.14],
                // Crisp cream ivory
                ivory: [0.90, 0.85, 0.72],
                // Warm raw hemp linen
                linen: [0.66, 0.57, 0.43],
            },
        }
    }
}

/// Interactive motif families for Explore mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motif {
    Kryvulka,
    RombP2mm,
    OakCmm,
    RozhaP4m,
    DerevoZhyttia,
    Kylym,
}

impl Motif {
    pub fn next(self) -> Motif {
        match self {
            Motif::Kryvulka => Motif::RombP2mm,
            Motif::RombP2mm => Motif::OakCmm,
            Motif::OakCmm => Motif::RozhaP4m,
            Motif::RozhaP4m => Motif::DerevoZhyttia,
            Motif::DerevoZhyttia => Motif::Kylym,
            Motif::Kylym => Motif::Kryvulka,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Motif::Kryvulka => "KRYVULKA MEANDER (FRIEZE)",
            Motif::RombP2mm => "ROMB FERTILITY LATTICE (P2MM)",
            Motif::OakCmm => "OAK-LEAF MEDALLION (CMM)",
            Motif::RozhaP4m => "ROZHA SOLAR STAR (P4M)",
            Motif::DerevoZhyttia => "DEREVO ZHYTTIA (TREE OF LIFE)",
            Motif::Kylym => "CARPATHIAN KYLYM LOOM",
        }
    }
}

/// Discrete embroidery / weave grid uploaded to the GPU as RGBA8Unorm.
#[derive(Clone, Debug)]
pub struct Pattern {
    pub width: u32,
    pub height: u32,
    pub cells: Vec<[u8; 4]>,
}

impl Pattern {
    pub fn new(width: u32, height: u32) -> Pattern {
        Pattern {
            width,
            height,
            cells: vec![[0, 255, 0, 0]; (width as usize) * (height as usize)],
        }
    }

    fn idx(&self, x: i32, y: i32) -> Option<usize> {
        if x < 0 || y < 0 {
            return None;
        }
        let (xu, yu) = (x as u32, y as u32);
        if xu >= self.width || yu >= self.height {
            return None;
        }
        Some((yu as usize) * (self.width as usize) + (xu as usize))
    }

    pub fn get(&self, x: u32, y: u32) -> [u8; 4] {
        self.idx(x as i32, y as i32)
            .and_then(|i| self.cells.get(i).copied())
            .unwrap_or([0, 255, 0, 0])
    }

    pub fn set(&mut self, x: i32, y: i32, color: u8, reveal: u8, kind: u8, relief: u8) {
        if let Some(i) = self.idx(x, y)
            && let Some(slot) = self.cells.get_mut(i)
        {
            *slot = [color, reveal, kind, relief];
        }
    }

    /// Sets both `(x, y)` and its horizontal mirror `(width - 1 - x, y)`.
    fn set_sym_x(&mut self, x: i32, y: i32, color: u8, reveal: u8, kind: u8, relief: u8) {
        self.set(x, y, color, reveal, kind, relief);
        let mx = (self.width as i32) - 1 - x;
        self.set(mx, y, color, reveal, kind, relief);
    }

    /// Sets a small 8-pointed Carpathian star (*zirka*) centered at `(cx, cy)`.
    fn stamp_star(&mut self, cx: i32, cy: i32, r: i32, primary: u8, accent: u8, reveal: u8) {
        for dy in -r..=r {
            for dx in -r..=r {
                let ax = dx.abs();
                let ay = dy.abs();
                let m = ax + ay;
                if ax == 0 && ay == 0 {
                    self.set(cx, cy, accent, reveal, 2, 230);
                } else if (ax == 0 || ay == 0) && m <= r {
                    let c = if m == r { 2 } else { primary };
                    self.set(cx + dx, cy + dy, c, reveal, 0, 200);
                } else if ax == ay && ax <= (r * 3) / 4 {
                    self.set(cx + dx, cy + dy, primary, reveal, 0, 190);
                } else if m <= r / 2 + 1 {
                    self.set(cx + dx, cy + dy, primary, reveal, 0, 180);
                }
            }
        }
    }

    /// Flattened RGBA bytes for GPU upload.
    pub fn bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.cells)
    }

    /// Fraction of cells carrying thread (`color_id > 0`).
    pub fn coverage(&self) -> f32 {
        if self.cells.is_empty() {
            return 0.0;
        }
        let stitched = self.cells.iter().filter(|c| c[0] > 0).count();
        stitched as f32 / self.cells.len() as f32
    }
}

fn clamp_u8(v: f32) -> u8 {
    v.clamp(0.0, 254.0).round() as u8
}

// ------------------------------------------------------------------ Scene 1: Kryvulka

/// Scene 1: Authentic Carpathian *kryvulka* (endless river meander) border runner (128x128).
/// Tileable horizontally across `x`; reveal order flows smoothly along the meander wave.
pub fn kryvulka_pattern() -> Pattern {
    const W: i32 = 128;
    const H: i32 = 128;
    let mut p = Pattern::new(W as u32, H as u32);

    // 1. Central Kryvulka meander wave: period 32 cells, amplitude 16 cells.
    // Classic Carpathian stepped diagonal wave with double crimson ribbon & charcoal outline.
    for x in 0..W {
        let phase = x.rem_euclid(32);
        // Triangle wave in [-16, 16]
        let wave = if phase < 16 {
            phase - 8
        } else {
            24 - phase
        };
        let cy = 64 + wave * 2;
        let flow_reveal = clamp_u8((x as f32 / W as f32) * 180.0);

        for dy in -5i32..=5 {
            let ady = dy.abs();
            let y = cy + dy;
            if ady == 5 {
                // Charcoal border stitch
                p.set(x, y, 2, flow_reveal.saturating_add(10), 0, 180);
            } else if ady == 0 && (x % 4 == 0) {
                // Metallic gold spine glint along the meander axis
                p.set(x, y, 6, flow_reveal.saturating_add(24), 2, 235);
            } else if ady <= 3 {
                // Rich crimson meander core
                p.set(x, y, 1, flow_reveal, 0, 210);
            } else {
                // Ivory highlight edge inside the black outline
                p.set(x, y, 5, flow_reveal.saturating_add(6), 0, 170);
            }
        }

        // Rhythmic secondary echo wave (parallel thin charcoal-crimson line)
        for &offset in &[-10, 10] {
            let ey = cy + offset;
            if (x + offset).rem_euclid(2) == 0 {
                p.set(x, ey, 2, flow_reveal.saturating_add(18), 0, 150);
            }
        }
    }

    // 2. Miniature 8-pointed stars (*zirky*) nestled in every crest and trough of the wave.
    for k in 0..4 {
        let x_crest = k * 32 + 16;
        let x_trough = k * 32;
        let r_crest = clamp_u8((x_crest as f32 / W as f32) * 185.0 + 30.0);
        let r_trough = clamp_u8((x_trough as f32 / W as f32) * 185.0 + 30.0);
        p.stamp_star(x_crest, 58, 6, 1, 6, r_crest);
        p.stamp_star((x_trough + 16).rem_euclid(W), 70, 5, 1, 3, r_trough);
        // Outer companion stars in the quiet bays
        p.stamp_star(x_trough, 86, 5, 1, 6, r_trough.saturating_add(16));
        p.stamp_star(x_crest, 42, 5, 1, 6, r_crest.saturating_add(16));
    }

    // 3. Flanking *zubtsi* (Carpathian sawtooth mountain bands) & diamond runner rails.
    for x in 0..W {
        let rx = clamp_u8(40.0 + (x as f32 / W as f32) * 195.0);
        let tooth = (x.rem_euclid(16) - 8).abs(); // 0..8
        for &side in &[-1, 1] {
            // Inner crisp black-red-black rail at y = 64 +/- 34
            let rail = 64 + side * 34;
            p.set(x, rail, 2, rx, 0, 170);
            if x % 2 == 0 {
                p.set(x, rail + side, 1, rx, 0, 185);
            }
            p.set(x, rail + side * 2, 2, rx, 0, 170);

            // Sawtooth *zubtsi* band
            let base = 64 + side * 40;
            for h in 0..=(8 - tooth) {
                let y = base + side * h;
                let col = if h == 8 - tooth {
                    2
                } else if h == 2 && tooth == 2 {
                    6
                } else {
                    1
                };
                let kind = if col == 6 { 2 } else { 0 };
                p.set(x, y, col, rx.saturating_add(14), kind, 195);
            }

            // Outer *merezhka* openwork hem border & stepped diamonds
            let outer = 64 + side * 54;
            if x % 4 != 2 {
                p.set(x, outer, 2, rx.saturating_add(20), 3, 140);
            }
            if (x % 8 - 4).abs() <= 1 {
                p.set(x, outer + side * 2, 1, rx.saturating_add(24), 0, 185);
                p.set(x, outer + side * 3, 1, rx.saturating_add(24), 0, 185);
                if x % 8 == 4 {
                    p.set(x, outer + side * 2, 6, rx.saturating_add(26), 2, 225);
                }
            }
            // Outer fine edge line
            p.set(x, 64 + side * 60, 1, rx.saturating_add(28), 0, 160);
        }
    }

    p
}

// ------------------------------------------------------------------ Scene 2: Wallpaper Groups

/// Fundamental-domain coordinate folded under horizontal & vertical mirrors of `[0, 127]`.
/// Guaranteed invariant under `x -> 127 - x` and `y -> 127 - y`.
#[inline]
fn fold_mirror_128(x: u32, y: u32) -> (i32, i32) {
    let u = (2 * x as i32 - 127).abs(); // odd integer in 1..=127
    let v = (2 * y as i32 - 127).abs(); // odd integer in 1..=127
    (u, v)
}

/// Scene 2A: Crystallographic wallpaper group `p2mm` — Transcarpathian *Romb* fertility lattice.
/// Rectangular reflection axes + 180-degree rotations:
/// `f(x, y) == f(W - 1 - x, y) == f(x, H - 1 - y)`.
pub fn wallpaper_p2mm() -> Pattern {
    const N: u32 = 128;
    let mut p = Pattern::new(N, N);

    for y in 0..N {
        for x in 0..N {
            // (u, v) in {1, 3, ..., 127}: 1 at tile center, 127 at tile edge.
            let (u, v) = fold_mirror_128(x, y);
            // Work in cell-distance units (0..64) from tile center.
            let du = u / 2;
            let dv = v / 2;
            let manhattan = du + dv;
            // Secondary rhomb centered at tile corners (du_c, dv_c)
            let du_c = 63 - du;
            let dv_c = 63 - dv;
            let corner_m = du_c + dv_c;

            let (mut color, mut kind, mut relief) = (0u8, 0u8, 0u8);

            // 1. Central grand *Romb* (fertility diamond with double stepped walls & hooked *kucheri*)
            if (42..=48).contains(&manhattan) {
                color = if manhattan == 42 || manhattan == 48 { 2 } else { 1 };
                relief = 215;
            } else if (36..=39).contains(&manhattan) {
                color = if manhattan == 38 { 6 } else { 1 };
                kind = if color == 6 { 2 } else { 0 };
                relief = 205;
            } else if (28..=32).contains(&manhattan) {
                color = if manhattan == 32 { 2 } else { 1 };
                relief = 195;
            } else if manhattan < 24 {
                // *Zasiane pole* (sown field): 4 inner crimson-gold seed diamonds divided by a charcoal cross!
                if du <= 1 || dv <= 1 {
                    color = 2;
                    relief = 185;
                } else {
                    let s_u = (du - 10).abs();
                    let s_v = (dv - 10).abs();
                    let sm = s_u + s_v;
                    if sm <= 5 {
                        color = if sm <= 1 { 6 } else if sm == 5 { 2 } else { 1 };
                        kind = if color == 6 { 2 } else { 0 };
                        relief = 225;
                    }
                }
            }

            // 2. Outward *kucheri* (curling horns / hooks) projecting from the central romb walls
            if manhattan > 48 && manhattan <= 58 {
                let near_axis = (du <= 5 && dv >= 45) || (dv <= 5 && du >= 45);
                let hook_arm = ((du - 24).abs() <= 2 && (dv - 28).abs() <= 4)
                    || ((dv - 24).abs() <= 2 && (du - 28).abs() <= 4);
                if near_axis || hook_arm {
                    color = if manhattan == 58 { 2 } else { 1 };
                    relief = 190;
                }
            }

            // 3. Corner interlocking *romb* medallions (seamless across tile edges)
            if corner_m <= 28 {
                if (22..=26).contains(&corner_m) {
                    color = if corner_m == 26 || corner_m == 22 { 2 } else { 1 };
                    relief = 200;
                } else if (12..=17).contains(&corner_m) {
                    color = if corner_m == 15 { 3 } else { 4 };
                    relief = 190;
                } else if corner_m <= 7 {
                    color = if corner_m <= 2 { 6 } else { 1 };
                    kind = if color == 6 { 2 } else { 0 };
                    relief = 220;
                }
            }

            // 4. Rectangular mirror-axis accent beads (gives distinct rectangular p2mm rhythm vs p4m)
            if color == 0 && dv <= 2 && (du == 56 || du == 60) {
                color = 3;
                relief = 175;
            }
            if color == 0 && du <= 2 && dv == 58 {
                color = 4;
                relief = 175;
            }

            let reveal = if color == 0 {
                255
            } else {
                clamp_u8((manhattan as f32 / 126.0) * 230.0)
            };
            p.set(x as i32, y as i32, color, reveal, kind, relief);
        }
    }

    p
}

/// Scene 2B: Crystallographic wallpaper group `cmm` — Lemko / Boyko oak-leaf & diamond medallions.
/// Centered rhombic lattice invariant under:
/// - `x -> 127 - x`
/// - `y -> 127 - y`
/// - `(x, y) -> ((x + 64) % 128, (y + 64) % 128)`
pub fn wallpaper_cmm() -> Pattern {
    const N: u32 = 128;
    let mut p = Pattern::new(N, N);

    for y in 0..N {
        for x in 0..N {
            let (mut u, mut v) = fold_mirror_128(x, y);
            // Canonicalize under the centered half-lattice translation (u, v) <-> (128 - u, 128 - v).
            if u + v > 128 {
                u = 128 - u;
                v = 128 - v;
            } else if u + v == 128 && u > v {
                std::mem::swap(&mut u, &mut v);
            }

            // Now (u, v) lies in the exact cmm fundamental triangle: u + v <= 128.
            // Distance from the rhombic center in cell units (0..64):
            let du = u / 2;
            let dv = v / 2;
            let m = du + dv; // 0..=64

            // Secondary staggered center (u_s, v_s) at (64, 0) / (0, 64)
            let ds_u = (64 - du).abs();
            let ds_v = dv;
            let ms1 = ds_u + ds_v;
            let ms2 = du + (64 - dv).abs();
            let ms = ms1.min(ms2);

            let (mut color, mut kind, mut relief) = (0u8, 0u8, 0u8);

            // 1. Stepped rhombic lattice frame separating the centered medallions
            if (58..=63).contains(&m) {
                color = if m == 58 || m == 63 { 2 } else { 1 };
                relief = 205;
            } else if m == 55 && (du % 4 < 2) {
                color = 6;
                kind = 2;
                relief = 215;
            }

            // 2. Elongated horizontal oak-leaf medallion (*dubove lystia*, breaks 4-fold symmetry -> genuine cmm!)
            let oak_x = du;
            let oak_y = dv * 3 / 2; // elliptical / rhombic elongation along X!
            let oak_d = oak_x + oak_y;
            if oak_d <= 44 {
                // Scalloped oak-leaf lobes along the horizontal axis
                let lobe = ((oak_x % 12) - 6).abs();
                if oak_d >= 36 && oak_d <= 42 - lobe / 2 {
                    color = if oak_d == 36 { 2 } else { 4 }; // Carpathian pine green oak leaf!
                    relief = 200;
                } else if (24..=31).contains(&oak_d) {
                    color = if oak_d == 31 || oak_d == 24 { 2 } else { 1 };
                    relief = 215;
                } else if (12..=19).contains(&oak_d) {
                    color = if oak_d == 16 { 6 } else { 3 }; // golden ochre inner ring
                    kind = if color == 6 { 2 } else { 0 };
                    relief = 225;
                } else if oak_d <= 8 {
                    color = if oak_d <= 2 { 5 } else { 1 };
                    relief = 220;
                }
            }

            // 3. Central vein and acorn buds along horizontal axis (dv small)
            if dv <= 2 && (10..=48).contains(&du) && color == 0 {
                color = if du % 6 == 0 { 6 } else { 2 };
                kind = if color == 6 { 2 } else { 0 };
                relief = 185;
            }

            // 4. Staggered crimson-gold diamond rosettes at the glide-reflection midpoints
            if color == 0 && ms <= 20 {
                if (15..=19).contains(&ms) {
                    color = if ms == 19 { 2 } else { 1 };
                    relief = 195;
                } else if (7..=11).contains(&ms) {
                    color = 3;
                    relief = 200;
                } else if ms <= 4 {
                    color = 6;
                    kind = 2;
                    relief = 230;
                }
            }

            let reveal = if color == 0 {
                255
            } else {
                clamp_u8((m as f32 / 64.0) * 230.0)
            };
            p.set(x as i32, y as i32, color, reveal, kind, relief);
        }
    }

    p
}

/// Scene 2C: Crystallographic wallpaper group `p4m` — Carpathian 8-pointed *Rozha* / *Alatyr* solar star.
/// Full square dihedral `D4` symmetry: invariant under horizontal mirror, vertical mirror,
/// 90-degree rotations, and diagonal transpose `f(x, y) == f(y, x)`.
pub fn wallpaper_p4m() -> Pattern {
    const N: u32 = 128;
    let mut p = Pattern::new(N, N);

    for y in 0..N {
        for x in 0..N {
            let (u, v) = fold_mirror_128(x, y);
            // Canonicalize under diagonal reflection (u, v) <-> (v, u) => full D4 / p4m symmetry!
            let (a, b) = if u <= v { (u / 2, v / 2) } else { (v / 2, u / 2) };
            // 0 <= a <= b <= 63
            let m = a + b;
            let r2 = a * a + b * b;

            let (mut color, mut kind, mut relief) = (0u8, 0u8, 0u8);

            // 1. Radiant 8-pointed *Rozha* star petals:
            // Cardinal petals along a small (0..12), diagonal petals along b - a small!
            let on_cardinal = a <= 10 && b <= 46 && (a + b / 3 <= 16);
            let on_diagonal = (b - a) <= 9 && b <= 38 && m <= 66;

            if on_cardinal || on_diagonal {
                let edge_card = a == 10 || b == 46 || (a + b / 3 == 16);
                let edge_diag = (b - a) == 9 || b == 38 || m == 66;
                let inner_spine = (a <= 2 && b <= 36) || ((b - a) <= 1 && b <= 30);
                if inner_spine {
                    color = if b % 5 == 0 { 6 } else { 3 };
                    kind = if color == 6 { 2 } else { 0 };
                    relief = 235;
                } else if (on_cardinal && edge_card && !on_diagonal)
                    || (on_diagonal && edge_diag && !on_cardinal)
                {
                    color = 2; // crisp charcoal contour
                    relief = 200;
                } else {
                    color = 1; // blazing madder crimson petals
                    relief = 220;
                }
            }

            // 2. Central *Alatyr* sunburst jewel
            if r2 <= 144 {
                if m <= 4 {
                    color = 5; // pearl ivory eye
                    relief = 240;
                } else if m <= 9 {
                    color = 6; // metallic gold ring
                    kind = 2;
                    relief = 245;
                } else {
                    color = 2;
                    relief = 215;
                }
            }

            // 3. Stepped octagonal outer garland connecting neighboring stars
            if color == 0 && (53..=59).contains(&b) {
                let notch = a % 12;
                if b == 53 || b == 59 {
                    color = 2;
                    relief = 185;
                } else if notch == 6 {
                    color = 6;
                    kind = 2;
                    relief = 225;
                } else {
                    color = 1;
                    relief = 195;
                }
            }

            // 4. Corner Carpathian fir-leaf diamonds (at a, b near 63)
            let ca = 63 - a;
            let cb = 63 - b;
            let cm = ca + cb;
            if color == 0 && cm <= 24 {
                if (19..=23).contains(&cm) {
                    color = if cm == 23 { 2 } else { 4 };
                    relief = 195;
                } else if (10..=15).contains(&cm) {
                    color = 1;
                    relief = 205;
                } else if cm <= 6 {
                    color = 6;
                    kind = 2;
                    relief = 230;
                }
            }

            // 5. Delicate star sparkles floating in the linen between petals
            if color == 0 && (b - 42).abs() + (a - 24).abs() <= 4 {
                color = if a == 24 && b == 42 { 6 } else { 3 };
                kind = if color == 6 { 2 } else { 0 };
                relief = 195;
            }

            let reveal = if color == 0 {
                255
            } else {
                clamp_u8((b as f32 / 63.0) * 225.0)
            };
            p.set(x as i32, y as i32, color, reveal, kind, relief);
        }
    }

    p
}

// ------------------------------------------------------------------ Scene 3 & 5: Derevo Zhyttia

/// Scene 3 & 5: Sacred three-tier Carpathian Tree of Life (*Derevo Zhyttia*) ceremonial *rushnyk*.
/// Size `192 x 256` (`y = 0` at bottom hem, `y = 255` at top crown), exact bilateral symmetry
/// `f(x, y) == f(191 - x, y)`, and bottom-to-top radial reveal ordering.
pub fn derevo_zhyttia_pattern() -> Pattern {
    const W: i32 = 192;
    const H: i32 = 256;
    let mut p = Pattern::new(W as u32, H as u32);
    let mid_l = W / 2 - 1; // 95 (paired with 96)

    // Helper: compute ceremonial bottom-to-top reveal order (0..248) with slight center-outward lead.
    let reveal_at = |x: i32, y: i32, bias: f32| -> u8 {
        let dx = ((2 * x - (W - 1)).abs() as f32) / (W as f32);
        let yn = (y as f32) / (H as f32);
        clamp_u8((yn * 0.84 + dx * 0.14 + bias) * 242.0)
    };

    // 1. Lower & upper ceremonial hem runners (*merezhka* + *kryvulka* trim)
    for x in 6..=mid_l {
        // Bottom hem bands (y = 8..24)
        let tooth = ((x % 12) - 6).abs();
        p.set_sym_x(x, 8, 2, reveal_at(x, 8, 0.0), 3, 150);
        p.set_sym_x(x, 10, 1, reveal_at(x, 10, 0.0), 0, 185);
        for h in 0..=(5 - tooth.min(5)) {
            let y = 12 + h;
            let col = if h == 5 - tooth.min(5) { 2 } else { 1 };
            p.set_sym_x(x, y, col, reveal_at(x, y, 0.0), 0, 195);
        }
        if tooth == 0 {
            p.set_sym_x(x, 14, 6, reveal_at(x, 14, 0.01), 2, 230);
        }
        p.set_sym_x(x, 20, 2, reveal_at(x, 20, 0.0), 0, 175);
        if x % 4 != 2 {
            p.set_sym_x(x, 22, 6, reveal_at(x, 22, 0.01), 2, 210);
        }
        p.set_sym_x(x, 24, 1, reveal_at(x, 24, 0.0), 0, 185);

        // Top crown hem band (y = 240..249)
        p.set_sym_x(x, 241, 1, reveal_at(x, 241, 0.02), 0, 185);
        if (x % 8 - 4).abs() <= 1 {
            p.set_sym_x(x, 244, 6, reveal_at(x, 244, 0.02), 2, 225);
            p.set_sym_x(x, 245, 1, reveal_at(x, 245, 0.02), 0, 195);
        }
        p.set_sym_x(x, 248, 2, reveal_at(x, 248, 0.02), 3, 155);
    }

    // 2. Vertical framing borders on both sides (x = 8..20 and mirrored)
    for y in 12i32..=244 {
        let zig = ((y % 16) - 8).abs();
        let bx = 11 + zig / 2;
        let r = reveal_at(bx, y, 0.03);
        p.set_sym_x(8, y, 2, r, 0, 160);
        p.set_sym_x(bx, y, 1, r, 0, 195);
        p.set_sym_x(bx + 1, y, 1, r, 0, 195);
        if y % 8 == 0 {
            p.set_sym_x(bx + 1, y, 6, r.saturating_add(4), 2, 230);
        }
        p.set_sym_x(19, y, 2, r, 0, 160);
        if y % 4 == 0 {
            p.set_sym_x(21, y, 1, r, 0, 175);
        }
    }

    // 3. TIER 1 — Earthen Ritual Vessel (*Vazon*, y = 27..74)
    for y in 27..=74 {
        // Classic stepped Carpathian goblet / amphora silhouette
        let half_w = if y < 34 {
            // Flared pedestal foot
            22 - (y - 27) * 2
        } else if y < 40 {
            // Narrow stem waist
            10 + (y - 34)
        } else if y < 58 {
            // Swelling earthen belly
            16 + ((y - 40) * 16) / 18
        } else if y < 68 {
            // Tapered shoulder
            32 - ((y - 58) * 14) / 10
        } else {
            // Flared chalice rim
            18 + (y - 68) * 2
        };

        for dx in 0..=half_w {
            let x = mid_l - dx;
            let r = reveal_at(x, y, -0.02);
            let is_edge = dx >= half_w - 1 || y == 27 || y == 74;
            let in_belly = (42..=64).contains(&y);
            // Embedded fertility *romb* diamond on the belly of the vessel
            let d_romb = dx + (y - 53).abs();
            let (col, kind, rel) = if is_edge {
                (2, 0, 200)
            } else if in_belly && d_romb <= 11 {
                if d_romb == 11 || d_romb == 10 {
                    (2, 0, 210)
                } else if d_romb <= 3 {
                    (6, 2, 240)
                } else if (dx + y) % 2 == 0 {
                    (3, 0, 220)
                } else {
                    (5, 0, 200)
                }
            } else if y == 39 || y == 68 || y == 71 {
                (6, 2, 230)
            } else {
                (1, 0, 210)
            };
            p.set_sym_x(x, y, col, r, kind, rel);
        }

        // Sweeping scrolled vessel handles (y = 44..64)
        if (44..=64).contains(&y) {
            let hy = (y - 54).abs();
            let handle_x = mid_l - (34 + (10 - hy) / 2);
            let r = reveal_at(handle_x, y, 0.0);
            p.set_sym_x(handle_x, y, 2, r, 0, 185);
            p.set_sym_x(handle_x - 1, y, 1, r, 0, 195);
            if hy >= 8 {
                for fill in 0..6 {
                    p.set_sym_x(handle_x + fill, y, 1, r, 0, 185);
                }
            }
        }
    }

    // 4. TIER 2 — Sacred Central Axis / Trunk (y = 74..186)
    for y in 74..=186 {
        let swell = if (y - 74) % 28 < 8 { 2 } else { 0 };
        let trunk_w = 3 + swell;
        for dx in 0..=trunk_w {
            let x = mid_l - dx;
            let r = reveal_at(x, y, -0.02);
            let (col, kind, rel) = if dx == trunk_w {
                (2, 0, 200)
            } else if dx == 0 && (y % 4 < 2) {
                (6, 2, 235)
            } else if swell > 0 && dx <= 2 {
                (3, 0, 220)
            } else {
                (1, 0, 210)
            };
            p.set_sym_x(x, y, col, r, kind, rel);
        }
    }

    // 5. Three ascending pairs of flowering branches with stepped oak leaves & *rozha* blossoms
    let branches: [(i32, i32, i32); 3] = [
        (82, 56, 22),  // lower sweeping boughs
        (118, 62, 26), // middle grand boughs
        (154, 48, 22), // upper crown boughs
    ];
    for &(y0, span, rise) in &branches {
        for s in 0..=span {
            let t = s as f32 / span as f32;
            let bx = mid_l - (4 + s);
            // Graceful upward-curving Carpathian folk S-curve
            let by = y0 + ((t * t * 0.75 + t * 0.25) * rise as f32).round() as i32;
            let r = reveal_at(bx, by, 0.0);
            for dy in -1..=1 {
                let col = if dy == -1 { 2 } else { 1 };
                p.set_sym_x(bx, by + dy, col, r, 0, 200);
            }
            // Paired Carpathian fir / oak leaves sprouting along the bough
            if s > 10 && s < span - 8 && s % 14 == 0 {
                for l in 1..=8 {
                    let ly = by + l;
                    let lx = bx + l / 2;
                    let lr = reveal_at(lx, ly, 0.01);
                    p.set_sym_x(lx, ly, 4, lr, 0, 195);
                    p.set_sym_x(lx - 1, ly, 4, lr, 0, 195);
                    if l == 8 {
                        p.set_sym_x(lx, ly + 1, 2, lr, 0, 185);
                    }
                    // Lower curling bud
                    let by2 = by - l / 2 - 2;
                    p.set_sym_x(bx - l / 3, by2, 3, lr, 0, 190);
                }
            }
        }
        // Blooming 8-pointed *rozha* flower at the tip of every branch!
        let fx = mid_l - (4 + span);
        let fy = y0 + rise + 2;
        let fr = reveal_at(fx, fy, 0.02);
        for dy in -9i32..=9 {
            for dx in -9i32..=9 {
                let ax = dx.abs();
                let ay = dy.abs();
                let m = ax + ay;
                let in_petal = (ax <= 2 && ay <= 9)
                    || (ay <= 2 && ax <= 9)
                    || ((ax - ay).abs() <= 2 && m <= 12);
                if in_petal {
                    let (col, kind, rel) = if m <= 2 {
                        (6, 2, 240)
                    } else if m <= 4 {
                        (5, 0, 225)
                    } else if ax == 9 || ay == 9 || m == 12 {
                        (2, 0, 200)
                    } else {
                        (1, 0, 220)
                    };
                    p.set_sym_x(fx + dx, fy + dy, col, fr, kind, rel);
                }
            }
        }
    }

    // 6. Dual mirrored pairs of Carpathian folk songbirds (*ptakhy*) facing the central tree!
    // Each bird is drawn on the left half facing right (+x toward trunk) and mirrored to the right half!
    let birds: [(i32, i32, bool); 2] = [
        (56, 98, false), // lower perched songbirds above the first boughs
        (52, 146, true), // upper heraldic songbirds with raised wings
    ];
    for &(cx, cy, upper) in &birds {
        // Stepped cross-stitch folk bird body: plump chest, curved neck, head, beak facing trunk, fan tail
        for dy in -10..=14 {
            for dx in -16..=14 {
                let x = cx + dx;
                let y = cy + dy;
                // Body oval
                let in_body = (dx + 2) * (dx + 2) * 3 + (dy + 1) * (dy + 1) * 5 <= 260;
                // Neck & head toward +dx (facing center trunk)
                let in_head = (dx - 8) * (dx - 8) + (dy - 7) * (dy - 7) <= 20;
                let in_neck = (3..=9).contains(&dx) && (0..=7).contains(&dy);
                // Pointed beak pointing inward (+dx)
                let in_beak = (6..=8).contains(&dy) && (12..=15).contains(&dx) && (dx - 12) + (dy - 7).abs() <= 3;
                // Crown crest on head
                let in_crest = (11..=13).contains(&dy) && (dx == 6 || dx == 8 || dx == 10);
                // Sweeping stepped tail feathers to the left (-dx, +dy)
                let in_tail = (-16..=-6).contains(&dx) && (-2..=10).contains(&dy) && (dy - (-dx - 5)).abs() <= 3;
                // Raised heraldic wing for upper birds
                let in_wing = upper && (-12..=2).contains(&dx) && (4..=12).contains(&dy) && (dy - (4 - dx / 2)).abs() <= 3;
                // Perched legs
                let in_legs = (dx == 0 || dx == 3) && (-10..=-5).contains(&dy);

                if in_beak {
                    p.set_sym_x(x, y, 6, reveal_at(x, y, 0.02), 2, 235);
                } else if in_legs {
                    p.set_sym_x(x, y, 2, reveal_at(x, y, 0.0), 0, 185);
                } else if in_crest {
                    p.set_sym_x(x, y, 3, reveal_at(x, y, 0.02), 0, 215);
                } else if in_body || in_head || in_neck || in_tail || in_wing {
                    // Eye detail
                    if dx == 9 && dy == 8 {
                        p.set_sym_x(x, y, 5, reveal_at(x, y, 0.03), 0, 240);
                    } else if dx == 8 && dy == 8 {
                        p.set_sym_x(x, y, 2, reveal_at(x, y, 0.03), 0, 230);
                    } else if in_tail && (dx + dy) % 3 == 0 {
                        p.set_sym_x(x, y, 6, reveal_at(x, y, 0.02), 2, 230);
                    } else if in_wing && (dx + dy) % 2 == 0 {
                        p.set_sym_x(x, y, 3, reveal_at(x, y, 0.02), 0, 220);
                    } else if in_body && dx <= -1 && (-1..=4).contains(&dy) {
                        // Charcoal-and-gold decorative wing inlay on the bird's flank
                        let col = if (dx + dy) % 2 == 0 { 2 } else { 6 };
                        let kind = if col == 6 { 2 } else { 0 };
                        p.set_sym_x(x, y, col, reveal_at(x, y, 0.01), kind, 225);
                    } else {
                        p.set_sym_x(x, y, 1, reveal_at(x, y, 0.01), 0, 215);
                    }
                }
            }
        }
    }

    // 7. TIER 3 — Radiant Celestial Solar Crown (*Rozha* + Golden Brocade Rays, y = 178..236)
    let sun_y = 207;
    for dy in -28i32..=28 {
        for dx in 0i32..=28 {
            let x = mid_l - dx;
            let y = sun_y + dy;
            let ax = dx;
            let ay = dy.abs();
            let m = ax + ay;
            let r2 = ax * ax + ay * ay;

            // 8-pointed stepped solar rays
            let card_ray = ax <= 5 && ay <= 27 && (ax * 3 + ay <= 32);
            let horiz_ray = ay <= 5 && ax <= 27 && (ay * 3 + ax <= 32);
            let diag_ray = (ax - ay).abs() <= 4 && m <= 36;
            let inner_disk = r2 <= 160;

            if card_ray || horiz_ray || diag_ray || inner_disk {
                let rev = reveal_at(x, y, 0.03);
                let (col, kind, rel) = if r2 <= 16 {
                    (5, 2, 250) // blazing ivory solar core
                } else if r2 <= 64 {
                    (6, 2, 250) // pure metallic gold brocade inner sun
                } else if r2 <= 110 {
                    (1, 0, 230) // deep crimson ring
                } else if r2 <= 160 {
                    if (ax + ay) % 3 == 0 { (6, 2, 240) } else { (2, 0, 215) }
                } else if (ax <= 1 || ay <= 1 || (ax - ay).abs() <= 1) && m <= 32 {
                    (6, 2, 245) // golden spine along all 8 solar rays!
                } else if m == 36 || ax == 27 || ay == 27 {
                    (2, 0, 205) // crisp charcoal ray outline
                } else {
                    (1, 0, 225) // crimson flame rays
                };
                p.set_sym_x(x, y, col, rev, kind, rel);
            }
        }
    }

    // Companion celestial stars flanking the solar crown (exact bilateral symmetry!)
    for &(sx, sy) in &[(42, 214), (34, 186)] {
        let rev = reveal_at(sx, sy, 0.04);
        for dy in -7i32..=7 {
            for dx in -7i32..=7 {
                let ax = dx.abs();
                let ay = dy.abs();
                let m = ax + ay;
                if ax == 0 && ay == 0 {
                    p.set_sym_x(sx, sy, 6, rev, 2, 240);
                } else if (ax == 0 || ay == 0) && m <= 7 {
                    let c = if m == 7 { 2 } else if m <= 2 { 6 } else { 1 };
                    let k = if c == 6 { 2 } else { 0 };
                    p.set_sym_x(sx + dx, sy + dy, c, rev, k, 215);
                } else if ax == ay && ax <= 5 {
                    p.set_sym_x(sx + dx, sy + dy, 3, rev, 0, 205);
                }
            }
        }
    }

    p
}

// ------------------------------------------------------------------ Scene 4: Carpathian Kylym

/// Scene 4: Stepped geometric Carpathian *kylym* flat-weave tapestry (128x128).
/// Authentic natural-dye stepped diamonds (*zubtsi*), zigzags (*blyskavka*), and weft stripes.
pub fn kylym_pattern() -> Pattern {
    const N: u32 = 128;
    let mut p = Pattern::new(N, N);

    for y in 0..N {
        for x in 0..N {
            // Quantize diagonal steps into 2-cell weft terraces for authentic slit-tapestry silhouette
            let qx = (x / 2) * 2;
            let qy = (y / 2) * 2;
            let (u, v) = fold_mirror_128(qx, qy);
            let du = u / 2;
            let dv = v / 2;

            // Stepped concentric *kylym* diamond terraces
            let step_m = (du / 2) * 2 + (dv / 2) * 2;
            // Lightning chevron *blyskavka* wave
            let wave_y = ((x as i32).rem_euclid(32) - 16).abs();
            let chevron_d = ((y as i32 - 16).rem_euclid(64) - 32).abs();

            let (color, kind, relief) = if step_m <= 10 {
                // Radiant saffron-gold & ivory diamond core
                if step_m <= 4 {
                    (5, 1, 235)
                } else {
                    (6, 2, 240)
                }
            } else if step_m <= 22 {
                // Deep woad indigo / charcoal terrace
                (2, 1, 210)
            } else if step_m <= 36 {
                // Bold madder crimson main stepped diamond
                if step_m == 30 && (du % 4 == 0) {
                    (5, 1, 225)
                } else {
                    (1, 1, 220)
                }
            } else if step_m <= 44 {
                // Saffron ochre serrated step
                (3, 1, 215)
            } else if step_m <= 54 {
                // Carpathian forest pine wool band
                (4, 1, 205)
            } else if (chevron_d - wave_y).abs() <= 4 {
                // Serrated *blyskavka* zigzag ribbon in ivory & crimson
                if (chevron_d - wave_y).abs() <= 1 {
                    (5, 1, 220)
                } else {
                    (1, 1, 210)
                }
            } else if (y / 4) % 4 == 0 {
                // Horizontal natural-dye weft bars (charcoal/indigo ground)
                (2, 1, 185)
            } else if (y / 4) % 4 == 2 {
                (1, 1, 195)
            } else {
                // Warm raw wool ochre-ivory weft weave
                (3, 1, 190)
            };

            let reveal = clamp_u8((step_m as f32 / 126.0) * 220.0);
            p.set(x as i32, y as i32, color, reveal, kind, relief);
        }
    }

    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wallpaper_p2mm_symmetry_is_exact() {
        let p = wallpaper_p2mm();
        assert_eq!((p.width, p.height), (128, 128));
        assert!(p.coverage() > 0.25 && p.coverage() < 0.85, "coverage {}", p.coverage());
        for y in 0..p.height {
            for x in 0..p.width {
                let c = p.get(x, y);
                let mx = p.get(p.width - 1 - x, y);
                let my = p.get(x, p.height - 1 - y);
                let r180 = p.get(p.width - 1 - x, p.height - 1 - y);
                assert_eq!(c[0], mx[0], "p2mm horizontal mirror failed at ({x},{y})");
                assert_eq!(c[0], my[0], "p2mm vertical mirror failed at ({x},{y})");
                assert_eq!(c[0], r180[0], "p2mm 180-deg rotation failed at ({x},{y})");
                assert!(c[0] <= 6, "invalid color id {}", c[0]);
            }
        }
    }

    #[test]
    fn wallpaper_cmm_centered_rhombic_symmetry_is_exact() {
        let p = wallpaper_cmm();
        assert_eq!((p.width, p.height), (128, 128));
        assert!(p.coverage() > 0.25 && p.coverage() < 0.85, "coverage {}", p.coverage());
        let half = p.width / 2;
        let mut breaks_p4m = false;
        for y in 0..p.height {
            for x in 0..p.width {
                let c = p.get(x, y);
                let mx = p.get(p.width - 1 - x, y);
                let my = p.get(x, p.height - 1 - y);
                let centered = p.get((x + half) % p.width, (y + half) % p.height);
                assert_eq!(c[0], mx[0], "cmm horizontal mirror failed at ({x},{y})");
                assert_eq!(c[0], my[0], "cmm vertical mirror failed at ({x},{y})");
                assert_eq!(c[0], centered[0], "cmm centered half-shift failed at ({x},{y})");
                if c[0] != p.get(y, x)[0] {
                    breaks_p4m = true;
                }
            }
        }
        assert!(breaks_p4m, "cmm motif should be genuinely rhombic (distinct from p4m)");
    }

    #[test]
    fn wallpaper_p4m_dihedral_symmetry_is_exact() {
        let p = wallpaper_p4m();
        assert_eq!((p.width, p.height), (128, 128));
        assert!(p.coverage() > 0.25 && p.coverage() < 0.85, "coverage {}", p.coverage());
        for y in 0..p.height {
            for x in 0..p.width {
                let c = p.get(x, y);
                let mx = p.get(p.width - 1 - x, y);
                let my = p.get(x, p.height - 1 - y);
                let diag = p.get(y, x);
                let rot90 = p.get(p.height - 1 - y, x);
                assert_eq!(c[0], mx[0], "p4m mirror X failed at ({x},{y})");
                assert_eq!(c[0], my[0], "p4m mirror Y failed at ({x},{y})");
                assert_eq!(c[0], diag[0], "p4m diagonal transpose failed at ({x},{y})");
                assert_eq!(c[0], rot90[0], "p4m 90-deg rotation failed at ({x},{y})");
            }
        }
    }

    #[test]
    fn derevo_zhyttia_bilateral_symmetry_and_vertical_stitch_progression() {
        let p = derevo_zhyttia_pattern();
        assert_eq!((p.width, p.height), (192, 256));
        assert!(p.coverage() > 0.22 && p.coverage() < 0.80, "coverage {}", p.coverage());

        let (mut sum_bot, mut cnt_bot) = (0u64, 0u64);
        let (mut sum_mid, mut cnt_mid) = (0u64, 0u64);
        let (mut sum_top, mut cnt_top) = (0u64, 0u64);

        for y in 0..p.height {
            for x in 0..p.width {
                let c = p.get(x, y);
                let m = p.get(p.width - 1 - x, y);
                assert_eq!(c[0], m[0], "Tree of Life bilateral color mismatch at ({x},{y})");
                assert_eq!(c[1], m[1], "Tree of Life bilateral reveal mismatch at ({x},{y})");
                if c[0] > 0 {
                    if y < 75 {
                        sum_bot += u64::from(c[1]);
                        cnt_bot += 1;
                    } else if y < 175 {
                        sum_mid += u64::from(c[1]);
                        cnt_mid += 1;
                    } else {
                        sum_top += u64::from(c[1]);
                        cnt_top += 1;
                    }
                }
            }
        }
        assert!(cnt_bot > 500 && cnt_mid > 1000 && cnt_top > 500);
        let mean_bot = sum_bot as f64 / cnt_bot as f64;
        let mean_mid = sum_mid as f64 / cnt_mid as f64;
        let mean_top = sum_top as f64 / cnt_top as f64;
        assert!(
            mean_bot < mean_mid && mean_mid < mean_top,
            "Tree of Life must stitch upwards: bot={mean_bot:.1}, mid={mean_mid:.1}, top={mean_top:.1}"
        );
    }

    #[test]
    fn kryvulka_and_kylym_have_rich_stitch_coverage() {
        let k = kryvulka_pattern();
        let ky = kylym_pattern();
        assert!(k.coverage() > 0.20 && k.coverage() < 0.85, "kryvulka coverage {}", k.coverage());
        assert!(ky.coverage() > 0.90, "kylym is a full flat-weave tapestry: {}", ky.coverage());
    }
}
