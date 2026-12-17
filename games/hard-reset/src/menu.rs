use crate::api::Preview;
use crate::audio::Cue;
use crate::content::{self, Action as Module, Choice, Layer, Library, Look};
use crate::items::{self, Dice, cycle};
use crate::maps::Map;
use crate::pack::PackUi;
use crate::props::{Edit, Editor};
use crate::save::{self, Profile};
use crate::settings::{Action, BINDS, Mode, Motion};
use crate::sim::Sim;
use crate::sim::replay::{NAMES, Review};
use window::{Button, Input, KeyCode::*, MouseButton};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Page {
    #[default]
    Play,
    Hub,
    World,
    Travel,
    Face,
    Wear,
    Gear,
    Styles,
    Bag,
    Inspect,
    Tools,
    Settings,
    Keys,
    Routes,
    Mods,
}
use Page::*;

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Hub | Play => "HARD RESET",
            World => "SANDBOX",
            Travel => "MAPS",
            Face => "IDENTITY",
            Wear => "WARDROBE",
            Gear => "PULSE LAB",
            Styles => "LOOKBOOK",
            Bag => "CARRY",
            Inspect => "INSPECT",
            Tools => "WORKSHOP",
            Settings => "OPTIONS",
            Keys => "CONTROLS",
            Routes => "GHOST LINE",
            Mods => "MODULES",
        }
    }
}

#[derive(Clone, Copy)]
pub enum Op {
    Go(Page),
    Exit,
    Write,
    Read,
    Reset,
    Visit(Map),
    Place(usize),
    Scenario,
    Mode,
    Population,
    Tempo,
    Goal,
    Sun,
    Rain,
    Velocity,
    Persistent,
    Motion,
    Skis,
    Gravity,
    Air,
    Jump,
    Friction,
    Random,
    Height,
    Build,
    Legs,
    Skin,
    Eyes,
    Face,
    Cut,
    Hair,
    Beard,
    Scar,
    Shirt,
    Coat,
    Pants,
    Boots,
    Gloves,
    Trim,
    Jacket,
    Base,
    Shorts,
    Shoes,
    Belt,
    TopFinish,
    LegFinish,
    ShoeFinish,
    Hat,
    Mask,
    Glasses,
    Backpack,
    Headset,
    Fabric,
    Shape,
    Core,
    Fins,
    Shell,
    Accent,
    Glow,
    Finish,
    Wear,
    Decal,
    Undo,
    Redo,
    Store,
    Restore(usize),
    Export,
    Import,
    Preset(usize),
    Fov,
    Sens,
    Invert,
    Bob,
    Hud,
    Inputs,
    Scale,
    Level,
    Music,
    Bind(usize),
    Retry,
    Line(usize),
    Review,
    Clear,
    Modules(Module),
    Auto,
    Preference(Choice),
    Audition,
    MusicVolume,
    MusicRate,
    Texture,
    Paint,
    Variant,
    ApplyVariant,
    Register,
    Character,
    Garment(Layer),
    Material,
    Equipment,
    Movement,
    Form,
    Grouped,
    Edit(Edit),
    Sheet,
    ExportLayout,
    ImportLayout,
    Selection,
    UndoBuild,
    RedoBuild,
    Bank,
    StoreLoadout,
    RecallLoadout,
}

pub struct Row {
    pub name: String,
    pub value: String,
    pub color: Option<u32>,
    pub op: Op,
}

#[derive(Default)]
pub struct Menu {
    pub page: Page,
    pub destination: Option<Map>,
    pub profile: Profile,
    pub modules: content::Manager,
    pub selected: usize,
    pub scroll: usize,
    pub turn: f32,
    pub zoom: f32,
    pub key: Option<usize>,
    pub review: Option<Review>,
    confirm_clear: bool,
    pending_delete: Option<usize>,
    pub bag: PackUi,
    pub editor: Editor,
    pub style_undo: Vec<Look>,
    pub style_redo: Vec<Look>,
    style_item: Option<u32>,
    bank: usize,
    pub rows: Vec<Row>,
    pub scenario: usize,
    pub variant: usize,
    pub texture: usize,
    audition: usize,
    pub exit: bool,
    pub locked_save: bool,
    pub loaded: bool,
    pub open_time: f32,
}

pub const VISIBLE: usize = 13;
pub const TOP: f32 = 143.0;
pub const ROW: f32 = 37.0;
pub const PANEL: f32 = 444.0;

pub fn unit([w, h]: [u32; 2], scale: f32) -> f32 {
    (w as f32 / 1170.0).min(h as f32 / 720.0).max(0.01) * scale.min(1.0)
}
fn toggle(v: bool) -> &'static str {
    if v { "On" } else { "Off" }
}
fn next(n: &mut u8, by: i32, count: i32) {
    *n = (*n as i32 + by).rem_euclid(count) as u8;
}
fn index(n: &mut usize, by: i32, count: usize) {
    *n = (*n as i32 + by).rem_euclid(count.max(1) as i32) as usize;
}
fn adjust(v: &mut f32, amount: f32, lo: f32, hi: f32) {
    *v = (*v + amount).clamp(lo, hi);
}

// A hand-edited design is outside the list: start at the first (or last)
// matching entry rather than skipping it on the first click.
fn choose<T>(
    mut list: impl Iterator<Item = T> + Clone,
    matches: impl FnMut(T) -> bool,
    by: i32,
) -> Option<T> {
    let count = list.clone().count();
    let mut i = list
        .clone()
        .position(matches)
        .unwrap_or_else(|| if by > 0 { count.saturating_sub(1) } else { 0 });
    index(&mut i, by, count);
    list.nth(i)
}

fn audition(index: usize) -> Cue {
    Cue::ALL.get(index).copied().unwrap_or(Cue::Pulse)
}

