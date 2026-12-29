//! One moment of the world as what the GPU draws: every tile with its
//! character and colours, and the figures and words over them.

use crate::glyphs::{Block, Glyph, Type};
use crate::lexicon::{BAMBOO_HAT, Ground, IRON_SWORD, Noun, RICE_WINE, Thing, Who, number};
use crate::look::Look;
use crate::story::{STEP, Sky};
use crate::world::{Actor, HIGH, MY_LIFE, Pos, WIDE, World};
use seed::num::{lerp, smoothstep};
use seed::{Fractal, Noise, cell, unit};
use std::f32::consts::{FRAC_PI_2, PI};

/// The picture's size in pixels, the map's part of it, and a tile's side.
pub const SIZE: [f32; 2] = [1920.0, 1080.0];
pub const MAP: f32 = 1440.0;
pub const TILE: f32 = 40.0;
/// A map character's em.
const EM: f32 = 36.0;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Frame {
    pub size: [f32; 4],
    pub view: [f32; 4],
    pub sky: [f32; 4],
    pub me: [f32; 4],
    pub day: [f32; 4],
    pub lamp: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Cell {
    uv: u32,
    shape: u32,
    kind: u32,
    fg: u32,
    bg: u32,
    lamp: u32,
    rnd: u32,
    off: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Quad {
    pub rect: [f32; 4],
    uv: u32,
    size: u32,
    color: u32,
    back: u32,
    kind: u32,
    param: f32,
    turn: f32,
    seed: f32,
}

/// The kinds of quad, as `base.wgsl` numbers them.
#[derive(Clone, Copy)]
enum Kind {
    Text = 0,
    Actor = 1,
    Paper = 2,
    Mote = 3,
    Dragon = 4,
    Pop = 5,
    Rain = 6,
    Glow = 7,
}

#[derive(Default)]
pub struct Scene {
    pub frame: Frame,
    pub cells: Vec<Cell>,
    pub quads: Vec<Quad>,
    /// How many of `quads` lie on the map; the rest are the panel's.
    pub on_map: u32,
    /// The world pixel in the map's middle, and when it was put there.
    eye: Option<([f32; 2], f32)>,
    /// What the card shows, and since when.
    card: Option<(char, Noun, bool, f32)>,
}

fn pair([a, b]: [u32; 2]) -> u32 {
    (a & 0xFFFF) | (b << 16)
}

/// 0xRRGGBB and an opacity as the bytes R, G, B, A.
pub fn rgba(hex: u32, alpha: f32) -> u32 {
    let [_, r, g, b] = hex.to_be_bytes();
    u32::from_le_bytes([r, g, b, (alpha.clamp(0.0, 1.0) * 255.0) as u8])
}

/// The colour a little lighter or darker (`by` of its own brightness).
fn shaded(hex: u32, by: f32) -> u32 {
    let [_, r, g, b] = hex.to_be_bytes();
    let f = |v: u8| ((f32::from(v) + 3.0) * (1.0 + by)).clamp(0.0, 255.0) as u8;
    u32::from_be_bytes([0, f(r), f(g), f(b)])
}

fn middle((x, y): Pos) -> [f32; 2] {
    [(x as f32 + 0.5) * TILE, (y as f32 + 0.5) * TILE]
}

/// Where an actor is drawn: gliding from tile to tile, lunging as it strikes.
fn glide(a: &Actor, now: f32) -> [f32; 2] {
    let t = smoothstep(0.0, 1.0, (now - a.moved) / (STEP * 0.95));
    let ([x0, y0], [x1, y1]) = (middle(a.from), middle(a.at));
    let mut at = [lerp(x0, x1, t), lerp(y0, y1, t) - (t * PI).sin() * 5.0];
    if let Some((when, whom)) = a.struck {
        let k = ((now - when) / 0.24).clamp(0.0, 1.0);
        let reach = (k * PI).sin() * 17.0;
        let [x, y] = middle(whom);
        let far = (x - x1).hypot(y - y1).max(1.0);
        at[0] += (x - x1) / far * reach;
        at[1] += (y - y1) / far * reach;
    }
    at
}

/// The dragon's path: in from far off, round and round `about`.
fn dragon([x, y]: [f32; 2], u: f32) -> [f32; 2] {
    let reach = (8.2 + 24.0 * (-u * 1.15).exp()) * TILE;
    let turn = 3.5 + u * 1.12;
    let wave = (u * 5.2).sin() * 0.9 * TILE;
    [
        x + turn.cos() * (reach + wave),
        y + turn.sin() * (reach * 0.72 + wave),
    ]
}

struct Painter<'a> {
    look: &'a Look,
    glyphs: &'a mut Type,
    quads: &'a mut Vec<Quad>,
    /// The map's top left in the world.
    view: [f32; 2],
}

/// How a figure looks, apart from its character and place.
struct Style {
    kind: Kind,
    color: u32,
    back: u32,
    param: f32,
    turn: f32,
    seed: f32,
}

impl Painter<'_> {
    /// A character of the map's face, its middle at a point of the world.
    fn figure(&mut self, c: char, px: f32, [x, y]: [f32; 2], s: Style) {
        let px = if self.look.snap > 1.0 {
            self.snapped(px)
        } else {
            px * self.look.swell
        };
        let Some(g) = self.glyphs.single(self.look.map, c, px) else {
            return;
        };
        let [w, h] = g.size.map(|v| v as f32);
        let at = [x - self.view[0] - w * 0.5, y - self.view[1] - h * 0.5];
        if at[0] > MAP || at[1] > SIZE[1] || at[0] < -w || at[1] < -h {
            return;
        }
        let at = if s.turn == 0.0 {
            at.map(f32::round)
        } else {
            at
        };
        self.quads.push(Quad {
            rect: [at[0], at[1], w, h],
            uv: pair(g.uv),
            size: pair(g.size),
            color: s.color,
            back: s.back,
            kind: s.kind as u32,
            param: s.param,
            turn: s.turn,
            seed: s.seed,
        });
    }

    fn snapped(&self, px: f32) -> f32 {
        let snap = self.look.snap.max(1.0);
        ((px / snap).round() * snap).max(snap)
    }

    fn block(&mut self, [x, y]: [f32; 2], block: &Block) {
        for p in &block.glyphs {
            self.letter([x + p.at[0], y + p.at[1]], &p.glyph, p.color);
        }
    }

    fn letter(&mut self, [x, y]: [f32; 2], g: &Glyph, color: u32) {
        self.quads.push(Quad {
            rect: [x.round(), y.round(), g.size[0] as f32, g.size[1] as f32],
            uv: pair(g.uv),
            size: pair(g.size),
            color,
            kind: Kind::Text as u32,
            ..Quad::default()
        });
    }

    fn lay(&mut self, runs: &[(&str, u32)], px: f32, width: f32) -> Block {
        let px = self.snapped(px);
        self.glyphs.text(self.look.text, runs, px, width)
    }

    /// A line of words; its height.
    fn words(&mut self, at: [f32; 2], px: f32, text: &str, hex: u32, alpha: f32) -> f32 {
        let block = self.lay(&[(text, rgba(hex, alpha))], px, SIZE[0] - at[0]);
        self.block(at, &block);
        block.size[1]
    }
}

