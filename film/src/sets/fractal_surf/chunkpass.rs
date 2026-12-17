//! The chunks on the GPU: each built chunk's triangles (`chunks.wgsl`),
//! drawn twice a frame: at the march's size as distance only, so the march
//! skips what they hide, and at the window's as the picture.

use glam::DVec3;
use gpu::{Gpu, wgpu};
use std::collections::HashMap;
use world_art::ColoredMesh;
use world_gen::explore::ChunkKey;

pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// The nearest the chunks are drawn, metres (`chunks.wgsl` takes it from
/// here).
pub const NEAR: f32 = 0.1;

/// The depth the chunks' vertex stage gives a point `z` metres along the
/// view (`chunks.wgsl`: clip z, `NEAR`, over clip w, `z`): 1 at the
/// nearest, falling toward 0 with no farthest, so the nearer is the
/// greater and the depth buffer is cleared to 0. It goes by the inverse of
/// the distance, as depth must to be carried straight across the screen,
/// and a float keeps it finest where it is smallest, far off.
#[cfg(test)]
pub fn depth(z: f32) -> f32 {
    NEAR / z
}

/// The shadow map's side, texels, and the half-width it covers round the
/// eye, metres (20 cm texels).
const SHADOW_SIZE: u32 = 2048;
pub const SHADOW_REACH: f32 = 200.0;

/// What a draw of the chunks is for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Draw {
    Cover,
    Shadow,
    Lit,
}

/// A vertex: its place in the chunk (m), its normal, its colour.
const VERTEX: usize = 10 * 4;

struct Held {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
    corner: DVec3,
    /// Its material family's number (`chunks.wgsl`).
    family: f32,
}

pub struct Chunks {
    cover: wgpu::RenderPipeline,
    lit: wgpu::RenderPipeline,
    /// The sun's depth-only view of the chunks, its map, and the map as
    /// the lit pass reads it (group 1).
    shadow: wgpu::RenderPipeline,
    pub shadow_view: wgpu::TextureView,
    pub shadow_bind: wgpu::BindGroup,
    held: HashMap<ChunkKey, Held>,
    /// Each held chunk's corner from the view's origin (`slots`' order).
    corners: wgpu::Buffer,
    room: usize,
    slots: Vec<ChunkKey>,
    /// The slots in view, nearest first, and those that may cast a
    /// shadow into the sun's map.
    order: Vec<u32>,
    casters: Vec<u32>,
    /// The swarms' lights (`life.rs`): an instance a mote, drawn over the
    /// lit chunks.
    motes: wgpu::RenderPipeline,
    lights: wgpu::Buffer,
    lights_room: usize,
    lights_count: u32,
}

/// A mote's instance: where it is and its radius; its light.
pub const LIGHT: usize = 8;

