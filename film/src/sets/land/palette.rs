//! cathedra's 64 colours (its LOOK.md): eight ramps of eight, dark to light,
//! darks leaning to ink, lights leaning warm. Every pixel of a land shot is
//! pressed to the nearest of them, through a table of 32³ colours.

/// The palette (sRGB): stone, lime, wood, ruby, gold, green, ice, rose.
pub const PALETTE: [u32; 64] = [
    0x0b0a14, 0x1d1b2a, 0x2f2c3f, 0x413d55, 0x5d5a72, 0x848197, 0xaba8bb, 0xd2cfe0, //
    0x1a1420, 0x3a2f35, 0x5a4b49, 0x7a665e, 0x998473, 0xb7a38a, 0xd6c3a1, 0xf4e2b8, //
    0x140c10, 0x2d1c19, 0x452c22, 0x5e3c2b, 0x795037, 0x966945, 0xb38152, 0xd09a60, //
    0x1c0810, 0x420e17, 0x67131e, 0x8d1925, 0xae272d, 0xc93d36, 0xe4543f, 0xff6a48, //
    0x2a1008, 0x5c2e0f, 0x8d4b16, 0xbf691d, 0xde8933, 0xe9ac5a, 0xf4cf81, 0xfff2a8, //
    0x08140c, 0x132d17, 0x1e4523, 0x295e2e, 0x417a3b, 0x679b4a, 0x8ebb59, 0xb4dc68, //
    0x0a0e1f, 0x141f3a, 0x1f3155, 0x2e4672, 0x45638f, 0x6685ad, 0x91aecb, 0xc6dbeb, //
    0x140824, 0x311242, 0x4e1d5f, 0x6b277d, 0x8d3f94, 0xb365a4, 0xd98ab4, 0xffb0c4, //
];

/// Steps a side of the pressing table.
pub const PRESS: u32 = 32;

fn encoded(c: u32) -> [f32; 3] {
    [(c >> 16) & 255, (c >> 8) & 255, c & 255].map(|v| v as f32 / 255.0)
}

/// sRGB (0..1) to OKLab, where distance is what the eye sees.
fn oklab(c: [f32; 3]) -> [f32; 3] {
    let lin = c.map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
    let [r, g, b] = lin;
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// For each of `PRESS`³ colours (red along a row, blue picking one of
/// `PRESS` blocks, green down), the nearest palette colour's bytes, its
/// index in the palette times four in alpha (for palette cycling).
pub fn press() -> Vec<u8> {
    let pal = PALETTE.map(|p| oklab(encoded(p)));
    let n = PRESS as usize;
    let inv = 1.0 / (n - 1) as f32;
    let mut out = Vec::with_capacity(n * n * n * 4);
    for g in 0..n {
        let gf = g as f32 * inv;
        for b in 0..n {
            let bf = b as f32 * inv;
            for r in 0..n {
                let q = oklab([r as f32 * inv, gf, bf]);
                let k = pal
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        let dist = |e: &[f32; 3]| {
                            let d = [e[0] - q[0], e[1] - q[1], e[2] - q[2]];
                            d[0] * d[0] + 1.6 * (d[1] * d[1] + d[2] * d[2])
                        };
                        dist(a).total_cmp(&dist(b))
                    })
                    .map_or(0, |(k, _)| k);
                let p = PALETTE.get(k).copied().unwrap_or(0);
                out.extend([(p >> 16) as u8, (p >> 8) as u8, p as u8, (k * 4) as u8]);
            }
        }
    }
    out
}

/// The palette as sRGB 0..1, for the shader.
pub fn colours() -> [[f32; 4]; 64] {
    PALETTE.map(|c| {
        let [r, g, b] = encoded(c);
        [r, g, b, 1.0]
    })
}