impl Scene {
    /// Draws `world` at `now` seconds in `look`; `title` names the look in
    /// the picture's corner, as faintly as it says.
    pub fn build(
        &mut self,
        world: &World,
        sky: Sky,
        look: &Look,
        glyphs: &mut Type,
        now: f32,
        title: f32,
    ) {
        let Some(me) = world.me() else { return };
        let mine = glide(me, now);
        self.follow(mine, now);
        let eye = self.eye.map_or(mine, |(at, _)| at);
        let view = [
            (eye[0] - MAP * 0.5).round(),
            (eye[1] - SIZE[1] * 0.5).round(),
        ];
        let about = middle((66, 21));
        let head = sky.dragon.map(|u| dragon(about, u));
        self.light(sky, look, now, view, mine, head);
        self.tiles(world, look, glyphs);

        self.quads.clear();
        let mut paint = Painter {
            look,
            glyphs,
            quads: &mut self.quads,
            view,
        };
        motes(&mut paint, world, sky, now);
        actors(&mut paint, world, now);
        if let Some(u) = sky.dragon {
            serpent(&mut paint, about, u);
        }
        rain(&mut paint, sky, now);
        pops(&mut paint, world, now);
        if title > 0.0 {
            name(&mut paint, title);
        }
        self.on_map = u32::try_from(paint.quads.len()).unwrap_or(0);

        let seen = world.notable();
        // The card is held a moment, or it would flicker as I walk.
        let stale = self.card.is_none_or(|(c, _, foe, since)| {
            seen.is_some_and(|(s, _, danger)| s != c && (now - since > 0.8 || danger && !foe))
        });
        if stale && let Some((c, noun, foe)) = seen {
            self.card = Some((c, noun, foe, now));
        }
        panel(&mut paint, world, sky, self.card, now);
    }