impl Menu {
    pub fn enter_map(&mut self, sim: &mut Sim) {
        self.editor = Editor::default();
        self.style_undo.clear();
        self.style_redo.clear();
        self.bag = PackUi::default();
        self.loaded = true;
        self.go(Play, sim);
    }
    pub fn go(&mut self, page: Page, sim: &mut Sim) {
        let active = sim.w.bag.dock(sim.w.bag.slot).map(|i| i.id);
        if self.style_item != active {
            self.style_item = active;
            self.style_undo.clear();
            self.style_redo.clear();
        }
        let previous = self.page;
        self.page = page;
        self.selected = 0;
        self.scroll = 0;
        self.turn = 0.24;
        self.zoom = 1.0;
        self.open_time = 0.0;
        self.key = None;
        self.review = None;
        self.pending_delete = None;
        self.confirm_clear = false;
        if page == Tools
            && let Some(id) = sim.pointed(12.0)
        {
            sim.selected = Some(id);
        }
        if previous == Inspect || page == Inspect {
            self.bag.reset_trial();
        }
        if page == Bag && previous != Inspect {
            self.bag = PackUi::new(&sim.w.bag);
        }
        self.rows(sim);
    }
    pub fn preview(&self, sim: &Sim) -> Option<Preview> {
        let (turn, zoom) = (self.turn, self.zoom);
        match self.page {
            Face | Wear | Styles => Some(Preview::Avatar { turn, zoom }),
            Gear => Some(Preview::Gear { turn, zoom }),
            Inspect => Some(Preview::Item {
                turn,
                zoom,
                item: self.bag.preview(sim)?,
            }),
            _ => None,
        }
    }
    pub fn rows(&mut self, sim: &Sim) {
        use Op as O;
        let w = &sim.w;
        let cfg = &self.profile.settings;
        let r = &w.rules;
        let a = w.avatar;
        let g = w.bag.gear();
        self.rows.clear();
        let mut put = |op, name: &str, value: String, color| {
            self.rows.push(Row {
                name: name.into(),
                value,
                op,
                color,
            })
        };
        macro_rules! row {
            ($op:expr, $label:expr, $val:expr) => {
                put($op, $label, ($val).to_string(), None)
            };
            ($op:expr, $label:expr) => {
                row!($op, $label, ">")
            };
        }
        macro_rules! tint {
            ($op:ident, $label:literal, $val:expr) => {
                put(O::$op, $label, format!("#{:06X}", $val), Some($val))
            };
        }
        match self.page {
            Play | Bag | Inspect => return,
            Hub => {
                row!(O::Go(Play), "Resume", "ESC");
                row!(O::Go(World), "Play / Rules", format!("{:?}", r.mode));
                row!(O::Go(Travel), "Maps / Travel", sim.map.label());
                row!(O::Go(Face), "Character", "F2");
                row!(O::Go(Wear), "Wardrobe");
                row!(O::Go(Gear), "Pulse lab", "F3");
                row!(O::Go(Bag), "Inventory", cfg.label(Action::Bag));
                row!(O::Go(Tools), "Workshop", cfg.label(Action::Build));
                row!(O::Go(Routes), "Routes / Replay");
                row!(O::Go(Mods), "Modules", sim.lib.packs.len());
                row!(O::Go(Settings), "Settings");
                row!(O::Go(Keys), "Controls", "F1");
                row!(O::Exit, "Save and quit", "//");
            }
            World => {
                row!(O::Go(Play), "Play now");
                row!(O::Mode, "Mode", format!("{:?}", r.mode));
                if sim.map == Map::Resort {
                    row!(
                        O::Skis,
                        &format!("Skis / {}", cfg.label(Action::Ski)),
                        toggle(r.skis)
                    );
                }
                row!(
                    O::Scenario,
                    "Load circuit",
                    sim.lib
                        .scenarios
                        .get(self.scenario)
                        .map_or("-", |s| s.id.as_str())
                );
                row!(O::Population, "Carriers", r.bots);
                row!(O::Tempo, "Bot tempo", format!("{:.2}x", r.tempo));
                row!(O::Goal, "Circuit length", r.goal);
                row!(O::Sun, "Daylight", format!("{:.0}%", r.sun * 100.0));
                let weather = if sim.map == Map::Resort {
                    "Snow"
                } else {
                    "Rain"
                };
                row!(O::Rain, weather, format!("{:.0}%", r.rain * 100.0));
                row!(O::Velocity, "World rate", format!("{:.2}x", r.speed));
                row!(O::Persistent, "Keep changes", toggle(r.persistent));
                row!(O::Motion, "Movement", format!("{:?}", r.motion));
                row!(
                    O::Movement,
                    "Move preset",
                    sim.lib
                        .movements
                        .iter()
                        .find(|m| m.active(r))
                        .map_or("Browse", |m| m.id.as_str())
                );
                let cv = r.movement();
                row!(O::Gravity, "Gravity", cv.gravity);
                row!(O::Air, "Air accel", cv.airaccelerate);
                row!(O::Jump, "Jump", format!("{:.0}", cv.jump_impulse));
                row!(O::Friction, "Friction", format!("{:.1}", cv.friction));
                row!(O::Write, &format!("Save {}", sim.map.label()), "F5");
                row!(O::Read, &format!("Load {}", sim.map.label()), "F9");
                row!(O::Reset, "Restore architecture");
            }
            Travel => {
                for map in Map::ALL {
                    row!(
                        O::Visit(map),
                        &map.label(),
                        if map == sim.map {
                            "Here"
                        } else {
                            map.description()
                        }
                    );
                }
                row!(O::Place(0), &format!("{} / Entry", sim.map.label()), "00");
                for (i, (name, _)) in sim.room.places.iter().enumerate() {
                    row!(O::Place(i + 1), name, format!("{:02}", i + 1));
                }
            }
            Face => {
                row!(O::Random, "Shuffle character");
                if !sim.lib.characters.is_empty() {
                    row!(
                        O::Character,
                        "Cast",
                        sim.lib
                            .characters
                            .iter()
                            .find(|c| c.avatar == a)
                            .map_or("Browse", |c| c.id.as_str())
                    );
                }
                row!(O::Height, "Height", format!("{:.0} cm", 100.0 * a.height));
                row!(O::Build, "Build", format!("{:.0}%", 100.0 * a.build));
                row!(O::Legs, "Leg length", format!("{:.0}%", 100.0 * a.legs));
                tint!(Skin, "Complexion", a.skin);
                tint!(Eyes, "Iris", a.eyes);
                row!(O::Face, "Face", a.face + 1);
                row!(O::Cut, "Haircut", a.cut);
                tint!(Hair, "Hair", a.hair);
                row!(O::Beard, "Facial hair", a.beard);
                row!(O::Scar, "Scar", toggle(a.scar));
                row!(O::Go(Wear), "Wardrobe");
                row!(O::Go(Styles), "Lookbook");
            }
            Wear => {
                let cut = a.outfit;
                let jacket = match a.jacket {
                    1 => "Track",
                    2 => "Long coat",
                    3 => "Vest",
                    4 => "Hooded",
                    _ => "Off",
                };
                row!(O::Jacket, "Jacket", jacket);
                row!(O::Base, "Base layer", format!("{:?}", cut.base));
                row!(
                    O::Shorts,
                    "Legwear",
                    if cut.shorts { "Shorts" } else { "Trousers" }
                );
                row!(
                    O::Shoes,
                    "Footwear",
                    if cut.shoes { "Shoes" } else { "Boots" }
                );
                row!(O::Belt, "Belt", format!("{:?}", cut.belt));
                row!(O::TopFinish, "Base fabric", format!("{:?}", cut.top));
                row!(O::LegFinish, "Leg fabric", format!("{:?}", cut.bottom));
                row!(O::ShoeFinish, "Foot fabric", format!("{:?}", cut.footwear));
                let outer = match a.textile {
                    crate::api::Mat::Carpet => "Wool",
                    crate::api::Mat::Fabric => "Canvas",
                    crate::api::Mat::Leather => "Leather",
                    crate::api::Mat::Plastic => "Nylon",
                    _ => "Rubber",
                };
                row!(O::Fabric, "Outer fabric", outer);
                for layer in Layer::ALL {
                    let mut designs = sim.lib.garments.iter().filter(|g| g.layer == layer);
                    if designs.clone().next().is_some() {
                        row!(
                            O::Garment(layer),
                            layer.label(),
                            designs
                                .find(|v| v.worn(a))
                                .map_or("Browse", |v| v.id.as_str())
                        );
                    }
                }
                row!(
                    O::Material,
                    "Coat preset",
                    sim.lib
                        .materials
                        .iter()
                        .find(|m| m.mat == a.textile && m.color == a.coat)
                        .map_or("Browse", |m| m.id.as_str())
                );
                tint!(Shirt, "Inner layer", a.shirt);
                tint!(Coat, "Outer layer", a.coat);
                tint!(Pants, "Leg color", a.pants);
                tint!(Boots, "Foot color", a.boots);
                tint!(Gloves, "Gloves", a.gloves);
                tint!(Trim, "Trim", a.trim);
                row!(O::Hat, "Headwear", a.hat);
                row!(O::Mask, "Mask", toggle(a.mask));
                row!(O::Glasses, "Glasses", toggle(a.glasses));
                row!(O::Backpack, "Pack shell", toggle(a.pack));
                row!(O::Headset, "Headset", toggle(a.headset));
                row!(O::Go(Styles), "Lookbook");
            }
            Gear => {
                row!(
                    O::Shape,
                    "Voice",
                    sim.lib.chord(g).map_or("-", |c| c.id.as_str())
                );
                row!(
                    O::Equipment,
                    "Design",
                    sim.lib
                        .equipment
                        .iter()
                        .find(|e| e.gear == g)
                        .map_or("Browse", |e| e.id.as_str())
                );
                row!(
                    O::Material,
                    "Shell material",
                    sim.lib
                        .materials
                        .iter()
                        .find(|m| m.mat == g.mat && m.color == g.shell)
                        .map_or("Browse", |m| m.id.as_str())
                );
                row!(O::Core, "Clock", g.core + 1);
                row!(O::Fins, "Petals", g.fins);
                tint!(Shell, "Shell", g.shell);
                tint!(Accent, "Inlay", g.accent);
                tint!(Glow, "Radiance", g.glow);
                row!(O::Finish, "Finish", format!("{:?}", g.mat));
                row!(O::Wear, "Patina", format!("{:.0}%", g.wear * 100.0));
                row!(O::Decal, "Glyph", g.decal);
                row!(O::Random, "Shuffle");
                row!(O::Undo, "Undo", "CTRL Z");
                row!(O::Redo, "Redo", "CTRL Y");
                row!(O::Go(Styles), "Lookbook");
            }
            Styles => {
                let saved = self
                    .profile
                    .loadouts
                    .get(self.bank)
                    .and_then(Option::as_ref);
                row!(O::Bank, "Loadout bank", format!("{} / 4", self.bank + 1));
                row!(
                    O::StoreLoadout,
                    "Store docks",
                    if saved.is_some() { "Replace" } else { "Empty" }
                );
                let voices = saved
                    .map(|kit| {
                        kit.docks
                            .iter()
                            .map(|entry| {
                                entry
                                    .and_then(|(_, gear)| sim.lib.chord(gear))
                                    .map_or("-", |ch| ch.id.as_str())
                            })
                            .collect::<Vec<_>>()
                            .join(" / ")
                    })
                    .unwrap_or_else(|| "Empty".into());
                row!(O::RecallLoadout, "Recall", voices);
                row!(
                    O::Store,
                    "Keep look",
                    format!("{} / 12", self.profile.looks.len())
                );
                row!(O::Export, "Export", "look.ron");
                row!(O::Import, "Import", "look.ron");
                for (i, l) in self.profile.looks.iter().enumerate() {
                    if self.pending_delete == Some(i) {
                        row!(O::Restore(i), &format!("Delete {:02}?", i + 1), "Confirm");
                        continue;
                    }
                    put(
                        O::Restore(i),
                        &format!("Archive {:02}", i + 1),
                        format!("{:.2} m", l.avatar.height),
                        Some(l.gear.glow),
                    );
                }
                for (i, l) in sim.lib.looks.iter().enumerate() {
                    put(
                        O::Preset(i),
                        &format!("Pack {:02}", i + 1),
                        format!("{:.2} m", l.avatar.height),
                        Some(l.gear.glow),
                    );
                }
            }
            Tools => {
                let selected = w.props.iter().find(|p| Some(p.id) == sim.selected);
                row!(
                    O::Selection,
                    "Select",
                    selected.map_or("Look at object", |p| p.name.as_str())
                );
                row!(
                    O::Form,
                    "Pattern",
                    sim.lib
                        .forms
                        .get(self.editor.form)
                        .map_or("-", |f| f.id.as_str())
                );
                row!(O::Edit(Edit::Place), "Place at cursor");
                row!(O::Sheet, "Shared file", self.editor.sheet_name());
                row!(O::ExportLayout, "Export layout", "New only");
                row!(O::ImportLayout, "Import layout", "Replace");
                row!(O::Register, "Register export", "New level");
                if let Some(texture) = sim.lib.textures.get(self.texture) {
                    row!(O::Texture, "Surface print", &texture.id);
                    row!(O::Paint, "Apply print", "Replace trim");
                }
                for (op, name) in [
                    (Edit::Copy, "Duplicate"),
                    (Edit::Yaw, "Turn"),
                    (Edit::Scale, "Scale"),
                    (Edit::X, "Move X"),
                    (Edit::Y, "Raise"),
                    (Edit::Z, "Move Z"),
                    (Edit::Finish, "Material"),
                    (Edit::Tint, "Palette"),
                    (Edit::Mass, "Mass kg"),
                    (Edit::Anchor, "Physics"),
                    (Edit::Group, "Group"),
                ] {
                    let val = selected.map_or_else(
                        || "-".into(),
                        |p| match op {
                            Edit::Mass => format!("{:.1}", p.mass),
                            Edit::Group => p.group.to_string(),
                            Edit::Anchor => format!("{:?}", p.kind).chars().take(12).collect(),
                            Edit::Finish => p
                                .parts
                                .first()
                                .map_or_else(String::new, |b| format!("{:?}", b.mat)),
                            _ => "- / +".into(),
                        },
                    );
                    row!(O::Edit(op), name, val);
                }
                row!(O::Grouped, "Edit group", toggle(self.editor.grouped));
                row!(O::Edit(Edit::Lamp), "Add light");
                row!(O::Edit(Edit::Power), "Nearest power", "- / +");
                row!(O::Edit(Edit::LampTint), "Nearest tint", "- / +");
                row!(O::Edit(Edit::Remove), "Remove");
                row!(O::UndoBuild, "Undo", "CTRL Z");
                row!(O::RedoBuild, "Redo", "CTRL Y");
                row!(O::Write, &format!("Save {}", sim.map.label()), "F5");
                row!(O::Read, &format!("Load {}", sim.map.label()), "F9");
            }
            Settings => {
                row!(O::Fov, "Field of view", format!("{:.0} deg", cfg.fov));
                row!(O::Sens, "Sensitivity", format!("{:.1}", cfg.sensitivity));
                row!(O::Invert, "Invert Y", toggle(cfg.invert));
                row!(O::Bob, "Camera motion", toggle(cfg.bob));
                row!(O::Hud, "HUD", toggle(cfg.hud));
                row!(O::Inputs, "Input display", toggle(cfg.input));
                row!(
                    O::Preference(Choice::Theme),
                    "Theme",
                    self.modules
                        .theme(&sim.lib)
                        .map_or("Default", |t| t.id.as_str())
                );
                row!(O::Scale, "UI size", format!("{:.0}%", cfg.scale * 100.0));
                row!(O::Level, "Volume", format!("{:.0}%", cfg.volume * 100.0));
                row!(
                    O::Music,
                    "Audio",
                    match cfg.music {
                        1 => "Atmosphere",
                        2 => "Extreme",
                        _ => "Simulation",
                    }
                );
                row!(
                    O::Preference(Choice::Palette),
                    "Cue palette",
                    self.modules
                        .palette(&sim.lib)
                        .map_or("Default", |p| p.id.as_str())
                );
                row!(
                    O::Audition,
                    "Audition cue",
                    format!("{:?}", audition(self.audition))
                );
                row!(
                    O::Preference(Choice::Score),
                    "Music mix",
                    self.modules
                        .score(&sim.lib)
                        .map_or("Default", |s| s.id.as_str())
                );
                row!(
                    O::MusicVolume,
                    "Music volume",
                    format!("{}%", self.modules.music_volume())
                );
                row!(
                    O::MusicRate,
                    "Music rate",
                    format!("{}%", self.modules.music_rate())
                );
                row!(O::Go(Keys), "Controls");
            }
            Keys => {
                for (i, (act, _, label)) in BINDS.iter().enumerate() {
                    row!(
                        O::Bind(i),
                        label,
                        if self.key == Some(i) {
                            "Press key".into()
                        } else {
                            cfg.label(*act)
                        }
                    );
                }
            }
            Routes => {
                let active = sim.lines.name();
                row!(O::Retry, &format!("Race {active}"), "F6");
                row!(O::Review, &format!("Replay {active}"), sim.route.status());
                for (i, name) in NAMES.iter().enumerate() {
                    let mark = if sim.lines.active == i { ">" } else { " " };
                    let status = sim.line(i).map_or_else(|| "Empty".into(), |r| r.status());
                    row!(O::Line(i), &format!("{mark} 0{} / {name}", i + 1), status);
                }
                let clear = if self.confirm_clear {
                    "Confirm clear"
                } else {
                    "Clear"
                };
                row!(O::Clear, &format!("{clear} {active}"));
            }
            Mods => {
                row!(
                    O::Modules(Module::Refresh),
                    "Reload packs",
                    if self.modules.rejected {
                        "Held"
                    } else {
                        "Rescan"
                    }
                );
                row!(O::Modules(Module::Install), "Install example", "Orbit");
                row!(O::Modules(Module::DisableAll), "Disable all", "Stock only");
                row!(O::Auto, "Live reload", toggle(self.modules.auto));
                row!(
                    O::Preference(Choice::Theme),
                    "Theme",
                    self.modules
                        .theme(&sim.lib)
                        .map_or("Default", |t| t.id.as_str())
                );
                row!(O::Go(Settings), "Audio / Music");
                if let Some(level) = sim.lib.levels.get(self.variant) {
                    row!(O::Variant, "Level variant", &level.id);
                    if level.map == sim.map {
                        row!(
                            O::ApplyVariant,
                            "Replace layout",
                            format!("Slot {:02}", level.slot)
                        );
                    } else {
                        row!(O::ApplyVariant, "Visit base first", level.map.label());
                    }
                }
                for (i, entry) in self.modules.entries.iter().enumerate() {
                    let label = if entry.id.is_empty() {
                        &entry.file
                    } else {
                        &entry.id
                    };
                    row!(
                        O::Modules(Module::Toggle(i)),
                        &format!("{:02}  {label}", i + 1),
                        entry.status(self.modules.rejected)
                    );
                }
            }
        }
        self.selected = self.selected.min(self.rows.len().saturating_sub(1));
        self.scroll = self
            .scroll
            .min(self.selected)
            .max((self.selected + 1).saturating_sub(VISIBLE));
    }

