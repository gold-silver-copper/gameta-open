//! Windows of streamed Web Mercator tiles on the GPU: per level, a
//! `span` x `span` tile window of a [`Pyramid`] at some zoom round a point,
//! one layer of a texture array (with mipmaps made per tile, so distant and
//! grazing ground filters instead of shimmering), filled as tiles arrive
//! (downloading in the background, or at once when
//! [`crate::assets::blocking`] is set for headless shots). Each level may
//! take its tiles from a different pyramid (the USGS imagery over the US,
//! Sentinel-2 elsewhere). Sentinel-2, the terrain and streamed raster
//! layers go through it; `engine::geo::tiles` in WGSL reads the windows.

use crate::assets::Pyramid;
use crate::gfx::Gpu;

pub const TILE: u32 = 256;
/// Mip levels of a tile (256 down to 1 texel).
const MIPS: u32 = 9;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Window {
    source: usize,
    zoom: u32,
    x0: u32,
    y0: u32,
    have: u64,
}

/// A tile's texels as the texture takes them.
pub trait TileBytes: Send + Sync + 'static {
    fn texels(&self) -> Option<&[u8]>;
}

impl TileBytes for crate::data::Image {
    fn texels(&self) -> Option<&[u8]> {
        (self.size == [TILE, TILE]).then_some(&self.pixels[..])
    }
}

impl TileBytes for Vec<f32> {
    fn texels(&self) -> Option<&[u8]> {
        (self.len() == (TILE * TILE) as usize).then(|| bytemuck::cast_slice(&self[..]))
    }
}

/// A level's window as the shaders take it (`TileLevel` in tiles.wgsl):
/// zoom (-1: none), the window's x0, y0 and span; the tiles there (bits,
/// row by row, low word first).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct LevelU {
    pub a: [f32; 4],
    pub bits: [u32; 4],
}

impl LevelU {
    pub const NONE: LevelU = LevelU {
        a: [-1.0, 0.0, 0.0, 0.0],
        bits: [0; 4],
    };

    /// The same window with x0, y0 made relative to (lat, lon): the
    /// point's tile coordinates within the window (the terrain's shader
    /// works in offsets from its centre).
    pub fn centred(self, lat: f64, lon: f64) -> LevelU {
        if self.a[0] < 0.0 {
            return self;
        }
        let z = self.a[0] as u32;
        let n = f64::from(1u32 << z);
        let (mx, my) = merc(lat, lon, z);
        LevelU {
            a: [
                self.a[0],
                (mx - f64::from(self.a[1])).rem_euclid(n) as f32,
                (my - f64::from(self.a[2])) as f32,
                self.a[3],
            ],
            bits: self.bits,
        }
    }

    /// The share of the window's tiles that are there.
    pub fn filled(&self) -> f32 {
        let span = self.a[3].max(1.0);
        (self.bits[0].count_ones() + self.bits[1].count_ones()) as f32 / (span * span)
    }
}

/// What a level asks for: a pyramid's window at `zoom` round (lat, lon).
pub struct Want<T: 'static> {
    pub pyramid: &'static Pyramid<T>,
    pub lat: f64,
    pub lon: f64,
    pub zoom: u32,
}

impl<T> Clone for Want<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Want<T> {}

/// The window round (lat, lon) degrees at `zoom`, `span` tiles across:
/// its top-left tile, the point within the middle tiles.
pub fn window_at(lat: f64, lon: f64, zoom: u32, span: u32) -> (u32, u32) {
    let n = 1i64 << zoom;
    let half = i64::from(span / 2);
    let (mx, my) = merc(lat, lon, zoom);
    let x0 = (mx.round() as i64 - half).rem_euclid(n) as u32;
    let y0 = (my.round() as i64 - half).clamp(0, (n - i64::from(span)).max(0)) as u32;
    (x0, y0)
}

