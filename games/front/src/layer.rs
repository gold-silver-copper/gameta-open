//! The war as it lies on the map, in one shader: each power's wash of
//! colour, its army as a swarm of lights, the snow, and the front, which
//! glows where two enemies touch and burns where they fight.

use crate::sim::land::{DLAT, DLON, H, NORTH_EDGE, W, WEST_EDGE};
use crate::sim::{Field, Land, POWERS, Sim, season};
use board::{Shore, shaders};
use engine::geo::{self, GeoGpu, GeoLayer, Prepare, cells};
use engine::gfx::{self, Gpu, PipeDesc, halves};
use std::any::Any;
use std::sync::Arc;

/// Texels: two to a cell across, so that every other row can stand half a
/// cell to the side.
pub const TW: usize = 2 * W + 2;
const PLANES: usize = 3;

/// The part of the world the pictures cover: north, south, west, east.
pub const BOUNDS: [f64; 4] = [
    NORTH_EDGE as f64,
    NORTH_EDGE as f64 - H as f64 * DLAT as f64,
    WEST_EDGE as f64,
    WEST_EDGE as f64 + (W as f64 + 1.0) * DLON as f64,
];

const SHADER: &str = r"
import package::engine::math::sat;
import package::engine::geo::{GEO, Surf, geo_lift, grid_uv, surface};
import package::board::shore::{km_per_px, land, smooth_at};

struct Look {
    bounds: vec4<f32>,
    // From the last pictures to these, fade, seconds, supply view.
    how: vec4<f32>,
    // Winter, mud, how much armies show, how much fronts glow.
    air: vec4<f32>,
    // Whose supply is shown.
    who: vec4<f32>,
    colours: array<vec4<f32>, 8>,
};
@group(3) @binding(0) var<uniform> L: Look;
@group(3) @binding(1) var a0: texture_2d<f32>;
@group(3) @binding(2) var b0: texture_2d<f32>;
@group(3) @binding(3) var c0: texture_2d<f32>;
@group(3) @binding(4) var a1: texture_2d<f32>;
@group(3) @binding(5) var b1: texture_2d<f32>;
@group(3) @binding(6) var c1: texture_2d<f32>;

@vertex fn vs_front(@builtin(vertex_index) vi: u32) -> Surf { return surface(vi, geo_lift(6e-5)); }

struct Held { a: vec4<f32>, b: vec4<f32> };

fn held(uv: vec2<f32>) -> Held {
    return Held(mix(smooth_at(a0, uv), smooth_at(a1, uv), L.how.x), mix(smooth_at(b0, uv), smooth_at(b1, uv), L.how.x));
}

fn part(h: Held, i: i32) -> f32 {
    if (i < 4) { return h.a[i]; }
    return h.b[i - 4];
}

fn hash2(p: vec2<f32>) -> vec3<f32> {
    let q = fract(vec3<f32>(p.xyx) * vec3<f32>(0.1031, 0.1030, 0.0973));
    let r = q + dot(q, q.yxz + 33.33);
    return fract((r.xxy + r.yzz) * r.zyx);
}

fn soft(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(hash2(i).x, hash2(i + vec2<f32>(1.0, 0.0)).x, u.x);
    let b = mix(hash2(i + vec2<f32>(0.0, 1.0)).x, hash2(i + vec2<f32>(1.0, 1.0)).x, u.x);
    return mix(a, b, u.y);
}

