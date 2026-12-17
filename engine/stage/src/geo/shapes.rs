//! Polygons on the Earth through the shared projection, so they morph
//! with every map:
//! - [`Areas`]: filled polygons with outlines on the surface (weather
//!   alerts, smoke, fire perimeters, storm cones); close to a local camera
//!   they show over the ground like a chart's overlay;
//! - [`Volumes`]: translucent 3D shells between a floor and a ceiling
//!   (airspace, TFRs, SIGMETs): lit walls, brighter at their edges, and
//!   faint caps, hidden behind mountains, seen from the globe and inside.
//!
//! Each is fed its shapes by [`Areas::set`] / [`Volumes::set`], or each
//! frame by [`Feed::Areas`] / [`Feed::Volumes`] under its id (uploaded
//! when the `Arc` changes).

use super::city::triangulate;
use super::lines::{Line, Polylines};
use super::{Feed, GeoGpu, GeoLayer, Prepare};
use crate::gfx::{Gpu, PipeDesc, entries, uniform_entry};
use bytemuck::{Pod, Zeroable};
use std::any::Any;
use std::sync::Arc;

/// A polygon on the surface.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    /// Rings of (lat, lon) degrees: the outline first, then any holes; a
    /// ring need not repeat its first point.
    pub rings: Vec<Vec<[f64; 2]>>,
    /// The fill's linear colour and opacity.
    pub fill: [f32; 4],
    /// The outline's linear colour and opacity, and width (pixels at 1080
    /// rows; 0: none).
    pub outline: [f32; 4],
    pub width: f32,
}

/// A volume: a polygon from `floor_m` to `ceiling_m` (above sea level).
#[derive(Clone, Debug, PartialEq)]
pub struct Volume {
    /// Rings of (lat, lon) degrees, outline then holes.
    pub rings: Vec<Vec<[f64; 2]>>,
    pub floor_m: f32,
    pub ceiling_m: f32,
    /// Linear colour and the walls' opacity.
    pub colour: [f32; 4],
}

impl Area {
    pub fn new(outline: Vec<[f64; 2]>, fill: [f32; 4], edge: [f32; 4], width: f32) -> Area {
        Area {
            rings: vec![outline],
            fill,
            outline: edge,
            width,
        }
    }

    /// A circle `radius_km` round (lat, lon) (a storm's cone, a TFR).
    pub fn circle(lat: f64, lon: f64, radius_km: f64, fill: [f32; 4], edge: [f32; 4]) -> Area {
        Area::new(circle(lat, lon, radius_km), fill, edge, 2.0)
    }
}

/// A ring of 64 points `radius_km` round (lat, lon).
pub fn circle(lat: f64, lon: f64, radius_km: f64) -> Vec<[f64; 2]> {
    let g = glam::DVec3::from_array(super::proj::geo_dir(lat, lon));
    let (e, n) = super::proj::east_north(g);
    let d = radius_km * 1000.0 / super::proj::EARTH_M;
    (0..64)
        .map(|i| {
            let a = f64::from(i) / 64.0 * std::f64::consts::TAU;
            let p = g * d.cos() + (n * a.cos() + e * a.sin()) * d.sin();
            let (la, lo) = super::proj::geo_latlon(p);
            [la, lo]
        })
        .collect()
}

/// A vertex: lat, lon (degrees), altitude (m), shade (walls: 0 at the
/// floor to 1 at the ceiling; caps: 2; fills: 3); the triangle's anchor
/// (lat, lon; it keeps the triangle on one side of a map's seam); linear
/// colour and opacity.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    pub a: [f32; 4],
    pub anchor: [f32; 4],
    pub colour: [f32; 4],
}