/// Web Mercator tile coordinates of (lat, lon) degrees at `zoom`.
pub fn merc(lat: f64, lon: f64, zoom: u32) -> (f64, f64) {
    let n = f64::from(1u32 << zoom);
    let lat = lat.clamp(-85.05, 85.05).to_radians();
    let x = (lon / 360.0 + 0.5).rem_euclid(1.0) * n;
    let y = (1.0 - (std::f64::consts::FRAC_PI_4 + lat / 2.0).tan().ln() / std::f64::consts::PI)
        * 0.5
        * n;
    (x, y)
}

pub struct Cascade {
    tex: wgpu::Texture,
    pub view: wgpu::TextureView,
    texel: u32,
    span: u32,
    mips: u32,
    srgb: bool,
    windows: Vec<Option<Window>>,
    /// Tile indices sorted nearest the window centre first (computed once).
    order: Vec<u32>,
}

impl Cascade {
    /// `levels` windows of `span` x `span` tiles of `format` texels
    /// (`texel` bytes each); `mipmapped` RGBA8 ones get mipmaps (heights,
    /// read texel by texel, don't).
    pub fn new(
        gpu: &Gpu,
        label: &str,
        format: wgpu::TextureFormat,
        texel: u32,
        levels: usize,
        span: u32,
        mipmapped: bool,
    ) -> Cascade {
        let mips = if mipmapped && texel == 4 { MIPS } else { 1 };
        let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: TILE * span,
                height: TILE * span,
                depth_or_array_layers: levels as u32,
            },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let mut order: Vec<u32> = (0..span * span).collect();
        let mid = (span as f32 - 1.0) * 0.5;
        order.sort_by(|a, b| {
            let d = |i: &u32| {
                let (x, y) = ((i % span) as f32 - mid, (i / span) as f32 - mid);
                x * x + y * y
            };
            d(a).total_cmp(&d(b))
        });
        Cascade {
            tex,
            view,
            texel,
            span,
            mips,
            srgb: format.is_srgb(),
            windows: vec![None; levels],
            order,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.windows.iter().all(Option::is_none)
    }

    /// Moves each level's window to what it wants (`None`: off) and
    /// uploads up to `budget` tiles that have arrived, nearest the middle
    /// first. Gives each level's window as the shaders take it.
    pub fn update<T: TileBytes>(
        &mut self,
        gpu: &Gpu,
        want: &[Option<Want<T>>],
        budget: &mut usize,
        until: std::time::Instant,
    ) -> Vec<LevelU> {
        let mut out = vec![LevelU::NONE; self.windows.len()];
        self.update_into(gpu, want, budget, until, &mut out);
        out
    }

    /// Like [`Cascade::update`], writing level uniforms into `out` with no per-frame allocation.
    pub fn update_into<T: TileBytes>(
        &mut self,
        gpu: &Gpu,
        want: &[Option<Want<T>>],
        budget: &mut usize,
        until: std::time::Instant,
        out: &mut [LevelU],
    ) {
        let span = self.span;
        let blocking = crate::assets::blocking();
        if blocking {
            fetch_all(want, span);
        }
        let mut uploaded = 0;
        for i in 0..self.windows.len() {
            let Some(w) = want.get(i).copied().flatten() else {
                if let Some(slot) = self.windows.get_mut(i) {
                    *slot = None;
                }
                if let Some(slot) = out.get_mut(i) {
                    *slot = LevelU::NONE;
                }
                continue;
            };
            let z = w.zoom.min(w.pyramid.max_zoom);
            let source = std::ptr::from_ref(w.pyramid) as usize;
            let (x0, y0) = window_at(w.lat, w.lon, z, span);
            let mut win = match self.windows.get(i).copied().flatten() {
                Some(o) if o.zoom == z && o.x0 == x0 && o.y0 == y0 && o.source == source => o,
                _ => Window {
                    source,
                    zoom: z,
                    x0,
                    y0,
                    have: 0,
                },
            };
            let n = 1u32 << z;
            for &bit in &self.order {
                // At least one tile a call, then until the frame's upload
                // time is spent (each upload builds the tile's mips).
                let late = uploaded > 0 && std::time::Instant::now() > until;
                if win.have & (1 << bit) != 0 || ((*budget == 0 || late) && !blocking) {
                    continue;
                }
                let (dx, dy) = (bit % span, bit / span);
                let (tx, ty) = ((x0 + dx) % n, (y0 + dy).min(n - 1));
                if let Some((zz, t)) = w.pyramid.best(z, tx, ty)
                    && zz == z
                    && let Some(px) = t.texels()
                {
                    self.upload(gpu, i, dx, dy, px);
                    win.have |= 1 << bit;
                    *budget = budget.saturating_sub(1);
                    uploaded += 1;
                }
            }
            if let Some(slot) = self.windows.get_mut(i) {
                *slot = Some(win);
            }
            if let Some(slot) = out.get_mut(i) {
                *slot = LevelU {
                    a: [z as f32, x0 as f32, y0 as f32, span as f32],
                    bits: [win.have as u32, (win.have >> 32) as u32, 0, 0],
                };
            }
        }
    }

