//! Small 3D models on the Earth, lit by the Sun and hazed, drawn relative
//! to the eye so they hold still close to a local camera: an aircraft of a
//! [`Category`] ([`super::aircraft`]) for the chased plane, placed at its
//! position, turned by its heading, pitched by its climb and banked by its
//! turn ([`Pose::from_track`]), with its lights glowing and flashing; and a
//! city's buildings from OpenStreetMap ([`super::city`]).

use super::aircraft::{Category, Glow, Light, TAIL};
use super::proj::{EARTH_M, east_north, geo_dir};
use super::{GeoGpu, GeoLayer, Prepare, depth};
use crate::gfx::{Gpu, PipeDesc, entries, uniform_entry};
use bytemuck::{Pod, Zeroable};
use glam::{DMat3, DMat4, DVec3};
use std::any::Any;

/// Where the model is and how it is turned (degrees, metres above sea
/// level).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub lat: f64,
    pub lon: f64,
    pub alt_m: f64,
    /// Clockwise from north.
    pub heading_deg: f64,
    /// Nose up.
    pub pitch_deg: f64,
    /// Right wing down.
    pub roll_deg: f64,
}

impl Pose {
    /// From a track: pitch from the climb (`climb_mps` over `speed_mps`),
    /// bank from the turn rate (degrees a second, + to the right) as a
    /// coordinated turn needs it.
    pub fn from_track(
        lat: f64,
        lon: f64,
        alt_m: f64,
        heading_deg: f64,
        speed_mps: f64,
        climb_mps: f64,
        turn_dps: f64,
    ) -> Pose {
        let pitch = climb_mps.atan2(speed_mps.max(1.0)).to_degrees();
        let roll = (speed_mps * turn_dps.to_radians() / 9.81)
            .atan()
            .to_degrees()
            .clamp(-35.0, 35.0);
        Pose {
            lat,
            lon,
            alt_m,
            heading_deg,
            pitch_deg: pitch,
            roll_deg: roll,
        }
    }

    /// The model's axes (right, up, forward) in geographic.
    pub fn axes(&self) -> DMat3 {
        let g = DVec3::from_array(geo_dir(self.lat, self.lon));
        let (e, n) = east_north(g);
        let (h, p, r) = (
            self.heading_deg.to_radians(),
            self.pitch_deg.to_radians(),
            self.roll_deg.to_radians(),
        );
        let fwd = (n * h.cos() + e * h.sin()) * p.cos() + g * p.sin();
        let right = fwd.cross(g).normalize_or(e);
        let up = right.cross(fwd);
        DMat3::from_cols(
            right * r.cos() - up * r.sin(),
            up * r.cos() + right * r.sin(),
            fwd,
        )
    }
}

/// A vertex of a model: metres in its frame (right, up, forward), its
/// normal, its colour (linear).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub colour: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ModelU {
    m: [[f32; 4]; 4],
    at: [f32; 4],
    sun: [f32; 4],
    up: [f32; 4],
    look: [f32; 4],
    cam_r: [f32; 4],
    cam_u: [f32; 4],
}

/// A face of a [`Mesh::sweep`]: a side between sections `i` and `i + 1`,
/// the `k`-th round; or an end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Side(usize, usize),
    Start,
    End,
}

/// A mesh being built: flat-shaded triangles.
pub struct Mesh(pub Vec<Vertex>);

impl Mesh {
    pub fn tri(&mut self, a: DVec3, b: DVec3, c: DVec3, colour: [f32; 3]) {
        let n = (b - a)
            .cross(c - a)
            .normalize_or(DVec3::Y)
            .as_vec3()
            .to_array();
        for p in [a, b, c] {
            self.0.push(Vertex {
                pos: p.as_vec3().to_array(),
                normal: n,
                colour,
            });
        }
    }

    pub fn quad(&mut self, a: DVec3, b: DVec3, c: DVec3, d: DVec3, colour: [f32; 3]) {
        self.tri(a, b, c, colour);
        self.tri(a, c, d, colour);
    }