@fragment fn fs_front(in: Surf) -> @location(0) vec4<f32> {
    let kpp = km_per_px(in.g);
    if (in.valid < 0.0) { discard; }
    let g = normalize(in.g);
    let uv = grid_uv(g, L.bounds);
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) { discard; }
    let ground = land(g, kpp);
    let h = held(uv);
    var first = 0;
    var second = 1;
    var most = -1.0;
    var next = -1.0;
    for (var i = 0; i < 8; i = i + 1) {
        let v = part(h, i);
        if (v > most) { second = first; next = most; first = i; most = v; }
        else if (v > next) { second = i; next = v; }
    }
    let n = vec2<f32>(textureDimensions(a1));
    let d = 0.7 / n;
    let e = held(uv + vec2<f32>(d.x, 0.0));
    let w = held(uv - vec2<f32>(d.x, 0.0));
    let u = held(uv - vec2<f32>(0.0, d.y));
    let s = held(uv + vec2<f32>(0.0, d.y));
    let down = (L.bounds.x - L.bounds.y) / n.y * 111.2 * 1.4;
    let across = (L.bounds.w - L.bounds.z) / n.x * 111.2 * 1.4 * max(sqrt(1.0 - g.y * g.y), 0.05);
    let slope = length(vec2<f32>(
        (part(e, first) - part(e, second) - part(w, first) + part(w, second)) / across,
        (part(u, first) - part(u, second) - part(s, first) + part(s, second)) / down));
    // The played land fades out where the table ends, not in a cut.
    let rim = min(min(uv.x, 1.0 - uv.x) * n.x * 0.5, min(uv.y, 1.0 - uv.y) * n.y);
    let there = smoothstep(0.1, 0.3, most) * smoothstep(0.5, 6.0, rim);
    // Kilometres, then pixels, to the line where two powers balance.
    let km = select(1e6, (most - next) / max(slope, 1e-6), next > 0.02);
    let px = GEO.view.y;
    let off = km / kpp / px;
    let more = mix(smooth_at(c0, uv), smooth_at(c1, uv), L.how.x);
    let men = more.x;
    let fire = more.y;
    let fed = more.z;
    let t = L.how.z;

    let ink = L.colours[first].rgb;
    // The wash is thin inland and gathers along the border, as a brush leaves it.
    let edge = exp(-off / 22.0);
    let grain = 0.85 + 0.3 * soft(uv * n * vec2<f32>(1.5, 3.0));
    var a = (0.24 + 0.40 * edge) * there * grain;
    var c = ink;
    if (L.how.w > 0.0) {
        // Fed ground shines like lamplight; hungry ground is a bruise.
        let bread = mix(vec3<f32>(0.20, 0.03, 0.16), mix(vec3<f32>(0.75, 0.16, 0.05), vec3<f32>(1.0, 0.72, 0.25), smoothstep(0.35, 0.95, fed)), smoothstep(0.02, 0.4, fed));
        // What others eat is not known: their land goes dark.
        let ours = select(0.0, 1.0, f32(first) == L.who.x);
        c = mix(c, mix(ink * 0.12, bread * 0.42, ours), L.how.w);
        a = mix(a, mix(0.72, 0.66, ours) * there, L.how.w);
    }
    // Snow and mud lie over the wash.
    let drift = soft(uv * n * vec2<f32>(0.7, 1.4) + 7.0);
    let snow = L.air.x * more.w * smoothstep(0.15, 0.75, more.w * L.air.x + 0.5 * drift);
    c = mix(c, vec3<f32>(0.80, 0.86, 0.95), 0.55 * snow);
    a = mix(a, max(a, 0.5), snow);
    c = mix(c, vec3<f32>(0.10, 0.06, 0.03), 0.4 * L.air.y * more.w * (1.0 - snow));
    var rgb = c * a;

    // The army: lights on a jittered grid, as many lit as there are men.
    let pitch = vec2<f32>(1.25, 2.5);
    let q = uv * n * pitch;
    var lamp = 0.0;
    for (var y = -1; y < 2; y = y + 1) {
        for (var x = -1; x < 2; x = x + 1) {
            let cell = floor(q) + vec2<f32>(f32(x), f32(y));
            let r = hash2(cell);
            let at = cell + 0.5 + 0.34 * (r.xy * 2.0 - 1.0) + 0.05 * vec2<f32>(sin(t * 0.7 + r.z * 40.0), cos(t * 0.6 + r.x * 40.0));
            let away = length((q - at) / pitch * vec2<f32>(across, down) / 1.4);
            let lit = smoothstep(r.z * 6.5, r.z * 6.5 + 0.5, men);
            let size = max(2.6, 2.3 * kpp * px);
            lamp = lamp + lit * (1.0 - smoothstep(size * 0.5, size, away));
        }
    }
    let near = sat(1.7 - kpp / 9.0);
    let glow = sat(men / 4.0);
    rgb = mix(rgb, mix(ink, vec3<f32>(1.0, 0.93, 0.78), 0.55) * 1.35, sat(lamp) * L.air.z * (0.35 + 0.65 * near) * there);
    a = max(a, sat(lamp) * L.air.z * 0.9 * there);
    rgb = rgb + mix(ink, vec3<f32>(1.0, 0.8, 0.5), 0.3) * glow * glow * 0.35 * L.air.z * there * (1.0 - snow * 0.6);

    // The line. At peace it is ink; at war it glows, and where they fight it burns.
    let war = smoothstep(0.05, 0.2, fire);
    let burn = smoothstep(0.35, 1.0, fire);
    let flick = 0.75 + 0.5 * soft(uv * n * 1.7 + vec2<f32>(t * 1.7, -t * 1.1));
    let wide = mix(0.8, mix(1.4, 2.6, burn), war);
    let core = 1.0 - smoothstep(wide - 0.6, wide + 0.6, off);
    let hot = mix(vec3<f32>(1.5, 0.62, 0.16), vec3<f32>(3.4, 2.2, 1.0), burn) * L.air.w;
    let line = mix(vec3<f32>(0.02, 0.018, 0.02), hot, war);
    let halo = war * (exp(-off / 7.0) * 0.30 + burn * flick * exp(-off / 20.0) * 0.55) * L.air.w;
    rgb = rgb * (1.0 - 0.4 * halo) + vec3<f32>(1.0, 0.36, 0.08) * halo;
    a = max(a, halo * 0.5);
    let k = core * mix(0.7, 1.0, war) * there;
    rgb = mix(rgb, line, k);
    a = max(a, k);
    return vec4<f32>(rgb, a) * ground * L.how.y;
}
";

