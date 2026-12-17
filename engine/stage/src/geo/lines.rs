//! Polylines on the Earth through the shared projection: routes, cables,
//! rivers, tracks, and Natural Earth's coastlines, borders and rivers.
//! Lines are split into great-circle segments of at most a degree, so they
//! bend with every projection.

use super::{Feed, GeoGpu, GeoLayer, Prepare, depth};
use crate::gfx::{Gpu, PipeDesc, entries, uniform_entry};
use bytemuck::{Pod, Zeroable};
use glam::DVec3;
use std::any::Any;
use std::sync::Arc;

/// A line to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Latitude, longitude (degrees), altitude (metres).
    pub points: Vec<[f32; 3]>,
    /// Linear colour and alpha.
    pub colour: [f32; 4],
    /// Pixels wide at 1080 rows.
    pub width: f32,
    /// Dash period, km (0: solid).
    pub dash_km: f32,
    /// How fast the dashes run along it, km a second.
    pub flow_kmps: f32,
}

impl Line {
    pub fn new(points: Vec<[f32; 3]>, colour: [f32; 4], width: f32) -> Line {
        Line {
            points,
            colour,
            width,
            dash_km: 0.0,
            flow_kmps: 0.0,
        }
    }

    /// The great circle from `a` to `b` (lat, lon degrees) at `alt_m`.
    pub fn great_circle(
        a: (f32, f32),
        b: (f32, f32),
        alt_m: f32,
        colour: [f32; 4],
        width: f32,
    ) -> Line {
        Line::new(vec![[a.0, a.1, alt_m], [b.0, b.1, alt_m]], colour, width)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Segment {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub colour: [f32; 4],
    pub dash: [f32; 4],
}

fn dir(p: [f32; 3]) -> DVec3 {
    DVec3::from_array(super::proj::geo_dir(f64::from(p[0]), f64::from(p[1])))
}

/// `lines` as segments of at most `max_deg` degrees along great circles.
pub fn segments(lines: &[Line], max_deg: f64) -> Vec<Segment> {
    let mut out = Vec::new();
    for l in lines {
        let mut km = 0.0f64;
        for w in l.points.windows(2) {
            let [p, q] = [
                w.first().copied().unwrap_or_default(),
                w.get(1).copied().unwrap_or_default(),
            ];
            let (a, b) = (dir(p), dir(q));
            let ang = a.angle_between(b);
            if !ang.is_finite() {
                continue;
            }
            let n = ((ang.to_degrees() / max_deg).ceil() as usize).max(1);
            let at = |k: f64| -> [f32; 3] {
                let g = if ang < 1e-9 {
                    a
                } else {
                    (a * ((1.0 - k) * ang).sin() + b * (k * ang).sin()) / ang.sin()
                };
                let (lat, lon) = super::proj::geo_latlon(g);
                [lat as f32, lon as f32, p[2] + (q[2] - p[2]) * k as f32]
            };
            let step_km = ang * super::proj::EARTH_M / 1000.0 / n as f64;
            let mut prev = at(0.0);
            for i in 1..=n {
                let next = at(i as f64 / n as f64);
                out.push(Segment {
                    a: [prev[0], prev[1], prev[2], l.width],
                    b: [next[0], next[1], next[2], 0.0],
                    colour: l.colour,
                    dash: [km as f32, (km + step_km) as f32, l.dash_km, l.flow_kmps],
                });
                km += step_km;
                prev = next;
            }
        }
    }
    out
}

/// Lines as one layer.
pub struct Polylines {
    pipe: wgpu::RenderPipeline,
    ubuf: wgpu::Buffer,
    group: wgpu::BindGroup,
    buf: wgpu::Buffer,
    count: u32,
    fed: Option<Arc<Vec<Line>>>,
    /// Lift (share of the camera's distance), width scale.
    pub lift: f32,
    pub width: f32,
}

impl Polylines {
    pub fn new(gpu: &Gpu, geo: &GeoGpu, lines: &[Line]) -> Polylines {
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("lines"),
                entries: &[uniform_entry(0, vf, false, 16)],
            });
        let ubuf = gpu.empty("lines", wgpu::BufferUsages::UNIFORM, 16);
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lines"),
            layout: &layout,
            entries: &entries(&[ubuf.as_entire_binding()]),
        });
        let pl = geo.pipeline_layout(gpu, "lines", &[&layout]);
        let module = super::shaders().module(gpu, "geo::lines");
        let vb = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Segment>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4],
        })];
        let pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            depth: depth(false),
            buffers: &vb,
            ..PipeDesc::scene(gpu, "lines", &pl, &module, "vs_lines", "fs_lines")
        });
        let mut p = Polylines {
            pipe,
            ubuf,
            group,
            buf: gpu.empty("segments", wgpu::BufferUsages::VERTEX, 64),
            count: 0,
            fed: None,
            lift: 1.5e-4,
            width: 1.0,
        };
        p.set(gpu, lines);
        p
    }

    /// Replaces the lines.
    pub fn set(&mut self, gpu: &Gpu, lines: &[Line]) {
        let segs = segments(lines, 1.0);
        self.buf = gpu.buffer(
            "segments",
            wgpu::BufferUsages::VERTEX,
            bytemuck::cast_slice(&segs),
            64,
        );
        self.count = segs.len() as u32;
    }
}