    fn upload(&self, gpu: &Gpu, level: usize, dx: u32, dy: u32, px: &[u8]) {
        let mut mip = Vec::new();
        for m in 0..self.mips {
            let size = TILE >> m;
            let data: &[u8] = if m == 0 {
                px
            } else {
                let src = if m == 1 { px } else { &mip };
                mip = halve(src, size * 2, self.srgb);
                &mip
            };
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.tex,
                    mip_level: m,
                    origin: wgpu::Origin3d {
                        x: dx * size,
                        y: dy * size,
                        z: level as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(size * self.texel),
                    rows_per_image: Some(size),
                },
                wgpu::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
            );
        }
    }
}

fn srgb_tables() -> &'static ([f32; 256], [f32; 256]) {
    static TABLES: std::sync::OnceLock<([f32; 256], [f32; 256])> = std::sync::OnceLock::new();
    TABLES.get_or_init(|| {
        let lin = std::array::from_fn(|v| (v as f32 / 255.0).powf(2.2));
        let edges = std::array::from_fn(|k| {
            if k == 0 {
                f32::MIN
            } else {
                (((k as f32 - 0.5) / 255.0).max(0.0)).powf(2.2)
            }
        });
        (lin, edges)
    })
}

/// An RGBA8 square `size` texels across, halved by averaging each 2 x 2
/// (in linear light when `srgb`).
fn halve(px: &[u8], size: u32, srgb: bool) -> Vec<u8> {
    let (lin, edges) = srgb_tables();
    let enc = |v: f32| (edges.partition_point(|e| *e <= v).saturating_sub(1)).min(255) as u8;
    let (s, h) = (size as usize, (size / 2) as usize);
    let mut out = vec![0u8; h * h * 4];
    for y in 0..h {
        let r0 = (2 * y) * s * 4;
        let r1 = (2 * y + 1) * s * 4;
        for x in 0..h {
            let x0 = 2 * x * 4;
            let x1 = (2 * x + 1) * 4;
            let dst = (y * h + x) * 4;
            for c in 0..4 {
                let v00 = px.get(r0 + x0 + c).copied().unwrap_or(0);
                let v10 = px.get(r0 + x1 + c).copied().unwrap_or(0);
                let v01 = px.get(r1 + x0 + c).copied().unwrap_or(0);
                let v11 = px.get(r1 + x1 + c).copied().unwrap_or(0);
                let val = if !srgb || c == 3 {
                    ((u16::from(v00) + u16::from(v10) + u16::from(v01) + u16::from(v11) + 2) >> 2)
                        as u8
                } else {
                    let get = |v: u8| lin.get(usize::from(v)).copied().unwrap_or(0.0);
                    enc((get(v00) + get(v10) + get(v01) + get(v11)) * 0.25)
                };
                if let Some(o) = out.get_mut(dst + c) {
                    *o = val;
                }
            }
        }
    }
    out
}