    fn change(&mut self, sim: &mut Sim, op: Op, by: i32) -> Result<(), String> {
        use Op as O;
        let d = by as f32;
        let old = sim.w.look();
        let Look {
            mut avatar,
            mut gear,
        } = old;
        let a = &mut avatar;
        let g = &mut gear;
        let cfg = &mut self.profile.settings;
        let r = &mut sim.w.rules;
        match op {
            O::Go(page) => {
                self.go(page, sim);
                return Ok(());
            }
            O::Exit => self.exit = true,
            O::Visit(map) => {
                if map == sim.map {
                    self.go(Play, sim);
                } else {
                    self.destination = Some(map);
                }
            }
            O::Write => {
                save::manual_save(sim, &self.profile)?;
                sim.say(format!("Saved {}", sim.map.manual()));
            }
            O::Read => {
                self.profile = save::manual_load(sim)?;
                self.enter_map(sim);
                sim.say(format!("Loaded {}", sim.map.manual()));
                return Ok(());
            }
            O::Place(i) => {
                let p = i
                    .checked_sub(1)
                    .and_then(|j| sim.room.places.get(j))
                    .map_or(sim.room.spawn, |p| p.1);
                sim.travel(p, sim.room.yaw)?;
                self.go(Play, sim);
            }
            O::Reset => {
                let feet = sim.w.reset_layout(&sim.room)?;
                sim.space.sync(&sim.w.props);
                sim.invalidate();
                self.editor = Editor::default();
                sim.place_player(feet);
                sim.say("Architecture restored");
            }
            O::Mode => {
                cycle(
                    &[
                        Mode::Sandbox,
                        Mode::Movement,
                        Mode::Freeplay,
                        Mode::Relay,
                        Mode::Creative,
                    ],
                    &mut r.mode,
                    by,
                );
                if r.mode == Mode::Freeplay {
                    r.persistent = true;
                }
                sim.population();
            }
            O::Scenario => {
                let mut target = self.scenario;
                index(&mut target, by, sim.lib.scenarios.len());
                let s = sim.lib.scenarios.get(target).ok_or("No scenario")?;
                if let Some(c) = sim.lib.characters.iter().find(|c| c.id == s.character) {
                    *a = c.avatar;
                }
                if let Some(v) = sim.lib.garments.iter().find(|v| v.id == s.garment) {
                    v.apply(a);
                }
                if let Some(e) = sim.lib.equipment.iter().find(|e| e.id == s.equipment) {
                    *g = e.gear;
                }
                // Check clearance before committing any rule, score or sound changes.
                if a.height > old.avatar.height && !sim.space.clear(sim.w.body.feet, a.height) {
                    return Err("Not enough headroom".into());
                }
                self.scenario = target;
                r.mode = s.mode.unwrap_or(Mode::Relay);
                if r.mode == Mode::Freeplay {
                    r.persistent = true;
                }
                r.motion = Motion::Custom;
                r.bots = s.bots;
                r.tempo = s.tempo;
                r.goal = s.goal;
                r.sun = s.sun;
                r.rain = s.rain;
                r.gravity = s.gravity;
                r.speed = s.speed.unwrap_or(r.speed);
                cfg.music = s.music.unwrap_or(cfg.music);
                if let Some(m) = sim.lib.movements.iter().find(|m| m.id == s.movement) {
                    m.apply(r);
                }
                sim.w.resets = 0;
                sim.w.points = 0;
                sim.w.bots.clear();
                sim.w.orbs.clear();
                sim.invalidate();
                sim.population();
            }
            O::Population => {
                r.bots = (r.bots as i32 + by).clamp(0, 24) as usize;
                sim.population();
            }
            O::Goal => r.goal = (r.goal as i32 + by).clamp(1, 999) as u32,
            O::Tempo => adjust(&mut r.tempo, d * 0.1, 0.3, 3.0),
            O::Sun => adjust(&mut r.sun, d * 0.05, 0.0, 1.0),
            O::Rain => adjust(&mut r.rain, d * 0.1, 0.0, 1.0),
            O::Velocity => adjust(&mut r.speed, d * 0.25, 0.25, 2.0),
            O::Persistent => r.persistent = !r.persistent,
            O::Skis => r.skis = sim.map == Map::Resort && !r.skis,
            O::Motion => cycle(
                &[
                    Motion::Classic,
                    Motion::Grounded,
                    Motion::Unrestricted,
                    Motion::Custom,
                ],
                &mut r.motion,
                by,
            ),
            O::Gravity | O::Air | O::Jump | O::Friction => {
                let cv = r.movement();
                r.gravity = cv.gravity;
                r.air = cv.airaccelerate;
                r.jump = cv.jump_impulse;
                r.friction = cv.friction;
                r.motion = Motion::Custom;
                match op {
                    O::Gravity => adjust(&mut r.gravity, d * 40.0, 200.0, 1400.0),
                    O::Air => adjust(&mut r.air, d * 25.0, 5.0, 1000.0),
                    O::Jump => adjust(&mut r.jump, d * 15.0, 120.0, 650.0),
                    _ => adjust(&mut r.friction, d * 0.5, 0.0, 10.0),
                }
            }
            O::Random => {
                let mut dice = Dice(sim.w.seed);
                if self.page == Gear {
                    *g = dice.gear();
                } else {
                    *a = dice.avatar();
                }
                sim.w.seed = dice.0;
            }
            O::Height => adjust(&mut a.height, d * 0.02, 1.5, 2.1),
            O::Build => adjust(&mut a.build, d * 0.05, 0.0, 1.0),
            O::Legs => adjust(&mut a.legs, d * 0.05, 0.0, 1.0),
            O::Skin => cycle(items::SKIN, &mut a.skin, by),
            O::Hair => cycle(items::HAIR, &mut a.hair, by),
            O::Eyes => cycle(items::SWATCHES, &mut a.eyes, by),
            O::Face => next(&mut a.face, by, 6),
            O::Cut => next(&mut a.cut, by, 6),
            O::Beard => next(&mut a.beard, by, 6),
            O::Scar => a.scar = !a.scar,
            O::Shirt => cycle(items::SWATCHES, &mut a.shirt, by),
            O::Coat => cycle(items::SWATCHES, &mut a.coat, by),
            O::Pants => cycle(items::SWATCHES, &mut a.pants, by),
            O::Boots => cycle(items::SWATCHES, &mut a.boots, by),
            O::Gloves => cycle(items::SWATCHES, &mut a.gloves, by),
            O::Trim => cycle(items::SWATCHES, &mut a.trim, by),
            O::Jacket => next(&mut a.jacket, by, 5),
            O::Base => cycle(items::BASES, &mut a.outfit.base, by),
            O::Shorts => a.outfit.shorts = !a.outfit.shorts,
            O::Shoes => a.outfit.shoes = !a.outfit.shoes,
            O::Belt => cycle(items::BELTS, &mut a.outfit.belt, by),
            O::TopFinish => cycle(items::WEAVES, &mut a.outfit.top, by),
            O::LegFinish => cycle(items::WEAVES, &mut a.outfit.bottom, by),
            O::ShoeFinish => cycle(items::WEAVES, &mut a.outfit.footwear, by),
            O::Hat => next(&mut a.hat, by, 5),
            O::Mask => a.mask = !a.mask,
            O::Glasses => a.glasses = !a.glasses,
            O::Backpack => a.pack = !a.pack,
            O::Headset => a.headset = !a.headset,
            O::Fabric => cycle(items::FABRICS, &mut a.textile, by),
            O::Shape => sim.lib.voice(g, by),
            O::Equipment => {
                if let Some(e) = choose(sim.lib.equipment.iter(), |e| e.gear == *g, by) {
                    *g = e.gear;
                }
            }
            O::Character => {
                if let Some(c) = choose(sim.lib.characters.iter(), |c| c.avatar == *a, by) {
                    *a = c.avatar;
                }
            }
            O::Garment(layer) => {
                let list = sim.lib.garments.iter().filter(|v| v.layer == layer);
                if let Some(v) = choose(list, |v| v.worn(*a), by) {
                    v.apply(a);
                }
            }
            O::Material => {
                let clothing = self.page == Wear;
                let (mat, color) = if clothing {
                    (&mut a.textile, &mut a.coat)
                } else {
                    (&mut g.mat, &mut g.shell)
                };
                let list = sim.lib.materials.iter().filter(|m| m.fits(clothing));
                if let Some(m) = choose(list, |m| m.mat == *mat && m.color == *color, by) {
                    *mat = m.mat;
                    *color = m.color;
                }
            }
            O::Movement => {
                if let Some(m) = choose(sim.lib.movements.iter(), |m| m.active(r), by) {
                    m.apply(r);
                }
            }
            O::Core => next(&mut g.core, by, 6),
            O::Fins => next(&mut g.fins, by, 6),
            O::Shell => cycle(items::SWATCHES, &mut g.shell, by),
            O::Accent => cycle(items::SWATCHES, &mut g.accent, by),
            O::Glow => cycle(items::SWATCHES, &mut g.glow, by),
            O::Finish => cycle(items::FINISH, &mut g.mat, by),
            O::Wear => adjust(&mut g.wear, d * 0.05, 0.0, 1.0),
            O::Decal => next(&mut g.decal, by, 6),
            O::Undo | O::Redo => {
                let (src, dst) = if matches!(op, O::Undo) {
                    (&mut self.style_undo, &mut self.style_redo)
                } else {
                    (&mut self.style_redo, &mut self.style_undo)
                };
                if let Some(l) = src.pop() {
                    dst.push(old);
                    *a = l.avatar;
                    *g = l.gear;
                }
            }
            O::Bank => index(&mut self.bank, by, self.profile.loadouts.len()),
            O::StoreLoadout => {
                let bank = self
                    .profile
                    .loadouts
                    .get_mut(self.bank)
                    .ok_or("Unknown bank")?;
                *bank = Some(items::Loadout::capture(&sim.w.bag));
                sim.say("Docks stored");
            }
            O::RecallLoadout => {
                let kit = self
                    .profile
                    .loadouts
                    .get(self.bank)
                    .and_then(Option::as_ref)
                    .ok_or("Empty bank")?;
                kit.apply(&mut sim.w.bag)?;
                self.style_undo.clear();
                self.style_redo.clear();
                self.style_item = sim.w.bag.dock(sim.w.bag.slot).map(|i| i.id);
                sim.say(format!("Loadout {} active", self.bank + 1));
                return Ok(());
            }
            O::Store => {
                let mut look = old;
                if self.page == Inspect {
                    let Some(items::Cargo::Pulse(trial)) = self.bag.preview(sim).map(|it| it.cargo)
                    else {
                        return Err("Inspect a device first".into());
                    };
                    look.gear = trial;
                    if let Some(i) = self.profile.looks.iter().position(|saved| *saved == look) {
                        sim.say(format!("Already in Lookbook / Archive {:02}", i + 1));
                        return Ok(());
                    }
                }
                if self.profile.looks.len() >= 12 {
                    return Err("Lookbook full / DEL on an Archive row to free space".into());
                }
                self.profile.looks.push(look);
                sim.say(format!(
                    "Lookbook / Archive {:02} kept",
                    self.profile.looks.len()
                ));
            }
            O::Restore(i) | O::Preset(i) => {
                let list = if matches!(op, O::Preset(_)) {
                    &sim.lib.looks
                } else {
                    &self.profile.looks
                };
                if let Some(l) = list.get(i) {
                    *a = l.avatar;
                    *g = l.gear;
                }
            }
            O::Export => {
                content::save("look.ron", &old)?;
                sim.say("Exported look.ron");
            }
            O::Import => {
                let l: Look = content::load("look.ron")?;
                if !l.valid() {
                    return Err("Invalid character or gear".into());
                }
                *a = l.avatar;
                *g = l.gear;
            }
            O::Fov => adjust(&mut cfg.fov, 2.0 * d, 50.0, 115.0),
            O::Sens => adjust(&mut cfg.sensitivity, 0.2 * d, 0.2, 12.0),
            O::Invert => cfg.invert = !cfg.invert,
            O::Bob => cfg.bob = !cfg.bob,
            O::Hud => cfg.hud = !cfg.hud,
            O::Inputs => cfg.input = !cfg.input,
            O::Scale => adjust(&mut cfg.scale, d * 0.05, 0.75, 1.4),
            O::Level => adjust(&mut cfg.volume, d * 0.05, 0.0, 1.0),
            O::Music => next(&mut cfg.music, by, 3),
            O::Bind(i) => self.key = Some(i),
            O::Line(i) => sim.select_line(i),
            O::Retry => {
                if sim.route.start.is_none() {
                    return Err("Choose a line with a start gate".into());
                }
                sim.retry();
                if sim.running {
                    self.go(Play, sim);
                }
            }
            O::Review => {
                if sim.route.ghost.is_empty() {
                    return Err("Set a route first".into());
                }
                self.review = Some(Review::new(&sim.route));
            }
            O::Clear => {
                if self.confirm_clear {
                    sim.stop_line();
                    sim.route = Default::default();
                    self.confirm_clear = false;
                } else {
                    self.confirm_clear = true;
                }
            }
            O::Auto => self.modules.auto = !self.modules.auto,
            O::Preference(choice) => {
                self.modules.cycle(&sim.lib, choice, by)?;
                if matches!(choice, Choice::Palette) {
                    sim.sound(audition(self.audition), sim.eye(), 0.5, 1.0);
                }
            }
            O::MusicVolume | O::MusicRate => self.modules.trim(matches!(op, O::MusicVolume), by)?,
            O::Audition => {
                index(&mut self.audition, by, Cue::ALL.len());
                sim.sound(audition(self.audition), sim.eye(), 0.5, 1.0);
            }
            O::Texture => index(&mut self.texture, by, sim.lib.textures.len()),
            O::Paint => self.editor.texture(sim, self.texture)?,
            O::Register => {
                let registered = self.editor.register(sim)?;
                let next = self
                    .modules
                    .update(Module::Refresh, 1)
                    .map_err(|e| format!("File created / {e}"))?;
                self.replace_library(sim, next);
                if let Some(i) = sim.lib.levels.iter().position(|l| l.id == registered) {
                    self.variant = i;
                    sim.say("Level registered / ESC > Modules");
                } else {
                    sim.say("Level file created / enable it in Modules");
                }
            }
            O::Variant => index(&mut self.variant, by, sim.lib.levels.len()),
            O::ApplyVariant => {
                let level = sim
                    .lib
                    .levels
                    .get(self.variant)
                    .ok_or("Choose a level")?
                    .clone();
                if level.map != sim.map {
                    self.destination = Some(level.map);
                } else {
                    self.editor.variant(sim, &level)?;
                    self.go(Tools, sim);
                    sim.say(format!("{} / CTRL Z to undo", level.id));
                }
            }
            O::Modules(action) => {
                // A rescan can insert a row before the selection, even when
                // the candidate fails. Keep the cursor on the same file.
                let anchor = self.rows.get(self.selected).and_then(|row| match row.op {
                    O::Modules(Module::Toggle(i)) => {
                        self.modules.entries.get(i).map(|e| e.file.clone())
                    }
                    _ => None,
                });
                let next = self.modules.update(action, by);
                // Level rows can appear or disappear before the file list.
                let result = next.map(|lib| self.replace_library(sim, lib));
                self.rows(sim);
                if let Some(file) = anchor
                    && let Some(i) = self.modules.entries.iter().position(|e| e.file == file)
                    && let Some(first) = self
                        .rows
                        .iter()
                        .position(|row| matches!(row.op, O::Modules(Module::Toggle(_))))
                {
                    self.selected = first + i;
                }
                result?;
                let faults = self.modules.faults();
                sim.say(format!(
                    "{} active + stock   /   {faults} blocked",
                    sim.lib.packs.len().saturating_sub(1)
                ));
            }
            O::Form => index(&mut self.editor.form, by, sim.lib.forms.len()),
            O::Grouped => self.editor.grouped = !self.editor.grouped,
            O::Edit(edit) => self.editor.apply(sim, edit, by)?,
            O::Sheet => index(&mut self.editor.sheet, by, crate::props::SHEETS),
            O::ExportLayout | O::ImportLayout => {
                self.editor.exchange(sim, matches!(op, O::ExportLayout))?;
            }
            O::Selection => sim.selected = sim.pointed(12.0),
            O::UndoBuild | O::RedoBuild => self.editor.undo(sim, matches!(op, O::RedoBuild)),
        }
        if avatar != old.avatar || gear != old.gear {
            if avatar.height > old.avatar.height && !sim.space.clear(sim.w.body.feet, avatar.height)
            {
                return Err("Not enough headroom".into());
            }
            if !matches!(op, O::Undo | O::Redo) {
                if self.style_undo.len() >= 64 {
                    self.style_undo.remove(0);
                }
                self.style_undo.push(old);
                self.style_redo.clear();
            }
            sim.w.body.height *= avatar.height / old.avatar.height;
            sim.w.avatar = avatar;
            sim.w.bag.dress(gear);
        }
        Ok(())
    }

