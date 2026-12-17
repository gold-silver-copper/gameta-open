//! DUBSTEP: procedural dubstep without end, and visuals for it. Each song
//! comes from a seed ([`compose`]); when one ends the next seed plays. The
//! visuals hear the music two ways ([`hear`]): the song's own cues (every
//! kick, snare, wub and section, so a kick flashes on the kick) and what is
//! actually playing (24 bands, the waveform, each part's level).
//!
//! Two views, V between them: the lab ([`stage`]: TERMINAL COLLECTIVE's
//! machines, each screen a visualizer, the camera cutting with the song)
//! and the flat one (vis.wgsl: five 2D visualizers).
//!
//! Keys: Space a new song, B held builds (let go: the drop), 1 / 2 / 3 a
//! new bass / drums / melody, S saves the song, V the view, Escape quits.
//!
//! ```text
//! film --dubstep [--song N]                 play, in a window
//! film --dubstep --song N --wav PATH        song N as a WAV file
//! film --dubstep ... --script 1280x720      offscreen (the music rendered with the frames, unheard)
//! ```

pub mod bass;
pub mod compose;
pub mod drums;
mod hear;
pub mod player;
mod stage;
pub mod styles;

use player::{BANDS, Control, Jukebox, Part, WAVE};

use gpu::{Gpu, Options, Paint, Painter, Rect, Surface, rgb};
use window::{Config, Ctx, Game, Input, KeyCode};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    res: [f32; 2],
    time: f32,
    beat: f32,
    kick: f32,
    snare: f32,
    wub: f32,
    energy: f32,
    style: f32,
    progress: f32,
    hue: f32,
    flash: f32,
    pad: [f32; 4],
    bands: [[f32; 4]; BANDS / 4],
    wave: [[f32; 4]; WAVE / 4],
}

struct Gfx {
    gpu: Gpu,
    surface: Surface,
    pipeline: wgpu::RenderPipeline,
    buffer: wgpu::Buffer,
    bind: wgpu::BindGroup,
    painter: Painter,
    stage: stage::Stage,
}

/// Which view shows.
#[derive(Clone, Copy, PartialEq)]
enum View {
    Lab,
    Flat,
}

struct Dub {
    seed: u64,
    jukebox: Option<Jukebox>,
    gfx: Option<Gfx>,
    time: f32,
    /// Seconds of the last frame.
    dt: f32,
    /// Seconds since a song began or a key was pressed: the HUD shows for a
    /// while.
    since: f32,
    last_seed: u64,
    view: View,
    /// B held last frame.
    building: bool,
    /// What the HUD says a key just did.
    said: String,
    /// The section playing, for the status line.
    kind: compose::Kind,
}

const SHADER: &str = include_str!("vis.wgsl");

impl Dub {
    /// The flat view: vis.wgsl over the whole picture.
    fn flat(g: &Gfx, encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("dubstep"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&g.pipeline);
        pass.set_bind_group(0, &g.bind, &[]);
        pass.draw(0..3, 0..1);
    }
}