    fn follow(&mut self, mine: [f32; 2], now: f32) {
        let half = [MAP * 0.5, SIZE[1] * 0.5];
        let far = [WIDE as f32 * TILE, HIGH as f32 * TILE];
        let goal: [f32; 2] = std::array::from_fn(|i| {
            let v = |a: &[f32; 2]| a.get(i).copied().unwrap_or(0.0);
            v(&mine).clamp(v(&half), v(&far) - v(&half))
        });
        let at = match self.eye {
            Some(([x, y], then)) if now >= then => {
                let k = 1.0 - (-(now - then) * 5.0).exp();
                [lerp(x, goal[0], k), lerp(y, goal[1], k)]
            }
            _ => goal,
        };
        self.eye = Some((at, now));
    }

    fn light(
        &mut self,
        sky: Sky,
        look: &Look,
        now: f32,
        view: [f32; 2],
        mine: [f32; 2],
        head: Option<[f32; 2]>,
    ) {
        let [noon, dusk, night] = look.sky;
        let day: [f32; 3] = std::array::from_fn(|i| {
            let v = |a: &[f32; 3]| a.get(i).copied().unwrap_or(0.0);
            if sky.night < 0.5 {
                lerp(v(&noon), v(&dusk), sky.night * 2.0)
            } else {
                lerp(v(&dusk), v(&night), sky.night * 2.0 - 1.0)
            }
        });
        let [hx, hy] = head.unwrap_or([-99999.0, -99999.0]);
        self.frame = Frame {
            size: [SIZE[0], SIZE[1], TILE, now],
            view: [view[0], view[1], MAP, SIZE[1]],
            sky: [sky.night, sky.rain, WIDE as f32, HIGH as f32],
            me: [mine[0], mine[1], hx, hy],
            day: [day[0], day[1], day[2], 0.0],
            lamp: [look.lamp[0], look.lamp[1], look.lamp[2], 0.0],
        };
    }

    fn tiles(&mut self, world: &World, look: &Look, glyphs: &mut Type) {
        self.cells.clear();
        let noise = Noise::gradient(world.seed, 11);
        let broad = Fractal::new(3);
        let em = if look.snap > 1.0 { EM } else { EM * look.swell };
        let shown = |at: Pos| {
            world.tile(at).map(|t| {
                if world.roofed(at) {
                    Ground::Roof
                } else {
                    t.ground
                }
            })
        };
        for y in 0..HIGH {
            for x in 0..WIDE {
                let at = (x, y);
                let (Some(tile), Some(ground)) = (world.tile(at), shown(at)) else {
                    continue;
                };
                let thing = if ground == Ground::Roof {
                    None
                } else {
                    tile.thing
                };
                let h = cell(world.seed, 21, x, y);
                let mut edges = 0;
                for (bit, (dx, dy)) in [(1, (0, -1)), (2, (1, 0)), (4, (0, 1)), (8, (-1, 0))] {
                    if shown((x + dx, y + dy)).is_some_and(|g| g.family() != ground.family()) {
                        edges |= bit;
                    }
                }
                let wide = broad.fbm(&noise, f64::from(x) * 0.17, f64::from(y) * 0.17);
                let by = look.vary * (wide * 1.4 + (unit(h) - 0.5) * 0.7);
                let (bg, fg) = (look.ground)(ground);
                let taken = world.actors.iter().any(|a| a.life > 0 && a.at == at);
                let drawn = ground.drawn();
                let c = match thing {
                    Some(t) => t.noun().zh.chars().next(),
                    None => drawn.get((h >> 40) as usize % drawn.len().max(1)).copied(),
                };
                let glyph = c
                    .filter(|_| !taken)
                    .and_then(|c| glyphs.single(look.map, c, em))
                    .unwrap_or_default();
                let fg = thing.map_or(shaded(fg, by), |t| shaded((look.thing)(t), by * 0.5));
                self.cells.push(Cell {
                    uv: pair(glyph.uv),
                    shape: pair(glyph.size),
                    kind: ground as u32
                        | thing.map_or(0, |t| t as u32 + 1) << 8
                        | edges << 16
                        | u32::from(tile.blood) << 24,
                    fg: rgba(fg, 1.0),
                    bg: rgba(shaded(bg, by), 1.0),
                    lamp: (world.lamp(at) * 255.0) as u32,
                    rnd: h as u32,
                    off: 0,
                });
            }
        }
    }
}

