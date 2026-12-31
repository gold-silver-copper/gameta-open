//! Layers of what a simulation keeps: [`Regions`], an owner for every place
//! with smooth borders, and [`Field`], numbers on a grid that change every
//! tick, with the line where they reach a value or where two powers balance.

use crate::base::{Shore, shaders};
use engine::geo::{self, GeoGpu, GeoLayer, Prepare, cells, surface::Ramp};
use engine::gfx::{self, Gpu, PipeDesc, halves};
use std::any::Any;
use std::sync::Arc;

/// Which region each cell of a grid is in: rows north first over `bounds`
/// (north, south, west, east degrees), 0 for none.
#[derive(Clone, Debug, PartialEq)]
pub struct RegionMap {
    pub size: [u32; 2],
    pub bounds: [f64; 4],
    pub ids: Vec<u16>,
}

impl RegionMap {
    /// The world's countries as Natural Earth has them today, 1/10 degree to
    /// a cell; region i + 1 is [`crate::earth::Earth::countries`]'s i.
    pub fn countries() -> RegionMap {
        RegionMap::of([90.0, -90.0, -180.0, 180.0], [3600, 1800], |lat, lon| {
            crate::earth::country_at(lat, lon).map_or(0, |i| i as u16 + 1)
        })
    }

    /// Each cell's region asked of `id` at its middle (lat, lon).
    pub fn of(bounds: [f64; 4], size: [u32; 2], id: impl Fn(f64, f64) -> u16) -> RegionMap {
        let [n, s, w, e] = bounds;
        let [across, down] = size.map(f64::from);
        let ids = (0..size[1])
            .flat_map(|y| (0..size[0]).map(move |x| (x, y)))
            .map(|(x, y)| {
                id(
                    n + (s - n) * (f64::from(y) + 0.5) / down,
                    w + (e - w) * (f64::from(x) + 0.5) / across,
                )
            })
            .collect();
        RegionMap { size, bounds, ids }
    }

    /// The region at (lat, lon), 0 for none: what a click is on.
    pub fn at(&self, lat: f64, lon: f64) -> u16 {
        let [n, s, w, e] = self.bounds;
        let x = (lon - w).rem_euclid(360.0) / (e - w) * f64::from(self.size[0]);
        let y = (n - lat) / (n - s) * f64::from(self.size[1]);
        if x >= f64::from(self.size[0]) || !(0.0..=f64::from(self.size[1])).contains(&y) {
            return 0;
        }
        let row = (y as usize).min((self.size[1] as usize).saturating_sub(1));
        let i = row * self.size[0] as usize + x as usize;
        self.ids.get(i).copied().unwrap_or(0)
    }
}

/// How one region looks now. Colours are from [`crate::shown`].
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Region {
    /// Its ground, alpha for how much of it covers the map.
    pub colour: [f32; 4],
    /// Diagonal stripes over it (land held by another); alpha 0 for none.
    pub stripe: [f32; 4],
    /// Regions of one owner have no border between them; 0 is nobody's.
    pub owner: u32,
    /// Added light, 0 for none (hovered, chosen).
    pub light: f32,
    pub unused: [f32; 2],
}

/// How the borders of [`Regions`] look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Borders {
    /// Between owners.
    pub ink: [f32; 4],
    /// Pixels wide at 1080 rows.
    pub px: f32,
    /// Between one owner's regions.
    pub inner_ink: [f32; 4],
    pub inner_px: f32,
    /// The owner's colour runs deeper along its border, this many pixels in.
    pub glow_px: f32,
    /// Ends at the coast.
    pub on_land: bool,
}

impl Default for Borders {
    fn default() -> Borders {
        Borders {
            ink: crate::shown(0x1a120c, 0.9),
            px: 2.2,
            inner_ink: crate::shown(0x1a120c, 0.35),
            inner_px: 1.0,
            glow_px: 14.0,
            on_land: true,
        }
    }
}

const REGIONS: &str = r"
import package::engine::math::sat;
import package::engine::geo::{GEO, Surf, geo_lift, grid_uv, surface};
import package::board::shore::{km_per_px, land};

struct Region { colour: vec4<f32>, stripe: vec4<f32>, owner: u32, light: f32, a: f32, b: f32 };
struct Look {
    bounds: vec4<f32>,
    ink: vec4<f32>,
    inner: vec4<f32>,
    // Border, inner border, glow (px), ends at the coast.
    px: vec4<f32>,
    // Fade.
    fade: vec4<f32>,
};
@group(3) @binding(0) var<uniform> L: Look;
@group(3) @binding(1) var ids: texture_2d<u32>;
@group(3) @binding(2) var<storage, read> regions: array<Region>;