/// The rings' points with each longitude unwrapped next to the first's,
/// closing points dropped.
fn unwrapped(rings: &[Vec<[f64; 2]>]) -> Vec<Vec<(f64, f64)>> {
    let lon0 = rings.first().and_then(|r| r.first()).map_or(0.0, |p| p[1]);
    rings
        .iter()
        .map(|r| {
            let mut out: Vec<(f64, f64)> = r
                .iter()
                .map(|p| (lon0 + (p[1] - lon0 + 540.0).rem_euclid(360.0) - 180.0, p[0]))
                .collect();
            if out.len() > 1 && out.first() == out.last() {
                out.pop();
            }
            out.dedup();
            out
        })
        .filter(|r| r.len() >= 3)
        .collect()
}

/// One ring with the holes joined into it by a cut from each hole's
/// easternmost point to the nearest outline point east of it (ear
/// clipping takes one ring).
fn joined(rings: Vec<Vec<(f64, f64)>>) -> Vec<(f64, f64)> {
    let mut it = rings.into_iter();
    let Some(mut outer) = it.next() else {
        return Vec::new();
    };
    let mut holes: Vec<Vec<(f64, f64)>> = it.collect();
    holes.sort_by(|a, b| {
        let mx = |r: &Vec<(f64, f64)>| r.iter().map(|p| p.0).fold(f64::MIN, f64::max);
        mx(b).total_cmp(&mx(a))
    });
    let signed = |r: &[(f64, f64)]| -> f64 {
        (0..r.len())
            .map(|i| {
                let a = r.get(i).copied().unwrap_or_default();
                let b = r.get((i + 1) % r.len()).copied().unwrap_or_default();
                a.0 * b.1 - b.0 * a.1
            })
            .sum()
    };
    let turn = signed(&outer).signum();
    for mut hole in holes {
        // A hole runs the other way round from the outline.
        if signed(&hole).signum() == turn {
            hole.reverse();
        }
        let Some((hi, h)) = hole
            .iter()
            .copied()
            .enumerate()
            .max_by(|a, b| a.1.0.total_cmp(&b.1.0))
        else {
            continue;
        };
        let near = outer
            .iter()
            .enumerate()
            .filter(|(_, p)| p.0 >= h.0)
            .min_by(|a, b| {
                let d = |p: &(f64, f64)| (p.0 - h.0).powi(2) + (p.1 - h.1).powi(2);
                d(a.1).total_cmp(&d(b.1))
            })
            .map(|(i, _)| i);
        let Some(oi) = near else { continue };
        let Some(&o) = outer.get(oi) else { continue };
        let mut ring: Vec<(f64, f64)> = outer.get(..=oi).unwrap_or(&[]).to_vec();
        ring.extend(hole.iter().cycle().skip(hi).take(hole.len() + 1));
        ring.push(o);
        ring.extend(outer.get(oi + 1..).unwrap_or(&[]));
        outer = ring;
    }
    outer
}

/// Triangles of a polygon's rings (lon, lat degrees, unwrapped),
/// subdivided until no edge is longer than `max_deg`, so they follow the
/// globe and bend with the maps.
pub fn fill(rings: &[Vec<[f64; 2]>], max_deg: f64) -> Vec<[(f64, f64); 3]> {
    let ring = joined(unwrapped(rings));
    let mut out = Vec::new();
    for t in triangulate(&ring) {
        let p = t.map(|i| ring.get(i).copied().unwrap_or_default());
        split(p, max_deg, 0, &mut out);
    }
    out
}

fn split(t: [(f64, f64); 3], max_deg: f64, depth: u32, out: &mut Vec<[(f64, f64); 3]>) {
    let len = |a: (f64, f64), b: (f64, f64)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
    let [a, b, c] = t;
    let (ab, bc, ca) = (len(a, b), len(b, c), len(c, a));
    if ab.max(bc).max(ca) <= max_deg || depth > 8 {
        out.push(t);
        return;
    }
    let mid = |p: (f64, f64), q: (f64, f64)| ((p.0 + q.0) * 0.5, (p.1 + q.1) * 0.5);
    // Halve the longest edge.
    let (p, q, r) = if ab >= bc && ab >= ca {
        (a, b, c)
    } else if bc >= ca {
        (b, c, a)
    } else {
        (c, a, b)
    };
    let m = mid(p, q);
    split([p, m, r], max_deg, depth + 1, out);
    split([m, q, r], max_deg, depth + 1, out);
}

