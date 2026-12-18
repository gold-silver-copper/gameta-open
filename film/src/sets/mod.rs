//! The sets: every renderer the engine has, each from one of gameta's games,
//! and the shots they can play, by name (`eyrie.channel`, `zero.clock`).
//! A film names its shots from this list.
//!
//! - `eyrie`: the sky. Cumulus, a sea of cloud, coast and sea; aircraft in flight.
//! - `fjell`: snow and mountains. Aurora, storms, fjords; figures on skis.
//! - `nightline`: the city at night. Lit or blacked out, burning, ruined.
//! - `cathedra`: stone. A gothic town and its great church, at war or after.
//! - `borrego`: the desert. Armour, dust, smoke, a town.
//! - `land`: the one renderer for every future shot: fjell's far terrain
//!   in cathedra's pixel look, with towns, armour, aircraft, ships, fires.
//! - `fractal_surf`: raymarched worlds. A dam over moonlit water, a breach.
//! - `newsreel`, `zero`: drawn by one shader each (searchlights, the Atlantic,
//!   Enigma, poppies; the station clock, the rails, rubble at dawn).

pub mod borrego;
pub mod cathedra;
pub mod eyrie;
pub mod fjell;
pub mod fractal_surf;
pub mod maschine;
pub mod mathe;
pub mod biochem;
pub mod bio;
pub mod chemie;
pub mod kern;
pub mod ki;
pub mod kosmos;
pub mod loch;
pub mod quanten;
pub mod schwing;
pub mod wehr;
pub mod werk;
pub mod uhr;
pub mod terminal;
pub mod luft;
pub mod zug;
pub mod tauch;
pub mod rechen;
pub mod land;
pub mod newsreel;
pub mod nightline;
pub mod zero;

use crate::stage::Scene;
use gpu::Gpu;

type Make = fn() -> Box<dyn Scene>;
type MakeIndexed = fn(u32) -> Box<dyn Scene>;

/// How to build a shot returned by [`find`].
pub enum Shot {
    Fn(Make),
    Indexed(MakeIndexed, u32),
}

impl Shot {
    pub fn make(self) -> Box<dyn Scene> {
        match self {
            Shot::Fn(f) => f(),
            Shot::Indexed(f, i) => f(i),
        }
    }
}

const FIXED: &[(&str, Make)] = &[
    ("eyrie.battle_of_britain", eyrie::battle_of_britain),
    ("eyrie.bomber_stream", eyrie::bomber_stream),
    ("fjell.narvik", fjell::narvik),
    ("fjell.heavy_water", fjell::heavy_water),
    ("nightline.blitz", nightline::blitz),
    ("nightline.ve_night", nightline::ve_night),
    ("nightline.berlin_blackout", nightline::berlin_blackout),
    ("nightline.hamburg", nightline::hamburg),
    ("nightline.berlin_1945", nightline::berlin_1945),
    ("cathedra.coventry", cathedra::coventry),
    ("cathedra.cassino", cathedra::cassino),
    ("cathedra.koeln", cathedra::koeln),
    ("cathedra.dresden", cathedra::dresden),
    ("borrego.alamein", borrego::alamein),
    ("borrego.tobruk", borrego::tobruk),
    ("borrego.afrika", borrego::afrika),
    ("borrego.retreat", borrego::retreat),
    ("land.ostfront", land::ostfront),
    ("land.town_burning", land::town_burning),
    ("land.fjord_dawn", land::fjord_dawn),
    ("land.steppe_armour", land::steppe_armour),
    ("land.valley_1939", land::valley_1939),
    ("land.reservoir", land::reservoir),
    ("land.trek", land::trek),
    ("land.ruins", land::ruins),
    ("land.valley_1945", land::valley_1945),
    ("land.tirpitz", land::scenes::tirpitz),
    ("land.uboat_dawn", land::scenes::uboat_dawn),
    ("land.crete", land::scenes::crete),
    ("land.kursk", land::scenes::kursk),
    ("land.atlantic_wall", land::scenes::atlantic_wall),
    ("land.ardennes", land::scenes::ardennes),
    ("land.v2", land::scenes::v2),
    ("land.haff", land::scenes::haff),
    ("land.remagen", land::scenes::remagen),
    ("land.elbe", land::scenes::elbe),
    ("fractal_surf.dambusters", fractal_surf::dambusters),
    ("fractal_surf.atlantic_wall", fractal_surf::atlantic_wall),
    ("fractal_surf.moehne", fractal_surf::moehne),
    ("newsreel.title", || newsreel::scene(newsreel::TITLE)),
    ("newsreel.atlantic", || newsreel::scene(newsreel::ATLANTIC)),
    ("newsreel.enigma", || newsreel::scene(newsreel::ENIGMA)),
    ("newsreel.poppies", || newsreel::scene(newsreel::POPPIES)),
    ("zero.clock", || zero::scene(zero::CLOCK)),
    ("zero.rails", || zero::scene(zero::RAILS)),
    ("zero.dawn", || zero::scene(zero::DAWN)),
    ("zero.zero", || zero::scene(zero::ZERO)),
];