    /// A closed solid: `sections` (closed polygons of as many points each)
    /// joined in order, both ends capped, wound outward whichever way the
    /// sections run.
    pub fn sweep(&mut self, sections: &[Vec<DVec3>], colour: impl Fn(Face) -> [f32; 3]) {
        let from = self.0.len();
        let next = |p: &[DVec3]| {
            p.iter()
                .cycle()
                .skip(1)
                .take(p.len())
                .copied()
                .collect::<Vec<_>>()
        };
        for (i, pair) in sections.windows(2).enumerate() {
            let [p, q] = pair else { continue };
            let (p1, q1) = (next(p), next(q));
            for (k, (((a, b), c), d)) in p.iter().zip(&p1).zip(&q1).zip(q).enumerate() {
                self.quad(*a, *b, *c, *d, colour(Face::Side(i, k)));
            }
        }
        for (end, face) in [
            (sections.first(), Face::Start),
            (sections.last(), Face::End),
        ] {
            let Some(poly) = end else { continue };
            let centre = poly.iter().sum::<DVec3>() / poly.len().max(1) as f64;
            for (a, b) in poly.iter().zip(next(poly)) {
                if face == Face::Start {
                    self.tri(centre, b, *a, colour(face))
                } else {
                    self.tri(centre, *a, b, colour(face))
                }
            }
        }
        // Outward: a positive volume.
        let part = self.0.get_mut(from..).unwrap_or_default();
        if volume(part) < 0.0 {
            for t in part.as_chunks_mut::<3>().0 {
                t.swap(1, 2);
                for v in t {
                    v.normal = v.normal.map(|x| -x);
                }
            }
        }
    }
}

/// The signed volume a closed mesh encloses (positive wound outward).
pub fn volume(v: &[Vertex]) -> f64 {
    v.as_chunks::<3>()
        .0
        .iter()
        .map(|[a, b, c]| {
            let p = |v: &Vertex| glam::Vec3::from_array(v.pos).as_dvec3();
            p(a).dot(p(b).cross(p(c))) / 6.0
        })
        .sum()
}

/// A polygon of `sides` round `centre`, `a` and `b` its semi-axes.
pub fn ring(centre: DVec3, a: DVec3, b: DVec3, sides: usize) -> Vec<DVec3> {
    (0..sides)
        .map(|k| {
            let t = k as f64 / sides as f64 * std::f64::consts::TAU;
            centre + a * t.cos() + b * t.sin()
        })
        .collect()
}

/// A wing's section: from the leading edge `le` `chord` m along `back`,
/// `thick` m thick along `across`, rounder at the front.
pub fn foil(le: DVec3, back: DVec3, chord: f64, across: DVec3, thick: f64) -> Vec<DVec3> {
    [
        (0.0, 0.0),
        (0.06, 0.32),
        (0.3, 0.5),
        (0.7, 0.28),
        (1.0, 0.0),
        (0.7, -0.22),
        (0.3, -0.4),
        (0.06, -0.26),
    ]
    .iter()
    .map(|&(c, t)| le + back * chord * c + across * thick * t)
    .collect()
}

const ATTRS: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3];

/// A light as the GPU draws it (one instance each): where and how big
/// (model metres), colour and how it shines, its phase.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct LightG {
    pos: [f32; 4],
    colour: [f32; 4],
    phase: [f32; 4],
}

const LIGHT_ATTRS: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];

impl From<&Light> for LightG {
    fn from(l: &Light) -> LightG {
        let glow = match l.glow {
            Glow::Steady => 0.0,
            Glow::Strobe => 1.0,
            Glow::Beacon => 2.0,
            Glow::Landing => 3.0,
        };
        let p = l.pos.as_vec3();
        LightG {
            pos: [p.x, p.y, p.z, l.size_m],
            colour: [l.colour[0], l.colour[1], l.colour[2], glow],
            phase: [l.phase, 0.0, 0.0, 0.0],
        }
    }
}

/// Below this (m, 10,000 ft) landing lights are on unless the caller says.
pub const LANDING_LIGHTS_BELOW_M: f64 = 3048.0;

