//! Unified Reversed-Z WGPU renderer for Crucible:
//! - 2048x2048 4-tap PCF sun shadow map
//! - Cached static alpine terrain + incrementally-updated greedy `voxphys` compound
//! - Live soft-body deforming `vehicles::Vehicle` + `gunfight-sim` combatants/tracers
//! - Live offscreen `engine/tui` (`512x384`) rendered onto a 3D Bunker CRT monitor
//! - Military compass HUD + interactive fullscreen `engine/tui` Tactical PDA (`Tab`)

use crate::Game;
use crate::pda::{self, PdaSnapshot};
use crate::voxmesh::Mesh;
use glam::{Vec3, vec3};
use gpu::{
    Gpu, Paint, Painter, Rect, Surface, depth, rgb,
    wgpu::{self as w, util::DeviceExt},
};
use tui::Terminal;

const SOURCE: &str = include_str!("crucible.wgsl");
const SHADOW_SIZE: u32 = 2048;
const CRT_SIZE: [u32; 2] = [512, 384];

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    clip: [[f32; 4]; 4],
    sun: [[f32; 4]; 4],
    eye: [f32; 4],
    light: [f32; 4],
    flash: [f32; 4],
    fx: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CrtVertex {
    pos: [f32; 3],
    uv: [f32; 2],
}

pub struct Draw {
    gpu: Gpu,
    surface: Surface,
    depth: w::TextureView,
    shadow: w::TextureView,
    frame: w::Buffer,
    passes: [(w::RenderPipeline, w::BindGroup); 2],
    crt_pipe: w::RenderPipeline,
    crt_frame_group: w::BindGroup,
    crt_group: w::BindGroup,
    crt_view: w::TextureView,
    crt_quad: w::Buffer,
    crt_terminal: Terminal,
    pda_terminal: Terminal,
    terrain_buf: w::Buffer,
    terrain_count: u32,
    still_buf: w::Buffer,
    still_count: u32,
    still_glass_buf: w::Buffer,
    still_glass_count: u32,
    still_version: u64,
    hud: Painter,
}

fn upload_mesh(gpu: &Gpu, mesh: &Mesh, label: &str) -> (w::Buffer, u32) {
    let verts = if mesh.0.is_empty() {
        vec![[0.0f32; 4]; 3]
    } else {
        mesh.0.clone()
    };
    let count = if mesh.0.is_empty() {
        0
    } else {
        mesh.0.len() as u32
    };
    let buf = gpu
        .device
        .create_buffer_init(&w::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::cast_slice(&verts),
            usage: w::BufferUsages::VERTEX,
        });
    (buf, count)
}