/// Every tile of the windows `want` asks for, fetched now, eight at a time
/// (headless shots).
fn fetch_all<T: TileBytes>(want: &[Option<Want<T>>], span: u32) {
    let mut jobs = Vec::new();
    for w in want.iter().flatten() {
        let z = w.zoom.min(w.pyramid.max_zoom);
        let (x0, y0) = window_at(w.lat, w.lon, z, span);
        let n = 1u32 << z;
        for bit in 0..(span * span) {
            jobs.push((
                w.pyramid,
                z,
                (x0 + bit % span) % n,
                (y0 + bit / span).min(n - 1),
            ));
        }
    }
    let chunk = jobs.len().div_ceil(8).max(1);
    std::thread::scope(|s| {
        for part in jobs.chunks(chunk) {
            s.spawn(move || {
                for &(p, z, x, y) in part {
                    if let Err(e) = p.fetch_now(z, x, y) {
                        eprintln!("{e}");
                    }
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tile's next mip, texel by texel, is the average of four in linear
    /// light, rounded back to 8 bits as a power would round it (at most a
    /// level off where a float lands on a rounding edge).
    #[test]
    fn a_mip_averages_in_linear_light() {
        let mut seed = 7u32;
        let px: Vec<u8> = (0..16 * 16 * 4)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 24) as u8
            })
            .collect();
        for srgb in [true, false] {
            let half = halve(&px, 16, srgb);
            for (k, out) in half.iter().enumerate() {
                let (t, c) = (k / 4, k % 4);
                let (x, y) = (t % 8, t / 8);
                let lin = |v: u8| {
                    let f = f32::from(v) / 255.0;
                    if srgb && c < 3 { f.powf(2.2) } else { f }
                };
                let get = |xx: usize, yy: usize| px[(yy * 16 + xx) * 4 + c];
                let m = (lin(get(2 * x, 2 * y))
                    + lin(get(2 * x + 1, 2 * y))
                    + lin(get(2 * x, 2 * y + 1))
                    + lin(get(2 * x + 1, 2 * y + 1)))
                    * 0.25;
                let want = if srgb && c < 3 { m.powf(1.0 / 2.2) } else { m };
                let want = (want * 255.0 + 0.5) as i32;
                assert!(
                    (i32::from(*out) - want).abs() <= 1,
                    "texel {k}: {out} for {want}"
                );
            }
        }
    }

    /// The point is always in the window's middle tiles.
    #[test]
    fn windows_centre_on_their_point() {
        for span in [4, 6, 8] {
            let lo = f64::from(span) / 2.0 - 0.5;
            for (lat, lon) in [
                (32.72, -117.16),
                (0.0, 179.99),
                (-60.0, -179.99),
                (84.0, 10.0),
            ] {
                for z in [3, 9, 14] {
                    let (x0, y0) = window_at(lat, lon, z, span);
                    let (mx, my) = merc(lat, lon, z);
                    let n = f64::from(1u32 << z);
                    let dx = (mx - f64::from(x0)).rem_euclid(n);
                    let dy = my - f64::from(y0);
                    assert!((lo..=lo + 1.0).contains(&dx), "{lat},{lon} z{z}: dx {dx}");
                    assert!((0.0..=f64::from(span)).contains(&dy), "{lat},{lon} z{z}");
                    if (f64::from(span)..n - f64::from(span)).contains(&my) {
                        assert!((lo..=lo + 1.0).contains(&dy), "{lat},{lon} z{z}: dy {dy}");
                    }
                }
            }
        }
    }

    /// A mip keeps the mean colour (in linear light) and the alpha.
    #[test]
    fn mips_keep_the_mean() {
        let px: Vec<u8> = [[0u8, 255, 10, 255], [255, 255, 10, 255]]
            .iter()
            .cycle()
            .take(4)
            .flatten()
            .copied()
            .collect();
        let m = halve(&px, 2, true);
        assert_eq!(m.len(), 4);
        // Half of full light, back in sRGB: about 186.
        assert!((180..=192).contains(&m[0]), "{m:?}");
        assert_eq!(m[1], 255);
        assert_eq!(m[2], 10);
        assert_eq!(m[3], 255);
    }
}