fn actors(paint: &mut Painter, world: &World, now: f32) {
    // (I am drawn last, over everyone.)
    for a in world.actors.iter().rev() {
        let gone = if a.life > 0 {
            0.0
        } else {
            (now - a.hurt - 0.15) / 0.7
        };
        if gone >= 1.0 || world.roofed(a.at) {
            continue;
        }
        let (fg, back) = (paint.look.who)(a.who);
        let alpha = 1.0 - gone.max(0.0);
        let hurt = (1.0 - (now - a.hurt) / 0.35).clamp(0.0, 1.0);
        let style = Style {
            kind: Kind::Actor,
            color: rgba(fg, alpha),
            back: rgba(back, alpha),
            param: hurt,
            turn: 0.0,
            seed: unit(a.who as u64 * 7919),
        };
        paint.figure(a.who.glyph(), EM, glide(a, now), style);
    }
}

/// Petals from the peach trees, smoke from the fires, fireflies at night.
fn motes(paint: &mut Painter, world: &World, sky: Sky, now: f32) {
    let look = paint.look;
    let [vx, vy] = paint.view;
    let (x0, y0) = ((vx / TILE) as i32 - 2, (vy / TILE) as i32 - 2);
    let mut glows = Vec::new();
    for y in y0..y0 + 31 {
        for x in x0..x0 + 40 {
            let at = (x, y);
            let Some(thing) = world
                .tile(at)
                .filter(|_| !world.roofed(at))
                .and_then(|t| t.thing)
            else {
                continue;
            };
            let h = cell(world.seed, 31, x, y);
            let [cx, cy] = middle(at);
            if thing.shines().is_some() && thing != Thing::Incense {
                glows.push([cx, cy]);
            }
            let (count, c, hex, long) = match thing {
                Thing::Peach => (1, '花', (look.thing)(Thing::Flower), 5.0),
                Thing::Fire => (3, '烟', look.words.faint, 3.2),
                Thing::Incense => (2, '烟', look.words.faint, 4.0),
                _ => continue,
            };
            for i in 0..count {
                let phase = unit(h ^ i) + i as f32 / count as f32;
                let t = (now / long + phase).fract();
                let sway = (now * 1.7 + phase * 40.0).sin();
                let to = if thing == Thing::Peach {
                    [cx + 14.0 + t * 95.0 + sway * 12.0, cy + t * 70.0]
                } else {
                    [cx + t * 26.0 + sway * 8.0, cy - 14.0 - t * 110.0]
                };
                let style = Style {
                    kind: Kind::Mote,
                    color: rgba(hex, (t * PI).sin() * 0.75),
                    back: 0,
                    param: t,
                    turn: sway * 0.6,
                    seed: phase,
                };
                paint.figure(c, 15.0, to, style);
            }
        }
    }
    let half = (vx + MAP * 0.5, vy + SIZE[1] * 0.5);
    for i in 0..(26.0 * smoothstep(0.75, 1.0, sky.night)) as u64 {
        let h = cell(world.seed, 32, i as i64, 0);
        let (a, b) = (unit(h), unit(h.rotate_left(20)));
        // Each keeps to its own place in the world, and wanders there.
        let wrap = |v: f32, about: f32, span: f32| {
            about + (v - about + span * 0.5).rem_euclid(span) - span * 0.5
        };
        let x = wrap(a * 9000.0, half.0, MAP) + (now * 0.7 + a * 60.0).sin() * 40.0;
        let y = wrap(b * 7000.0, half.1, SIZE[1]) + (now * 0.9 + b * 60.0).cos() * 28.0;
        let blink = 0.5 + 0.5 * (now * 2.3 + a * 50.0).sin();
        let style = Style {
            kind: Kind::Glow,
            color: rgba((look.thing)(Thing::Lantern), blink),
            back: 0,
            param: blink,
            turn: 0.0,
            seed: a,
        };
        paint.figure('萤', 13.0, [x, y], style);
    }
}