@vertex fn vs_regions(@builtin(vertex_index) vi: u32) -> Surf { return surface(vi, geo_lift(4e-5)); }

fn id_at(p: vec2<i32>, n: vec2<i32>) -> u32 {
    let round = L.bounds.w - L.bounds.z > 359.0;
    let x = select(clamp(p.x, 0, n.x - 1), (p.x % n.x + n.x) % n.x, round);
    return min(textureLoad(ids, vec2<i32>(x, clamp(p.y, 0, n.y - 1)), 0).r, arrayLength(&regions) - 1u);
}

@fragment fn fs_regions(in: Surf) -> @location(0) vec4<f32> {
    let kpp = km_per_px(in.g);
    if (in.valid < 0.0) { discard; }
    let g = normalize(in.g);
    let uv = grid_uv(g, L.bounds);
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) { discard; }
    let n = vec2<i32>(textureDimensions(ids));
    let p = uv * vec2<f32>(n);
    let mid = vec2<i32>(floor(p));
    let f = p - vec2<f32>(mid) - 0.5;
    let wx = vec3<f32>(0.5 * (0.5 - f.x) * (0.5 - f.x), 0.75 - f.x * f.x, 0.5 * (0.5 + f.x) * (0.5 + f.x));
    let wy = vec3<f32>(0.5 * (0.5 - f.y) * (0.5 - f.y), 0.75 - f.y * f.y, 0.5 * (0.5 + f.y) * (0.5 + f.y));

    // Each owner's share of the nine cells about here, smoothly weighed: the
    // greater has the place, and where two are equal is the border.
    var id: array<u32, 9>;
    var own: array<u32, 9>;
    var w: array<f32, 9>;
    var same = true;
    for (var k = 0; k < 9; k = k + 1) {
        id[k] = id_at(mid + vec2<i32>(k % 3 - 1, k / 3 - 1), n);
        own[k] = regions[id[k]].owner;
        w[k] = wx[k % 3] * wy[k / 3];
        same = same && id[k] == id[0];
    }
    var best = own[4];
    var here = id[4];
    var lead = 1.0;
    var inner = 1.0;
    if (!same) {
        var most = -1.0;
        var next = 0.0;
        for (var i = 0; i < 9; i = i + 1) {
            var sum = 0.0;
            var first = true;
            for (var j = 0; j < 9; j = j + 1) {
                if (own[j] == own[i]) {
                    sum = sum + w[j];
                    if (j < i) { first = false; }
                }
            }
            if (!first) { continue; }
            if (sum > most) { next = max(next, most); most = sum; best = own[i]; } else { next = max(next, sum); }
        }
        lead = most - next;
        most = -1.0;
        next = 0.0;
        for (var i = 0; i < 9; i = i + 1) {
            if (own[i] != best) { continue; }
            var sum = 0.0;
            var first = true;
            for (var j = 0; j < 9; j = j + 1) {
                if (id[j] == id[i]) {
                    sum = sum + w[j];
                    if (j < i) { first = false; }
                }
            }
            if (!first) { continue; }
            if (sum > most) { next = max(next, most); most = sum; here = id[i]; } else { next = max(next, sum); }
        }
        inner = most - next;
    }
    if (best == 0u) { discard; }
    let r = regions[here];
    // A lead of 1.5 is one cell in from the border.
    let cell = (L.bounds.x - L.bounds.y) / f32(n.y) * 111.2;
    let to_px = cell / 1.5 / kpp;
    let px = GEO.view.y;
    var a = r.colour.a;
    var c = r.colour.rgb * (1.0 + r.light) + vec3<f32>(r.light * 0.06);
    if (r.stripe.a > 0.0) {
        let s = abs(fract((in.clip.x + in.clip.y) / (11.0 * px)) - 0.5) * 11.0 * px;
        let k = sat(s - 2.2 * px + 0.5) * r.stripe.a;
        c = mix(c, r.stripe.rgb, k);
        a = max(a, k * 0.75);
    }
    if (L.px.z > 0.0 && lead < 0.98) {
        a = min(a * (1.0 + 0.9 * (1.0 - sat(lead * to_px / (L.px.z * px)))), 0.96);
    }
    let half_in = L.px.y * px * 0.5;
    let half_out = L.px.x * px * 0.5;
    let line_in = (1.0 - smoothstep(half_in - 0.5, half_in + 0.5, inner * to_px)) * L.inner.a * step(0.01, L.px.y);
    c = mix(c, L.inner.rgb, line_in);
    a = max(a, line_in);
    let line = (1.0 - smoothstep(half_out - 0.5, half_out + 0.5, lead * to_px)) * L.ink.a * step(0.01, L.px.x);
    c = mix(c, L.ink.rgb, line);
    a = max(a, line);
    a = a * mix(1.0, land(g, kpp), L.px.w) * L.fade.x;
    return vec4<f32>(c * a, a);
}
";