impl Chunks {
    /// `layout`: the camera's bind group (group 0 of `chunks.wgsl`).
    pub fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        source: &str,
        format: wgpu::TextureFormat,
    ) -> Chunks {
        let module = gpu::wgsl::module(device, "chunks", &[source]);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("chunks"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
        let vertex = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4];
        let corner = wgpu::vertex_attr_array![3 => Float32x4];
        let buffers = [
            Some(wgpu::VertexBufferLayout {
                array_stride: VERTEX as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &vertex,
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: 16,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &corner,
            }),
        ];
        let shadow_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow map"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let lit_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("chunks lit"),
            bind_group_layouts: &[Some(layout), Some(&shadow_bgl)],
            immediate_size: 0,
        });
        let shadow_view = gpu::texture(
            device,
            "shadow map",
            [SHADOW_SIZE, SHADOW_SIZE],
            1,
            DEPTH_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let compare = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let shadow_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow map"),
            layout: &shadow_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&compare),
                },
            ],
        });
        let shadow = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("chunks shadow"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_shadow"),
                compilation_options: Default::default(),
                buffers: &buffers,
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.0,
                    clamp: 0.0,
                },
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        });
        let pipeline = |label: &str, entry: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(if entry == "fs_lit" {
                    &lit_layout
                } else {
                    &pipeline_layout
                }),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_chunk"),
                    compilation_options: Default::default(),
                    buffers: &buffers,
                },
                // The chunks are two-sided.
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let light = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];
        let motes = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("motes"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_mote"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: (LIGHT * 4) as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &light,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            // Behind what the chunks hide; a light hides nothing.
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_mote"),
                compilation_options: Default::default(),
                // Added to the scene; its alpha (how far the surface is)
                // is left as it is.
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::REPLACE,
                    }),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Chunks {
            motes,
            lights: lights(device, 1024),
            lights_room: 1024,
            lights_count: 0,
            cover: pipeline("chunks cover", "fs_cover"),
            lit: pipeline("chunks", "fs_lit"),
            shadow,
            shadow_view,
            shadow_bind,
            held: HashMap::new(),
            corners: corners(device, 64),
            room: 64,
            slots: Vec::new(),
            order: Vec::new(),
            casters: Vec::new(),
        }
    }

    /// Puts a built chunk's mesh on the GPU (its vertices from its
    /// `corner`, metres), replacing what was held for its key.
    pub fn put(
        &mut self,
        gpu: &Gpu,
        key: ChunkKey,
        corner: DVec3,
        mesh: &ColoredMesh,
        family: f32,
    ) {
        let normals = mesh.normals().unwrap_or(&[]);
        let mut data: Vec<f32> = Vec::with_capacity(mesh.positions().len() * 10);
        for (k, (p, c)) in mesh.positions().iter().zip(mesh.colors()).enumerate() {
            let n = normals.get(k).copied().unwrap_or(glam::Vec3::Y);
            data.extend_from_slice(&[p.x, p.y, p.z, n.x, n.y, n.z]);
            data.extend_from_slice(c);
        }
        let make = |label: &str, bytes: &[u8], usage| {
            let b = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: bytes.len().max(4) as u64,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            gpu.queue.write_buffer(&b, 0, bytes);
            b
        };
        let indices = mesh.indices();
        self.held.insert(
            key,
            Held {
                vertices: make(
                    "chunk vertices",
                    bytemuck::cast_slice(&data),
                    wgpu::BufferUsages::VERTEX,
                ),
                indices: make(
                    "chunk indices",
                    bytemuck::cast_slice(indices),
                    wgpu::BufferUsages::INDEX,
                ),
                count: indices.len() as u32,
                corner,
                family,
            },
        );
    }

    pub fn clear(&mut self) {
        self.held.clear();
        self.lights_count = 0;
    }

    /// The motes to draw from now on: `LIGHT` numbers each (its place
    /// from the view's origin, metres, and its radius; its light).
    pub fn lights(&mut self, gpu: &Gpu, data: &[f32]) {
        let count = data.len() / LIGHT;
        if count > self.lights_room {
            self.lights_room = count.next_power_of_two();
            self.lights = lights(&gpu.device, self.lights_room);
        }
        gpu.queue
            .write_buffer(&self.lights, 0, bytemuck::cast_slice(data));
        self.lights_count = count as u32;
    }

    /// Draws the motes over the lit chunks (the camera's bind group is
    /// already set as group 0).
    pub fn draw_motes(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.lights_count > 0 {
            pass.set_pipeline(&self.motes);
            pass.set_vertex_buffer(0, self.lights.slice(..));
            pass.draw(0..4, 0..self.lights_count);
        }
    }

    pub fn remove(&mut self, key: ChunkKey) {
        self.held.remove(&key);
    }

    /// Before drawing: each chunk's corner as seen from `origin`, and
    /// which chunks are drawn: in the picture those the view's pyramid
    /// touches (`view`), nearest first so what is in front hides what is
    /// behind before it is shaded; into the sun's map those that reach its
    /// square round the eye.
    pub fn place(&mut self, gpu: &Gpu, origin: DVec3, view: &Sight) {
        self.slots.clear();
        self.order.clear();
        self.casters.clear();
        let eye = origin + view.eye.as_dvec3();
        let mut seen: Vec<(f64, u32)> = Vec::new();
        let mut data: Vec<f32> = Vec::with_capacity(self.held.len() * 4);
        for (k, (key, h)) in self.held.iter().enumerate() {
            let c = (h.corner - origin).as_vec3();
            data.extend_from_slice(&[c.x, c.y, c.z, h.family]);
            self.slots.push(*key);
            // A ball holding the chunk's mesh (it reaches a cell before
            // the corner and two past the far face).
            let to = (key.centre() - eye).as_vec3();
            let r = key.side() as f32 * 1.1;
            if view.sees(to, r) {
                seen.push((key.distance(eye), k as u32));
            }
            if view.shades(to, r) {
                self.casters.push(k as u32);
            }
        }
        seen.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.order.extend(seen.into_iter().map(|(_, k)| k));
        crate::sets::fractal_surf::prof::add("n:chunks held", self.held.len() as f64);
        crate::sets::fractal_surf::prof::add("n:chunks drawn", self.order.len() as f64);
        crate::sets::fractal_surf::prof::add("n:chunks shadowing", self.casters.len() as f64);
        if self.slots.len() > self.room {
            self.room = self.slots.len().next_power_of_two();
            self.corners = corners(&gpu.device, self.room);
        }
        gpu.queue
            .write_buffer(&self.corners, 0, bytemuck::cast_slice(&data));
    }

    /// Draws the chunks (after `place`): as distance only, into the sun's
    /// shadow map, or lit. The camera's bind group is already set as
    /// group 0.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, what: Draw) {
        let which = match what {
            Draw::Cover => {
                pass.set_pipeline(&self.cover);
                &self.order
            }
            Draw::Shadow => {
                pass.set_pipeline(&self.shadow);
                &self.casters
            }
            Draw::Lit => {
                pass.set_pipeline(&self.lit);
                pass.set_bind_group(1, &self.shadow_bind, &[]);
                &self.order
            }
        };
        pass.set_vertex_buffer(1, self.corners.slice(..));
        for k in which {
            let Some(h) = self
                .slots
                .get(*k as usize)
                .and_then(|key| self.held.get(key))
            else {
                continue;
            };
            pass.set_vertex_buffer(0, h.vertices.slice(..));
            pass.set_index_buffer(h.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..h.count, 0, *k..*k + 1);
        }
    }
}

