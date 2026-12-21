//! WGPU shadow-mapped theater renderer + tactical Mil-HUD, Mil-Dot/ACOG optics
//! and fullscreen topographic map overlay (`M`).

use crate::Game;
use crate::ballistics::Side;
use crate::combat::WeaponKind;
use crate::scene::Mesh;
use crate::terrain::{COMMS_POS, TECH_POS, height, is_road};
use glam::{Vec3, vec3};
use gpu::{
    Gpu, Paint, Painter, Rect, Surface, depth, rgb,
    wgpu::{self as w, util::DeviceExt},
};

const SOURCE: &str = include_str!("theater.wgsl");
const SHADOW_SIZE: u32 = 2048;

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

pub struct Draw {
    gpu: Gpu,
    surface: Surface,
    depth: w::TextureView,
    shadow: w::TextureView,
    frame: w::Buffer,
    passes: [(w::RenderPipeline, w::BindGroup); 2],
    terrain_buf: w::Buffer,
    terrain_count: u32,
    hud: Painter,
}

fn upload(gpu: &Gpu, mesh: &Mesh, label: &str) -> w::Buffer {
    gpu.device
        .create_buffer_init(&w::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::cast_slice(&mesh.0),
            usage: w::BufferUsages::VERTEX,
        })
}

impl Draw {
    pub fn new(ctx: &window::Ctx) -> Result<Self, String> {
        let (gpu, surface) = Surface::open(ctx, &Default::default())?;
        let dev = &gpu.device;
        let depth = depth::texture(dev, surface.size(), 1, w::TextureUsages::empty());
        let shadow = depth::texture(dev, [SHADOW_SIZE; 2], 1, w::TextureUsages::TEXTURE_BINDING);
        let sampler = gpu::shadow::sampler(dev, "sun", w::CompareFunction::LessEqual);
        let module = gpu::wgsl::module(dev, "theater", &[SOURCE]);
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
                label: Some(if sun { "shadow" } else { "theater" }),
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

        let terrain = Mesh::terrain();
        let terrain_count = terrain.0.len() as u32;
        let terrain_buf = upload(&gpu, &terrain, "terrain");
        let hud = Painter::new(dev, surface.format());
        gpu.check()?;
        Ok(Self {
            gpu,
            surface,
            depth,
            shadow,
            frame,
            passes,
            terrain_buf,
            terrain_count,
            hud,
        })
    }

    pub fn draw(&mut self, ctx: &mut window::Ctx, g: &Game) -> Result<(), String> {
        let gpu = &self.gpu;
        if self.surface.size() != ctx.size() {
            self.surface.resize(gpu, ctx.size())?;
            self.depth = depth::texture(&gpu.device, ctx.size(), 1, w::TextureUsages::empty());
        }
        let Some(image) = self.surface.frame(gpu)? else {
            ctx.retry_later();
            return Ok(());
        };
        let [w_px, h_px] = self.surface.size().map(|x| x as f32);

        let mut dyn_mesh = g.build_mesh();
        let opaque_count = dyn_mesh.0.len() as u32;
        dyn_mesh.fortress_glass(&g.fortress);
        dyn_mesh.smoke_clouds(&g.smokes);
        let total_count = dyn_mesh.0.len() as u32;
        let dyn_buf = upload(gpu, &dyn_mesh, "dynamic");

        let fov_deg = g.current_fov_deg();
        let proj = glam::camera::rh::proj::directx::perspective_infinite_reverse(
            fov_deg.to_radians(),
            (w_px / h_px.max(1.0)).max(0.1),
            0.08,
        );
        let clip = proj * g.camera_eye().view();

        let sun_dir = vec3(0.54, 0.62, 0.56).normalize();
        // Center shadow ortho around compound + active player corridor
        let shadow_center = vec3(0.0, 6.0, 24.0);
        let sun_mat = glam::camera::rh::proj::directx::orthographic(
            -155.0, 155.0, -155.0, 155.0, 10.0, 380.0,
        ) * glam::camera::rh::view::look_at_mat4(
            shadow_center + sun_dir * 185.0,
            shadow_center,
            Vec3::Y,
        );

        let (flash_pos, flash_int) = g.brightest_flash();
        let gamma = if self.surface.format().is_srgb() {
            1.0
        } else {
            1.0 / 2.2
        };
        let uniforms = Uniforms {
            clip: clip.to_cols_array_2d(),
            sun: sun_mat.to_cols_array_2d(),
            eye: g.camera_eye().pos.extend(g.time).to_array(),
            light: sun_dir.extend(1.0).to_array(),
            flash: flash_pos.extend(flash_int).to_array(),
            fx: [
                g.player.suppression,
                (1.0 - g.player.blood / 100.0).clamp(0.0, 1.0),
                gamma,
                0.0,
            ],
        };
        gpu.queue
            .write_buffer(&self.frame, 0, bytemuck::bytes_of(&uniforms));

        let mut enc = gpu.device.create_command_encoder(&Default::default());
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
            pass.set_vertex_buffer(0, self.terrain_buf.slice(..));
            pass.draw(0..self.terrain_count, 0..1);
            let draw_n = if sun { opaque_count } else { total_count };
            if draw_n > 0 {
                pass.set_vertex_buffer(0, dyn_buf.slice(..));
                pass.draw(0..draw_n, 0..1);
            }
        }