fn rain(paint: &mut Painter, sky: Sky, now: f32) {
    let [vx, vy] = paint.view;
    for i in 0..(230.0 * sky.rain) as u64 {
        let h = cell(5, 41, i as i64, 0);
        let (a, b) = (unit(h), unit(h.rotate_left(24)));
        let near = 0.6 + 0.4 * unit(h.rotate_left(44));
        let fall = (b + now * 1.15 * near).fract();
        let x = (a * (MAP + 200.0) - fall * 130.0).rem_euclid(MAP + 60.0) - 30.0;
        let whole = i % 6 == 0;
        let style = Style {
            kind: Kind::Rain,
            color: rgba(paint.look.rain, near * if whole { 0.8 } else { 0.6 }),
            back: 0,
            param: near,
            turn: 0.12,
            seed: a,
        };
        let at = [vx + x, vy + fall * (SIZE[1] + 60.0) - 30.0];
        paint.figure(
            if whole { '雨' } else { '丶' },
            if whole { 16.0 } else { 24.0 },
            at,
            style,
        );
    }
}

fn serpent(paint: &mut Painter, about: [f32; 2], u: f32) {
    const LONG: usize = 34;
    let (fg, back) = (paint.look.who)(Who::Dragon);
    // Tail first, so that each part lies over the one behind it.
    for i in (0..=LONG).rev() {
        let t = i as f32 / LONG as f32;
        let at = u - if i == 0 { 0.0 } else { 0.07 + i as f32 * 0.082 };
        let ([x0, y0], [x1, y1]) = (dragon(about, at - 0.02), dragon(about, at + 0.02));
        let way = (y1 - y0).atan2(x1 - x0);
        // Turned with the body, never upside down.
        let upright = (way + FRAC_PI_2).rem_euclid(PI) - FRAC_PI_2;
        let (c, px) = match i {
            0 => ('龙', 108.0),
            LONG => ('尾', 34.0),
            _ if i % 9 == 4 => ('爪', 62.0 - 22.0 * t),
            _ => ('鳞', 58.0 - 28.0 * t),
        };
        let style = Style {
            kind: Kind::Dragon,
            color: rgba(fg, 1.0),
            back: rgba(back, 1.0),
            param: t,
            turn: upright * if i == 0 { 0.3 } else { 0.55 } + 0.001,
            seed: t,
        };
        paint.figure(c, px, dragon(about, at), style);
    }
}

fn pops(paint: &mut Painter, world: &World, now: f32) {
    let words = &paint.look.words;
    for p in &world.pops {
        let t = (now - p.when) / 1.0;
        if !(0.0..1.0).contains(&t) {
            continue;
        }
        let [x, y] = middle(p.at);
        let rise = 1.0 - (1.0 - t) * (1.0 - t);
        let hex = if p.mine { words.life } else { words.gear };
        let style = Style {
            kind: Kind::Pop,
            color: rgba(hex, 1.0 - smoothstep(0.6, 1.0, t)),
            back: rgba(words.paper, 1.0 - smoothstep(0.6, 1.0, t)),
            param: t,
            turn: 0.0,
            seed: 0.0,
        };
        let c = number(p.harm).chars().next().unwrap_or('零');
        paint.figure(c, 40.0, [x + 20.0, y - 26.0 - rise * 34.0], style);
    }
}

/// The look's own name, low on the map.
fn name(paint: &mut Painter, alpha: f32) {
    let look = paint.look;
    let [vx, vy] = paint.view;
    for (i, c) in look.zh.chars().enumerate() {
        let style = Style {
            kind: Kind::Pop,
            color: rgba(look.words.ink, alpha),
            back: rgba(look.words.paper, alpha),
            param: 0.0,
            turn: 0.0,
            seed: 0.0,
        };
        paint.figure(
            c,
            84.0,
            [vx + 100.0 + i as f32 * 96.0, vy + SIZE[1] - 100.0],
            style,
        );
    }
    paint.words([64.0, SIZE[1] - 48.0], 24.0, look.en, look.words.ink, alpha);
}