/// What the chunks are seen from: the eye (metres from the view's
/// origin), the camera's axes (`view::Eye`'s: `render::View::sight`), the
/// tangent of half its angle across and its picture's width over its
/// height; and the sun's direction, for its map.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    pub eye: glam::Vec3,
    pub fwd: glam::Vec3,
    pub right: glam::Vec3,
    pub up: glam::Vec3,
    pub tan: f32,
    pub aspect: f32,
    pub sun: glam::Vec3,
}

impl Sight {
    /// Where a point `at` (metres from the view's origin) is put on the
    /// picture: its clip position, as `chunks.wgsl`'s `vs_chunk` makes it
    /// from the same numbers (x right, y up; depth `NEAR` over `w`, the
    /// distance ahead).
    pub fn clip(&self, at: glam::Vec3) -> glam::Vec4 {
        let v = at - self.eye;
        glam::Vec4::new(
            v.dot(self.right) / self.tan,
            v.dot(self.up) / self.tan * self.aspect,
            NEAR,
            v.dot(self.fwd),
        )
    }

    /// Where a point `at` (metres from the view's origin) is on the
    /// screen, -1 to 1 across (x right, y up), and how far ahead it is;
    /// nothing within a hair of the eye's plane or behind it.
    pub fn screen(&self, at: glam::Vec3) -> Option<(glam::Vec2, f32)> {
        let c = self.clip(at);
        (c.w > 0.025).then(|| (glam::Vec2::new(c.x, c.y) / c.w, c.w))
    }

    /// Whether a ball `r` round the point `to` (from the eye) touches the
    /// view's pyramid.
    pub fn sees(&self, to: glam::Vec3, r: f32) -> bool {
        let z = to.dot(self.fwd);
        let (tx, ty) = (self.tan, self.tan / self.aspect);
        z > -r
            && to.dot(self.right).abs() <= z * tx + r * (1.0 + tx * tx).sqrt()
            && to.dot(self.up).abs() <= z * ty + r * (1.0 + ty * ty).sqrt()
    }

    /// Whether such a ball may cast a shadow into the sun's map: it
    /// reaches the map's square round the eye, seen along the sun.
    pub fn shades(&self, to: glam::Vec3, r: f32) -> bool {
        let side = self.sun.cross(glam::Vec3::Y).normalize_or(glam::Vec3::X);
        let upward = side.cross(self.sun);
        to.dot(side).abs() <= SHADOW_REACH + r && to.dot(upward).abs() <= SHADOW_REACH + r
    }
}