        let mut paint = Paint::new(Rect::new(0.0, 0.0, w_px, h_px), 1.4);
        draw_hud(&mut paint, g, w_px, h_px);
        self.hud.draw(
            gpu,
            &mut enc,
            (&image.view, self.surface.size()),
            None,
            &[&paint],
        );

        gpu.queue.submit([enc.finish()]);
        image.present(gpu);
        gpu.check()?;
        Ok(())
    }
}

fn draw_hud(p: &mut Paint, g: &Game, w: f32, h: f32) {
    let cx = w * 0.5;
    let cy = h * 0.5;

    // 1. Suppression tunnel vignette & bleeding crimson edge
    if g.player.suppression > 0.08 {
        let a = (g.player.suppression * 0.52).clamp(0.0, 0.55);
        let dark = rgb(0x06080a).with_alpha(a);
        let clear = rgb(0x06080a).with_alpha(0.0);
        p.rect_grad(Rect::new(0.0, 0.0, w, h * 0.22), [dark, dark, clear, clear]);
        p.rect_grad(
            Rect::new(0.0, h * 0.78, w, h * 0.22),
            [clear, clear, dark, dark],
        );
    }
    if g.player.bleed > 0.05 || g.player.blood < 65.0 {
        let pulse = 0.5 + 0.5 * (g.time * 5.2).sin();
        let sev = ((1.0 - g.player.blood / 100.0) * 0.5 + (g.player.bleed / 5.0).min(0.4))
            .clamp(0.0, 0.65);
        let red = rgb(0x9b1111).with_alpha(sev * (0.55 + 0.45 * pulse));
        let clear = rgb(0x9b1111).with_alpha(0.0);
        p.rect_grad(Rect::new(0.0, 0.0, w * 0.14, h), [red, clear, clear, red]);
        p.rect_grad(
            Rect::new(w * 0.86, 0.0, w * 0.14, h),
            [clear, red, red, clear],
        );
    }

    // 2. Tactical Optic Reticle when ADS (Mil-Dot 6x / ACOG 4x / Red Dot 1x)
    let rifle = g.active_rifle();
    if g.ads > 0.72 && !g.map_open {
        draw_optic(p, g, rifle.kind, rifle.optic_zoomed, rifle.zero_m, w, h);
    } else if !g.map_open {
        // Subtle hip-fire reference dot (milsim: no giant arcade crosshair)
        p.disc((cx, cy), 1.6, rgb(0xe7e3cc).with_alpha(0.55));
    }

    // 3. Top Military Compass Bearing Tape
    draw_compass(p, g, w);

    // 4. Top-Left Radio Transcript & Mission Status
    let panel = rgb(0x0f1411).with_alpha(0.74);
    let border = rgb(0x5d6b52).with_alpha(0.65);
    let text_hi = rgb(0xe8e4cf);
    let text_amber = rgb(0xf2b84b);
    let text_green = rgb(0x8be27d);
    let text_red = rgb(0xf05848);

    let obj_box = Rect::new(14.0, 14.0, 310.0, 48.0);
    p.rect(obj_box, panel);
    p.outline(obj_box, 1.0, border);
    let opfor_alive = g
        .soldiers
        .iter()
        .filter(|s| s.side == Side::Opfor && s.alive())
        .count();
    let mission_line = if g.mission_complete() {
        "SECTOR SECURE — OPERATION IRON RIDGE COMPLETE".to_owned()
    } else if g.fortress.comms_hp <= 0.0 {
        format!("COMMS DESTROYED | CLEAR OPFOR ({opfor_alive} REM)")
    } else {
        format!(
            "OBJ: DESTROY COMMS ({:.0}%) | OPFOR: {opfor_alive}",
            g.fortress.comms_hp
        )
    };
    p.text(
        22.0,
        21.0,
        &mission_line,
        if g.mission_complete() {
            text_green
        } else {
            text_amber
        },
    );
    let range_str = g
        .lased_range_m
        .map_or_else(|| "LRF ---M".to_owned(), |r| format!("LRF {:3.0}M", r));
    let status_sub = format!(
        "GRID {} | {} | WIND {:.1}M/S E",
        g.grid_ref(g.feet),
        range_str,
        g.wind.length()
    );
    p.text(22.0, 40.0, &status_sub, rgb(0xb8c0ae));

    // Radio chatter messages
    let mut ry = 70.0;
    for msg in g.radio.iter().rev().take(4) {
        let tw = p.text_width(msg) + 14.0;
        p.rect(
            Rect::new(14.0, ry, tw.min(460.0), 20.0),
            rgb(0x0c110d).with_alpha(0.68),
        );
        p.text(20.0, ry + 3.0, msg, rgb(0xcde2b8));
        ry += 22.0;
    }

    // 5. Bottom-Left: Stance, Blood, Plate, Bleed, Bandage
    let bl = Rect::new(14.0, h - 84.0, 270.0, 70.0);
    p.rect(bl, panel);
    p.outline(bl, 1.0, border);
    let lean_tag = if g.lean < -0.2 {
        " LEAN-L"
    } else if g.lean > 0.2 {
        " LEAN-R"
    } else {
        ""
    };
    p.text(
        22.0,
        h - 76.0,
        &format!(
            "{}{} | PLATE {:3.0}% | BANDAGE[H]: {}",
            g.stance.label(),
            lean_tag,
            g.player.plate,
            g.player.bandages
        ),
        text_hi,
    );
    let blood_col = if g.player.blood > 70.0 {
        text_green
    } else if g.player.blood > 35.0 {
        text_amber
    } else {
        text_red
    };
    let med_line = if g.player.bandaging > 0.0 {
        format!("APPLYING TOURNIQUET... {:.1}S", g.player.bandaging)
    } else if g.player.bleed > 0.05 {
        format!("BLOOD {:3.0}% — BLEEDING! PRESS [H]", g.player.blood)
    } else if !g.player.alive() {
        "KIA — PRESS [F9] TO REINSERT".to_owned()
    } else {
        format!(
            "BLOOD {:3.0}% | STAMINA {:3.0}%",
            g.player.blood,
            g.stamina * 100.0
        )
    };
    p.text(22.0, h - 55.0, &med_line, blood_col);
    // Blood bar
    p.rect(Rect::new(22.0, h - 30.0, 250.0, 7.0), rgb(0x222624));
    p.rect(
        Rect::new(
            22.0,
            h - 30.0,
            250.0 * (g.player.blood / 100.0).clamp(0.0, 1.0),
            7.0,
        ),
        blood_col,
    );

    // 6. Bottom-Right: Weapon, Firemode, Zeroing, Magazines, Ordnance, Squad Order
    let br = Rect::new(w - 334.0, h - 98.0, 320.0, 84.0);
    p.rect(br, panel);
    p.outline(br, 1.0, border);
    let optic_tag = match rifle.kind {
        WeaponKind::M4A1 => {
            if rifle.optic_zoomed {
                "ACOG 4X"
            } else {
                "CCO 1X"
            }
        }
        _ => {
            if rifle.optic_zoomed {
                "MIL 6X"
            } else {
                "MIL 3X"
            }
        }
    };
    p.text(
        w - 324.0,
        h - 90.0,
        &format!(
            "{} [{}] | ZERO {}M | {}",
            rifle.kind.name(),
            rifle.mode.label(),
            rifle.zero_m,
            optic_tag
        ),
        text_amber,
    );
    let ammo_line = if rifle.reload_t > 0.0 {
        format!("RELOADING... {:.1}S", rifle.reload_t)
    } else {
        format!(
            "MAG {:02}/{:02} ({} RES) | FRAG[G]:{} SMOKE[T]:{} 81MM[X]:{}",
            rifle.rounds(),
            rifle.kind.mag_cap(),
            rifle.reserve_mags(),
            g.frags,
            g.smokes_left,
            g.mortar_salvos
        )
    };
    p.text(w - 324.0, h - 68.0, &ammo_line, text_hi);
    p.text(
        w - 324.0,
        h - 46.0,
        &format!("SQUAD: {} | [M] MAP [V] OPTIC [F] C4", g.order.label()),
        text_green,
    );
    p.text(
        w - 324.0,
        h - 28.0,
        "[1/2] RIFLE [B] MODE [PgUp/Dn] ZERO [C/Z] STANCE [Q/E] LEAN",
        rgb(0x949d8d),
    );

    // Context prompt (e.g., C4 plant near Comms Rack)
    if let Some(prompt) = g.context_prompt() {
        let pw = p.text_width(&prompt) + 24.0;
        let rx = cx - pw * 0.5;
        let ry = h * 0.68;
        p.rect(Rect::new(rx, ry, pw, 28.0), rgb(0x141812).with_alpha(0.86));
        p.outline(Rect::new(rx, ry, pw, 28.0), 1.2, text_amber);
        p.text(rx + 12.0, ry + 6.0, &prompt, text_amber);
    }

    // 7. Tactical Topographic Map Overlay (`M`)
    if g.map_open {
        draw_tactical_map(p, g, w, h);
    }
}