    fn replace_library(&mut self, sim: &mut Sim, next: Library) {
        if sim.lib == next {
            return;
        }
        self.scenario = sim
            .lib
            .scenarios
            .get(self.scenario)
            .and_then(|old| next.scenarios.iter().position(|s| s.id == old.id))
            .unwrap_or(0);
        self.editor.form = sim
            .lib
            .forms
            .get(self.editor.form)
            .and_then(|old| next.forms.iter().position(|f| f.id == old.id))
            .unwrap_or(0);
        self.variant = sim
            .lib
            .levels
            .get(self.variant)
            .and_then(|old| next.levels.iter().position(|v| v.id == old.id))
            .unwrap_or(0);
        self.texture = sim
            .lib
            .textures
            .get(self.texture)
            .and_then(|old| next.textures.iter().position(|t| t.id == old.id))
            .unwrap_or(0);
        sim.lib = next;
        sim.invalidate();
    }

    pub fn activate(&mut self, sim: &mut Sim, op: Op, by: i32) {
        self.pending_delete = None;
        if !matches!(op, Op::Clear) {
            self.confirm_clear = false;
        }
        if !matches!(op, Op::Audition | Op::Preference(Choice::Palette)) {
            sim.sound(Cue::Menu, sim.eye(), 0.28, if by > 0 { 1.1 } else { 0.9 });
        }
        // Checkpoints are full-world captures; never restore through a
        // player-authored change. Navigation and rejected edits keep them.
        let (rules, avatar, bag) = (sim.w.rules.clone(), sim.w.avatar, sim.w.bag.clone());
        if let Err(e) = self.change(sim, op, by) {
            eprintln!("{e}");
            sim.say(e);
        }
        if rules != sim.w.rules || avatar != sim.w.avatar || bag != sim.w.bag {
            sim.invalidate();
        }
        self.rows(sim);
    }