/// The pictures of one moment, ready for the GPU.
#[derive(Clone, Debug, Default)]
pub struct Shot {
    planes: [Vec<f32>; PLANES],
    cold: f32,
    mud: f32,
}

/// Spreads values over the sea next to them, so that a coast is held by
/// whoever holds the shore. (The shader ends it at the true coast.)
fn paint(land: &Land, value: &dyn Fn(usize) -> [f32; 4]) -> Vec<f32> {
    let mut grid = vec![[0.0f32; 4]; W * H];
    let mut known = vec![false; W * H];
    for i in 0..land.len() {
        let c = land.cell(i);
        let at = usize::from(c.y) * W + usize::from(c.x);
        if let (Some(g), Some(k)) = (grid.get_mut(at), known.get_mut(at)) {
            *g = value(i);
            *k = true;
        }
    }
    for _ in 0..3 {
        let (old, was) = (grid.clone(), known.clone());
        for y in 0..H {
            for x in 0..W {
                if was.get(y * W + x).copied().unwrap_or(true) {
                    continue;
                }
                let (mut sum, mut n) = ([0.0f32; 4], 0.0);
                for (dx, dy) in [(0usize, 1usize), (2, 1), (1, 0), (1, 2)] {
                    let (Some(nx), Some(ny)) = ((x + dx).checked_sub(1), (y + dy).checked_sub(1)) else { continue };
                    let at = ny * W + nx;
                    if nx < W && was.get(at).copied().unwrap_or(false) {
                        for (s, v) in sum.iter_mut().zip(old.get(at).copied().unwrap_or_default()) {
                            *s += v;
                        }
                        n += 1.0;
                    }
                }
                if n > 0.0
                    && let (Some(g), Some(k)) = (grid.get_mut(y * W + x), known.get_mut(y * W + x))
                {
                    *g = sum.map(|v| v / n);
                    *k = true;
                }
            }
        }
    }
    let mut out = Vec::with_capacity(TW * H * 4);
    for y in 0..H {
        for tx in 0..TW {
            let x = (tx.saturating_sub(y & 1) / 2).min(W - 1);
            out.extend(grid.get(y * W + x).copied().unwrap_or_default());
        }
    }
    out
}

