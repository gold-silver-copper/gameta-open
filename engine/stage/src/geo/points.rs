//! Moving points (aircraft, ships, satellites, quakes, fires): one instance
//! each, flown on along its great circle from its last report on the GPU,
//! shaped and turned to its heading, with a tail, its own colour and size,
//! and a ring when selected. Tens of thousands draw in one call. And
//! pulses: rings spreading from a point (a quake, an alert).

use super::proj::{ProjView, geo_dir};
use super::{Feed, GeoGpu, GeoLayer, Prepare, depth};
use crate::gfx::{Gpu, PipeDesc, entries, uniform_entry};
use bytemuck::{Pod, Zeroable};
use glam::DVec3;
use std::any::Any;
use std::sync::Arc;

/// A point's shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Dot = 0,
    Aircraft = 1,
    Ring = 2,
    Diamond = 3,
    Square = 4,
}

pub const SELECTED: u32 = 1 << 8;
pub const HIDDEN: u32 = 1 << 9;
pub const NO_TAIL: u32 = 1 << 10;

/// One point as the GPU takes it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Point {
    /// Latitude, longitude (degrees), altitude (metres), heading (degrees
    /// clockwise from north).
    pub a: [f32; 4],
    /// Speed (m/s), report time (seconds on the frame's clock), size (px
    /// at 1080 rows), flags (the shape | [`SELECTED`] | [`HIDDEN`] |
    /// [`NO_TAIL`], as a float).
    pub b: [f32; 4],
    /// Linear colour and alpha.
    pub colour: [f32; 4],
}

impl Point {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        lat: f32,
        lon: f32,
        alt_m: f32,
        heading: f32,
        speed: f32,
        time: f32,
        shape: Shape,
        size: f32,
        colour: [f32; 4],
    ) -> Point {
        Point {
            a: [lat, lon, alt_m, heading],
            b: [speed, time, size, shape as u32 as f32],
            colour,
        }
    }

    pub fn flags(&self) -> u32 {
        self.b[3] as u32
    }

    pub fn set_flag(&mut self, flag: u32, on: bool) {
        let f = if on {
            self.flags() | flag
        } else {
            self.flags() & !flag
        };
        self.b[3] = f as f32;
    }

    /// Where it is at `t` (the shader's dead reckoning), lat lon degrees.
    pub fn at(&self, t: f32, cap_s: f32) -> (f64, f64) {
        let g = DVec3::from_array(geo_dir(f64::from(self.a[0]), f64::from(self.a[1])));
        let dt = (t - self.b[1]).clamp(-cap_s, cap_s);
        let d = f64::from(self.b[0] * dt) / super::proj::EARTH_M;
        let h = f64::from(self.a[3]).to_radians();
        let east = DVec3::new(g.z, 0.0, -g.x).normalize_or(DVec3::X);
        let north = g.cross(east);
        let dir = north * h.cos() + east * h.sin();
        super::proj::geo_latlon(g * d.cos() + dir * d.sin())
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PointsU {
    look: [f32; 4],
    reckon: [f32; 4],
}

fn pipeline(
    gpu: &Gpu,
    geo: &GeoGpu,
    label: &str,
    vs: &str,
    fs: &str,
    stride: u64,
    attrs: &[wgpu::VertexAttribute],
) -> (wgpu::RenderPipeline, wgpu::Buffer, wgpu::BindGroup) {
    let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
    let size = std::mem::size_of::<PointsU>() as u64;
    let layout = gpu
        .device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries: &[uniform_entry(0, vf, false, size)],
        });
    let ubuf = gpu.empty(label, wgpu::BufferUsages::UNIFORM, size);
    let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout: &layout,
        entries: &entries(&[ubuf.as_entire_binding()]),
    });
    let pl = geo.pipeline_layout(gpu, label, &[&layout]);
    let module = super::shaders().module(gpu, "geo::points");
    let vb = [Some(wgpu::VertexBufferLayout {
        array_stride: stride,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: attrs,
    })];
    let pipe = gpu.pipeline(PipeDesc {
        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        depth: depth(false),
        buffers: &vb,
        ..PipeDesc::scene(gpu, label, &pl, &module, vs, fs)
    });
    (pipe, ubuf, group)
}