/// A model as a layer: drawn at [`Model::pose`] when it has one, with its
/// lights.
pub struct Model {
    pipe: wgpu::RenderPipeline,
    light_pipe: wgpu::RenderPipeline,
    ubuf: wgpu::Buffer,
    group: wgpu::BindGroup,
    vbuf: wgpu::Buffer,
    count: u32,
    lbuf: wgpu::Buffer,
    lights: u32,
    on: bool,
    /// The aircraft it shows, and its tail colour (`None`: a mesh given).
    aircraft: Option<(Category, [f32; 3])>,
    /// Where it is (`None`: not drawn).
    pub pose: Option<Pose>,
    /// Size (1: as built).
    pub scale: f64,
    pub exposure: f32,
    /// Lit windows on its walls at night (0: none; a city's buildings: 1).
    pub windows: f32,
    /// Landing lights on or off; `None`: on below
    /// [`LANDING_LIGHTS_BELOW_M`].
    pub landing_lights: Option<bool>,
    /// How bright its lights are (1: as built, 0: off).
    pub light_gain: f32,
}

impl Model {
    /// An aircraft of `category` with the default tail colour (no pose
    /// yet).
    pub fn aircraft(gpu: &Gpu, geo: &GeoGpu, category: Category) -> Model {
        let d = category.design(TAIL);
        let mut m = Model::with_lights(gpu, geo, &d.mesh.0, &d.lights);
        m.aircraft = Some((category, TAIL));
        m
    }

    /// Show `category` instead (the same tail colour); nothing to do if it
    /// already does.
    pub fn set_category(&mut self, gpu: &Gpu, category: Category) {
        let tail = self.aircraft.map_or(TAIL, |a| a.1);
        self.set_aircraft(gpu, category, tail);
    }

    /// Show `category` with `tail` (linear) on its fin.
    pub fn set_aircraft(&mut self, gpu: &Gpu, category: Category, tail: [f32; 3]) {
        if self.aircraft == Some((category, tail)) {
            return;
        }
        let d = category.design(tail);
        self.upload(gpu, &d.mesh.0, &d.lights);
        self.aircraft = Some((category, tail));
    }

    /// The aircraft it shows, if it is one.
    pub fn category(&self) -> Option<Category> {
        self.aircraft.map(|a| a.0)
    }

    /// A model of `verts` (no pose yet, no lights).
    pub fn new(gpu: &Gpu, geo: &GeoGpu, verts: &[Vertex]) -> Model {
        Model::with_lights(gpu, geo, verts, &[])
    }

    fn with_lights(gpu: &Gpu, geo: &GeoGpu, verts: &[Vertex], lights: &[Light]) -> Model {
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let size = std::mem::size_of::<ModelU>() as u64;
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("model"),
                entries: &[uniform_entry(0, vf, false, size)],
            });
        let ubuf = gpu.empty("model", wgpu::BufferUsages::UNIFORM, size);
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("model"),
            layout: &layout,
            entries: &entries(&[ubuf.as_entire_binding()]),
        });
        let pl = geo.pipeline_layout(gpu, "model", &[&layout]);
        let module = super::shaders().module(gpu, "geo::model");
        let vb = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &ATTRS,
        })];
        let pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            depth: depth(true),
            buffers: &vb,
            ..PipeDesc::scene(gpu, "model", &pl, &module, "vs_model", "fs_model")
        });
        // Lights: camera-facing glows, added on, depth-tested.
        let lb = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<LightG>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &LIGHT_ATTRS,
        })];
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let keep = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let light_pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState {
                color: add,
                alpha: keep,
            }),
            depth: depth(false),
            buffers: &lb,
            ..PipeDesc::scene(gpu, "model lights", &pl, &module, "vs_light", "fs_light")
        });
        let (vbuf, lbuf) = buffers(gpu, verts, lights);
        Model {
            pipe,
            light_pipe,
            ubuf,
            group,
            vbuf,
            count: verts.len() as u32,
            lbuf,
            lights: lights.len() as u32,
            on: false,
            aircraft: None,
            pose: None,
            scale: 1.0,
            exposure: 1.0,
            windows: 0.0,
            landing_lights: None,
            light_gain: 1.0,
        }
    }

    fn upload(&mut self, gpu: &Gpu, verts: &[Vertex], lights: &[Light]) {
        (self.vbuf, self.lbuf) = buffers(gpu, verts, lights);
        self.count = verts.len() as u32;
        self.lights = lights.len() as u32;
    }
}