fn vertex(p: (f64, f64), alt: f32, shade: f32, anchor: (f64, f64), colour: [f32; 4]) -> Vertex {
    Vertex {
        a: [p.1 as f32, p.0 as f32, alt, shade],
        anchor: [anchor.1 as f32, anchor.0 as f32, 0.0, 0.0],
        colour,
    }
}

/// The triangles of areas' fills.
pub fn area_mesh(areas: &[Area]) -> Vec<Vertex> {
    let mut out = Vec::new();
    for a in areas.iter().filter(|a| a.fill[3] > 0.0) {
        for t in fill(&a.rings, 1.0) {
            out.extend(t.map(|p| vertex(p, 0.0, 3.0, t[0], a.fill)));
        }
    }
    out
}

/// The triangles of volumes: walls along every ring (split at most a
/// degree long), and the caps.
pub fn volume_mesh(volumes: &[Volume]) -> Vec<Vertex> {
    shells(volumes, true)
}

fn shells(volumes: &[Volume], caps: bool) -> Vec<Vertex> {
    let mut out = Vec::new();
    for v in volumes {
        let (lo, hi) = (v.floor_m.min(v.ceiling_m), v.floor_m.max(v.ceiling_m));
        // A volume from the surface reaches into the ground, so its foot
        // is cut by the terrain instead of flickering on it.
        let lo = if lo <= 0.0 { -300.0 } else { lo };
        for ring in unwrapped(&v.rings) {
            for (i, &a) in ring.iter().enumerate() {
                let b = ring.get((i + 1) % ring.len()).copied().unwrap_or(a);
                let steps = (((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt())
                    .ceil()
                    .max(1.0);
                for s in 0..steps as u32 {
                    let at = |k: f64| (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
                    let (p, q) = (at(f64::from(s) / steps), at(f64::from(s + 1) / steps));
                    let c = v.colour;
                    let quad = [
                        vertex(p, lo, 0.0, p, c),
                        vertex(q, lo, 0.0, p, c),
                        vertex(q, hi, 1.0, p, c),
                        vertex(p, lo, 0.0, p, c),
                        vertex(q, hi, 1.0, p, c),
                        vertex(p, hi, 1.0, p, c),
                    ];
                    out.extend(quad);
                }
            }
        }
        for t in fill(&v.rings, 1.0).into_iter().filter(|_| caps) {
            for alt in [lo, hi] {
                out.extend(t.map(|p| vertex(p, alt, 2.0, t[0], v.colour)));
            }
        }
    }
    out
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ShapeU {
    /// Fade, lift, local weight, the eye's height (m).
    look: [f32; 4],
    /// The Sun, geographic.
    sun: [f32; 4],
    /// The Sun in the view's world (for the haze close up).
    sun_w: [f32; 4],
}

/// A mesh of [`Vertex`] through one pipeline.
struct Mesh {
    pipe: wgpu::RenderPipeline,
    ubuf: wgpu::Buffer,
    group: wgpu::BindGroup,
    buf: wgpu::Buffer,
    count: u32,
}

impl Mesh {
    fn new(gpu: &Gpu, geo: &GeoGpu, label: &str, fs: &str, depth_test: bool) -> Mesh {
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let size = std::mem::size_of::<ShapeU>() as u64;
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
        let module = super::shaders().module(gpu, "geo::shapes");
        let vb = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4],
        })];
        let pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            depth: Some((
                false,
                if depth_test {
                    wgpu::CompareFunction::GreaterEqual
                } else {
                    wgpu::CompareFunction::Always
                },
            )),
            buffers: &vb,
            ..PipeDesc::scene(gpu, label, &pl, &module, "vs_shapes", fs)
        });
        Mesh {
            pipe,
            ubuf,
            group,
            buf: gpu.empty(label, wgpu::BufferUsages::VERTEX, 48),
            count: 0,
        }
    }

    fn set(&mut self, gpu: &Gpu, verts: &[Vertex]) {
        self.buf = gpu.buffer(
            "shapes",
            wgpu::BufferUsages::VERTEX,
            bytemuck::cast_slice(verts),
            48,
        );
        self.count = verts.len() as u32;
    }

    fn prepare(&self, cx: &Prepare<'_>, lift: f32, fade: f32) {
        let view = &cx.frame.view;
        let s = cx.frame.sun.normalize_or(glam::DVec3::Z);
        let sw = view.globe_rot().transpose() * s;
        let height = (view.camera().eye.length() - 1.0) * super::proj::EARTH_M;
        let u = ShapeU {
            look: [fade, lift, view.local_weight() as f32, height as f32],
            sun: [s.x as f32, s.y as f32, s.z as f32, 0.0],
            sun_w: [sw.x as f32, sw.y as f32, sw.z as f32, 0.0],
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
        pass.draw(0..self.count, 0..1);
        crate::gfx::count_draws(1);
    }
}