/// Moving points as one layer.
pub struct Points {
    pipe: wgpu::RenderPipeline,
    ubuf: wgpu::Buffer,
    group: wgpu::BindGroup,
    buf: wgpu::Buffer,
    cap: usize,
    /// What it draws (kept for hit tests).
    points: Arc<Vec<Point>>,
    uploaded: Option<Arc<Vec<Point>>>,
    /// Lift (share of the camera's distance), the tail's seconds, size
    /// scale, seconds a report is flown on at most.
    pub lift: f32,
    pub tail_s: f32,
    pub size: f32,
    pub reckon_s: f32,
}

const ATTRS: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];

impl Points {
    pub fn new(gpu: &Gpu, geo: &GeoGpu) -> Points {
        let (pipe, ubuf, group) = pipeline(
            gpu,
            geo,
            "points",
            "vs_points",
            "fs_points",
            std::mem::size_of::<Point>() as u64,
            &ATTRS,
        );
        Points {
            pipe,
            ubuf,
            group,
            buf: gpu.empty("points", wgpu::BufferUsages::VERTEX, 48),
            cap: 1,
            points: Arc::new(Vec::new()),
            uploaded: None,
            lift: 3e-4,
            tail_s: 60.0,
            size: 1.0,
            reckon_s: 600.0,
        }
    }

    /// Replaces the points (uploaded at the next frame).
    pub fn set(&mut self, points: Arc<Vec<Point>>) {
        self.points = points;
    }

    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// The point nearest pixel `px` of a `size` frame within `radius_px`,
    /// at time `t` in `view`: its index.
    pub fn nearest(
        &self,
        view: &ProjView,
        size: [u32; 2],
        px: [f32; 2],
        radius_px: f32,
        t: f32,
    ) -> Option<usize> {
        let (vp, eye) = view.matrices(f64::from(size[0]) / f64::from(size[1].max(1)));
        let mut best: Option<(f32, usize)> = None;
        for (i, p) in self.points.iter().enumerate() {
            if p.flags() & HIDDEN != 0 {
                continue;
            }
            let (lat, lon) = p.at(t, self.reckon_s);
            let Some(n) = view.ndc(
                &vp,
                eye,
                DVec3::from_array(geo_dir(lat, lon)),
                f64::from(p.a[2]),
            ) else {
                continue;
            };
            let s = super::proj::ndc_px(n, size);
            let d = ((s[0] - px[0]).powi(2) + (s[1] - px[1]).powi(2)).sqrt();
            if d <= radius_px && best.is_none_or(|b| d < b.0) {
                best = Some((d, i));
            }
        }
        best.map(|b| b.1)
    }
}