    pub fn input(&mut self, sim: &mut Sim, i: &Input, dt: f32) {
        self.open_time += dt;
        if self.page == Mods {
            match self.modules.changed(dt) {
                Ok(true) => {
                    self.activate(sim, Op::Modules(Module::Refresh), 1);
                    return;
                }
                Err(e) => {
                    self.modules.auto = false;
                    self.rows(sim);
                    sim.say(e);
                }
                Ok(false) => (),
            }
        }
        if let Some(n) = self.key {
            if i.key_pressed(Escape) {
                self.key = None;
            } else if let Some(k) = i.pressed_all().iter().find_map(|b| {
                if let Button::Key(k) = b {
                    Some(*k)
                } else {
                    None
                }
            }) {
                if self.profile.settings.bind(n, k) {
                    self.key = None;
                } else {
                    sim.say("Reserved key");
                }
            }
            self.rows(sim);
            return;
        }
        let [dx, dy] = i.cursor_delta;
        let [_, wheel] = i.wheel;
        let u = unit(i.size, self.profile.settings.scale);
        let mouse = i.cursor.map(|[x, y]| (x / u, y / u));
        if self.page == Routes && i.key_pressed(F6) {
            self.activate(sim, Op::Retry, 1);
            return;
        }
        if let Some(t) = &mut self.review {
            if i.key_pressed(Escape) {
                self.review = None;
                return;
            }
            t.input(sim, i, dt);
            return;
        }
        let cfg = &self.profile.settings;
        if self.page == Inspect {
            let left = Button::Mouse(MouseButton::Left);
            if i.key_pressed(Escape)
                || i.key_pressed(Enter)
                || i.key_pressed(cfg.key(Action::Bag))
                || i.pressed(Button::Mouse(MouseButton::Right))
                || (i.pressed(left) && PackUi::back_hit(mouse))
            {
                self.go(Bag, sim);
                return;
            }
            if self.bag.trial_input(sim, &self.profile.looks, i, mouse) {
                self.activate(sim, Op::Store, 1);
                return;
            }
            if i.held(left) && mouse.is_some_and(|(x, _)| x > PANEL) {
                self.turn += dx * 0.012;
            }
            self.turn += (i.axis(KeyD, KeyA) + i.axis(ArrowRight, ArrowLeft)) * dt * 2.0;
            self.turn %= std::f32::consts::TAU;
            let magnify = (i.axis(KeyW, KeyS) + i.axis(ArrowUp, ArrowDown)) * dt;
            self.zoom = (self.zoom + magnify + wheel * 0.1).clamp(0.6, 2.0);
            return;
        }
        if i.key_pressed(Escape) {
            if self.pending_delete.take().is_some() {
                self.rows(sim);
                return;
            }
            self.go(
                if matches!(self.page, Hub | Bag | Tools) {
                    Play
                } else {
                    Hub
                },
                sim,
            );
            return;
        }
        if self.page == Bag {
            if i.key_pressed(cfg.key(Action::Bag)) {
                self.go(Play, sim);
            } else {
                let old = sim.w.bag.clone();
                let inspect = self.bag.input(sim, i, mouse);
                if old != sim.w.bag {
                    sim.invalidate();
                }
                if inspect {
                    self.go(Inspect, sim);
                }
            }
            return;
        }
        let toggle = match self.page {
            Tools => cfg.key(Action::Build),
            Keys => F1,
            Face => F2,
            Gear => F3,
            _ => Escape,
        };
        if i.key_pressed(toggle) {
            self.go(Play, sim);
            return;
        }
        if self.page == Hub && i.key_pressed(Space) {
            self.go(Play, sim);
            return;
        }
        let left = Button::Mouse(MouseButton::Left);
        let right = Button::Mouse(MouseButton::Right);
        let outside = mouse.is_some_and(|(x, _)| x > PANEL);
        if self.page == Tools && outside {
            // Drag the view while paused to aim without walking away from a selection.
            if i.held(right) {
                sim.w.body.yaw = (sim.w.body.yaw + dx * 0.006) % std::f32::consts::TAU;
                sim.w.pitch = (sim.w.pitch - dy * 0.006).clamp(-1.54, 1.54);
            }
            if i.pressed(left) {
                self.activate(
                    sim,
                    if i.mods.shift {
                        Op::Edit(Edit::Place)
                    } else {
                        Op::Selection
                    },
                    1,
                );
                return;
            }
            if wheel != 0.0 {
                self.activate(
                    sim,
                    Op::Edit(if i.mods.shift { Edit::Scale } else { Edit::Yaw }),
                    wheel.signum() as i32,
                );
                return;
            }
        }
        if self.preview(sim).is_some() {
            if outside && i.held(left) {
                self.turn += dx * 0.012;
            }
            self.turn += i.axis(KeyD, KeyA) * dt * 2.0;
            let (min, max, step) = if self.page == Gear {
                (0.6, 2.0, 0.1)
            } else {
                (1.0, 2.5, 0.15)
            };
            let mut delta = if outside { wheel * step } else { 0.0 };
            if i.key_pressed(KeyW) {
                delta += 0.2;
            }
            if i.key_pressed(KeyS) {
                delta -= 0.2;
            }
            self.zoom = (self.zoom + delta).clamp(min, max);
        }
        let ctrl = i.mods.ctrl || i.key(ControlLeft);
        if ctrl && (i.key_pressed(KeyZ) || i.key_pressed(KeyY)) {
            if self.page != Tools && self.preview(sim).is_none() {
                return;
            }
            let op = match (self.page == Tools, i.key_pressed(KeyY)) {
                (true, true) => Op::RedoBuild,
                (true, false) => Op::UndoBuild,
                (false, true) => Op::Redo,
                _ => Op::Undo,
            };
            self.activate(sim, op, 1);
            return;
        }
        let vertical = i.key_pressed(ArrowDown) as i32 - i.key_pressed(ArrowUp) as i32;
        let clicks = i.pressed(left) || i.pressed(right);
        let mut hover = false;
        if let Some((x, y)) = mouse
            && (22.0..PANEL - 16.0).contains(&x)
            && y >= TOP
        {
            let n = ((y - TOP) / ROW) as usize;
            if n < VISIBLE
                && n + self.scroll < self.rows.len()
                && (clicks || dx.abs() + dy.abs() > 0.1)
            {
                self.selected = n + self.scroll;
                hover = true;
            }
        }
        if vertical != 0 {
            index(&mut self.selected, vertical, self.rows.len());
        }
        if wheel != 0.0 && (!outside || self.preview(sim).is_none()) {
            self.selected = (self.selected as i32 - wheel.signum() as i32)
                .clamp(0, self.rows.len().saturating_sub(1) as i32)
                as usize;
        }
        self.scroll = self
            .scroll
            .min(self.selected)
            .max((self.selected + 1).saturating_sub(VISIBLE));
        if self.page == Styles {
            let archive = self.rows.get(self.selected).and_then(|row| match row.op {
                Op::Restore(n) => Some(n),
                _ => None,
            });
            if self.pending_delete.is_some() && self.pending_delete != archive {
                self.pending_delete = None;
                self.rows(sim);
            }
            let click = hover && i.pressed(left);
            if let Some(n) = archive {
                if i.key_pressed(Delete) || (click && i.mods.shift) {
                    self.pending_delete = Some(n);
                    self.rows(sim);
                    return;
                }
                if self.pending_delete == Some(n) {
                    if (i.key_pressed(Enter) || click) && n < self.profile.looks.len() {
                        self.profile.looks.remove(n);
                        self.pending_delete = None;
                        self.selected = self
                            .rows
                            .iter()
                            .position(|r| matches!(r.op, Op::Store))
                            .unwrap_or(0);
                        self.rows(sim);
                        sim.say(format!("Archive {:02} deleted", n + 1));
                    }
                    return;
                }
            }
        }
        let minus = i.key_pressed(ArrowLeft) || (hover && i.pressed(right));
        if (i.key_pressed(Enter) || i.key_pressed(ArrowRight) || minus || (clicks && hover))
            && let Some(op) = self.rows.get(self.selected).map(|r| r.op)
        {
            let op = match op {
                Op::Modules(Module::Toggle(n)) if i.mods.shift => Op::Modules(Module::Move(n)),
                _ => op,
            };
            self.activate(sim, op, if minus { -1 } else { 1 });
        }
    }
}

