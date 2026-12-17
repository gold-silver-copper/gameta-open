//! The sky, as a 3D-only layer: from a local camera, the atmosphere
//! (blue by day, sunrise and sunset, night) faded in with the camera's
//! blend; and the stars of the HYG catalogue (to magnitude 6.5, with their
//! colours) at infinity, turned with the Earth's rotation so they rise and
//! set, dimmed by daylight where a local camera is.

use super::{GeoGpu, GeoLayer, Prepare, depth};
use crate::gfx::{Gpu, PipeDesc, entries, uniform_entry};
use bytemuck::{Pod, Zeroable};
use glam::{DMat3, DMat4, DVec3};
use std::any::Any;
use std::sync::Arc;

const HYG: &str =
    "https://raw.githubusercontent.com/astronexus/HYG-Database/main/hyg/CURRENT/hygdata_v41.csv";
/// The faintest star kept.
const FAINTEST: f32 = 6.5;

/// A star of the catalogue: its direction (J2000 equatorial: x to RA 0h,
/// z to the north celestial pole), visual magnitude, and colour (unit
/// luminance), as the GPU takes it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Star {
    pub dir_mag: [f32; 4],
    pub colour: [f32; 4],
}

/// The naked-eye stars of HYG 4.1 (CC BY-SA 4.0), brightest first,
/// downloaded once into the data root.
pub fn catalogue() -> Result<Arc<Vec<Star>>, String> {
    crate::assets::shared("hyg stars", || {
        parse(&crate::assets::cache().get("hygdata_v41.csv", HYG)?)
    })
}

/// The catalogue's CSV: every star to [`FAINTEST`] but the Sun.
fn parse(csv: &[u8]) -> Result<Vec<Star>, String> {
    let text = std::str::from_utf8(csv).map_err(|e| format!("hyg: {e}"))?;
    let mut lines = text.lines();
    let header: Vec<&str> = lines
        .next()
        .ok_or("hyg: empty")?
        .split(',')
        .map(|h| h.trim_matches('"'))
        .collect();
    let col = |name: &str| {
        header
            .iter()
            .position(|h| *h == name)
            .ok_or(format!("hyg: no column {name}"))
    };
    let (cm, cc, cx, cy, cz, cd) = (
        col("mag")?,
        col("ci")?,
        col("x")?,
        col("y")?,
        col("z")?,
        col("dist")?,
    );
    let mut out = Vec::new();
    for line in lines {
        // No field the stars need is quoted; quoted names may hold commas,
        // so only the numbers' columns are read, by position.
        let f: Vec<&str> = split_csv(line);
        let num = |i: usize| {
            f.get(i)
                .and_then(|s| s.trim_matches('"').parse::<f32>().ok())
        };
        let (Some(mag), Some(x), Some(y), Some(z), Some(dist)) =
            (num(cm), num(cx), num(cy), num(cz), num(cd))
        else {
            continue;
        };
        if dist <= 0.0 || mag > FAINTEST {
            continue;
        }
        let l = (x * x + y * y + z * z).sqrt().max(1e-9);
        let rgb = bv_to_rgb(num(cc).unwrap_or(0.6));
        out.push(Star {
            dir_mag: [x / l, y / l, z / l, mag],
            colour: [rgb[0], rgb[1], rgb[2], 0.0],
        });
    }
    if out.len() < 1000 {
        return Err(format!("hyg: only {} stars read", out.len()));
    }
    out.sort_by(|a, b| a.dir_mag[3].total_cmp(&b.dir_mag[3]));
    Ok(out)
}