/// Who holds what: a fixed map of regions, each with an owner and a look
/// that may change every tick for the price of a small buffer. Borders are
/// smooth curves between owners, whatever the grid.
pub struct Regions {
    pub borders: Borders,
    looks: Vec<Region>,
    changed: bool,
    bounds: [f32; 4],
    pipe: wgpu::RenderPipeline,
    shore: Arc<Shore>,
    uniform: wgpu::Buffer,
    table: wgpu::Buffer,
    group: wgpu::BindGroup,
    cells: cells::Cells,
}

impl Regions {
    pub fn new(
        gpu: &Gpu,
        geo: &GeoGpu,
        shore: Arc<Shore>,
        map: &RegionMap,
        borders: Borders,
    ) -> Regions {
        let count = map.ids.iter().max().map_or(1, |m| usize::from(*m) + 1);
        let mut ids = map.ids.clone();
        ids.resize((map.size[0] * map.size[1]) as usize, 0);
        let picture = gpu
            .upload(
                "regions",
                map.size,
                wgpu::TextureFormat::R16Uint,
                bytemuck::cast_slice(&ids),
            )
            .create_view(&Default::default());
        let fs = wgpu::ShaderStages::FRAGMENT;
        let own = gpu::post::layout(
            &gpu.device,
            "regions",
            &[
                gfx::uniform_entry(0, fs, false, 80),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: fs,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                gfx::storage_entry(2, fs, true),
            ],
        );
        let uniform = gpu.empty("regions", wgpu::BufferUsages::UNIFORM, 80);
        let bytes = (count * std::mem::size_of::<Region>()) as u64;
        let table = gpu.empty("region looks", wgpu::BufferUsages::STORAGE, bytes);
        let group = gpu::post::bind(
            &gpu.device,
            "regions",
            &own,
            &[
                uniform.as_entire_binding(),
                wgpu::BindingResource::TextureView(&picture),
                table.as_entire_binding(),
            ],
        );
        let pl = geo.pipeline_layout(gpu, "regions", &[&shore.layout, &own]);
        let module = shaders().with("regions", REGIONS).module(gpu, "regions");
        let pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            depth: geo::depth(false),
            ..PipeDesc::scene(gpu, "regions", &pl, &module, "vs_regions", "fs_regions")
        });
        Regions {
            borders,
            looks: vec![Region::default(); count],
            changed: true,
            bounds: map.bounds.map(|v| v as f32),
            pipe,
            shore,
            uniform,
            table,
            group,
            cells: cells::Cells::all((0, 0)),
        }
    }

    /// Every region's look, by its number (0 is never drawn). Costs nothing
    /// when nothing changed.
    pub fn set(&mut self, looks: &[Region]) {
        for (now, new) in self.looks.iter_mut().zip(looks) {
            self.changed |= now != new;
            *now = *new;
        }
    }
}