fn draw_compass(p: &mut Paint, g: &Game, w: f32) {
    let bw = 360.0;
    let x0 = w * 0.5 - bw * 0.5;
    let y0 = 12.0;
    p.rect(Rect::new(x0, y0, bw, 32.0), rgb(0x0f1411).with_alpha(0.75));
    p.outline(
        Rect::new(x0, y0, bw, 32.0),
        1.0,
        rgb(0x5d6b52).with_alpha(0.65),
    );

    let heading_deg = g.eye.yaw.to_degrees().rem_euclid(360.0);
    let px_per_deg = bw / 110.0;
    p.push_clip(Rect::new(x0 + 2.0, y0, bw - 4.0, 32.0));

    let start_tick = ((heading_deg - 60.0) / 5.0).floor() as i32 * 5;
    for step in 0..25 {
        let deg = start_tick + step * 5;
        let diff = deg as f32 - heading_deg;
        let x = w * 0.5 + diff * px_per_deg;
        let norm = deg.rem_euclid(360);
        let major = norm % 15 == 0;
        let h_tick = if major { 9.0 } else { 5.0 };
        p.line((x, y0 + 2.0), (x, y0 + 2.0 + h_tick), 1.2, rgb(0xd7d8c5));
        if major {
            let label = match norm {
                0 => "N".to_owned(),
                45 => "NE".to_owned(),
                90 => "E".to_owned(),
                135 => "SE".to_owned(),
                180 => "S".to_owned(),
                225 => "SW".to_owned(),
                270 => "W".to_owned(),
                315 => "NW".to_owned(),
                d => format!("{d:03}"),
            };
            let tw = p.text_width(&label);
            let col = if norm == 0 {
                rgb(0xf2b84b)
            } else {
                rgb(0xd4d9c4)
            };
            p.text(x - tw * 0.5, y0 + 13.0, &label, col);
        }
    }

    // Objective bearing chevron on compass
    let to_obj = COMMS_POS - g.feet;
    let obj_deg = to_obj.x.atan2(-to_obj.z).to_degrees().rem_euclid(360.0);
    let mut delta = obj_deg - heading_deg;
    if delta > 180.0 {
        delta -= 360.0;
    } else if delta < -180.0 {
        delta += 360.0;
    }
    let ox = w * 0.5 + delta * px_per_deg;
    p.disc((ox, y0 + 28.0), 3.4, rgb(0xf2b84b));

    p.pop_clip();
    // Center lubber needle
    p.line(
        (w * 0.5, y0 - 2.0),
        (w * 0.5, y0 + 10.0),
        2.0,
        rgb(0xf2b84b),
    );
}