impl Shot {
    /// The war as `viewer` knows it: his own armies as they are, the others'
    /// as they are reported.
    pub fn of(sim: &Sim, viewer: Option<u8>) -> Shot {
        let land = &sim.land;
        let mut shot = Shot::map(land, &sim.owner, &|i| sim.hold.at(i), sim.day);
        let shown = |i: usize| match viewer {
            Some(v) if sim.owner.at(i) != v => sim.reported(v, i),
            _ => sim.mass.at(i) + 1.5 * sim.armour.at(i),
        };
        if let Some(plane) = shot.planes.get_mut(2) {
            *plane = paint(land, &|i| {
                let war = if sim.front.at(i) == 0 { 0.3 } else { 0.0 };
                let c = land.cell(i);
                [shown(i), war + sim.fire.at(i), sim.stock.at(i), if shot.mud > shot.cold { c.wet } else { c.cold }]
            });
        }
        shot
    }

    /// Only who holds what: a frame of the film.
    pub fn map(land: &Land, owner: &Field<u8>, hold: &dyn Fn(usize) -> f32, day: u32) -> Shot {
        let (cold, mud) = season(day);
        let half = |from: usize| {
            paint(land, &|i| {
                let mut v = [0.0; 4];
                if let Some(v) = usize::from(owner.at(i)).checked_sub(from).and_then(|k| v.get_mut(k)) {
                    *v = 0.55 + 0.45 * hold(i);
                }
                v
            })
        };
        let last = paint(land, &|i| {
            let c = land.cell(i);
            let front = land.near(i).any(|(_, j)| owner.at(j) != owner.at(i));
            [0.0, if front { 0.3 } else { 0.0 }, 1.0, if mud > cold { c.wet } else { c.cold }]
        });
        Shot { planes: [half(0), half(4), last], cold, mud }
    }
}

pub struct FrontLayer {
    /// The powers' colours, from [`board::shown`].
    pub colours: [[f32; 4]; POWERS],
    /// 0 is the political map, 1 is supply.
    pub supply: f32,
    pub armies: f32,
    pub glow: f32,
    pub viewer: u8,
    fresh: Option<(Shot, f32)>,
    air: [f32; 2],
    along: f32,
    speed: f32,
    newest: usize,
    clock: f32,
    pictures: Vec<[wgpu::Texture; PLANES]>,
    groups: Vec<wgpu::BindGroup>,
    uniform: wgpu::Buffer,
    pipe: wgpu::RenderPipeline,
    shore: Arc<Shore>,
    cells: cells::Cells,
}