impl Draw {
    pub fn new(ctx: &window::Ctx, g: &Game) -> Result<Self, String> {
        let (gpu, surface) = Surface::open(ctx, &Default::default())?;
        let dev = &gpu.device;
        let depth = depth::texture(dev, surface.size(), 1, w::TextureUsages::empty());
        let shadow = depth::texture(dev, [SHADOW_SIZE; 2], 1, w::TextureUsages::TEXTURE_BINDING);
        let sampler = gpu::shadow::sampler(dev, "sun", w::CompareFunction::LessEqual);
        let module = gpu::wgsl::module(dev, "crucible", &[SOURCE]);
        let frame = dev.create_buffer(&w::BufferDescriptor {
            label: Some("frame"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let targets = [Some(w::ColorTargetState {
            format: surface.format(),
            blend: Some(w::BlendState::ALPHA_BLENDING),
            write_mask: w::ColorWrites::ALL,
        })];

        let passes = [true, false].map(|sun| {
            let pipe = dev.create_render_pipeline(&w::RenderPipelineDescriptor {
                label: Some(if sun { "shadow" } else { "crucible" }),
                layout: None,
                vertex: w::VertexState {
                    module: &module,
                    entry_point: Some(if sun { "shadow" } else { "main" }),
                    compilation_options: Default::default(),
                    buffers: &[Some(w::VertexBufferLayout {
                        array_stride: 16,
                        step_mode: w::VertexStepMode::Vertex,
                        attributes: &w::vertex_attr_array![0 => Float32x4],
                    })],
                },
                primitive: Default::default(),
                depth_stencil: Some(depth::state(
                    true,
                    if sun {
                        w::CompareFunction::Less
                    } else {
                        depth::NEARER
                    },
                )),
                multisample: Default::default(),
                fragment: if sun {
                    None
                } else {
                    Some(w::FragmentState {
                        module: &module,
                        entry_point: Some("paint"),
                        compilation_options: Default::default(),
                        targets: &targets,
                    })
                },
                multiview_mask: None,
                cache: None,
            });
            let mut entries = vec![w::BindGroupEntry {
                binding: 0,
                resource: frame.as_entire_binding(),
            }];
            if !sun {
                entries.extend([
                    w::BindGroupEntry {
                        binding: 1,
                        resource: w::BindingResource::TextureView(&shadow),
                    },
                    w::BindGroupEntry {
                        binding: 2,
                        resource: w::BindingResource::Sampler(&sampler),
                    },
                ]);
            }
            let group = dev.create_bind_group(&w::BindGroupDescriptor {
                label: None,
                layout: &pipe.get_bind_group_layout(0),
                entries: &entries,
            });
            (pipe, group)
        });

        // Offscreen 512x384 texture + live 3D CRT quad pipeline
        let crt_fmt = w::TextureFormat::Rgba8UnormSrgb;
        let [crt_w, crt_h] = CRT_SIZE;
        let crt_tex = dev.create_texture(&w::TextureDescriptor {
            label: Some("bunker_crt"),
            size: w::Extent3d {
                width: crt_w,
                height: crt_h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: w::TextureDimension::D2,
            format: crt_fmt,
            usage: w::TextureUsages::RENDER_ATTACHMENT | w::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let crt_view = crt_tex.create_view(&Default::default());
        let crt_samp = dev.create_sampler(&w::SamplerDescriptor {
            label: Some("crt_samp"),
            mag_filter: w::FilterMode::Linear,
            min_filter: w::FilterMode::Linear,
            ..Default::default()
        });
        let crt_pipe = dev.create_render_pipeline(&w::RenderPipelineDescriptor {
            label: Some("bunker_crt_pipe"),
            layout: None,
            vertex: w::VertexState {
                module: &module,
                entry_point: Some("crt_vs"),
                compilation_options: Default::default(),
                buffers: &[Some(w::VertexBufferLayout {
                    array_stride: std::mem::size_of::<CrtVertex>() as u64,
                    step_mode: w::VertexStepMode::Vertex,
                    attributes: &w::vertex_attr_array![0 => Float32x3, 1 => Float32x2],
                })],
            },
            primitive: Default::default(),
            depth_stencil: Some(depth::state(true, depth::NEARER)),
            multisample: Default::default(),
            fragment: Some(w::FragmentState {
                module: &module,
                entry_point: Some("crt_fs"),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        let crt_frame_group = dev.create_bind_group(&w::BindGroupDescriptor {
            label: Some("crt_frame_bg"),
            layout: &crt_pipe.get_bind_group_layout(0),
            entries: &[w::BindGroupEntry {
                binding: 0,
                resource: frame.as_entire_binding(),
            }],
        });
        let crt_group = dev.create_bind_group(&w::BindGroupDescriptor {
            label: Some("crt_bg"),
            layout: &crt_pipe.get_bind_group_layout(1),
            entries: &[
                w::BindGroupEntry {
                    binding: 0,
                    resource: w::BindingResource::TextureView(&crt_view),
                },
                w::BindGroupEntry {
                    binding: 1,
                    resource: w::BindingResource::Sampler(&crt_samp),
                },
            ],
        });

        // Build 3D screen quad positioned on the compound's bunker CRT kiosk (facing +Z south)
        let c = g.crt_pos;
        let hw = 0.88;
        let hh = 0.66;
        let z = c.z + 0.24;
        let quad_verts = [
            CrtVertex {
                pos: [c.x - hw, c.y - hh, z],
                uv: [0.0, 1.0],
            },
            CrtVertex {
                pos: [c.x + hw, c.y - hh, z],
                uv: [1.0, 1.0],
            },
            CrtVertex {
                pos: [c.x + hw, c.y + hh, z],
                uv: [1.0, 0.0],
            },
            CrtVertex {
                pos: [c.x - hw, c.y - hh, z],
                uv: [0.0, 1.0],
            },
            CrtVertex {
                pos: [c.x + hw, c.y + hh, z],
                uv: [1.0, 0.0],
            },
            CrtVertex {
                pos: [c.x - hw, c.y + hh, z],
                uv: [0.0, 0.0],
            },
        ];
        let crt_quad = dev.create_buffer_init(&w::util::BufferInitDescriptor {
            label: Some("crt_quad"),
            contents: bytemuck::cast_slice(&quad_verts),
            usage: w::BufferUsages::VERTEX,
        });

        let mut crt_terminal = pda::make_terminal(&gpu, crt_fmt, true);
        tui::fit(
            &mut crt_terminal,
            Rect::new(0.0, 0.0, crt_w as f32, crt_h as f32),
            1,
        );
        let mut pda_terminal = pda::make_terminal(&gpu, surface.format(), false);
        let [sw, sh] = surface.size().map(|v| v as f32);
        tui::fit(
            &mut pda_terminal,
            Rect::new(40.0, 48.0, sw - 80.0, sh - 96.0),
            2,
        );

        let terrain_mesh = Mesh::terrain(&g.terrain);
        let (terrain_buf, terrain_count) = upload_mesh(&gpu, &terrain_mesh, "terrain");

        let mut still_mesh = Mesh::default();
        let mut still_glass = Mesh::default();
        still_mesh.voxphys_scene(&mut still_glass, &g.combat, &g.sector, true);
        let (still_buf, still_count) = upload_mesh(&gpu, &still_mesh, "vox_still");
        let (still_glass_buf, still_glass_count) = upload_mesh(&gpu, &still_glass, "vox_glass");

        let hud = Painter::new(dev, surface.format());
        gpu.check()?;
        Ok(Self {
            gpu,
            surface,
            depth,
            shadow,
            frame,
            passes,
            crt_pipe,
            crt_frame_group,
            crt_group,
            crt_view,
            crt_quad,
            crt_terminal,
            pda_terminal,
            terrain_buf,
            terrain_count,
            still_buf,
            still_count,
            still_glass_buf,
            still_glass_count,
            still_version: g.vox_version,
            hud,
        })
    }

    pub fn draw(&mut self, ctx: &mut window::Ctx, g: &Game) -> Result<(), String> {
        let gpu = &self.gpu;
        if self.surface.size() != ctx.size() {
            self.surface.resize(gpu, ctx.size())?;
            self.depth = depth::texture(&gpu.device, ctx.size(), 1, w::TextureUsages::empty());
            let [sw, sh] = self.surface.size().map(|v| v as f32);
            tui::fit(
                &mut self.pda_terminal,
                Rect::new(40.0, 48.0, (sw - 80.0).max(240.0), (sh - 96.0).max(180.0)),
                2,
            );
        }

        // Incrementally remesh `voxphys` compound ONLY when a wall breach / bullet hole happened!
        if self.still_version != g.vox_version {
            let mut still_mesh = Mesh::default();
            let mut still_glass = Mesh::default();
            still_mesh.voxphys_scene(&mut still_glass, &g.combat, &g.sector, true);
            let (sb, sc) = upload_mesh(gpu, &still_mesh, "vox_still");
            let (gb, gc) = upload_mesh(gpu, &still_glass, "vox_glass");
            self.still_buf = sb;
            self.still_count = sc;
            self.still_glass_buf = gb;
            self.still_glass_count = gc;
            self.still_version = g.vox_version;
        }

        let Some(image) = self.surface.frame(gpu)? else {
            ctx.retry_later();
            return Ok(());
        };
        let [w_px, h_px] = self.surface.size().map(|x| x as f32);

        // Build dynamic opaque + transparent meshes (vehicle, combatants, debris, CRT kiosk cabinet)
        let mut dyn_opaque = Mesh::default();
        let mut dyn_trans = Mesh::default();
        dyn_opaque.voxphys_scene(&mut dyn_trans, &g.combat, &g.sector, false);
        dyn_opaque.vehicle(
            &g.vehicle,
            &g.vehicle_skins,
            &g.xpbd,
            g.in_vehicle && g.cockpit_view,
        );
        dyn_opaque.combatants(&mut dyn_trans, &g.combat, &g.sector, !g.in_vehicle);
        // Heavy armored steel bunker CRT kiosk housing behind the live textured screen
        dyn_opaque.block(g.crt_pos, vec3(1.98, 1.54, 0.42), 0x363c3a);
        dyn_opaque.block(
            vec3(g.crt_pos.x, g.crt_pos.y - 0.95, g.crt_pos.z),
            vec3(1.5, 0.7, 0.55),
            0x292d2c,
        );
        // Radio relay mast in compound (visual landmark for Dijkstra RF node!)
        let mast_col = if g.radio_net.nodes.get(2).is_some_and(|n| n.online) {
            0xc84632
        } else {
            0x444745
        };
        dyn_opaque.block(
            vec3(g.crt_pos.x + 2.4, 4.5, g.crt_pos.z - 0.6),
            vec3(0.24, 9.0, 0.24),
            0x52575a,
        );
        dyn_opaque.block(
            vec3(g.crt_pos.x + 2.4, 9.1, g.crt_pos.z - 0.6),
            vec3(0.45, 0.45, 0.45),
            mast_col,
        );

        let cam = g.camera_eye();
        if !g.in_vehicle {
            dyn_opaque.viewmodel(
                cam.pos,
                cam.rotation(),
                g.ads,
                g.recoil_kick,
                g.muzzle_flash,
            );
        }

        let (dyn_buf, dyn_count) = upload_mesh(gpu, &dyn_opaque, "dyn_opaque");
        let (trans_buf, trans_count) = upload_mesh(gpu, &dyn_trans, "dyn_trans");

        let fov_deg = if !g.in_vehicle && g.ads > 0.1 {
            70.0 - 28.0 * g.ads
        } else if g.in_vehicle {
            74.0
        } else {
            70.0
        };
        let proj = glam::camera::rh::proj::directx::perspective_infinite_reverse(
            fov_deg.to_radians(),
            (w_px / h_px.max(1.0)).max(0.1),
            0.08,
        );
        let clip = proj * cam.view();

        let sun_dir = g.sun_dir();
        let shadow_center = vec3(cam.pos.x * 0.4, 2.0, cam.pos.z * 0.4);
        let sun_mat = glam::camera::rh::proj::directx::orthographic(
            -110.0, 110.0, -110.0, 110.0, 10.0, 320.0,
        ) * glam::camera::rh::view::look_at_mat4(
            shadow_center + sun_dir * 150.0,
            shadow_center,
            Vec3::Y,
        );

        let gamma = if self.surface.format().is_srgb() {
            1.0
        } else {
            1.0 / 2.2
        };
        let uniforms = Uniforms {
            clip: clip.to_cols_array_2d(),
            sun: sun_mat.to_cols_array_2d(),
            eye: cam.pos.extend(g.time).to_array(),
            light: sun_dir.extend(1.0).to_array(),
            flash: cam.pos.extend(g.muzzle_flash * 1.6).to_array(),
            fx: [
                gamma,
                (1.0 - g.player_blood_pct() / 100.0).clamp(0.0, 1.0),
                0.0,
                0.0,
            ],
        };
        gpu.queue
            .write_buffer(&self.frame, 0, bytemuck::bytes_of(&uniforms));

        // Update live `engine/tui` screens (both 3D Bunker CRT & Handheld PDA)
        let snap = g.pda_snapshot();
        let _ = self.crt_terminal.draw(|f| pda::draw_pda(f, &snap));
        if g.pda_open {
            let _ = self.pda_terminal.draw(|f| pda::draw_pda(f, &snap));
        }

        let mut enc = gpu.device.create_command_encoder(&Default::default());

        // 1. Render live `engine/tui` into offscreen 3D Bunker CRT texture!
        self.crt_terminal
            .backend_mut()
            .render(&mut enc, (&self.crt_view, CRT_SIZE), true);

        // 2. Shadow pass + Main Reversed-Z 3D scene pass
        for (i, (pipeline, group)) in self.passes.iter().enumerate() {
            let sun = i == 0;
            let colors = [Some(gpu::post::color(&image.view, Some(w::Color::BLACK)))];
            let mut pass = enc.begin_render_pass(&w::RenderPassDescriptor {
                label: None,
                color_attachments: if sun { &[] } else { &colors },
                depth_stencil_attachment: Some(if sun {
                    depth::cleared_to(&self.shadow, 1.0)
                } else {
                    depth::cleared(&self.depth)
                }),
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            for (buf, count) in [
                (&self.terrain_buf, self.terrain_count),
                (&self.still_buf, self.still_count),
                (&dyn_buf, dyn_count),
            ] {
                if count > 0 {
                    pass.set_vertex_buffer(0, buf.slice(..));
                    pass.draw(0..count, 0..1);
                }
            }
            if !sun {
                // Draw live textured 3D Bunker CRT quad inside the world!
                pass.set_pipeline(&self.crt_pipe);
                pass.set_bind_group(0, &self.crt_frame_group, &[]);
                pass.set_bind_group(1, &self.crt_group, &[]);
                pass.set_vertex_buffer(0, self.crt_quad.slice(..));
                pass.draw(0..6, 0..1);

                // Transparent glass & smoke after opaque geometry
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, group, &[]);
                for (buf, count) in [
                    (&self.still_glass_buf, self.still_glass_count),
                    (&trans_buf, trans_count),
                ] {
                    if count > 0 {
                        pass.set_vertex_buffer(0, buf.slice(..));
                        pass.draw(0..count, 0..1);
                    }
                }
            }
        }

        // 3. Minimal diegetic compass & status strip
        let mut paint = Paint::new(Rect::new(0.0, 0.0, w_px, h_px), 1.4);
        draw_overlay(&mut paint, g, &snap, w_px, h_px);
        self.hud.draw(
            gpu,
            &mut enc,
            (&image.view, self.surface.size()),
            None,
            &[&paint],
        );

        // 4. Fullscreen `engine/tui` Tactical PDA overlay when `Tab` is active
        if g.pda_open {
            self.pda_terminal.backend_mut().render(
                &mut enc,
                (&image.view, self.surface.size()),
                false,
            );
        }

        gpu.queue.submit([enc.finish()]);
        image.present(gpu);
        gpu.check()?;
        Ok(())
    }
}

fn draw_overlay(p: &mut Paint, g: &Game, snap: &PdaSnapshot, w: f32, h: f32) {
    let cx = w * 0.5;
    let cy = h * 0.5;
    let bg = rgb(0x0c120e).with_alpha(0.76);
    let edge = rgb(0x637658).with_alpha(0.70);
    let hi = rgb(0xe9e6d0);
    let amber = rgb(0xf2b84b);
    let green = rgb(0x88ef8e);

    if g.pda_open {
        // Ruggedized dark tactical tablet backing so `engine/tui` renders at full contrast
        let pad = Rect::new(30.0, 38.0, (w - 60.0).max(260.0), (h - 76.0).max(200.0));
        p.rect(pad, rgb(0x050b07).with_alpha(0.95));
        p.outline(pad, 2.0, rgb(0x4e8c58).with_alpha(0.92));
    }
    if !g.in_vehicle && !g.pda_open {
        p.disc((cx, cy), 1.8, rgb(0xfff1c4).with_alpha(0.7));
    }

    // Compact top military compass strip
    let bw = 340.0;
    let x0 = cx - bw * 0.5;
    p.rect(Rect::new(x0, 10.0, bw, 28.0), bg);
    p.outline(Rect::new(x0, 10.0, bw, 28.0), 1.0, edge);
    let hdg = g.camera_eye().yaw.to_degrees().rem_euclid(360.0);
    let txt = format!(
        "HDG {:03.0}° | {} | GRID {}",
        hdg,
        if g.in_vehicle { "VEHICLE" } else { "INFANTRY" },
        snap.grid
    );
    let tw = p.text_width(&txt);
    p.text(cx - tw * 0.5, 16.0, &txt, amber);

    // Compact bottom status strip (full telemetry lives inside the diegetic `engine/tui` PDA/CRT!)
    let bar = Rect::new(14.0, h - 56.0, w - 28.0, 44.0);
    p.rect(bar, bg);
    p.outline(bar, 1.0, edge);
    let left_line = if g.in_vehicle {
        format!(
            "XPBD BUGGY | {:.0} KM/H | {:.0} RPM G{} | BEAMS SNAPPED: {} | BREACHED: {} VOX",
            snap.speed_kmh, snap.rpm, snap.gear, snap.broken_beams, snap.total_voxels_breached
        )
    } else {
        format!(
            "CS:S SURF + GUNFIGHT-SIM | {} | BLOOD {:3.0}% | OPFOR: {} | BREACHED: {} VOX",
            snap.weapon_label, snap.blood_pct, snap.opfor_alive, snap.total_voxels_breached
        )
    };
    p.text(24.0, h - 49.0, &left_line, green);
    let keys = if g.in_vehicle {
        "[WASD] DRIVE  [SPACE] HANDBRAKE  [F] DISMOUNT TO FPS  [V] CAM  [K] RADIO  [TAB] TUI PDA"
    } else {
        "[WASD/SPACE/C] CS:S MOVE  [LMB/RMB] FIRE/ADS  [R] RELOAD  [G] FRAG  [F] ENTER VEHICLE  [E] CRT/DOOR  [TAB] TUI PDA"
    };
    p.text(24.0, h - 29.0, keys, hi);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crucible_shader_validates() {
        gpu::wgsl::check(&gpu::wgsl::join(&[SOURCE])).unwrap();
    }
}