fn draw_optic(
    p: &mut Paint,
    g: &Game,
    weapon: WeaponKind,
    zoomed: bool,
    zero_m: u16,
    w: f32,
    h: f32,
) {
    let cx = w * 0.5;
    let cy = h * 0.5;
    let black = rgb(0x050606);

    if matches!(weapon, WeaponKind::M4A1) && !zoomed {
        // 1x Aimpoint Red Dot
        p.arc(
            (cx, cy),
            44.0,
            48.0,
            0.0,
            std::f32::consts::TAU,
            rgb(0x1b1e1c).with_alpha(0.75),
        );
        p.disc((cx, cy), 2.4, rgb(0xff2d20));
        return;
    }

    // Magnified scope housing mask (4x ACOG or 6x Mil-Dot)
    let r = h * 0.41;
    // Outer black rectangles + ring mask approximating circular ocular tube
    p.rect(Rect::new(0.0, 0.0, (cx - r).max(0.0), h), black);
    p.rect(Rect::new(cx + r, 0.0, (w - (cx + r)).max(0.0), h), black);
    p.rect(Rect::new(cx - r, 0.0, r * 2.0, (cy - r).max(0.0)), black);
    p.rect(
        Rect::new(cx - r, cy + r, r * 2.0, (h - (cy + r)).max(0.0)),
        black,
    );
    p.arc(
        (cx, cy),
        r - 2.0,
        r * 1.48,
        0.0,
        std::f32::consts::TAU,
        black,
    );
    p.arc(
        (cx, cy),
        r - 5.0,
        r + 2.0,
        0.0,
        std::f32::consts::TAU,
        rgb(0x161918),
    );

    let wire = rgb(0x090b0a);
    let tritium = if matches!(weapon, WeaponKind::M4A1) {
        rgb(0xff3824)
    } else {
        rgb(0xf2b84b)
    };

    if matches!(weapon, WeaponKind::M110) {
        // 6x Mil-Dot Precision Reticle
        p.line((cx - r, cy), (cx + r, cy), 1.0, wire);
        p.line((cx, cy - r), (cx, cy + r), 1.0, wire);
        // Heavy outer duplex posts
        p.line((cx - r, cy), (cx - r * 0.52, cy), 3.6, wire);
        p.line((cx + r * 0.52, cy), (cx + r, cy), 3.6, wire);
        p.line((cx, cy + r * 0.54), (cx, cy + r), 3.6, wire);
        // 1-mil stadia dots vertically & horizontally
        let mil = r * 0.105;
        for i in 1..=5 {
            let d = i as f32 * mil;
            p.disc((cx - d, cy), 2.1, wire);
            p.disc((cx + d, cy), 2.1, wire);
            p.disc((cx, cy - d), 2.1, wire);
            p.disc((cx, cy + d), 2.1, wire);
        }
        // Illuminated center dot
        p.disc((cx, cy), 2.2, tritium);
    } else {
        // 4x ACOG BDC Chevron + Drop Ladder (200 / 300 / 400 / 500 m stadia)
        p.line((cx - r, cy), (cx - 18.0, cy), 1.8, wire);
        p.line((cx + 18.0, cy), (cx + r, cy), 1.8, wire);
        p.line((cx, cy + 12.0), (cx, cy + r), 1.5, wire);
        // Glowing red chevron at point of aim
        p.line((cx - 9.0, cy + 9.0), (cx, cy), 2.2, tritium);
        p.line((cx, cy), (cx + 9.0, cy + 9.0), 2.2, tritium);
        // BDC horizontal shoulder-width stadia bars
        for (idx, drop_px) in [(1, 22.0f32), (2, 46.0), (3, 76.0), (4, 112.0)] {
            let half = 24.0 / (idx as f32 * 0.55 + 0.65);
            p.line(
                (cx - half, cy + drop_px),
                (cx + half, cy + drop_px),
                1.5,
                wire,
            );
        }
    }

    // Internal optic digital rangefinder & zeroing telemetry
    let lrf = g
        .lased_range_m
        .map_or_else(|| "---M".to_owned(), |d| format!("{d:3.0}M"));
    let info = format!(
        "ZERO {zero_m}M | LRF {lrf} | WIND {:.1}M/S",
        g.wind.length()
    );
    let tw = p.text_width(&info);
    p.text(cx - tw * 0.5, cy + r * 0.72, &info, tritium);
}

