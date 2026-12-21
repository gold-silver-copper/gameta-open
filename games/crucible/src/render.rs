//! Unified Reversed-Z WGPU renderer for Crucible: Outpost Kestrel
//! - 2048x2048 4-tap PCF sun shadow map
//! - Smooth-normal alpine dusk terrain + grounded Outpost Kestrel architecture
//! - Incrementally-updated brick-accelerated `voxphys` destructible masonry
//! - Live soft-body `vehicles::Vehicle` + readable `gunfight-sim` combatants & tracers
//! - 4 dynamic world lights (headlight beam, gate floodlight, watchtower, bunker tungsten)
//! - Recessed 3D Command Bunker CRT console + compact handheld Field Tablet (`Tab`)
//! - Minimal, diegetic military HUD

use crate::Game;
use crate::outpost::{CRT_WORLD_POS, LIGHT_BUNKER_POS, LIGHT_GATE_POS, LIGHT_TOWER_POS};
use crate::pda::{self, PdaSnapshot};
use crate::voxmesh::{Mesh, Vert};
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
    lights_pos: [[f32; 4]; 4],
    lights_col: [[f32; 4]; 4],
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
    dressing_buf: w::Buffer,
    dressing_count: u32,
    dressing_state: (bool, bool),
    still_buf: w::Buffer,
    still_count: u32,
    still_glass_buf: w::Buffer,
    still_glass_count: u32,
    still_version: u64,
    hud: Painter,
}

fn pda_inner_rect(w: f32, h: f32) -> Rect {
    let pw = (w * 0.58).clamp(360.0, (w - 48.0).max(240.0));
    let ph = (h * 0.60).clamp(240.0, (h - 72.0).max(180.0));
    let x = (w - pw) * 0.5;
    let y = (h - ph) * 0.54;
    Rect::new(x, y, pw, ph)
}