/// Filled polygons with outlines on the surface. Close to a local camera
/// (where the ground is 3D and would hide them) the fill fades and each
/// outline stands as a translucent curtain from the ground up, hidden by
/// hills in front of it.
pub struct Areas {
    fill: Mesh,
    curtain: Mesh,
    lines: Polylines,
    fed: Option<Arc<Vec<Area>>>,
    /// Lift off the surface (share of the camera's distance).
    pub lift: f32,
    /// How high the curtains reach close up (m above sea level).
    pub curtain_m: f32,
}

impl Areas {
    pub fn new(gpu: &Gpu, geo: &GeoGpu) -> Areas {
        Areas {
            // Over the ground close up (no depth test: an overlay).
            fill: Mesh::new(gpu, geo, "areas", "fs_areas", false),
            curtain: Mesh::new(gpu, geo, "area curtains", "fs_volumes", true),
            lines: Polylines::new(gpu, geo, &[]),
            fed: None,
            lift: 7e-5,
            curtain_m: 1200.0,
        }
    }

    pub fn set(&mut self, gpu: &Gpu, areas: &[Area]) {
        self.fill.set(gpu, &area_mesh(areas));
        let walls: Vec<Volume> = areas
            .iter()
            .map(|a| Volume {
                rings: a.rings.clone(),
                floor_m: 0.0,
                ceiling_m: self.curtain_m,
                colour: [a.outline[0], a.outline[1], a.outline[2], a.outline[3] * 0.3],
            })
            .collect();
        self.curtain.set(gpu, &shells(&walls, false));
        let lines: Vec<Line> = areas
            .iter()
            .filter(|a| a.width > 0.0 && a.outline[3] > 0.0)
            .flat_map(|a| {
                a.rings.iter().map(|r| {
                    let mut pts: Vec<[f32; 3]> =
                        r.iter().map(|p| [p[0] as f32, p[1] as f32, 0.0]).collect();
                    if let Some(&first) = pts.first()
                        && pts.last() != Some(&first)
                    {
                        pts.push(first);
                    }
                    Line::new(pts, a.outline, a.width)
                })
            })
            .collect();
        self.lines.set(gpu, &lines);
    }
}