/// A CSV line's fields (quotes kept off commas inside them).
fn split_csv(line: &str) -> Vec<&str> {
    let mut out = Vec::with_capacity(40);
    let (mut start, mut quoted) = (0, false);
    for (i, ch) in line.char_indices() {
        match ch {
            '"' => quoted = !quoted,
            ',' if !quoted => {
                out.push(line.get(start..i).unwrap_or(""));
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(line.get(start..).unwrap_or(""));
    out
}

/// Star colour from the B-V index: temperature (Ballesteros 2012), then
/// the blackbody's colour, at unit luminance.
pub fn bv_to_rgb(bv: f32) -> [f32; 3] {
    let bv = bv.clamp(-0.4, 2.0);
    let t = 46.0 * (1.0 / (0.92 * bv + 1.7) + 1.0 / (0.92 * bv + 0.62));
    let r = if t <= 66.0 {
        255.0
    } else {
        329.7 * (t - 60.0).powf(-0.133)
    };
    let g = if t <= 66.0 {
        99.47 * t.ln() - 161.12
    } else {
        288.12 * (t - 60.0).powf(-0.0755)
    };
    let b = if t >= 66.0 {
        255.0
    } else if t <= 19.0 {
        0.0
    } else {
        138.52 * (t - 10.0).ln() - 305.04
    };
    let c = [r, g, b].map(|v: f32| (v / 255.0).clamp(0.0, 1.0));
    let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    c.map(|v| v / l.max(0.05))
}

/// Greenwich mean sidereal time at `unix` seconds, radians.
pub fn gmst(unix: f64) -> f64 {
    let days = unix / 86400.0 - 10957.5;
    (280.460_618_37 + 360.985_647_366_29 * days).to_radians()
}

/// J2000 equatorial to geographic (the engine's globe axes) at sidereal
/// time `theta`: the star over longitude RA - theta.
pub fn equatorial_to_geo(theta: f64) -> DMat3 {
    let (s, c) = theta.sin_cos();
    // geo = (ey cos - ex sin, ez, ex cos + ey sin)
    DMat3::from_cols(DVec3::new(-s, 0.0, c), DVec3::new(c, 0.0, s), DVec3::Y)
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct AtmosU {
    to_geo: [[f32; 4]; 4],
    up: [f32; 4],
    sun: [f32; 4],
    look: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct StarsU {
    to_world: [[f32; 4]; 4],
    look: [f32; 4],
}

pub struct Sky {
    atmos: (wgpu::RenderPipeline, wgpu::Buffer, wgpu::BindGroup),
    stars: (wgpu::RenderPipeline, wgpu::Buffer, wgpu::BindGroup),
    buf: wgpu::Buffer,
    count: u32,
    atmos_on: bool,
    /// Stars' brightness and size.
    pub brightness: f32,
    pub star_size: f32,
    /// The sky's exposure.
    pub exposure: f32,
    /// Seconds since 1970 at the frame clock's zero, and simulated seconds
    /// per second of it (the sky turns with the Sun's clock).
    pub epoch_unix: f64,
    pub rate: f64,
}

fn group(
    gpu: &Gpu,
    label: &str,
    size: u64,
) -> (wgpu::BindGroupLayout, wgpu::Buffer, wgpu::BindGroup) {
    let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
    let layout = gpu
        .device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries: &[uniform_entry(0, vf, false, size)],
        });
    let buf = gpu.empty(label, wgpu::BufferUsages::UNIFORM, size);
    let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout: &layout,
        entries: &entries(&[buf.as_entire_binding()]),
    });
    (layout, buf, group)
}

const ATTRS: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];

impl Sky {
    /// The sky with the catalogue's stars (downloaded once).
    pub fn new(gpu: &Gpu, geo: &GeoGpu, epoch_unix: f64) -> Result<Sky, String> {
        let stars = catalogue()?;
        let module = super::shaders().module(gpu, "geo::sky");
        let (al, abuf, agroup) = group(gpu, "atmos", std::mem::size_of::<AtmosU>() as u64);
        let apl = geo.pipeline_layout(gpu, "atmos", &[&al]);
        let apipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ..PipeDesc::scene(gpu, "atmos", &apl, &module, "vs_atmos", "fs_atmos")
        });
        let (sl, sbuf, sgroup) = group(gpu, "stars", std::mem::size_of::<StarsU>() as u64);
        let spl = geo.pipeline_layout(gpu, "stars", &[&sl]);
        let vb = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Star>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &ATTRS,
        })];
        let spipe = gpu.pipeline(PipeDesc {
            blend: crate::gfx::additive(),
            depth: depth(false),
            buffers: &vb,
            ..PipeDesc::scene(gpu, "stars", &spl, &module, "vs_stars", "fs_stars")
        });
        let buf = gpu.buffer(
            "stars",
            wgpu::BufferUsages::VERTEX,
            bytemuck::cast_slice(&stars),
            32,
        );
        Ok(Sky {
            atmos: (apipe, abuf, agroup),
            stars: (spipe, sbuf, sgroup),
            buf,
            count: stars.len() as u32,
            atmos_on: false,
            brightness: 1.0,
            star_size: 1.0,
            exposure: 1.0,
            epoch_unix,
            rate: 1.0,
        })
    }
}