impl GeoLayer for Regions {
    fn prepare(&mut self, cx: &mut Prepare<'_>) {
        self.cells = cx.cells;
        let b = &self.borders;
        let u = [
            self.bounds,
            b.ink,
            b.inner_ink,
            [b.px, b.inner_px, b.glow_px, f32::from(u8::from(b.on_land))],
            [cx.fade, 0.0, 0.0, 0.0],
        ];
        let q = &cx.gpu.queue;
        q.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&u));
        if std::mem::take(&mut self.changed) {
            q.write_buffer(&self.table, 0, bytemuck::cast_slice(&self.looks));
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(2, &self.shore.group, &[]);
        pass.set_bind_group(3, &self.group, &[]);
        pass.draw(0..self.cells.count() * 6, 0..1);
        gfx::count_draws(1);
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// What a [`Field`]'s numbers mean.
#[derive(Clone, Debug)]
pub enum Reading {
    /// One number a cell, coloured by a ramp (its colours sRGB, 0..1), with
    /// a line where it is `iso`, and at every `every` from there if that is
    /// over 0.
    Ramp { ramp: Ramp, iso: f32, every: f32 },
    /// Four powers' strengths a cell: the strongest colours the place, more
    /// opaque up to a strength of `full`, and the line is where two are equal.
    /// Under a tenth of `full` nobody is there.
    Powers { colours: [[f32; 4]; 4], full: f32 },
}

/// How a [`Field`] looks. Its colours are from [`crate::shown`]; one
/// brighter than white glows.
#[derive(Clone, Debug)]
pub struct FieldLook {
    pub reading: Reading,
    pub line: [f32; 4],
    /// Pixels wide at 1080 rows, and its glow.
    pub line_px: f32,
    pub glow_px: f32,
    pub on_land: bool,
}

const FIELD: &str = r"
import package::engine::math::sat;
import package::engine::geo::{GEO, Surf, geo_lift, grid_uv, surface};
import package::board::shore::{km_per_px, land, shore_s, smooth_at};

struct Look {
    bounds: vec4<f32>,
    line: vec4<f32>,
    // Line, glow (px), ends at the coast, fade.
    px: vec4<f32>,
    // Powers (1) or a ramp (0), from the last values to these, full; iso.
    how: vec4<f32>,
    // The ramp's first and last value, every.
    ramp: vec4<f32>,
    colours: array<vec4<f32>, 4>,
};
@group(3) @binding(0) var<uniform> L: Look;
@group(3) @binding(1) var was: texture_2d<f32>;
@group(3) @binding(2) var now: texture_2d<f32>;
@group(3) @binding(3) var ramp: texture_2d<f32>;

@vertex fn vs_field(@builtin(vertex_index) vi: u32) -> Surf { return surface(vi, geo_lift(6e-5)); }

fn value(uv: vec2<f32>) -> vec4<f32> {
    return mix(smooth_at(was, uv), smooth_at(now, uv), L.how.y);
}

// The strongest, and by how much it leads.
fn leader(v: vec4<f32>) -> vec3<f32> {
    var best = 0.0;
    var most = v.x;
    var next = -1e9;
    for (var i = 1; i < 4; i = i + 1) {
        if (v[i] > most) { next = most; most = v[i]; best = f32(i); } else { next = max(next, v[i]); }
    }
    return vec3<f32>(best, most, most - next);
}

@fragment fn fs_field(in: Surf) -> @location(0) vec4<f32> {
    let kpp = km_per_px(in.g);
    if (in.valid < 0.0) { discard; }
    let g = normalize(in.g);
    let uv = grid_uv(g, L.bounds);
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) { discard; }
    let v = value(uv);
    // The slope from cells beside this place, not from the pixels beside it:
    // the line keeps its width where the field is flat or the winner changes.
    let n = vec2<f32>(textureDimensions(now));
    let d = 0.5 / n;
    let e = value(uv + vec2<f32>(d.x, 0.0));
    let w = value(uv - vec2<f32>(d.x, 0.0));
    let u = value(uv - vec2<f32>(0.0, d.y));
    let s = value(uv + vec2<f32>(0.0, d.y));
    let down = (L.bounds.x - L.bounds.y) / n.y * 111.2;
    let across = (L.bounds.w - L.bounds.z) / n.x * 111.2 * max(sqrt(1.0 - g.y * g.y), 0.05);
    let px = GEO.view.y;
    var c: vec3<f32>;
    var a: f32;
    var off: f32;
    var ends = 1.0;
    if (L.how.x > 0.5) {
        let l = leader(v);
        let i = i32(l.x);
        let there = smoothstep(L.how.z * 0.05, L.how.z * 0.15, l.y);
        let col = L.colours[i];
        c = col.rgb;
        a = col.a * there * mix(0.35, 1.0, sat(l.y / max(L.how.z, 1e-6)));
        // The runner-up's place, to take the slope of their difference.
        var j = 0;
        var second = -1e9;
        for (var k = 0; k < 4; k = k + 1) {
            if (k != i && v[k] > second) { second = v[k]; j = k; }
        }
        let slope = length(vec2<f32>((e[i] - e[j] - w[i] + w[j]) / across, (u[i] - u[j] - s[i] + s[j]) / down));
        off = l.z / max(slope, 1e-9) / kpp;
        // The line dies away where the weaker of the two does.
        ends = smoothstep(L.how.z * 0.03, L.how.z * 0.14, second);
    } else {
        let t = sat((v.x - L.ramp.x) / max(L.ramp.y - L.ramp.x, 1e-9));
        let col = textureSampleLevel(ramp, shore_s, vec2<f32>(t * 0.996 + 0.002, 0.5), 0.0);
        c = col.rgb;
        a = col.a;
        let slope = length(vec2<f32>((e.x - w.x) / across, (u.x - s.x) / down));
        var rest = v.x - L.how.w;
        if (L.ramp.z > 0.0) { rest = (fract(rest / L.ramp.z + 0.5) - 0.5) * L.ramp.z; }
        off = abs(rest) / max(slope, 1e-9) / kpp;
    }
    let half = L.px.x * px * 0.5;
    let line = (1.0 - smoothstep(half - 0.5, half + 0.5, off)) * L.line.a * step(0.01, L.px.x);
    var glow = 0.0;
    if (L.px.y > 0.0) {
        let k = sat(1.0 - off / (L.px.y * px));
        glow = k * k * L.line.a * 0.55;
    }
    let cut = mix(1.0, land(g, kpp), L.px.z) * L.px.w;
    let under = vec4<f32>(c * a, a);
    let lit = max(line, glow) * ends;
    let mixed = vec4<f32>(L.line.rgb * lit, lit) + under * (1.0 - lit);
    return mixed * cut;
}
";

