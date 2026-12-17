use crate::api::Gear;
use crate::arcade::{power, rhythm};
use crate::content::Look;
use crate::hud::{ASH, Canvas, DARK, GOLD, INK, MINT, MUTED};
use crate::items::{Bag, Bin, Cargo, Item, Place};
use crate::menu::PANEL;
use crate::sim::Sim;
use window::{Button, Input, KeyCode::*, MouseButton};

const CELL: f32 = 48.0;
const ACTION_X: f32 = 857.0;
const ACTION_Y: f32 = 401.0;
const DESIGN_Y: f32 = 407.0;
const VOICE_Y: f32 = 451.0;
const KEEP_Y: f32 = 495.0;

fn litres(ml: u32) -> String {
    format!("{}.{:02}", ml / 1000, ml % 1000 / 10)
}

fn usage(bag: &Bag, bin: Bin) -> String {
    format!(
        "{} / {} L",
        litres(bag.used_ml(bin)),
        litres(bin.capacity_ml())
    )
}

#[derive(Clone, Copy)]
struct Grid(Bin, f32, f32, &'static str);

#[cfg(test)]
#[test]
fn inspect_button_is_read_only_for_every_kind() {
    let mut sim = crate::tests::arena();
    let before = sim.w.bag.clone();
    let mut input = Input::default();
    input.press(Button::Mouse(MouseButton::Left));
    for item in &before.items {
        let mut ui = PackUi {
            selected: Some(item.id),
            ..PackUi::default()
        };
        assert!(ui.input(&mut sim, &input, Some((ACTION_X + 10.0, ACTION_Y + 120.0))));
        assert_eq!(ui.inspect(&sim), Some(*item));
        assert_eq!(sim.w.bag, before);
    }
}

#[cfg(test)]
#[test]
fn inspection_returns_to_the_same_selection_without_touching_gear() {
    use crate::api::Preview;
    use crate::menu::{Menu, Page};
    let mut sim = crate::tests::arena();
    let mut menu = Menu::default();
    menu.go(Page::Bag, &mut sim);
    let inventory = sim.w.bag.clone();
    for &item in &inventory.items {
        menu.bag.selected = Some(item.id);
        let mut input = Input::default();
        input.press(Button::Key(Enter));
        menu.input(&mut sim, &input, 0.1);
        let Some(Preview::Item {
            item: shown,
            turn,
            zoom,
        }) = menu.preview(&sim)
        else {
            panic!("expected item inspection");
        };
        assert_eq!(shown, item);
        let mut adjust = Input::default();
        adjust.press(Button::Key(KeyD));
        adjust.press(Button::Key(KeyW));
        menu.input(&mut sim, &adjust, 0.1);
        assert!(menu.turn > turn && menu.zoom > zoom);
        let mut back = Input::default();
        back.press(Button::Key(Escape));
        menu.input(&mut sim, &back, 0.1);
        assert_eq!(menu.page, Page::Bag);
        assert_eq!(menu.bag.inspect(&sim), Some(item));
        assert_eq!(sim.w.bag, inventory);
    }
}

#[derive(Default)]
pub struct PackUi {
    selected: Option<u32>,
    drag: Option<(u32, u8, u8)>,
    rotate: bool,
    mouse: Option<(f32, f32)>,
    context: bool,
    trial: Option<Gear>,
}

impl PackUi {
    pub fn new(b: &Bag) -> Self {
        Self {
            selected: b.dock(b.slot).map(|i| i.id),
            ..Self::default()
        }
    }
    fn grids(&self, b: &Bag) -> impl Iterator<Item = Grid> {
        let case = b
            .items
            .iter()
            .find(|i| i.cargo == Cargo::Case && b.carried(**i));
        let grids = [
            Grid(Bin::Pack, 54.0, 160.0, "PACK"),
            Grid(Bin::Pocket, 484.0, 160.0, "POCKET"),
            Grid(Bin::Quick(0), 54.0, 534.0, "01"),
            Grid(Bin::Quick(1), 222.0, 534.0, "02"),
            Grid(Bin::Quick(2), 390.0, 534.0, "03"),
        ];
        grids
            .into_iter()
            .chain(case.map(|i| Grid(Bin::Case(i.id), 580.0, 388.0, "IN CASE")))
    }
    fn cell(&self, b: &Bag) -> Option<(Bin, u8, u8)> {
        let (x, y) = self.mouse?;
        self.grids(b).find_map(|Grid(bin, l, t, _)| {
            let (w, h) = bin.size();
            let u = ((x - l) / CELL).floor();
            let v = ((y - t) / CELL).floor();
            (u >= 0.0 && v >= 0.0 && u < w as f32 && v < h as f32)
                .then_some((bin, u as u8, v as u8))
        })
    }
    fn actions(it: Item) -> impl Iterator<Item = (u8, &'static str, f32)> {
        let primary = match it.cargo {
            Cargo::Pulse(_) => "Equip     E",
            Cargo::Case => "Storage   E",
            _ => "Use       E",
        };
        [primary, "Rotate    R", "Drop      G", "Inspect 3D    ENTER"]
            .into_iter()
            .enumerate()
            .map(|(n, title)| (n as u8, title, ACTION_Y + n as f32 * 39.0))
    }
    fn action(&self, it: Item) -> Option<u8> {
        let (x, y) = self.mouse?;
        if !(ACTION_X..ACTION_X + 253.0).contains(&x) {
            return None;
        }
        Self::actions(it).find_map(|(n, _, top)| (top..top + 35.0).contains(&y).then_some(n))
    }
    pub fn inspect(&self, sim: &Sim) -> Option<Item> {
        self.selected
            .and_then(|id| sim.w.bag.get(id))
            .filter(|i| sim.w.bag.carried(*i))
    }
    pub fn reset_trial(&mut self) {
        self.trial = None;
    }

    // Only this copy goes to the model renderer and Lookbook. Physical
    // identity, condition, grid placement and equipped gear stay in Bag.
    pub fn preview(&self, sim: &Sim) -> Option<Item> {
        let mut item = self.inspect(sim)?;
        if let Some(g) = self.trial
            && matches!(item.cargo, Cargo::Pulse(_))
        {
            item.cargo = Cargo::Pulse(g);
        }
        Some(item)
    }

    pub fn trial_input(
        &mut self,
        sim: &Sim,
        looks: &[Look],
        i: &Input,
        mouse: Option<(f32, f32)>,
    ) -> bool {
        let Some(Cargo::Pulse(original)) = self.inspect(sim).map(|it| it.cargo) else {
            return false;
        };
        let click = |top: f32, right: bool| {
            i.pressed(Button::Mouse(MouseButton::Left))
                && mouse.is_some_and(|(x, y)| {
                    (36.0..PANEL - 36.0).contains(&x)
                        && (top..top + 38.0).contains(&y)
                        && (x >= PANEL * 0.5) == right
                })
        };
        let mut gear = self.trial.unwrap_or(original);
        let prev = i.key_pressed(KeyQ) || click(DESIGN_Y, false);
        let back = i.key_pressed(KeyZ) || click(VOICE_Y, false);
        if i.key_pressed(KeyR) || click(KEEP_Y, false) {
            self.reset_trial();
        } else if prev || i.key_pressed(KeyE) || click(DESIGN_Y, true) {
            let mut designs: Vec<_> = std::iter::once(original)
                .chain(
                    sim.lib
                        .equipment
                        .iter()
                        .map(|e| e.gear)
                        .filter(|g| *g != original),
                )
                .collect();
            // Pack designs were validated at load time. A carried or archived
            // design can outlive a disabled voice; don't offer its fallback.
            let bag = &sim.w.bag;
            let carried = bag.items.iter().filter_map(|item| match item.cargo {
                Cargo::Pulse(g) if bag.carried(*item) => Some(g),
                _ => None,
            });
            for g in looks.iter().map(|l| l.gear).chain(carried) {
                if sim.lib.chord(g).is_some_and(|c| !c.is_fallback(g)) && !designs.contains(&g) {
                    designs.push(g);
                }
            }
            crate::items::cycle(&designs, &mut gear, if prev { -1 } else { 1 });
            self.trial = Some(gear);
        } else if back || i.key_pressed(KeyX) || click(VOICE_Y, true) {
            sim.lib.voice(&mut gear, if back { -1 } else { 1 });
            self.trial = Some(gear);
        } else if i.key_pressed(KeyF) || click(KEEP_Y, true) {
            return true;
        }
        false
    }

    pub fn input(&mut self, sim: &mut Sim, i: &Input, mouse: Option<(f32, f32)>) -> bool {
        self.mouse = mouse;
        let left = Button::Mouse(MouseButton::Left);
        let right = Button::Mouse(MouseButton::Right);
        let clicked = i.pressed(left);
        let cell = self.cell(&sim.w.bag);
        if (clicked || i.pressed(right))
            && let Some((b, x, y)) = cell
        {
            self.context = i.pressed(right);
            if let Some(it) = sim.w.bag.items.iter().find(|it| it.covers(b, x, y)) {
                self.selected = Some(it.id);
                if clicked && let Place::Grid(_, u, v) = it.place {
                    self.drag = Some((it.id, x - u, y - v));
                    self.rotate = false;
                }
            }
        }
        if self.drag.is_none() && (i.key_pressed(ArrowDown) || i.key_pressed(ArrowUp)) {
            let ids: Vec<_> = sim
                .w
                .bag
                .items
                .iter()
                .filter(|it| sim.w.bag.carried(**it))
                .map(|it| it.id)
                .collect();
            let mut id = self.selected.unwrap_or(0);
            crate::items::cycle(&ids, &mut id, if i.key_pressed(ArrowDown) { 1 } else { -1 });
            self.selected = Some(id);
        }
        if let Some((id, u, v)) = self.drag {
            if i.key_pressed(KeyR) {
                self.rotate = !self.rotate;
            }
            if !i.held(left) {
                self.drag = None;
                if let Some((bin, x, y)) = cell {
                    let at = if matches!(bin, Bin::Quick(_)) {
                        Place::Grid(bin, 0, 0)
                    } else if self.rotate {
                        Place::Grid(bin, x.saturating_sub(v), y.saturating_sub(u))
                    } else {
                        Place::Grid(bin, x.saturating_sub(u), y.saturating_sub(v))
                    };
                    if let Some(it) = sim.w.bag.get(id)
                        && sim.w.bag.over_capacity(it, bin)
                    {
                        let free = bin.capacity_ml().saturating_sub(sim.w.bag.used_ml(bin));
                        sim.say(format!(
                            "Volume limit   /   {} L needed   /   {} L free",
                            litres(it.volume_ml()),
                            litres(free)
                        ));
                    } else if !sim.w.bag.transfer(id, at, self.rotate) {
                        sim.say("Blocked   /   Check fit and active dock");
                    }
                }
            }
            return false;
        }
        let Some(it) = self.inspect(sim) else {
            return false;
        };
        let action = if clicked { self.action(it) } else { None };
        if i.key_pressed(Enter) || i.key_pressed(KeyI) || action == Some(3) {
            return true;
        }
        if i.key_pressed(KeyR) || action == Some(1) {
            if !sim.w.bag.transfer(it.id, it.place, true) {
                sim.say("No room to rotate");
            }
        } else if i.key_pressed(KeyG) || action == Some(2) {
            if sim.drop_item(it.id) {
                self.selected = None;
                sim.say("Dropped");
            } else {
                sim.say("Keep one pulse docked or move near the ground");
            }
        } else if let Some(slot) = [Digit1, Digit2, Digit3]
            .into_iter()
            .position(|k| i.key_pressed(k))
        {
            let dest = Place::Grid(Bin::Quick(slot as u8), 0, 0);
            if sim.w.bag.transfer(it.id, dest, it.rotated) {
                sim.w.bag.slot = slot as u8;
            } else {
                sim.say("Dock accepts pulses only");
            }
        } else if i.key_pressed(KeyE) || action == Some(0) {
            match it.cargo {
                Cargo::Pulse(_) => {
                    if let Some(Bin::Quick(n)) = it.bin() {
                        sim.w.bag.slot = n;
                    } else if !sim.w.bag.transfer(
                        it.id,
                        Place::Grid(Bin::Quick(sim.w.bag.slot), 0, 0),
                        it.rotated,
                    ) {
                        sim.say("Cannot exchange; make room in pack");
                        return false;
                    }
                    sim.say("Dock active");
                }
                Cargo::Case => sim.say("Drag items into IN CASE"),
                _ => sim.consume(it.id),
            }
        }
        false
    }

    pub fn back_hit(mouse: Option<(f32, f32)>) -> bool {
        mouse.is_some_and(|(x, y)| (36.0..PANEL - 36.0).contains(&x) && (566.0..612.0).contains(&y))
    }

    pub fn inspection(&self, c: &mut Canvas, sim: &Sim, zoom: f32, looks: &[Look]) {
        let Some(it) = self.preview(sim) else { return };
        let original = self.inspect(sim) == Some(it);
        let x = 36.0;
        let width = PANEL - 72.0;
        c.boxed(0.0, 0.0, PANEL, c.h, DARK, 0.96);
        c.boxed(PANEL - 2.0, 0.0, 2.0, c.h, it.color(), 0.78);
        let mode = if original { "OBJECT" } else { "PREVIEW ONLY" };
        c.text(
            x,
            23.0,
            &format!("CARRY   /   {mode} {:03}", it.id),
            1.8,
            if original { MINT } else { GOLD },
        );
        c.text(x, 57.0, it.name(), 4.6, INK);
        let detail = if matches!(it.cargo, Cargo::Pulse(_)) {
            "Try designs here without equipping"
        } else {
            it.detail()
        };
        c.fit(x, 111.0, width, detail, 1.72, MUTED);
        let Some(bin) = it.bin() else { return };
        let location = match bin {
            Bin::Pocket => "Pocket".into(),
            Bin::Pack => "Pack".into(),
            Bin::Quick(n) => format!("Dock {}", n + 1),
            Bin::Case(id) => format!("Case {id:03}"),
        };
        let (w, h) = it.size();
        for (i, (label, value)) in [
            ("Location", location),
            ("Space used", usage(&sim.w.bag, bin)),
            ("Stack", it.count.to_string()),
            ("Volume", format!("{} L", litres(it.volume_ml()))),
            (
                if original { "Mass" } else { "Preview mass" },
                format!("{:.2} kg", it.kg()),
            ),
            ("Footprint", format!("{w} x {h}")),
            ("Condition", format!("{:.0}%", it.condition * 100.0)),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 145.0 + 25.0 * i as f32;
            c.text(x, y, label, 1.72, MUTED);
            c.fit(x + 160.0, y, width - 160.0, &value, 1.76, INK);
        }
        c.boxed(x, 321.0, width, 4.0, ASH, 1.0);
        c.boxed(x, 321.0, width * it.condition, 4.0, it.color(), 1.0);
        match it.cargo {
            Cargo::Pulse(g) => {
                if let Some(ch) = sim.lib.chord(g) {
                    c.fit(
                        x,
                        340.0,
                        width,
                        &format!(
                            "{:?}  /  {:.1} Hz  /  {:.2} strength",
                            g.mat,
                            100.0 / rhythm(g, ch) as f32,
                            power(g, ch)
                        ),
                        1.62,
                        INK,
                    );
                    c.fit(x, 369.0, width - 88.0, ch.effect.text(), 1.58, MUTED);
                    for (n, color) in [g.shell, g.accent, g.glow].into_iter().enumerate() {
                        c.round(
                            PANEL - 115.0 + n as f32 * 27.0,
                            369.0,
                            22.0,
                            16.0,
                            3.0,
                            color,
                            1.0,
                        );
                    }
                    let design = if original {
                        "Original".into()
                    } else if let Some(e) = sim.lib.equipment.iter().find(|e| e.gear == g) {
                        e.id.clone()
                    } else if let Some(i) = looks.iter().position(|l| l.gear == g) {
                        format!("Archive {:02}", i + 1)
                    } else if let Some(source) = sim
                        .w
                        .bag
                        .items
                        .iter()
                        .find(|it| it.cargo == Cargo::Pulse(g) && sim.w.bag.carried(**it))
                    {
                        format!("Device {:03}", source.id)
                    } else {
                        "Custom".into()
                    };
                    let voice = if ch.is_fallback(g) {
                        "Offline / fallback"
                    } else {
                        &ch.id
                    };
                    for (y, prev, label, next) in [
                        (DESIGN_Y, "Q <", format!("Design / {design}"), "> E"),
                        (VOICE_Y, "Z <", format!("Voice / {voice}"), "> X"),
                    ] {
                        c.round(x, y, width, 38.0, 5.0, ASH, 1.0);
                        c.text(x + 10.0, y + 10.0, prev, 1.66, MINT);
                        c.fit(x + 57.0, y + 10.0, width - 110.0, &label, 1.6, INK);
                        c.text(PANEL - 82.0, y + 10.0, next, 1.66, MINT);
                    }
                    let saved = looks
                        .iter()
                        .position(|l| l.avatar == sim.w.avatar && l.gear == g);
                    let label = saved.map_or_else(
                        || "F  Favorite look".into(),
                        |n| format!("Kept / {:02}", n + 1),
                    );
                    let half = width * 0.5;
                    c.round(x, KEEP_Y, half - 2.0, 38.0, 5.0, ASH, 1.0);
                    c.text(x + 12.0, KEEP_Y + 10.0, "R  Original", 1.65, INK);
                    c.round(x + half + 2.0, KEEP_Y, half - 2.0, 38.0, 5.0, GOLD, 1.0);
                    c.fit(
                        x + half + 12.0,
                        KEEP_Y + 10.0,
                        half - 20.0,
                        &label,
                        1.65,
                        DARK,
                    );
                }
            }
            Cargo::Case => {
                let inside = Bin::Case(it.id);
                let contents = sim.w.bag.items.iter().filter(|i| i.bin() == Some(inside));
                let mass = contents.clone().map(|i| i.kg()).sum::<f32>() + it.kg();
                c.text(x, 367.0, "INSIDE CASE", 1.72, MUTED);
                c.fit(x, 406.0, width, &usage(&sim.w.bag, inside), 2.5, MINT);
                c.fit(
                    x,
                    450.0,
                    width,
                    &format!("{} stacks   /   {mass:.2} kg loaded", contents.count()),
                    1.8,
                    GOLD,
                );
            }
            _ => c.text(x, 414.0, "Consumable   /   E in bag to use", 1.62, GOLD),
        }
        c.round(x, 566.0, PANEL - 72.0, 46.0, 6.0, MINT, 1.0);
        c.text(x + 16.0, 579.0, "<   Back to bag       ESC", 2.0, DARK);
        c.text(x, 644.0, "Drag / A D     Turn", 1.77, INK);
        c.text(
            x,
            675.0,
            &format!("Wheel / W S    Zoom   {zoom:.1}x"),
            1.77,
            INK,
        );
    }

    fn tile(c: &mut Canvas, sim: &Sim, it: Item, x: f32, y: f32, picked: bool) {
        let (cols, rows) = it.size();
        let w = cols as f32 * CELL - 5.0;
        let h = rows as f32 * CELL - 5.0;
        let tint = it.color();
        c.round(x, y, w, h, 5.0, tint, if picked { 0.93 } else { 0.24 });
        c.boxed(x + 3.0, y + 6.0, 2.0, h - 12.0, tint, 1.0);
        let ink = if picked { DARK } else { INK };
        let title = match it.cargo {
            Cargo::Pulse(g) => sim.lib.chord(g).map_or("Pulse", |c| c.id.as_str()),
            _ => it.name(),
        };
        if cols > 1 {
            c.text(x + 12.0, y + 9.0, title, 1.85, ink);
            c.text(
                x + 12.0,
                y + h - 17.0,
                &format!("ID {:03}", it.id),
                1.23,
                ink,
            );
        } else {
            c.text(
                x + 12.0,
                y + 5.0,
                &title.chars().take(1).collect::<String>(),
                2.1,
                ink,
            );
            if it.count > 1 {
                c.text(x + 20.0, y + 25.0, &format!("x{}", it.count), 1.48, ink);
            }
        }
    }
    pub fn draw(&self, c: &mut Canvas, sim: &Sim) {
        let bag = &sim.w.bag;
        c.boxed(0.0, 0.0, c.w, c.h, DARK, 0.94);
        c.text(54.0, 33.0, "CARRY", 6.1, INK);
        let mass: f32 = bag
            .items
            .iter()
            .filter(|it| bag.carried(**it))
            .map(|it| it.kg())
            .sum();
        c.text(
            287.0,
            62.0,
            &format!("{mass:.2} KG   /   PERSONAL STORAGE"),
            1.88,
            MINT,
        );
        for Grid(b, x, y, title) in self.grids(bag) {
            let active = b == Bin::Quick(bag.slot);
            if matches!(b, Bin::Quick(_)) {
                c.text(x, y - 26.0, title, 1.74, if active { MINT } else { MUTED });
            } else {
                let width = f32::from(b.size().0) * CELL - 5.0;
                let used = bag.used_ml(b);
                let cap = b.capacity_ml();
                let blocked = self
                    .drag
                    .and_then(|(id, ..)| bag.get(id))
                    .is_some_and(|it| bag.over_capacity(it, b));
                let ink = if blocked || used >= cap { GOLD } else { MINT };
                c.fit(
                    x,
                    y - 29.0,
                    width,
                    &format!("{title}   {}", usage(bag, b)),
                    1.71,
                    ink,
                );
                c.boxed(x, y - 8.0, width, 3.0, ASH, 1.0);
                c.boxed(
                    x,
                    y - 8.0,
                    width * used.min(cap) as f32 / cap as f32,
                    3.0,
                    ink,
                    1.0,
                );
            }
            if active {
                c.text(x + 38.0, y - 26.0, "ACTIVE", 1.55, MINT);
            }
            let (w, h) = b.size();
            for u in 0..w {
                for v in 0..h {
                    let hover = self.cell(bag) == Some((b, u, v));
                    c.round(
                        x + u as f32 * CELL,
                        y + v as f32 * CELL,
                        CELL - 4.0,
                        CELL - 4.0,
                        5.0,
                        if hover { MINT } else { ASH },
                        if hover { 0.46 } else { 0.83 },
                    );
                }
            }
            for it in &bag.items {
                if let Place::Grid(bin, u, v) = it.place
                    && bin == b
                {
                    Self::tile(
                        c,
                        sim,
                        *it,
                        x + u as f32 * CELL,
                        y + v as f32 * CELL,
                        self.selected == Some(it.id),
                    );
                }
            }
        }
        c.round(826.0, 114.0, 312.0, 517.0, 14.0, ASH, 0.88);
        let x = ACTION_X;
        if let Some(it) = self.inspect(sim) {
            c.text(
                x,
                139.0,
                if self.context { "ACTIONS" } else { "SELECTED" },
                1.65,
                it.color(),
            );
            c.text(x, 176.0, it.name(), 4.36, INK);
            c.text(x, 234.0, it.detail(), 1.57, INK);
            let (w, h) = it.size();
            c.text(
                x,
                268.0,
                &format!(
                    "{:.2} kg   /   {w} x {h}   /   {:.0}%",
                    it.kg(),
                    100.0 * it.condition
                ),
                1.76,
                MUTED,
            );
            if let Cargo::Pulse(g) = it.cargo
                && let Some(ch) = sim.lib.chord(g)
            {
                c.text(x, 306.0, &format!("{}  /  {:?}", ch.id, g.mat), 1.8, g.glow);
                let rate = |g, ch| power(g, ch) * 100.0 / rhythm(g, ch) as f32;
                let active = bag.gear();
                let before = sim.lib.chord(active).map_or(0.0, |ch| rate(active, ch));
                let score = rate(g, ch);
                c.text(
                    x,
                    341.0,
                    &format!("{score:.2}/s  {:+.2} vs active", score - before),
                    1.56,
                    INK,
                );
            }
            c.text(
                x,
                370.0,
                &format!("Volume   {} L", litres(it.volume_ml())),
                1.62,
                MINT,
            );
            for (j, title, y) in Self::actions(it) {
                let hover = self.action(it) == Some(j);
                c.round(
                    x,
                    y,
                    253.0,
                    35.0,
                    5.0,
                    if hover { MINT } else { DARK },
                    0.91,
                );
                c.text(
                    x + 12.0,
                    y + 9.0,
                    title,
                    1.7,
                    if hover { DARK } else { INK },
                );
            }
            if matches!(it.cargo, Cargo::Pulse(_)) {
                c.text(x, 584.0, "1 / 2 / 3   Swap to dock", 1.68, GOLD);
            }
        } else {
            c.text(x, 150.0, "Pick an item", 2.1, INK);
        }
        c.text(
            54.0,
            672.0,
            "DRAG  Transfer    R  Rotate    E  Equip / use    ENTER  Inspect    ESC  Return",
            1.76,
            MUTED,
        );
        if let Some((id, u, v)) = self.drag
            && let Some(mut it) = bag.get(id)
            && let Some((x, y)) = self.mouse
        {
            it.rotated ^= self.rotate;
            let (a, b) = if self.rotate { (v, u) } else { (u, v) };
            Self::tile(
                c,
                sim,
                it,
                x - a as f32 * CELL - 20.0,
                y - b as f32 * CELL - 20.0,
                true,
            );
        }
    }
}

#[cfg(test)]
#[test]
fn stored_device_trials_only_write_a_favorite() {
    use crate::api::Preview;
    use crate::menu::{Menu, Page};
    use crate::save::Profile;
    let mut sim = crate::tests::arena();
    let mut menu = Menu::default();
    let before = sim.w.bag.clone();
    let stored = before
        .items
        .iter()
        .find(|it| it.bin() == Some(Bin::Pack) && matches!(it.cargo, Cargo::Pulse(_)))
        .copied()
        .unwrap();
    let key = |menu: &mut Menu, sim: &mut Sim, k| {
        let mut i = Input::default();
        i.press(Button::Key(k));
        menu.input(sim, &i, 0.01);
    };
    menu.go(Page::Bag, &mut sim);
    menu.bag.selected = Some(stored.id);
    key(&mut menu, &mut sim, Enter);
    key(&mut menu, &mut sim, KeyE);
    let Some(Preview::Item { item, .. }) = menu.preview(&sim) else {
        panic!("Expected an inspection preview");
    };
    assert_eq!(item.id, stored.id);
    assert_ne!(item.cargo, stored.cargo);
    key(&mut menu, &mut sim, KeyX);
    let trial = menu.bag.preview(&sim).unwrap();
    assert_ne!(trial.cargo, item.cargo);
    key(&mut menu, &mut sim, KeyF);
    key(&mut menu, &mut sim, KeyF);
    let text = ron::ser::to_string(&menu.profile).unwrap();
    let profile: Profile = ron::from_str(&text).unwrap();
    assert_eq!(profile.looks.len(), 1);
    assert_eq!(Cargo::Pulse(profile.looks[0].gear), trial.cargo);
    assert_eq!(profile.looks[0].avatar, sim.w.avatar);
    key(&mut menu, &mut sim, Escape);
    assert_eq!(menu.page, Page::Bag);
    assert_eq!(menu.bag.preview(&sim), Some(stored));
    assert_eq!(sim.w.bag, before);
}