fn upload_mesh(gpu: &Gpu, mesh: &Mesh, label: &str) -> (w::Buffer, u32) {
    let dummy = Vert {
        pos: [0.0; 3],
        norm: [0.0, 1.0, 0.0],
        rgb_mat: 0,
        ao_rough: 0,
    };
    let verts = if mesh.0.is_empty() {
        vec![dummy; 3]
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

        let vert_attrs = w::vertex_attr_array![
            0 => Float32x3,
            1 => Float32x3,
            2 => Uint32,
            3 => Uint32,
        ];

        let passes = [true, false].map(|sun| {
            let pipe = dev.create_render_pipeline(&w::RenderPipelineDescriptor {
                label: Some(if sun { "shadow" } else { "crucible" }),
                layout: None,
                vertex: w::VertexState {
                    module: &module,
                    entry_point: Some(if sun { "shadow" } else { "main" }),
                    compilation_options: Default::default(),
                    buffers: &[Some(w::VertexBufferLayout {
                        array_stride: std::mem::size_of::<Vert>() as u64,
                        step_mode: w::VertexStepMode::Vertex,
                        attributes: &vert_attrs,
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
                fragment: (!sun).then_some(w::FragmentState {
                    module: &module,
                    entry_point: Some("paint"),
                    compilation_options: Default::default(),
                    targets: &targets,
                }),
                multiview_mask: None,
                cache: None,
            });
            let mut entries = vec![w::BindGroupEntry {
                binding: 0,
                resource: frame.as_entire_binding(),
            }];
            if !sun {
                entries.push(w::BindGroupEntry {
                    binding: 1,
                    resource: w::BindingResource::TextureView(&shadow),
                });
                entries.push(w::BindGroupEntry {
                    binding: 2,
                    resource: w::BindingResource::Sampler(&sampler),
                });
            }
            let group = dev.create_bind_group(&w::BindGroupDescriptor {
                label: Some(if sun { "shadow_bg" } else { "crucible_bg" }),
                layout: &pipe.get_bind_group_layout(0),
                entries: &entries,
            });
            (pipe, group)
        });

        // Offscreen 512x384 texture for the recessed 3D Command Bunker CRT monitor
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
            label: Some("crt_sampler"),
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

        // Flush recessed CRT screen quad mounted inside the Command Bunker steel console
        let c = CRT_WORLD_POS;
        let hw = 0.66;
        let hh = 0.46;
        let z = c.z + 0.005;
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
        tui::fit(&mut pda_terminal, pda_inner_rect(sw, sh), 2);

        let terrain_mesh = Mesh::terrain(&g.terrain);
        let (terrain_buf, terrain_count) = upload_mesh(&gpu, &terrain_mesh, "terrain");

        let mast_online = g.radio_net.nodes.get(2).is_some_and(|n| n.online);
        let dressing_state = (g.gate_breached, mast_online);
        let mut dressing_mesh = Mesh::default();
        dressing_mesh.outpost_dressing(dressing_state.0, dressing_state.1);
        let (dressing_buf, dressing_count) = upload_mesh(&gpu, &dressing_mesh, "outpost_dressing");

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
            dressing_buf,
            dressing_count,
            dressing_state,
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
            tui::fit(&mut self.pda_terminal, pda_inner_rect(sw, sh), 2);
        }

        let mast_online = g.radio_net.nodes.get(2).is_some_and(|n| n.online);
        let want_dressing = (g.gate_breached, mast_online);
        if self.dressing_state != want_dressing {
            let mut dressing_mesh = Mesh::default();
            dressing_mesh.outpost_dressing(want_dressing.0, want_dressing.1);
            let (db, dc) = upload_mesh(gpu, &dressing_mesh, "outpost_dressing");
            self.dressing_buf = db;
            self.dressing_count = dc;
            self.dressing_state = want_dressing;
        }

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
            68.0 - 24.0 * g.ads
        } else if g.in_vehicle {
            70.0
        } else {
            68.0
        };
        let proj = glam::camera::rh::proj::directx::perspective_infinite_reverse(
            fov_deg.to_radians(),
            (w_px / h_px.max(1.0)).max(0.1),
            0.08,
        );
        let clip = proj * cam.view();

        let sun_dir = g.sun_dir();
        let shadow_center = vec3(cam.pos.x * 0.35, 2.0, cam.pos.z * 0.35);
        let sun_mat = glam::camera::rh::proj::directx::orthographic(
            -95.0, 95.0, -95.0, 95.0, 10.0, 290.0,
        ) * glam::camera::rh::view::look_at_mat4(
            shadow_center + sun_dir * 140.0,
            shadow_center,
            Vec3::Y,
        );

        // Compute dynamic vehicle headlight pool ahead of the recon buggy
        let headlight_pool = if let Some((vp, vq)) = g.vehicle.frame(&g.xpbd) {
            let p = vp.as_vec3();
            let fwd = (vq.as_quat() * Vec3::NEG_Z).normalize_or(Vec3::NEG_Z);
            p + fwd * 6.5 + Vec3::Y * 1.15
        } else {
            vec3(0.0, 1.5, 40.0)
        };

        let lights_pos = [
            [headlight_pool.x, headlight_pool.y, headlight_pool.z, 0.022],
            [LIGHT_GATE_POS.x, LIGHT_GATE_POS.y, LIGHT_GATE_POS.z, 0.017],
            [
                LIGHT_TOWER_POS.x,
                LIGHT_TOWER_POS.y,
                LIGHT_TOWER_POS.z,
                0.015,
            ],
            [
                LIGHT_BUNKER_POS.x,
                LIGHT_BUNKER_POS.y,
                LIGHT_BUNKER_POS.z,
                0.032,
            ],
        ];
        let lights_col = [
            [2.45, 2.25, 1.88, 0.0], // Recon headlights
            [2.65, 1.72, 0.80, 0.0], // Checkpoint gatehouse warm sodium floodlight
            [2.35, 1.58, 0.82, 0.0], // Watchtower courtyard worklight
            [2.25, 1.65, 0.98, 0.0], // Command Bunker interior tungsten ceiling light
        ];

        let gamma = if self.surface.format().is_srgb() {
            0.0
        } else {
            1.0
        };
        let flash_pos = cam.pos + cam.forward() * 0.72;
        let blood_loss = (1.0 - g.player_blood_pct() / 100.0).clamp(0.0, 1.0);
        let uniforms = Uniforms {
            clip: clip.to_cols_array_2d(),
            sun: sun_mat.to_cols_array_2d(),
            eye: [cam.pos.x, cam.pos.y, cam.pos.z, g.time],
            light: [sun_dir.x, sun_dir.y, sun_dir.z, 0.88],
            flash: [flash_pos.x, flash_pos.y, flash_pos.z, g.muzzle_flash],
            fx: [gamma, blood_loss, 0.0, 0.0],
            lights_pos,
            lights_col,
        };
        gpu.queue
            .write_buffer(&self.frame, 0, bytemuck::bytes_of(&uniforms));

        // Update live `engine/tui` Command Bunker CRT + Handheld Field Tablet
        let snap = g.pda_snapshot();
        let _ = self.crt_terminal.draw(|f| pda::draw_bunker_crt(f, &snap));
        if g.pda_open {
            let _ = self.pda_terminal.draw(|f| pda::draw_pda(f, &snap));
        }

        let mut enc = gpu.device.create_command_encoder(&Default::default());

        // 1. Render live Bunker Signal Console onto offscreen 512x384 CRT texture
        self.crt_terminal
            .backend_mut()
            .render(&mut enc, (&self.crt_view, CRT_SIZE), true);

        // 2. Shadow Pass + Main Reversed-Z 3D Pass
        for (idx, (pipeline, group)) in self.passes.iter().enumerate() {
            let sun = idx == 0;
            let colors = [(!sun).then_some(w::RenderPassColorAttachment {
                view: &image.view,
                depth_slice: None,
                resolve_target: None,
                ops: w::Operations {
                    load: w::LoadOp::Clear(w::Color::BLACK),
                    store: w::StoreOp::Store,
                },
            })];
            let mut pass = enc.begin_render_pass(&w::RenderPassDescriptor {
                label: Some(if sun { "shadow_pass" } else { "world_pass" }),
                color_attachments: if sun { &[] } else { &colors },
                depth_stencil_attachment: Some(if sun {
                    depth::cleared_to(&self.shadow, 1.0)
                } else {
                    depth::cleared(&self.depth)
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            for (buf, count) in [
                (&self.terrain_buf, self.terrain_count),
                (&self.dressing_buf, self.dressing_count),
                (&self.still_buf, self.still_count),
                (&dyn_buf, dyn_count),
            ] {
                if count > 0 {
                    pass.set_vertex_buffer(0, buf.slice(..));
                    pass.draw(0..count, 0..1);
                }
            }
            if !sun {
                // Draw live recessed 3D Bunker CRT quad inside the Command Bunker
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

        // 3. Minimal diegetic military HUD & compact handheld tablet chassis
        let mut paint = Paint::new(Rect::new(0.0, 0.0, w_px, h_px), 1.3);
        draw_overlay(&mut paint, g, &snap, w_px, h_px);
        self.hud.draw(
            gpu,
            &mut enc,
            (&image.view, self.surface.size()),
            None,
            &[&paint],
        );

        // 4. Compact handheld `engine/tui` Field Tablet (`Tab`)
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
    let bg = rgb(0x0c1114).with_alpha(0.68);
    let edge = rgb(0x526168).with_alpha(0.55);
    let bone = rgb(0xdad8cc);
    let amber = rgb(0xe3a84f);
    let sage = rgb(0x9ac79f);

    if g.pda_open {
        // Ruggedized compact handheld field tablet bezel leaving the 3D world visible around it
        let inner = pda_inner_rect(w, h);
        let bezel = Rect::new(
            inner.x - 12.0,
            inner.y - 14.0,
            inner.w + 24.0,
            inner.h + 28.0,
        );
        p.rect(bezel, rgb(0x181f1b).with_alpha(0.96));
        p.outline(bezel, 2.0, rgb(0x4b5c51).with_alpha(0.92));
        p.rect(inner, rgb(0x090e0b).with_alpha(0.96));
        p.outline(inner, 1.0, rgb(0x3a4a40).with_alpha(0.85));
    }

    // Crisp minimal 4-tick hairline crosshair when on foot (hipfire only, hidden in ADS/PDA)
    if !g.in_vehicle && !g.pda_open && g.ads < 0.35 {
        let alpha = (1.0 - g.ads * 2.5).clamp(0.0, 0.72);
        let c = rgb(0xece9dc).with_alpha(alpha);
        let gap = 5.0 + g.recoil_kick * 5.0;
        let len = 6.0;
        p.rect(Rect::new(cx - gap - len, cy - 0.75, len, 1.5), c);
        p.rect(Rect::new(cx + gap, cy - 0.75, len, 1.5), c);
        p.rect(Rect::new(cx - 0.75, cy - gap - len, 1.5, len), c);
        p.rect(Rect::new(cx - 0.75, cy + gap, 1.5, len), c);
    }

    // Whisper-quiet top compass strip
    let bw = 276.0;
    let x0 = cx - bw * 0.5;
    p.rect(Rect::new(x0, 12.0, bw, 24.0), bg);
    p.outline(Rect::new(x0, 12.0, bw, 24.0), 1.0, edge);
    let hdg = g.camera_eye().yaw.to_degrees().rem_euclid(360.0);
    let txt = format!("HDG {:03.0}°  ·  KESTREL  ·  {}", hdg, snap.grid);
    let tw = p.text_width(&txt);
    p.text(cx - tw * 0.5, 17.0, &txt, bone);

    // Compact bottom-left tactical status pill (zero debug spam!)
    let pill = Rect::new(16.0, h - 56.0, 326.0, 42.0);
    p.rect(pill, bg);
    p.outline(pill, 1.0, edge);
    let primary = if g.in_vehicle {
        format!(
            "RECON-01  ·  {:02.0} KM/H  ·  G{}  ·  {:.0} RPM",
            snap.speed_kmh, snap.gear, snap.rpm
        )
    } else {
        format!("HP {:3.0}%  ·  {}", snap.blood_pct, snap.weapon_label)
    };
    let obj = format!("OBJ: {}", snap.objective_short());
    p.text(26.0, h - 49.0, &primary, sage);
    p.text(26.0, h - 31.0, &obj, amber);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crucible_shader_validates() {
        gpu::wgsl::check(&gpu::wgsl::join(&[SOURCE])).unwrap();
    }
}