/// Numbers on a grid over part of the world that change with every tick of a
/// simulation; each new set runs smoothly into the next.
pub struct Field {
    pub look: FieldLook,
    size: [u32; 2],
    bounds: [f32; 4],
    /// Waiting to go to the GPU, and how long the change to it takes.
    fresh: Option<(Vec<f32>, f32)>,
    /// How far from the last values to these, 0..1, and its speed.
    along: f32,
    speed: f32,
    /// Which picture holds the newest.
    newest: usize,
    pictures: [wgpu::Texture; 2],
    groups: [wgpu::BindGroup; 2],
    uniform: wgpu::Buffer,
    pipe: wgpu::RenderPipeline,
    shore: Arc<Shore>,
    cells: cells::Cells,
}

impl Field {
    /// A field of `size` cells over `bounds` (north, south, west, east
    /// degrees), rows north first, all 0 until [`Field::set`].
    pub fn new(
        gpu: &Gpu,
        geo: &GeoGpu,
        shore: Arc<Shore>,
        size: [u32; 2],
        bounds: [f64; 4],
        look: FieldLook,
    ) -> Field {
        let format = match look.reading {
            Reading::Ramp { .. } => wgpu::TextureFormat::R16Float,
            Reading::Powers { .. } => wgpu::TextureFormat::Rgba16Float,
        };
        let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        let pictures = ["field a", "field b"].map(|l| gpu.texture(l, size, format, 1, usage));
        let baked = match &look.reading {
            Reading::Ramp { ramp, .. } => {
                // As the screen shows them, through the renderer's tone curve.
                let texels = ramp.bake();
                let (texels, _) = texels.as_chunks::<4>();
                let lit = texels.iter().flat_map(|[r, g, b, a]| {
                    let rgb = u32::from_be_bytes([0, *r, *g, *b]);
                    crate::shown(rgb, f32::from(*a) / 255.0)
                });
                lit.collect::<Vec<f32>>()
            }
            Reading::Powers { .. } => vec![0.0; 256 * 4],
        };
        let ramp = gpu
            .upload(
                "ramp",
                [256, 1],
                wgpu::TextureFormat::Rgba16Float,
                &halves(&baked),
            )
            .create_view(&Default::default());
        let fs = wgpu::ShaderStages::FRAGMENT;
        let picture = |i| gfx::texture_entry(i, fs, wgpu::TextureViewDimension::D2);
        let bytes = std::mem::size_of::<[[f32; 4]; 9]>() as u64;
        let own = gpu::post::layout(
            &gpu.device,
            "field",
            &[
                gfx::uniform_entry(0, fs, false, bytes),
                picture(1),
                picture(2),
                picture(3),
            ],
        );
        let uniform = gpu.empty("field", wgpu::BufferUsages::UNIFORM, bytes);
        let [a, b] =
            [0, 1].map(|i: usize| pictures.get(i).map(|t| t.create_view(&Default::default())));
        let group = |was: &Option<wgpu::TextureView>, now: &Option<wgpu::TextureView>| {
            let blank = &ramp;
            gpu::post::bind(
                &gpu.device,
                "field",
                &own,
                &[
                    uniform.as_entire_binding(),
                    wgpu::BindingResource::TextureView(was.as_ref().unwrap_or(blank)),
                    wgpu::BindingResource::TextureView(now.as_ref().unwrap_or(blank)),
                    wgpu::BindingResource::TextureView(&ramp),
                ],
            )
        };
        let groups = [group(&b, &a), group(&a, &b)];
        let pl = geo.pipeline_layout(gpu, "field", &[&shore.layout, &own]);
        let module = shaders().with("field", FIELD).module(gpu, "field");
        let pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            depth: geo::depth(false),
            ..PipeDesc::scene(gpu, "field", &pl, &module, "vs_field", "fs_field")
        });
        Field {
            look,
            size,
            bounds: bounds.map(|v| v as f32),
            fresh: None,
            along: 1.0,
            speed: 0.0,
            newest: 0,
            pictures,
            groups,
            uniform,
            pipe,
            shore,
            cells: cells::Cells::all((0, 0)),
        }
    }

    /// New values, reached over `seconds` (give the time to the next tick):
    /// one a cell for a ramp, four for powers, any missing 0.
    pub fn set(&mut self, values: &[f32], seconds: f32) {
        self.fresh = Some((values.to_vec(), seconds));
    }

    fn channels(&self) -> usize {
        match self.look.reading {
            Reading::Ramp { .. } => 1,
            Reading::Powers { .. } => 4,
        }
    }
}