const TERMINAL_NAMES: [&str; 11] = [
    "teletype", "teletype_wide", "tek", "adm3a", "pet", "ibm", "vt100", "vt220", "keys", "wall", "end",
];

const INDEXED: &[(&str, &[&str], MakeIndexed)] = &[
    ("maschine", &maschine::NAMES, maschine::scene),
    ("wehr", &wehr::NAMES, wehr::scene),
    ("uhr", &uhr::NAMES, uhr::scene),
    ("luft", &luft::NAMES, luft::scene),
    ("zug", &zug::NAMES, zug::scene),
    ("tauch", &tauch::NAMES, tauch::scene),
    ("rechen", &rechen::NAMES, rechen::scene),
    ("schwing", &schwing::NAMES, schwing::scene),
    ("ki", &ki::NAMES, ki::scene),
    ("kern", &kern::NAMES, kern::scene),
    ("bio", &bio::NAMES, bio::scene),
    ("chemie", &chemie::NAMES, chemie::scene),
    ("biochem", &biochem::NAMES, biochem::scene),
    ("quanten", &quanten::NAMES, quanten::scene),
    ("loch", &loch::NAMES, loch::scene),
    ("kosmos", &kosmos::NAMES, kosmos::scene),
    ("mathe", &mathe::NAMES, mathe::scene),
    ("terminal", &TERMINAL_NAMES, terminal::scene),
];

/// Every shot name.
pub fn all() -> Vec<String> {
    let mut out: Vec<String> = FIXED.iter().map(|(n, _)| (*n).to_string()).collect();
    for &(set, names, _) in INDEXED {
        for &scene in names {
            out.push(format!("{set}.{scene}"));
        }
    }
    out
}

/// The shot called `name`.
pub fn find(name: &str) -> Option<Shot> {
    if let Some(&(_, f)) = FIXED.iter().find(|&&(n, _)| n == name) {
        return Some(Shot::Fn(f));
    }
    let (set, scene) = name.split_once('.')?;
    let &(_, names, make) = INDEXED.iter().find(|&&(s, _, _)| s == set)?;
    let idx = names.iter().position(|&n| n == scene)?;
    Some(Shot::Indexed(make, idx as u32))
}

/// The live simulation behind a shot ("ki.backprop", "kern.spaltung", ...),
/// for scores that hear the science: the same deterministic Sim the shot
/// draws. None for shots that have none.
pub fn sim_for(set: &str) -> Option<Box<dyn ki::sim::Sim>> {
    let (film, name) = set.split_once('.')?;
    let pos = |names: &[&str]| names.iter().position(|n| *n == name);
    match film {
        "ki" => pos(&ki::NAMES).map(ki::sim::make),
        "kern" => pos(&kern::NAMES).map(kern::sim::make),
        "bio" => pos(&bio::NAMES).map(bio::sim::make),
        "chemie" => pos(&chemie::NAMES).map(chemie::sim::make),
        "biochem" => pos(&biochem::NAMES).map(biochem::sim::make),
        "quanten" => pos(&quanten::NAMES).map(quanten::sim::make),
        "loch" => pos(&loch::NAMES).map(loch::sim::make),
        "kosmos" => pos(&kosmos::NAMES).map(kosmos::sim::make),
        "mathe" => pos(&mathe::NAMES).map(mathe::sim::make),
        _ => None,
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct InterludeUniform {
    res: [f32; 2],
    time: f32,
    scene: f32,
    local: f32,
    length: f32,
    beat: f32,
    pad: f32,
}

struct InterludeGfx {
    pipeline: wgpu::RenderPipeline,
    buffer: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

struct Interlude {
    shader: &'static str,
    which: u32,
    gfx: Option<InterludeGfx>,
}

/// Shared fullscreen interlude scene runner (`zero`, `newsreel`).
pub(crate) fn interlude(shader: &'static str, which: u32) -> Box<dyn Scene> {
    Box::new(Interlude { shader, which, gfx: None })
}

impl Scene for Interlude {
    fn open(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, _size: [u32; 2]) -> Result<(), String> {
        let module = gpu::wgsl::module(&gpu.device, "interlude", &[self.shader]);
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("interlude"),
            entries: &[gpu::post::uniform(0)],
        });
        let pipeline = gpu::post::pipeline(&gpu.device, "interlude", &layout, &module, "fs", format.into());
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("interlude"),
            size: std::mem::size_of::<InterludeUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("interlude"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
        });
        self.gfx = Some(InterludeGfx { pipeline, buffer, bind });
        Ok(())
    }

    fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, size: [u32; 2], t: f32, length: f32) -> Result<(), String> {
        let Some(g) = &self.gfx else { return Ok(()) };
        let u = InterludeUniform {
            res: size.map(|v| v as f32),
            time: t,
            scene: self.which as f32,
            local: t,
            length,
            beat: (t * crate::score::BPM / 60.0).fract(),
            pad: 0.0,
        };
        gpu.queue.write_buffer(&g.buffer, 0, bytemuck::bytes_of(&u));
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        terminal::pass(&mut encoder, "interlude", &[target], &g.pipeline, &g.bind);
        gpu.queue.submit([encoder.finish()]);
        Ok(())
    }
}