type Card = Option<(char, Noun, bool, f32)>;

fn panel(paint: &mut Painter, world: &World, sky: Sky, card: Card, now: f32) {
    let w = &paint.look.words;
    let (left, wide) = (MAP + 34.0, SIZE[0] - MAP - 62.0);
    paint.quads.push(Quad {
        rect: [MAP, 0.0, SIZE[0] - MAP, SIZE[1]],
        kind: Kind::Paper as u32,
        ..Quad::default()
    });

    let place = if world.my_place().0 < 36 {
        ("柳河村", "Willow River Village")
    } else if world.my_place().0 < 58 {
        ("竹林", "Bamboo Forest")
    } else {
        ("古寺", "Old Temple")
    };
    paint.words([left, 30.0], 42.0, place.0, w.ink, 1.0);
    paint.words([left, 86.0], 18.0, place.1, w.faint, 1.0);
    let (hour, weather) = (sky.hour(), sky.weather());
    let zh = format!("{} · {}", hour.0, weather.0);
    let en = format!("{}, {}", hour.1, weather.1);
    for (y, px, text, hex) in [(44.0, 24.0, zh, w.ink), (86.0, 18.0, en, w.faint)] {
        let block = paint.lay(&[(&text, rgba(hex, 1.0))], px, wide);
        paint.block([left + wide - block.size[0], y], &block);
    }

    // My life, a character each.
    let life = world.me().map_or(0, |a| a.life);
    for i in 0..MY_LIFE {
        let alpha = if i < life { 1.0 } else { 0.18 };
        paint.words([left + i as f32 * 41.0, 132.0], 30.0, "命", w.life, alpha);
    }
    for (i, gear) in [IRON_SWORD, BAMBOO_HAT, RICE_WINE].into_iter().enumerate() {
        let y = 192.0 + i as f32 * 38.0;
        paint.words([left, y], 24.0, gear.zh, w.gear, 1.0);
        paint.words([left + 84.0, y + 5.0], 18.0, gear.en, w.faint, 1.0);
    }

    if let Some((c, noun, foe, since)) = card {
        let fresh = smoothstep(0.0, 0.18, now - since);
        let hex = if foe { w.foe } else { w.ink };
        let px = paint.snapped(142.0);
        if let Some(g) = paint.glyphs.single(paint.look.map, c, px) {
            let at = [
                left + 74.0 - g.size[0] as f32 * 0.5,
                400.0 - g.size[1] as f32 * 0.5 + (1.0 - fresh) * 10.0,
            ];
            paint.letter(at, &g, rgba(hex, fresh));
        }
        let x = left + 168.0;
        paint.words([x, 336.0], 36.0, noun.zh, hex, fresh);
        paint.words([x, 388.0], 24.0, noun.pinyin, w.gear, fresh);
        paint.words([x, 424.0], 22.0, noun.en, w.faint, fresh);
    }

    // What happened, the newest lowest.
    let mut y = SIZE[1] - 34.0;
    for (i, (when, line)) in world.log.iter().rev().enumerate() {
        let alpha = (0.95 - i as f32 * 0.13) * smoothstep(0.0, 0.2, now - when);
        let runs = |side: &[(String, crate::say::Tone)], dim: f32| -> Vec<(String, u32)> {
            let of = |(t, tone): &(String, _)| (t.clone(), rgba(w.tone(*tone), alpha * dim));
            side.iter().map(of).collect()
        };
        let mut blocks = Vec::new();
        for (runs, px) in [(runs(&line.zh, 1.0), 25.0), (runs(&line.en, 0.62), 18.0)] {
            let runs: Vec<_> = runs.iter().map(|(t, c)| (t.as_str(), *c)).collect();
            blocks.push(paint.lay(&runs, px, wide));
        }
        let high: f32 = blocks.iter().map(|b| b.size[1]).sum();
        y -= high;
        if y < 505.0 || alpha <= 0.0 {
            break;
        }
        let mut top = y;
        for block in &blocks {
            paint.block([left, top], block);
            top += block.size[1];
        }
        y -= 15.0;
    }
}