#[cfg(test)]
#[test]
fn catalogue_commit_tracks_ids_and_fences_captures_only_on_change() {
    use crate::settings::Cmd;
    let mut sim = crate::tests::arena();
    let mut menu = Menu::default();
    let scenario = sim.lib.scenarios[menu.scenario].id.clone();
    let form = sim.lib.forms[menu.editor.form].id.clone();
    sim.tick(Cmd {
        mark: true,
        ..Cmd::default()
    });
    sim.running = true;
    let mut next = sim.lib.clone();
    menu.replace_library(&mut sim, next.clone());
    assert!(sim.running);
    next.scenarios.reverse();
    next.forms.reverse();
    menu.replace_library(&mut sim, next);
    assert!(!sim.running);
    assert_eq!(sim.lib.scenarios[menu.scenario].id, scenario);
    assert_eq!(sim.lib.forms[menu.editor.form].id, form);
    let time = sim.w.time;
    sim.tick(Cmd {
        recall: true,
        ..Cmd::default()
    });
    assert!(sim.w.time >= time);
}

#[cfg(test)]
#[test]
fn wardrobe_is_scrollable_and_keeps_complete_looks() {
    use crate::api::{Base, Belt, Outfit};
    let mut sim = crate::tests::arena();
    let mut menu = Menu::default();
    menu.go(Wear, &mut sim);
    let original = sim.w.look();
    let saved = ron::ser::to_string(&original).unwrap();
    assert_eq!(
        ron::from_str::<Look>(&saved).unwrap().avatar.outfit,
        Outfit::default()
    );
    assert!(ron::from_str::<Outfit>("(base:Unknown)").is_err());
    for n in 0..menu.rows.len() {
        menu.selected = n;
        menu.rows(&sim);
        assert!((menu.scroll..menu.scroll + VISIBLE).contains(&n));
    }
    use Op as O;
    for op in [O::Base, O::Base, O::Shorts, O::Shoes, O::Belt, O::LegFinish] {
        menu.activate(&mut sim, op, 1);
    }
    let changed = sim.w.look();
    let outfit = changed.avatar.outfit;
    assert!(outfit.shorts && outfit.shoes);
    assert_eq!(outfit.base, Base::Sweater);
    assert_eq!(outfit.belt, Belt::Utility);
    menu.go(Styles, &mut sim);
    menu.activate(&mut sim, Op::Store, 1);
    menu.activate(&mut sim, Op::Undo, 1);
    assert_ne!(sim.w.look(), changed);
    menu.activate(&mut sim, Op::Restore(0), 1);
    assert_eq!(sim.w.look(), changed);
}