impl Game for Dub {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        let (gpu, surface) = Surface::open(ctx, &Options { label: "dubstep", ..Options::default() }).map_err(|e| e.0)?;
        let module = gpu::wgsl::module(&gpu.device, "dubstep", &[SHADER]);
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dubstep"),
            entries: &[gpu::post::uniform(0)],
        });
        let pipeline = gpu::post::pipeline(&gpu.device, "dubstep", &layout, &module, "fs", surface.format().into());
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dubstep"),
            size: std::mem::size_of::<Uniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dubstep"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
        });
        let painter = Painter::new(&gpu.device, surface.format());
        let stage = stage::Stage::new(&gpu, surface.format());
        self.gfx = Some(Gfx { gpu, surface, pipeline, buffer, bind, painter, stage });
        self.jukebox = Some(Jukebox::start(self.seed, window::scripted())?);
        Ok(())
    }

    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        if input.key_pressed(KeyCode::Escape) || input.key_pressed(KeyCode::KeyQ) {
            ctx.exit();
        }
        self.time += dt;
        self.dt = dt;
        self.since += dt;
        if input.key_pressed(KeyCode::KeyV) {
            self.view = if self.view == View::Lab { View::Flat } else { View::Lab };
        }
        let Some(j) = &mut self.jukebox else { return };
        let mut said = None;
        if input.key_pressed(KeyCode::Space) {
            j.control(Control::NewSong);
            said = Some("a new song");
        }
        let building = input.key(KeyCode::KeyB);
        if building != self.building {
            self.building = building;
            j.control(Control::Build(building));
            said = Some(if building { "building" } else { "drop" });
        }
        for (key, part, what) in [(KeyCode::Digit1, Part::Bass, "a new bass"), (KeyCode::Digit2, Part::Drums, "new drums"), (KeyCode::Digit3, Part::Melody, "a new melody")] {
            if input.key_pressed(key) {
                j.control(Control::Reroll(part));
                said = Some(what);
            }
        }
        if input.key_pressed(KeyCode::KeyS) {
            j.control(Control::Save);
            said = Some("saved");
        }
        if let Some(s) = said {
            self.said = s.into();
            self.since = self.since.min(1.0);
        }
        j.frame(dt);
    }

    fn render(&mut self, ctx: &mut Ctx, _blend: f32) -> Result<(), String> {
        let Some(snap) = self.jukebox.as_mut().and_then(Jukebox::snapshot) else { return Ok(()) };
        let m = &snap.meters;
        if m.seed != self.last_seed {
            self.last_seed = m.seed;
            self.since = 0.0;
            self.said.clear();
        }
        let h = hear::hear(&snap);
        self.kind = h.kind;
        let Some(g) = &mut self.gfx else { return Ok(()) };
        let size = g.surface.size();
        let Some(frame) = g.surface.frame(&g.gpu).map_err(|e| e.0)? else {
            ctx.retry_later();
            return Ok(());
        };
        let mut encoder = g.gpu.device.create_command_encoder(&Default::default());
        match self.view {
            View::Lab => {
                let heard = stage::Heard { hear: h, bands: &m.bands, wave: &m.wave, cues: &snap.cues, name: &snap.name, dt: self.dt, time: self.time };
                g.stage.draw(&g.gpu, &mut encoder, &frame.view, size, &heard);
            }
            View::Flat => {
                let sec = snap.cues.sections.partition_point(|s| s.0 <= h.beat).saturating_sub(1);
                let style = ((m.seed as usize).wrapping_mul(7) + sec * 3) % 5;
                let mut u = Uniform {
                    res: size.map(|v| v as f32),
                    time: self.time,
                    beat: h.beat,
                    kick: h.kick,
                    snare: h.snare,
                    wub: h.wub,
                    energy: h.energy(),
                    style: style as f32,
                    progress: h.progress(),
                    hue: h.hue(),
                    flash: (-h.since() * 3.0).exp(),
                    pad: [h.bpm, h.build, 0.0, 0.0],
                    bands: [[0.0; 4]; BANDS / 4],
                    wave: [[0.0; 4]; WAVE / 4],
                };
                for (slot, b) in u.bands.iter_mut().flatten().zip(&m.bands) {
                    *slot = *b;
                }
                for (slot, w) in u.wave.iter_mut().flatten().zip(&m.wave) {
                    *slot = *w;
                }
                g.gpu.queue.write_buffer(&g.buffer, 0, bytemuck::bytes_of(&u));
                Self::flat(g, &mut encoder, &frame.view);
            }
        }
        let [w, hgt] = size.map(|v| v as f32);
        let mut paint = Paint::new(Rect::new(0.0, 0.0, w, hgt), (hgt / 360.0).max(1.0));
        let fade = (1.0 - (self.since - 5.0) / 2.0).clamp(0.0, 1.0);
        if fade > 0.0 {
            let c = (fade * 230.0) as u32;
            let ink = rgb((c << 16) | ((c * 230 / 255) << 8) | (c * 170 / 255));
            let note = if self.said.is_empty() { String::new() } else { format!("   ({})", self.said) };
            paint.text(w * 0.03, hgt * 0.86, &format!("#{}  {}{note}", self.last_seed, snap.name), ink);
            paint.text(w * 0.03, hgt * 0.90, "SPACE new song   B hold: build, let go: drop   1 2 3 new bass, drums, melody", ink);
            paint.text(w * 0.03, hgt * 0.94, "S save   V lab / flat view   ESC quit", ink);
        }
        g.painter.draw(&g.gpu, &mut encoder, (&frame.view, size), None, &[&paint]);
        g.gpu.queue.submit([encoder.finish()]);
        frame.present(&g.gpu);
        Ok(())
    }

    fn status(&self) -> String {
        format!("playing song {} {:?}", self.last_seed, self.kind)
    }
}

/// Plays procedural dubstep from song `seed` on.
pub fn run(launch: &window::Launch, seed: u64) -> Result<(), String> {
    let mut config = Config::new("dubstep");
    config.title = "DUBSTEP".into();
    window::launch(config, launch, move || {
        Ok(Dub {
            seed,
            jukebox: None,
            gfx: None,
            time: 0.0,
            dt: 1.0 / 60.0,
            since: 0.0,
            last_seed: u64::MAX,
            view: View::Lab,
            building: false,
            said: String::new(),
            kind: compose::Kind::Intro,
        })
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_shader_compiles() {
        if let Err(e) = gpu::wgsl::check(&gpu::wgsl::join(&[super::SHADER])) {
            panic!("{e}");
        }
    }

}