impl GeoLayer for Sky {
    fn prepare(&mut self, cx: &mut Prepare<'_>) {
        let view = &cx.frame.view;
        let rot = view.globe_rot();
        let to_world =
            rot.transpose() * equatorial_to_geo(gmst(self.epoch_unix + cx.frame.time * self.rate));
        // Where a local camera is: its zenith, height and the daylight.
        let eye = rot * view.camera().eye;
        let up = eye.normalize_or(DVec3::Y);
        let height = (eye.length() - 1.0) * super::proj::EARTH_M;
        let sun = cx.frame.sun.normalize_or(DVec3::Z);
        let w = view.local_weight();
        let s = sun.dot(up);
        let night = 1.0 - ((s + 0.2) / 0.18).clamp(0.0, 1.0);
        let thin = (height / 30000.0).clamp(0.0, 1.0);
        let stars = 1.0 - w * (1.0 - night.max(thin));
        let su = StarsU {
            to_world: DMat4::from_mat3(to_world).as_mat4().to_cols_array_2d(),
            look: [
                self.brightness * cx.fade * stars as f32,
                self.star_size,
                0.0,
                0.0,
            ],
        };
        cx.gpu
            .queue
            .write_buffer(&self.stars.1, 0, bytemuck::bytes_of(&su));
        let a = cx.fade * w as f32;
        self.atmos_on = a > 0.0;
        let au = AtmosU {
            to_geo: DMat4::from_mat3(rot).as_mat4().to_cols_array_2d(),
            up: [up.x as f32, up.y as f32, up.z as f32, height as f32],
            sun: [sun.x as f32, sun.y as f32, sun.z as f32, 0.0],
            look: [a, self.exposure, 0.0, 0.0],
        };
        cx.gpu
            .queue
            .write_buffer(&self.atmos.1, 0, bytemuck::bytes_of(&au));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.atmos_on {
            pass.set_pipeline(&self.atmos.0);
            pass.set_bind_group(2, &self.atmos.2, &[]);
            pass.draw(0..3, 0..1);
            crate::gfx::count_draws(1);
        }
        pass.set_pipeline(&self.stars.0);
        pass.set_bind_group(2, &self.stars.2, &[]);
        pass.set_vertex_buffer(0, self.buf.slice(..));
        pass.draw(0..6, 0..self.count);
        crate::gfx::count_draws(1);
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct AirU {
    to_geo: [[f32; 4]; 4],
    eye: [f32; 4],
    sun: [f32; 4],
}

/// The atmosphere seen from outside it, as a 3D-only layer drawn over the
/// surface layers: the blue limb round the globe, the haze over its day
/// side, reddening towards the terminator. It fades out as a local
/// camera comes in (the sky and the haze close up are the [`Sky`] layer's
/// and each layer's own).
pub struct Air {
    pipe: wgpu::RenderPipeline,
    buf: wgpu::Buffer,
    group: wgpu::BindGroup,
    on: bool,
    /// The air's light against the globe's imagery (which is
    /// reflectance, not lit radiance like the ground close up).
    pub exposure: f32,
}

impl Air {
    pub fn new(gpu: &Gpu, geo: &GeoGpu) -> Air {
        let module = super::shaders().module(gpu, "geo::sky");
        let (layout, buf, group) = group(gpu, "air", std::mem::size_of::<AirU>() as u64);
        let pl = geo.pipeline_layout(gpu, "air", &[&layout]);
        let pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ..PipeDesc::scene(gpu, "air", &pl, &module, "vs_atmos", "fs_air")
        });
        Air {
            pipe,
            buf,
            group,
            on: false,
            exposure: 0.3,
        }
    }
}

impl GeoLayer for Air {
    fn prepare(&mut self, cx: &mut Prepare<'_>) {
        let view = &cx.frame.view;
        let rot = view.globe_rot();
        let eye = rot * view.camera().eye;
        let op = cx.fade * (1.0 - view.local_weight()) as f32;
        self.on = op > 0.0;
        let sun = cx.frame.sun.normalize_or(DVec3::Z);
        let u = AirU {
            to_geo: DMat4::from_mat3(rot).as_mat4().to_cols_array_2d(),
            eye: [eye.x as f32, eye.y as f32, eye.z as f32, op],
            sun: [sun.x as f32, sun.y as f32, sun.z as f32, self.exposure],
        };
        cx.gpu
            .queue
            .write_buffer(&self.buf, 0, bytemuck::bytes_of(&u));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.on {
            pass.set_pipeline(&self.pipe);
            pass.set_bind_group(2, &self.group, &[]);
            pass.draw(0..3, 0..1);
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

    /// Polaris stays over the north pole; a star on the equator at RA
    /// equal to sidereal time is over Greenwich.
    #[test]
    fn the_sky_turns_with_the_earth() {
        let m = equatorial_to_geo(1.0);
        assert!((m * DVec3::Z - DVec3::Y).length() < 1e-12);
        let ra = DVec3::new(1f64.cos(), 1f64.sin(), 0.0);
        assert!((m * ra - DVec3::Z).length() < 1e-12, "{:?}", m * ra);
    }

    #[test]
    fn hyg_lines_parse() {
        let mut csv = String::from(
            "id,hip,proper,ra,dec,dist,mag,ci,x,y,z\n0,,Sol,0,0,0.000,-26.7,0.656,0,0,0\n",
        );
        csv.push_str("2,2,,0,0,10,9.0,0.0,0,10,0\n");
        for _ in 0..1000 {
            csv.push_str("1,1,\"Name, with comma\",0,0,10,1.5,0.0,10,0,0\n");
        }
        let stars = parse(csv.as_bytes()).unwrap_or_default();
        assert_eq!(stars.len(), 1000, "the Sun and the faint star are left out");
        assert_eq!(stars.first().map(|s| s.dir_mag), Some([1.0, 0.0, 0.0, 1.5]));
    }
}