fn draw_tactical_map(p: &mut Paint, g: &Game, w: f32, h: f32) {
    let size = (w.min(h) * 0.78).min(640.0);
    let x0 = (w - size) * 0.5;
    let y0 = (h - size) * 0.5;
    let span = 300.0; // world [-150..+150] in X and Z

    p.rect(
        Rect::new(x0 - 12.0, y0 - 34.0, size + 24.0, size + 52.0),
        rgb(0x0c110d).with_alpha(0.92),
    );
    p.outline(
        Rect::new(x0 - 12.0, y0 - 34.0, size + 24.0, size + 52.0),
        1.5,
        rgb(0x7c8b68),
    );
    p.text(
        x0,
        y0 - 24.0,
        "TACTICAL MAP — OPERATION IRON RIDGE (SCALE 1:50M GRID)  [M] CLOSE",
        rgb(0xf2b84b),
    );

    let to_px = |wx: f32, wz: f32| -> (f32, f32) {
        let nx = ((wx + 150.0) / span).clamp(0.0, 1.0);
        let nz = ((wz + 150.0) / span).clamp(0.0, 1.0);
        (x0 + nx * size, y0 + nz * size)
    };

    // Elevation contour shading cells
    let cells = 36;
    let cell_px = size / cells as f32;
    for ix in 0..cells {
        for iz in 0..cells {
            let wx = -150.0 + (ix as f32 + 0.5) * (span / cells as f32);
            let wz = -150.0 + (iz as f32 + 0.5) * (span / cells as f32);
            let elev = height(wx, wz);
            let col = if is_road(wx, wz) {
                rgb(0x4b4c47)
            } else if elev > 22.0 {
                rgb(0x524c3e)
            } else if elev > 12.0 {
                rgb(0x3e4b35)
            } else if elev > 4.0 {
                rgb(0x2f3d29)
            } else {
                rgb(0x222e20)
            };
            p.rect(
                Rect::new(
                    x0 + ix as f32 * cell_px,
                    y0 + iz as f32 * cell_px,
                    cell_px + 0.6,
                    cell_px + 0.6,
                ),
                col,
            );
        }
    }

    // 50m MGRS grid lines
    for i in 0..=6 {
        let t = i as f32 / 6.0;
        let gx = x0 + t * size;
        let gy = y0 + t * size;
        let gc = rgb(0x889974).with_alpha(0.32);
        p.line((gx, y0), (gx, y0 + size), 1.0, gc);
        p.line((x0, gy), (x0 + size, gy), 1.0, gc);
        if i < 6 {
            p.text(gx + 4.0, y0 + 4.0, &format!("0{}", i + 1), rgb(0x9fb08b));
            p.text(x0 + 4.0, gy + 4.0, &format!("0{}", i + 1), rgb(0x9fb08b));
        }
    }

    // Compound structure footprints
    for b in &g.fortress.blocks {
        let (ax, ay) = to_px(b.lo.x, b.lo.z);
        let (bx, by) = to_px(b.hi.x, b.hi.z);
        p.rect(
            Rect::new(ax, ay, (bx - ax).max(2.0), (by - ay).max(2.0)),
            rgb(0xbcb59d).with_alpha(0.75),
        );
    }

    // Active mortar fire missions
    for m in &g.mortars {
        let (mx, my) = to_px(m.target.x, m.target.z);
        p.arc(
            (mx, my),
            8.0,
            11.0,
            0.0,
            std::f32::consts::TAU,
            rgb(0xff7d30),
        );
    }

    // Objective marker (HQ Comms)
    let (ox, oy) = to_px(COMMS_POS.x, COMMS_POS.z);
    p.arc(
        (ox, oy),
        7.0,
        9.5,
        0.0,
        std::f32::consts::TAU,
        rgb(0xf2b84b),
    );
    p.text(ox + 10.0, oy - 6.0, "OBJ COMMS", rgb(0xf2b84b));
    let (tx, ty) = to_px(TECH_POS.x, TECH_POS.z);
    let tcol = if g.fortress.tech_hp > 0.0 {
        rgb(0xf05848)
    } else {
        rgb(0x70746e)
    };
    p.rect(Rect::new(tx - 4.0, ty - 4.0, 8.0, 8.0), tcol);
    p.text(
        tx + 8.0,
        ty - 6.0,
        if g.fortress.tech_hp > 0.0 {
            "TECH"
        } else {
            "TECH [KO]"
        },
        tcol,
    );

    // Soldiers (BLUFOR green, spotted/firing OPFOR red)
    for s in &g.soldiers {
        if !s.alive() {
            continue;
        }
        if s.side == Side::Opfor && s.spotted_timer <= 0.0 && s.muzzle_flash <= 0.05 {
            continue;
        }
        let (sx, sy) = to_px(s.feet.x, s.feet.z);
        let col = match s.side {
            Side::Blufor => rgb(0x66e878),
            Side::Opfor => rgb(0xf0483e),
        };
        p.disc((sx, sy), 4.0, col);
        if s.side == Side::Blufor {
            p.text(sx + 6.0, sy - 6.0, s.callsign, col);
        }
    }

    // Player icon + look cone
    let (px, py) = to_px(g.feet.x, g.feet.z);
    let f = g.eye.forward();
    p.line(
        (px, py),
        (px + f.x * 16.0, py + f.z * 16.0),
        2.0,
        rgb(0x88f7ff),
    );
    p.disc((px, py), 5.0, rgb(0x88f7ff));
    p.text(px + 8.0, py - 6.0, "ALPHA 1-1 (YOU)", rgb(0x88f7ff));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theater_shader_validates() {
        gpu::wgsl::check(&gpu::wgsl::join(&[SOURCE])).unwrap();
    }
}