fn lights(device: &wgpu::Device, room: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("motes"),
        size: (room * LIGHT * 4) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn corners(device: &wgpu::Device, room: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("chunk corners"),
        size: (room * 16) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    /// Depth is right inside a triangle, not only at its corners: the
    /// GPU carries depth straight across the screen, and halfway across
    /// the screen between a corner 1 m off and one 100 m off the surface is
    /// 1.98 m off (distances along a line on screen go by their inverses),
    /// so the depth carried there must be that point's own, and a wall
    /// 10 m off must lie behind it. (Depth went by the distance itself:
    /// halfway it read as 50.5 m, and the wall 10 m off was drawn over the
    /// surface 2 m off.)
    #[test]
    fn depth_is_carried_true_across_a_triangle() {
        for (a, b) in [(1.0f32, 100.0), (0.5, 30.0), (4.0, 900.0), (20.0, 3000.0)] {
            for t in [0.25f32, 0.5, 0.75] {
                let carried = depth(a) + (depth(b) - depth(a)) * t;
                let truly = 1.0 / ((1.0 - t) / a + t / b);
                assert!(
                    (carried - depth(truly)).abs() < 1e-6,
                    "{a} m to {b} m at {t}: carried {carried}, its own {}",
                    depth(truly)
                );
                // Whatever is truly behind that point reads as behind it.
                let behind = truly * 1.5 + 1.0;
                assert!(
                    (depth(behind) - carried).signum() == (depth(b) - depth(a)).signum(),
                    "{behind} m is behind {truly} m"
                );
            }
        }
    }

    /// The shader's vertex stages write the depth `depth` states, and no
    /// other.
    #[test]
    fn the_shader_writes_that_depth() {
        let source = include_str!("chunks.wgsl");
        assert_eq!(source.matches("        NEAR,\n        z,\n").count(), 2);
        assert!(!source.contains("FAR_PLANE"));
    }

    /// `vs_chunk` puts a vertex where `Sight::clip` does: from the eye in
    /// the same metres, along the same axes, nothing scaled or turned
    /// between (so the tests of `Sight` are tests of the picture).
    #[test]
    fn the_shader_puts_a_vertex_where_sight_does() {
        let source = include_str!("chunks.wgsl");
        let vs = source
            .split("fn vs_chunk")
            .nth(1)
            .and_then(|s| s.split("\n}\n").next())
            .unwrap_or_default();
        for line in [
            "let at = in.pos + in.corner.xyz;",
            "let v = at - u.eye.xyz;",
            "let z = dot(v, u.fwd.xyz);",
            "let th = u.eye.w;",
            "dot(v, u.right.xyz) / th,",
            "dot(v, u.up.xyz) / th * u.screen.x / u.screen.y,",
        ] {
            assert!(vs.contains(line), "vs_chunk has no `{line}`:\n{vs}");
        }
    }

    /// A chunk is drawn if any of it can be in the picture: every ball
    /// that holds a point in view is seen (points scattered through the
    /// view's pyramid, balls of every size round and beside them), and
    /// one well outside is not.
    #[test]
    fn nothing_in_view_is_culled() {
        let s = Sight {
            eye: Vec3::ZERO,
            fwd: Vec3::Z,
            right: Vec3::X,
            up: Vec3::Y,
            tan: 1.2,
            aspect: 16.0 / 9.0,
            sun: Vec3::new(0.3, 0.8, 0.5).normalize(),
        };
        let mut draws = seed::Rng::new(1);
        let mut next = || draws.unit();
        for _ in 0..4000 {
            let z = 0.5 + next() * 900.0;
            let (x, y) = (
                (next() * 2.0 - 1.0) * z * 1.2,
                (next() * 2.0 - 1.0) * z * 1.2 * 9.0 / 16.0,
            );
            let point = Vec3::new(x, y, z);
            let r = 1.0 + next() * 80.0;
            let off = (Vec3::new(next(), next(), next()) - 0.5).normalize_or(Vec3::X) * r * 0.99;
            assert!(s.sees(point + off, r), "{point} + {off}, r {r}");
        }
        assert!(!s.sees(Vec3::new(0.0, 0.0, -100.0), 30.0));
        assert!(!s.sees(Vec3::new(900.0, 0.0, 100.0), 30.0));
        assert!(!s.sees(Vec3::new(0.0, 500.0, 100.0), 30.0));
        // The sun's map: what stands over the eye up the sun's way shades;
        // what is far to the side does not.
        assert!(s.shades(s.sun * 500.0, 30.0));
        assert!(s.shades(Vec3::new(150.0, 0.0, 0.0), 30.0));
        assert!(!s.shades(Vec3::new(600.0, 0.0, 0.0), 30.0));
    }
}
