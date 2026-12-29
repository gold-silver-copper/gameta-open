//! The game in its window: a step a key, the hour and the weather going by
//! with the turns, Tab for the next art direction.

use crate::glyphs::Type;
use crate::look::LOOKS;
use crate::render::Render;
use crate::scene::{SIZE, Scene};
use crate::story::{STEP, Sky};
use crate::world::World;
use gpu::{Gpu, Options, Surface};
use window::{Ctx, Game, Input, KeyCode};

/// Turns in a day.
const DAY: f32 = 600.0;

struct Graphics {
    gpu: Gpu,
    surface: Surface,
    render: Render,
}

pub struct Play {
    world: World,
    look: usize,
    now: f32,
    /// When the next step of a held key is due.
    next: f32,
    glyphs: Type,
    scene: Scene,
    graphics: Option<Graphics>,
}

impl Play {
    pub fn new(seed: u64, look: usize) -> Play {
        Play {
            world: World::new(seed),
            look,
            now: 0.0,
            next: 0.0,
            glyphs: Type::default(),
            scene: Scene::default(),
            graphics: None,
        }
    }

    fn sky(&self) -> Sky {
        let day = self.world.turn as f32 / DAY;
        let wet = (day * 11.0).sin() * (day * 4.7 + 1.0).sin();
        Sky {
            night: 0.5 - 0.5 * (day * std::f32::consts::TAU).cos(),
            rain: ((wet - 0.45) * 5.0).clamp(0.0, 1.0),
            dragon: None,
        }
    }
}

const WAYS: [([KeyCode; 2], (i32, i32)); 5] = [
    ([KeyCode::ArrowLeft, KeyCode::KeyA], (-1, 0)),
    ([KeyCode::ArrowRight, KeyCode::KeyD], (1, 0)),
    ([KeyCode::ArrowUp, KeyCode::KeyW], (0, -1)),
    ([KeyCode::ArrowDown, KeyCode::KeyS], (0, 1)),
    ([KeyCode::Space, KeyCode::Period], (0, 0)),
];

impl Game for Play {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        let (gpu, surface) = Surface::open(ctx, &Options::default())?;
        let render = Render::new(&gpu, surface.format());
        self.graphics = Some(Graphics {
            gpu,
            surface,
            render,
        });
        Ok(())
    }

    fn resized(&mut self, _ctx: &mut Ctx, size: [u32; 2]) {
        if let Some(g) = &mut self.graphics
            && let Err(e) = g.surface.resize(&g.gpu, size)
        {
            eprintln!("{e}");
        }
    }

    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        self.now += dt;
        if input.key_pressed(KeyCode::Escape) {
            ctx.exit();
        }
        if input.key_pressed(KeyCode::Tab) {
            self.look = (self.look + 1) % LOOKS.len();
            self.glyphs.clear();
        }
        if let Some(look) = LOOKS.get(self.look) {
            ctx.set_title(&format!("ChinaRL · {} {}", look.zh, look.en));
        }
        for (keys, (dx, dy)) in WAYS {
            let tapped = keys.iter().any(|k| input.key_pressed(*k));
            let held = keys.iter().any(|k| input.key(*k)) && self.now >= self.next;
            if tapped || held {
                self.world.go(dx, dy, self.now);
                self.next = self.now + STEP;
                break;
            }
        }
    }

    fn render(&mut self, ctx: &mut Ctx, _blend: f32) -> Result<(), String> {
        let sky = self.sky();
        let (Some(g), Some(look)) = (&mut self.graphics, LOOKS.get(self.look)) else {
            return Ok(());
        };
        let Some(frame) = g.surface.frame(&g.gpu)? else {
            ctx.retry_later();
            return Ok(());
        };
        self.scene
            .build(&self.world, sky, look, &mut self.glyphs, self.now, 0.0);
        // The whole picture, as large as the window lets it be.
        let [w, h] = g.surface.size().map(|v| v as f32);
        let by = (w / SIZE[0]).min(h / SIZE[1]);
        let (pw, ph) = (SIZE[0] * by, SIZE[1] * by);
        let at = [(w - pw) * 0.5, (h - ph) * 0.5, pw, ph];
        g.render
            .draw(&g.gpu, look, &self.scene, &mut self.glyphs, &frame.view, at)?;
        frame.present(&g.gpu);
        Ok(())
    }

    fn status(&self) -> String {
        let (x, y) = self.world.my_place();
        let look = LOOKS.get(self.look).map_or("", |l| l.key);
        format!("turn {} at {x},{y} look {look}", self.world.turn)
    }
}