impl GeoLayer for Field {
    fn prepare(&mut self, cx: &mut Prepare<'_>) {
        self.cells = cx.cells;
        self.along = (self.along + self.speed * cx.dt).min(1.0);
        if let Some((mut values, seconds)) = self.fresh.take() {
            let [w, h] = self.size;
            values.resize((w * h) as usize * self.channels(), 0.0);
            self.newest = 1 - self.newest;
            if let Some(t) = self.pictures.get(self.newest) {
                cx.gpu.queue.write_texture(
                    t.as_image_copy(),
                    &halves(&values),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(w * 2 * self.channels() as u32),
                        rows_per_image: None,
                    },
                    t.size(),
                );
            }
            (self.along, self.speed) = if seconds > 0.0 {
                (0.0, 1.0 / seconds)
            } else {
                (1.0, 0.0)
            };
        }
        let l = &self.look;
        let (how, ramp, colours) = match &l.reading {
            Reading::Ramp { ramp, iso, every } => {
                let (lo, hi) = ramp.range();
                (
                    [0.0, self.along, 0.0, *iso],
                    [lo, hi, *every, 0.0],
                    [[0.0; 4]; 4],
                )
            }
            Reading::Powers { colours, full } => {
                ([1.0, self.along, *full, 0.0], [0.0; 4], *colours)
            }
        };
        let [a, b, c, d] = colours;
        let u = [
            self.bounds,
            l.line,
            [
                l.line_px,
                l.glow_px,
                f32::from(u8::from(l.on_land)),
                cx.fade,
            ],
            how,
            ramp,
            a,
            b,
            c,
            d,
        ];
        cx.gpu
            .queue
            .write_buffer(&self.uniform, 0, bytemuck::cast_slice(&u));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(group) = self.groups.get(self.newest) else {
            return;
        };
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(2, &self.shore.group, &[]);
        pass.set_bind_group(3, group, &[]);
        pass.draw(0..self.cells.count() * 6, 0..1);
        gfx::count_draws(1);
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shaders_are_valid() {
        let s = shaders().with("regions", REGIONS).with("field", FIELD);
        engine::shader::validate(&s, &["regions", "field"]).unwrap();
        assert_eq!(std::mem::size_of::<Region>(), 48);
    }

    #[test]
    fn a_click_finds_the_region_drawn_there() {
        let m = RegionMap::of([60.0, 30.0, -10.0, 40.0], [100, 60], |lat, lon| {
            u16::from(lat > 45.0) + 2 * u16::from(lon > 15.0) + 1
        });
        assert_eq!(m.at(50.0, 0.0), 2);
        assert_eq!(m.at(40.0, 20.0), 3);
        assert_eq!(m.at(50.0, 20.0), 4);
        assert_eq!(m.at(50.0, 41.0), 0, "outside");
        assert_eq!(m.at(29.0, 0.0), 0);
        let world = RegionMap::countries();
        let there = usize::from(world.at(48.8, 2.3)) - 1;
        assert_eq!(crate::earth::earth().countries[there].name, "France");
    }
}