impl GeoLayer for Areas {
    fn prepare(&mut self, cx: &mut Prepare<'_>) {
        if let Some(Feed::Areas(a)) = cx.feed
            && self.fed.as_ref().is_none_or(|f| !Arc::ptr_eq(f, a))
        {
            self.set(cx.gpu, a);
            self.fed = Some(a.clone());
        }
        let local = cx.frame.view.local_weight() as f32;
        self.fill.prepare(cx, self.lift, cx.fade * (1.0 - local));
        self.curtain.prepare(cx, 0.0, cx.fade * local);
        self.lines.lift = self.lift * 1.2;
        let mut lx = Prepare {
            gpu: cx.gpu,
            enc: &mut *cx.enc,
            views: cx.views,
            geo: cx.geo,
            frame: cx.frame,
            fade: cx.fade * (1.0 - local),
            feed: None,
            dt: cx.dt,
            cells: cx.cells,
            upload_until: cx.upload_until,
        };
        self.lines.prepare(&mut lx);
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.fill.draw(pass);
        self.curtain.draw(pass);
        self.lines.draw(pass);
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Translucent 3D volumes.
pub struct Volumes {
    mesh: Mesh,
    fed: Option<Arc<Vec<Volume>>>,
}

impl Volumes {
    pub fn new(gpu: &Gpu, geo: &GeoGpu) -> Volumes {
        Volumes {
            mesh: Mesh::new(gpu, geo, "volumes", "fs_volumes", true),
            fed: None,
        }
    }

    pub fn set(&mut self, gpu: &Gpu, volumes: &[Volume]) {
        self.mesh.set(gpu, &volume_mesh(volumes));
    }
}

impl GeoLayer for Volumes {
    fn prepare(&mut self, cx: &mut Prepare<'_>) {
        if let Some(Feed::Volumes(v)) = cx.feed
            && self.fed.as_ref().is_none_or(|f| !Arc::ptr_eq(f, v))
        {
            self.set(cx.gpu, v);
            self.fed = Some(v.clone());
        }
        self.mesh.prepare(cx, 0.0, cx.fade);
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.mesh.draw(pass);
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(t: &[(f64, f64); 3]) -> f64 {
        let [a, b, c] = *t;
        ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)).abs() * 0.5
    }

    /// A square with a square hole: the fill covers the square less the
    /// hole, in triangles no edge of which is longer than asked.
    #[test]
    fn fills_cover_the_polygon_less_its_holes() {
        let outer = vec![[0.0, 0.0], [0.0, 4.0], [4.0, 4.0], [4.0, 0.0]];
        let hole = vec![[1.0, 1.0], [1.0, 2.0], [2.0, 2.0], [2.0, 1.0]];
        let t = fill(&[outer, hole], 1.0);
        let total: f64 = t.iter().map(area).sum();
        assert!((total - 15.0).abs() < 1e-9, "{total}");
        for tri in &t {
            for i in 0..3 {
                let (a, b) = (tri[i], tri[(i + 1) % 3]);
                assert!(((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt() <= 1.0 + 1e-9);
            }
        }
    }

    /// A polygon across the antimeridian fills the small way round.
    #[test]
    fn fills_cross_the_antimeridian() {
        let ring = vec![[0.0, 179.0], [0.0, -179.0], [2.0, -179.0], [2.0, 179.0]];
        let total: f64 = fill(&[ring], 1.0).iter().map(area).sum();
        assert!((total - 4.0).abs() < 1e-9, "{total}");
    }

    /// A volume has a wall per edge (2 triangles each, split per degree)
    /// from floor to ceiling, and both caps.
    #[test]
    fn volumes_have_walls_and_caps() {
        let v = Volume {
            rings: vec![vec![[0.0, 0.0], [0.0, 0.5], [0.5, 0.5], [0.5, 0.0]]],
            floor_m: 0.0,
            ceiling_m: 3000.0,
            colour: [1.0, 0.0, 0.0, 0.3],
        };
        let m = volume_mesh(&[v]);
        let walls = m.iter().filter(|x| x.a[3] <= 1.0).count();
        assert_eq!(walls, 4 * 6);
        assert!(m.iter().any(|x| x.a[2] == 3000.0) && m.iter().any(|x| x.a[2] < 0.0));
        assert_eq!((m.len() - walls) % 6, 0, "two caps of the same triangles");
    }

    #[test]
    fn circles_have_their_radius() {
        let r = circle(32.7, -117.2, 50.0);
        let c = glam::DVec3::from_array(super::super::proj::geo_dir(32.7, -117.2));
        for p in r {
            let g = glam::DVec3::from_array(super::super::proj::geo_dir(p[0], p[1]));
            let km = c.angle_between(g) * super::super::proj::EARTH_M / 1000.0;
            assert!((km - 50.0).abs() < 0.01, "{km}");
        }
    }
}