impl GeoLayer for Points {
    fn prepare(&mut self, cx: &mut Prepare<'_>) {
        if let Some(Feed::Points(p)) = cx.feed {
            self.points = p.clone();
        }
        if self
            .uploaded
            .as_ref()
            .is_none_or(|u| !Arc::ptr_eq(u, &self.points))
        {
            let n = self.points.len();
            if n > self.cap {
                self.cap = n.next_power_of_two();
                self.buf = gpu_points(cx.gpu, self.cap);
            }
            cx.gpu
                .queue
                .write_buffer(&self.buf, 0, bytemuck::cast_slice(&self.points));
            self.uploaded = Some(self.points.clone());
        }
        let u = PointsU {
            look: [cx.fade, self.lift, self.tail_s, self.size],
            reckon: [self.reckon_s, 0.0, 0.0, 0.0],
        };
        cx.gpu
            .queue
            .write_buffer(&self.ubuf, 0, bytemuck::bytes_of(&u));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.points.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(2, &self.group, &[]);
        pass.set_vertex_buffer(0, self.buf.slice(..));
        pass.draw(0..6, 0..self.points.len().min(self.cap) as u32);
        crate::gfx::count_draws(1);
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

fn gpu_points(gpu: &Gpu, n: usize) -> wgpu::Buffer {
    gpu.empty(
        "points",
        wgpu::BufferUsages::VERTEX,
        (n * std::mem::size_of::<Point>()) as u64,
    )
}

// ---------------------------------------------------------------- pulses

/// A ring spreading from a point.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Pulse {
    /// Latitude, longitude (degrees), start (seconds on the frame's
    /// clock), period (seconds).
    pub a: [f32; 4],
    /// Radius it reaches (km), rings at once, unused, unused.
    pub b: [f32; 4],
    pub colour: [f32; 4],
}

impl Pulse {
    pub fn new(
        lat: f32,
        lon: f32,
        start: f32,
        period: f32,
        radius_km: f32,
        rings: f32,
        colour: [f32; 4],
    ) -> Pulse {
        Pulse {
            a: [lat, lon, start, period],
            b: [radius_km, rings, 0.0, 0.0],
            colour,
        }
    }
}

pub struct Pulses {
    pipe: wgpu::RenderPipeline,
    ubuf: wgpu::Buffer,
    group: wgpu::BindGroup,
    buf: wgpu::Buffer,
    count: u32,
    fed: Option<Arc<Vec<Pulse>>>,
    pub lift: f32,
}

impl Pulses {
    pub fn new(gpu: &Gpu, geo: &GeoGpu) -> Pulses {
        let (pipe, ubuf, group) = pipeline(
            gpu,
            geo,
            "pulses",
            "vs_pulses",
            "fs_pulses",
            std::mem::size_of::<Pulse>() as u64,
            &ATTRS,
        );
        Pulses {
            pipe,
            ubuf,
            group,
            buf: gpu.empty("pulses", wgpu::BufferUsages::VERTEX, 48),
            count: 0,
            fed: None,
            lift: 2e-4,
        }
    }

    pub fn set(&mut self, gpu: &Gpu, pulses: &[Pulse]) {
        self.buf = gpu.buffer(
            "pulses",
            wgpu::BufferUsages::VERTEX,
            bytemuck::cast_slice(pulses),
            48,
        );
        self.count = pulses.len() as u32;
    }
}

impl GeoLayer for Pulses {
    fn prepare(&mut self, cx: &mut Prepare<'_>) {
        if let Some(Feed::Pulses(p)) = cx.feed
            && self.fed.as_ref().is_none_or(|f| !Arc::ptr_eq(f, p))
        {
            self.set(cx.gpu, p);
            self.fed = Some(p.clone());
        }
        let u = PointsU {
            look: [cx.fade, self.lift, 0.0, 1.0],
            reckon: [0.0; 4],
        };
        cx.gpu
            .queue
            .write_buffer(&self.ubuf, 0, bytemuck::bytes_of(&u));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.count == 0 {
            return;
        }
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(2, &self.group, &[]);
        pass.set_vertex_buffer(0, self.buf.slice(..));
        pass.draw(0..6, 0..self.count);
        crate::gfx::count_draws(1);
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flown on east along the equator at 250 m/s for an hour: 900 km, about
    /// 8.1 degrees.
    #[test]
    fn dead_reckoning() {
        let p = Point::new(
            0.0,
            0.0,
            10000.0,
            90.0,
            250.0,
            0.0,
            Shape::Aircraft,
            8.0,
            [1.0; 4],
        );
        let (lat, lon) = p.at(3600.0, 7200.0);
        assert!(
            lat.abs() < 1e-3 && (lon - 8.094).abs() < 0.01,
            "{lat} {lon}"
        );
        let (_, capped) = p.at(36000.0, 3600.0);
        assert!((capped - lon).abs() < 1e-6, "capped at an hour");
    }
}