impl FrontLayer {
    pub fn new(gpu: &Gpu, geo: &GeoGpu, shore: Arc<Shore>, colours: [[f32; 4]; POWERS]) -> FrontLayer {
        let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        let size = [TW as u32, H as u32];
        let pictures: Vec<[wgpu::Texture; PLANES]> =
            (0..2).map(|_| std::array::from_fn(|_| gpu.texture("front", size, wgpu::TextureFormat::Rgba16Float, 1, usage))).collect();
        let fs = wgpu::ShaderStages::FRAGMENT;
        let bytes = std::mem::size_of::<[[f32; 4]; 4 + POWERS]>() as u64;
        let mut entries = vec![gfx::uniform_entry(0, fs, false, bytes)];
        entries.extend((1..7).map(|i| gfx::texture_entry(i, fs, wgpu::TextureViewDimension::D2)));
        let own = gpu::post::layout(&gpu.device, "front", &entries);
        let uniform = gpu.empty("front", wgpu::BufferUsages::UNIFORM, bytes);
        let views: Vec<Vec<wgpu::TextureView>> =
            pictures.iter().map(|p| p.iter().map(|t| t.create_view(&Default::default())).collect()).collect();
        // Group k reads picture k as the newest and the other as the last.
        let groups = (0..2)
            .map(|k| {
                let mut all = vec![uniform.as_entire_binding()];
                let order = views.iter().rev().cycle().skip(k).take(2);
                all.extend(order.flatten().map(wgpu::BindingResource::TextureView));
                gpu::post::bind(&gpu.device, "front", &own, &all)
            })
            .collect();
        let layout = geo.pipeline_layout(gpu, "front", &[&shore.layout, &own]);
        let module = shaders().with("front", SHADER).module(gpu, "front");
        let pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            depth: geo::depth(false),
            ..PipeDesc::scene(gpu, "front", &layout, &module, "vs_front", "fs_front")
        });
        FrontLayer {
            colours,
            supply: 0.0,
            armies: 1.0,
            glow: 1.0,
            viewer: 0,
            fresh: None,
            air: [0.0; 2],
            along: 1.0,
            speed: 0.0,
            newest: 0,
            clock: 0.0,
            pictures,
            groups,
            uniform,
            pipe,
            shore,
            cells: cells::Cells::all((0, 0)),
        }
    }

    /// The next moment, reached over `seconds`.
    pub fn show(&mut self, shot: Shot, seconds: f32) {
        self.fresh = Some((shot, seconds));
    }
}

impl GeoLayer for FrontLayer {
    fn prepare(&mut self, cx: &mut Prepare<'_>) {
        self.cells = cx.cells;
        self.clock += cx.dt;
        self.along = (self.along + self.speed * cx.dt).min(1.0);
        if let Some((shot, seconds)) = self.fresh.take() {
            self.newest = 1 - self.newest;
            self.air = [shot.cold, shot.mud];
            if let Some(pictures) = self.pictures.get(self.newest) {
                for (t, plane) in pictures.iter().zip(&shot.planes) {
                    cx.gpu.queue.write_texture(
                        t.as_image_copy(),
                        &halves(plane),
                        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(TW as u32 * 8), rows_per_image: None },
                        t.size(),
                    );
                }
            }
            (self.along, self.speed) = if seconds > 0.0 { (0.0, 1.0 / seconds) } else { (1.0, 0.0) };
        }
        let mut u = vec![
            BOUNDS.map(|v| v as f32),
            [self.along, cx.fade, self.clock, self.supply],
            [self.air.first().copied().unwrap_or(0.0), self.air.last().copied().unwrap_or(0.0), self.armies, self.glow],
            [f32::from(self.viewer), 0.0, 0.0, 0.0],
        ];
        u.extend(self.colours);
        cx.gpu.queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&u));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(group) = self.groups.get(self.newest) else { return };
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
    fn the_shader_is_valid() {
        engine::shader::validate(&shaders().with("front", SHADER), &["front"]).unwrap();
    }

    #[test]
    fn a_cell_is_painted_where_it_lies() {
        let land = crate::ground::land().unwrap();
        let mark = land.nearest(48.86, 2.35).unwrap();
        let plane = paint(&land, &|i| [f32::from(u8::from(i == mark)), 0.0, 0.0, 0.0]);
        let (mut lat, mut lon, mut n) = (0.0, 0.0, 0.0);
        for (k, v) in plane.chunks(4).enumerate() {
            if v[0] > 0.99 {
                let (x, y) = ((k % TW) as f64 + 0.5, (k / TW) as f64 + 0.5);
                lat += BOUNDS[0] - y / H as f64 * (BOUNDS[0] - BOUNDS[1]);
                lon += BOUNDS[2] + x / TW as f64 * (BOUNDS[3] - BOUNDS[2]);
                n += 1.0;
            }
        }
        let want = land.latlon(mark);
        assert!((lat / n - f64::from(want.0)).abs() < 0.01 && (lon / n - f64::from(want.1)).abs() < 0.01);
    }
}