impl GeoLayer for Polylines {
    fn prepare(&mut self, cx: &mut Prepare<'_>) {
        if let Some(Feed::Lines(l)) = cx.feed
            && self.fed.as_ref().is_none_or(|f| !Arc::ptr_eq(f, l))
        {
            self.set(cx.gpu, l);
            self.fed = Some(l.clone());
        }
        let u = [cx.fade, self.lift, self.width, 0.0];
        cx.gpu
            .queue
            .write_buffer(&self.ubuf, 0, bytemuck::cast_slice(&u));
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

// ---------------------------------------------------------------- Natural Earth

const NE: &str = "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/master/geojson/";

/// The lines of a GeoJSON document (LineStrings, MultiLineStrings and
/// polygon rings), in `colour`, `width` pixels wide.
pub fn geojson_lines(bytes: &[u8], colour: [f32; 4], width: f32) -> Result<Vec<Line>, String> {
    let v: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|e| format!("geojson: {e}"))?;
    let features = v
        .get("features")
        .and_then(|f| f.as_array())
        .ok_or("geojson: no features")?;
    let ring = |r: &serde_json::Value| -> Option<Line> {
        let pts: Vec<[f32; 3]> = r
            .as_array()?
            .iter()
            .filter_map(|p| {
                let p = p.as_array()?;
                Some([p.get(1)?.as_f64()? as f32, p.first()?.as_f64()? as f32, 0.0])
            })
            .collect();
        (pts.len() >= 2).then(|| Line::new(pts, colour, width))
    };
    let mut out = Vec::new();
    for f in features {
        let Some(g) = f.get("geometry") else { continue };
        let (Some(kind), Some(c)) = (g.get("type").and_then(|t| t.as_str()), g.get("coordinates"))
        else {
            continue;
        };
        let empty = Vec::new();
        let arr = c.as_array().unwrap_or(&empty);
        match kind {
            "LineString" => out.extend(ring(c)),
            "MultiLineString" | "Polygon" => out.extend(arr.iter().filter_map(ring)),
            "MultiPolygon" => out.extend(
                arr.iter()
                    .flat_map(|p| p.as_array().unwrap_or(&empty).iter().filter_map(ring)),
            ),
            _ => {}
        }
    }
    Ok(out)
}

fn natural_earth(name: &str, colour: [f32; 4], width: f32) -> Result<Vec<Line>, String> {
    let bytes = crate::assets::cache().get(
        &format!("natural_earth/{name}.geojson"),
        &format!("{NE}{name}.geojson"),
    )?;
    geojson_lines(&bytes, colour, width)
}

/// Natural Earth's coastlines, 1:50m (public domain).
pub fn coastlines() -> Result<Vec<Line>, String> {
    natural_earth("ne_50m_coastline", [0.8, 0.9, 1.0, 0.55], 0.7)
}

/// Natural Earth's land borders between countries, 1:50m.
pub fn borders() -> Result<Vec<Line>, String> {
    natural_earth(
        "ne_50m_admin_0_boundary_lines_land",
        [1.0, 0.85, 0.55, 0.4],
        0.6,
    )
}

/// Natural Earth's rivers and lake centrelines, 1:50m.
pub fn rivers() -> Result<Vec<Line>, String> {
    natural_earth(
        "ne_50m_rivers_lake_centerlines",
        [0.35, 0.65, 1.0, 0.6],
        0.6,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_split_along_great_circles() {
        let l = Line::great_circle((32.7, -117.2), (51.5, -0.1), 0.0, [1.0; 4], 1.0);
        let s = segments(&[l], 1.0);
        assert!(s.len() > 70, "{}", s.len());
        // The great circle from San Diego to London goes north of both.
        let north = s.iter().map(|g| g.a[0]).fold(f32::MIN, f32::max);
        assert!(north > 60.0, "{north}");
        // Distances run on, about 8800 km in all.
        let end = s.last().map(|g| g.dash[1]).unwrap_or(0.0);
        assert!((end - 8800.0).abs() < 150.0, "{end}");
    }

    #[test]
    fn geojson_lines_read_every_geometry() {
        let doc = br#"{"features":[
            {"geometry":{"type":"LineString","coordinates":[[0,0],[1,1]]}},
            {"geometry":{"type":"MultiLineString","coordinates":[[[0,0],[1,1]],[[2,2],[3,3]]]}},
            {"geometry":{"type":"Polygon","coordinates":[[[0,0],[1,0],[1,1],[0,0]]]}}]}"#;
        let l = geojson_lines(doc, [1.0; 4], 1.0).unwrap();
        assert_eq!(l.len(), 4);
        assert_eq!(l.first().map(|l| l.points[1]), Some([1.0, 1.0, 0.0]));
    }
}