fn buffers(gpu: &Gpu, verts: &[Vertex], lights: &[Light]) -> (wgpu::Buffer, wgpu::Buffer) {
    let lg: Vec<LightG> = lights.iter().map(LightG::from).collect();
    (
        gpu.buffer(
            "model",
            wgpu::BufferUsages::VERTEX,
            bytemuck::cast_slice(verts),
            36,
        ),
        gpu.buffer(
            "model lights",
            wgpu::BufferUsages::VERTEX,
            bytemuck::cast_slice(&lg),
            48,
        ),
    )
}

impl GeoLayer for Model {
    fn prepare(&mut self, cx: &mut Prepare<'_>) {
        let view = &cx.frame.view;
        let globe = view.globe_weight();
        let Some(p) = self.pose.filter(|_| globe > 0.0) else {
            self.on = false;
            return;
        };
        self.on = true;
        let rot_t = view.globe_rot().transpose();
        let g = DVec3::from_array(geo_dir(p.lat, p.lon));
        let cam = view.camera();
        let at = view.globe_world(g, p.alt_m) - cam.eye;
        let m = rot_t * p.axes() * (self.scale / EARTH_M);
        let sun = rot_t * cx.frame.sun.normalize_or(DVec3::Z);
        let up = rot_t * g;
        let eye_h = (cam.eye.length() - 1.0) * EARTH_M;
        // The screen's axes in the world, and pixels per unit at a unit
        // away, for the lights' glows.
        let fwd = (cam.target - cam.eye).normalize_or(DVec3::Z);
        let right = fwd.cross(cam.up).normalize_or(DVec3::X);
        let screen_up = right.cross(fwd);
        let focal = f64::from(cx.frame.size[1].max(1)) / 2.0 / (cam.fov.to_radians() / 2.0).tan();
        let landing = self
            .landing_lights
            .unwrap_or(p.alt_m < LANDING_LIGHTS_BELOW_M);
        let v4 = |v: DVec3, w: f64| [v.x as f32, v.y as f32, v.z as f32, w as f32];
        let u = ModelU {
            m: DMat4::from_mat3(m).as_mat4().to_cols_array_2d(),
            at: v4(at, f64::from(cx.fade) * globe),
            sun: v4(sun, f64::from(self.exposure)),
            up: v4(up, eye_h),
            look: [
                self.windows,
                cx.frame.time.rem_euclid(120.0) as f32,
                if landing { 1.0 } else { 0.0 },
                self.light_gain,
            ],
            cam_r: v4(right, focal),
            cam_u: v4(screen_up, 1.6),
        };
        cx.gpu
            .queue
            .write_buffer(&self.ubuf, 0, bytemuck::bytes_of(&u));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if !self.on {
            return;
        }
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(2, &self.group, &[]);
        pass.set_vertex_buffer(0, self.vbuf.slice(..));
        pass.draw(0..self.count, 0..1);
        crate::gfx::count_draws(1);
        if self.lights > 0 && self.light_gain > 0.0 {
            pass.set_pipeline(&self.light_pipe);
            pass.set_vertex_buffer(0, self.lbuf.slice(..));
            pass.draw(0..6, 0..self.lights);
            crate::gfx::count_draws(1);
        }
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A level plane heading east has its nose east, its right wing south;
    /// banked right, its right wing goes down.
    #[test]
    fn poses_turn_the_model() {
        let p = Pose::from_track(0.0, 0.0, 1000.0, 90.0, 200.0, 0.0, 0.0);
        let a = p.axes();
        let (g, (e, n)) = (DVec3::Z, east_north(DVec3::Z));
        assert!(
            (a.z_axis - e).length() < 1e-9
                && (a.x_axis + n).length() < 1e-9
                && (a.y_axis - g).length() < 1e-9
        );
        let banked = Pose::from_track(0.0, 0.0, 1000.0, 90.0, 200.0, 0.0, 3.0);
        assert!(
            banked.roll_deg > 20.0 && banked.axes().x_axis.dot(g) < -0.3,
            "{banked:?}"
        );
        let climbing = Pose::from_track(0.0, 0.0, 1000.0, 90.0, 200.0, 20.0, 0.0);
        assert!((climbing.pitch_deg - 5.71).abs() < 0.01);
    }
}
