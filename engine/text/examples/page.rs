//! Hand-built layout fixture. No passage here is pack content.
mod fixture;
use atlas_text::{
    draw::Renderer,
    equation::Rect,
    page::{Page, Typesetter, View},
};
use fixture::fixture;
use gpu::{Gpu, Options, Surface};
use window::{Config, Ctx, Game, Input, Launch, Seeded};
#[derive(Default)]
struct Example {
    gfx: Option<(Gpu, Surface, Renderer)>,
    setter: Typesetter,
    page: Page,
    scroll: f32,
    width: f32,
    scale: f32,
    pointer: Option<[f32; 2]>,
    hover: Option<atlas_text::page::Target>,
}
impl Game for Example {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        let (gpu, surface) = Surface::open(ctx, &Options::default())?;
        let renderer = Renderer::new(&gpu.device, &gpu.queue, surface.format())?;
        self.gfx = Some((gpu, surface, renderer));
        Ok(())
    }
    fn resized(&mut self, _: &mut Ctx, size: [u32; 2]) {
        if let Some((gpu, surf, _)) = &mut self.gfx
            && let Err(e) = surf.resize(gpu, size)
        {
            eprintln!("{e}")
        }
    }
    fn frame(&mut self, _: &mut Ctx, input: &mut Input, _: f32) {
        self.pointer = input.cursor;
        let [_, wheel] = input.wheel;
        self.scroll = (self.scroll - wheel * 35.).max(0.)
    }
    fn status(&self) -> String {
        format!("scroll {} hover {:?}", self.scroll, self.hover)
    }
    fn render(&mut self, ctx: &mut Ctx, _: f32) -> Result<(), String> {
        let Some((gpu, surf, renderer)) = &mut self.gfx else {
            return Ok(());
        };
        let Some(frame) = surf.frame(gpu)? else {
            ctx.retry_later();
            return Ok(());
        };
        let size = surf.size();
        let [w, h] = size.map(|v| v as f32);
        let scale = ctx.scale() as f32 * 1.35;
        let width = (w - 48. * scale).clamp(1., 540. * scale);
        if self.width != width || self.scale != scale {
            self.page = self.setter.page(&fixture(), width, scale)?;
            self.width = width;
            self.scale = scale
        }
        let pad = (32. * scale).min(h / 4.);
        let r = Rect {
            x: (w - width) / 2.,
            y: pad,
            width,
            height: h - 2. * pad,
        };
        let view = View::new(&self.page, r, self.scroll);
        self.scroll = view.scroll;
        self.hover = self.pointer.and_then(|p| view.hit(&self.page, p)).cloned();
        renderer.prepare(&gpu.device, &gpu.queue, &self.page, view, size, 1.)?;
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = gpu::post::pass(
                &mut enc,
                "page",
                &frame.view,
                Some(wgpu::Color {
                    r: 0.96,
                    g: 0.95,
                    b: 0.92,
                    a: 1.,
                }),
            );
            renderer.draw(&mut pass)
        }
        gpu.queue.submit([enc.finish()]);
        frame.present(gpu);
        gpu.check()?;
        Ok(())
    }
}
fn main() -> Result<(), String> {
    window::launch(
        Config::new("Page specimen"),
        &Launch::from_env(Seeded::No)?,
        || Ok(Example::default()),
    )
}