#[cfg(test)]
#[test]
fn full_lookbook_needs_confirmation_before_reusing_space() {
    let mut sim = crate::tests::arena();
    let mut menu = Menu::default();
    let current = sim.w.look();
    let mut saved = current;
    for _ in 0..12 {
        saved.gear.shell = saved.gear.shell.wrapping_add(1) & 0xffffff;
        menu.profile.looks.push(saved);
    }
    menu.go(Styles, &mut sim);
    let mut expected = menu.profile.looks.clone();
    assert!(menu.change(&mut sim, Op::Store, 1).is_err());
    menu.selected = menu
        .rows
        .iter()
        .position(|r| matches!(r.op, Op::Restore(4)))
        .unwrap();
    let mut press = |menu: &mut Menu, k| {
        let mut i = Input::default();
        i.press(Button::Key(k));
        menu.input(&mut sim, &i, 0.01);
    };
    press(&mut menu, Delete);
    press(&mut menu, Escape);
    assert_eq!(menu.page, Styles);
    assert_eq!(menu.profile.looks, expected);
    press(&mut menu, Delete);
    assert_eq!(menu.profile.looks, expected);
    press(&mut menu, Enter);
    expected.remove(4);
    assert_eq!(menu.profile.looks, expected);
    assert_eq!(sim.w.look(), current);
    menu.activate(&mut sim, Op::Store, 1);
    expected.push(current);
    assert_eq!(menu.profile.looks, expected);
}
