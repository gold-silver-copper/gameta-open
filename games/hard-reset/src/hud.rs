use crate::api::Kind;
use crate::arcade::{power, rhythm};
use crate::menu::{self, Menu, PANEL, Page, ROW, TOP, VISIBLE};
use crate::settings::{Action, Cmd, Mode};
use crate::sim::Sim;
use gpu::{Paint, Rect, rgb};
use surf::body::basis;

pub const DARK: u32 = 0x0c151c;
pub const ASH: u32 = 0x24343d;
pub const INK: u32 = 0xf3efdd;
pub const MUTED: u32 = 0xa4b5bd;
pub const MINT: u32 = 0x70f4cb;
pub const GOLD: u32 = 0xffb767;
const CORAL: u32 = 0xff6444;

pub struct Canvas {
    pub w: f32,
    pub h: f32,
    s: f32,
    font: f32,
    paint: Paint,
    palette: [u32; 4],
}

impl Canvas {
    fn new(size: [u32; 2], scale: f32) -> Self {
        let [w, h] = size.map(|n| n as f32);
        let s = menu::unit(size, scale);
        Self {
            w: w / s,
            h: h / s,
            s,
            font: 1.0 + (scale - 1.0).max(0.0) * 0.48,
            palette: [DARK, MINT, GOLD, INK],
            paint: Paint::new(Rect::new(0.0, 0.0, w, h), 2.0 * s),
        }
    }
    fn color(&self, color: u32) -> u32 {
        let [dark, accent, highlight, ink] = self.palette;
        match color {
            DARK => dark,
            MINT => accent,
            GOLD => highlight,
            INK => ink,
            _ => color,
        }
    }
    pub fn text(&mut self, x: f32, y: f32, label: &str, scale: f32, ink: u32) {
        self.paint.text_styled(
            (x * self.s, y * self.s),
            label,
            self.s * scale * self.font,
            rgb(self.color(ink)),
            0.0,
        );
    }
    fn width(&self, text: &str, scale: f32) -> f32 {
        self.paint
            .measure_styled(text, self.s * scale * self.font, 0.0)
            .0
            / self.s
    }
    pub fn fit(&mut self, x: f32, y: f32, width: f32, label: &str, scale: f32, ink: u32) {
        let factor = (width / self.width(label, scale).max(1.0)).min(1.0);
        self.text(x, y, label, scale * factor, ink);
    }
    fn right(&mut self, x: f32, y: f32, label: &str, scale: f32, ink: u32) {
        self.text(x - self.width(label, scale), y, label, scale, ink);
    }
    fn center(&mut self, y: f32, label: &str, scale: f32, ink: u32) {
        self.text(
            (self.w - self.width(label, scale)) * 0.5,
            y,
            label,
            scale,
            ink,
        );
    }
    pub fn boxed(&mut self, x: f32, y: f32, w: f32, h: f32, color: u32, opacity: f32) {
        self.paint.rect(
            Rect::new(x * self.s, y * self.s, w * self.s, h * self.s),
            rgb(self.color(color)).with_alpha(opacity),
        );
    }
    #[allow(clippy::too_many_arguments)]
    pub fn round(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: u32, opacity: f32) {
        self.paint.round_rect(
            Rect::new(x * self.s, y * self.s, w * self.s, h * self.s),
            radius * self.s,
            rgb(self.color(color)).with_alpha(opacity),
        );
    }
    fn segment(&mut self, a: (f32, f32), b: (f32, f32), thickness: f32, color: u32) {
        self.paint.line(
            (a.0 * self.s, a.1 * self.s),
            (b.0 * self.s, b.1 * self.s),
            self.s * thickness,
            rgb(self.color(color)),
        );
    }
    fn banner(&mut self, y: f32, text: &str, color: u32) {
        let w = self.width(text, 1.78) + 34.0;
        self.round((self.w - w) * 0.5, y, w, 34.0, 6.0, DARK, 0.91);
        self.center(y + 8.0, text, 1.78, color);
    }
    fn cross(&mut self, sim: &Sim) {
        let b = sim.w.body;
        let (x, y) = (self.w * 0.5, self.h * 0.5);
        let gap = 6.0 + b.kick * 6.0 - b.focus * 3.0;
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            let a = (x + dx * gap, y + dy * gap);
            let z = (x + dx * (gap + 5.0), y + dy * (gap + 5.0));
            self.segment(a, z, 3.2, DARK);
            self.segment(a, z, 1.62, INK);
            if sim.linked > 0.12 {
                let (u, v) = (dx + dy, dx - dy);
                self.segment(
                    (x + u * 8.0, y + v * 8.0),
                    (x + u * 14.0, y + v * 14.0),
                    2.32,
                    MINT,
                );
            }
        }
        self.paint
            .disc((x * self.s, y * self.s), 1.6 * self.s, rgb(self.color(INK)));
    }
    fn play(&mut self, sim: &Sim, menu: &Menu, cmd: Cmd) {
        let w = &sim.w;
        let cfg = &menu.profile.settings;
        let (right, bottom) = (self.w - 26.0, self.h - 26.0);
        if w.hurt > 116 && w.hurt <= 150 {
            let a = (w.hurt - 116) as f32 / 34.0;
            let red = rgb(CORAL).with_alpha(a * 0.58);
            let clear = red.with_alpha(0.0);
            for (y, colors) in [
                (0.0, [red, red, clear, clear]),
                (self.h - 124.0, [clear, clear, red, red]),
            ] {
                self.paint.rect_grad(
                    Rect::new(0.0, y * self.s, self.w * self.s, 124.0 * self.s),
                    colors,
                );
            }
        }
        self.cross(sim);
        let x = 26.0;
        let y = bottom - 77.0;
        self.round(x, y, 233.0, 77.0, 9.0, DARK, 0.82);
        self.text(
            x + 14.0,
            y + 12.0,
            &format!("{:05.1}", w.speed()),
            3.18,
            INK,
        );
        self.text(x + 114.0, y + 24.0, "M/S", 1.56, MUTED);
        let speed = w.body.vel;
        let (f, r) = basis(w.body.yaw + sim.head);
        let (dx, dz) = (speed.dot(r), speed.dot(f));
        let mag = 18.0 / w.speed().max(8.0);
        let end = (x + 196.0 + dx * mag, y + 29.0 - dz * mag);
        self.segment((x + 196.0, y + 29.0), end, 2.2, MINT);
        self.paint.disc(
            (end.0 * self.s, end.1 * self.s),
            2.65 * self.s,
            rgb(self.color(MINT)),
        );
        let bar = if w.sync < 0.32 { CORAL } else { MINT };
        self.boxed(x + 15.0, y + 54.0, 201.0, 5.0, ASH, 1.0);
        self.boxed(x + 15.0, y + 54.0, 201.0 * w.sync, 5.0, bar, 1.0);
        self.boxed(
            x + 15.0,
            y + 64.0,
            201.0 * (1.0 - (w.dash as f32 / 105.0).min(1.0)),
            2.0,
            GOLD,
            1.0,
        );
        if w.rules.mode != Mode::Movement {
            self.round(right - 225.0, y + 15.0, 225.0, 62.0, 9.0, DARK, 0.82);
            let g = w.bag.gear();
            let name = sim.lib.chord(g).map_or("Pulse", |ch| ch.id.as_str());
            let scale = 2.49 * (148.0 / self.width(name, 2.49).max(1.0)).min(1.0);
            self.text(right - 209.0, y + 24.0, name, scale, INK);
            self.right(
                right - 18.0,
                y + 27.0,
                &format!("0{}", w.bag.slot + 1),
                2.0,
                g.glow,
            );
            for slot in 0..3 {
                let color = w.bag.dock(slot).map_or(ASH, |i| i.color());
                self.boxed(
                    right - 209.0 + slot as f32 * 66.0,
                    y + 59.0,
                    60.0,
                    4.0,
                    color,
                    if slot == w.bag.slot { 1.0 } else { 0.34 },
                );
            }
        }
        if !w.bots.is_empty() {
            self.round(x, 23.0, 243.0, 49.0, 7.0, DARK, 0.79);
            self.text(x + 14.0, 35.0, &format!("{:06}", w.points), 2.45, INK);
            let label = if w.rules.mode == Mode::Relay {
                format!("{} / {}", w.resets % w.rules.goal, w.rules.goal)
            } else {
                format!("{} RESET", w.resets)
            };
            self.right(x + 227.0, 39.0, &label, 1.58, MINT);
            if w.combo > 0 {
                self.round(x, 77.0, 116.0, 33.0, 6.0, DARK, 0.8);
                self.text(x + 12.0, 84.0, &format!("LINK x{}", w.chain), 1.88, GOLD);
                self.boxed(x, 110.0, 116.0 * w.combo as f32 / 390.0, 2.0, GOLD, 1.0);
            }
        }
        if w.float > 0 || w.prism > 0 {
            self.banner(
                80.0,
                &format!(
                    "LIFT {}s   /   PRISM {}s",
                    w.float.div_ceil(100),
                    w.prism.div_ceil(100)
                ),
                GOLD,
            );
        }
        if sim.running || w.rules.mode == Mode::Movement {
            self.banner(
                25.0,
                &format!(
                    "{}   /   {:.2} s   /   {}   /   {:.1} m/s",
                    sim.lines.name(),
                    sim.elapsed as f32 * 0.01,
                    sim.route.status(),
                    sim.route.top
                ),
                MINT,
            );
        }
        if sim.mover.surf.is_some() {
            self.banner(bottom - 116.0, "SURF", GOLD);
        }
        if cfg.input {
            let mut key_x = x;
            for (key, active) in [
                (Action::Forward, cmd.fwd > 0.0),
                (Action::Left, cmd.side < 0.0),
                (Action::Back, cmd.fwd < 0.0),
                (Action::Right, cmd.side > 0.0),
                (Action::Jump, cmd.jump),
                (Action::Duck, cmd.crouch),
            ] {
                let label = cfg.label(key);
                let width = self.width(&label, 1.54) + 19.0;
                self.round(
                    key_x,
                    y - 40.0,
                    width,
                    30.0,
                    4.0,
                    if active { MINT } else { DARK },
                    0.92,
                );
                self.text(
                    key_x + 9.0,
                    y - 33.0,
                    &label,
                    1.54,
                    if active { DARK } else { MUTED },
                );
                key_x += width + 4.0;
            }
        }
        let prompt = if sim.held.is_some() {
            Some(format!(
                "{}  Release   /   LMB  Throw   /   Wheel  Reach",
                cfg.label(Action::Use)
            ))
        } else if sim.floor_item().is_some() {
            Some(format!("{}  Recover item", cfg.label(Action::Use)))
        } else {
            sim.pointed(3.1)
                .and_then(|id| w.props.iter().find(|p| p.id == id))
                .map(|p| {
                    let action = match p.kind {
                        Kind::Loose | Kind::Breakable => "Carry",
                        Kind::Lift(_) => "Ride",
                        Kind::Switch(_) => "Toggle",
                        Kind::Fixed => "Edit",
                        _ if p.active => "Close",
                        _ => "Open",
                    };
                    let key = cfg.label(if matches!(p.kind, Kind::Fixed) {
                        Action::Build
                    } else {
                        Action::Use
                    });
                    format!("{key}  {action}   /   {}", p.name)
                })
        };
        if let Some(label) = prompt {
            self.banner(self.h * 0.59, &label, INK);
        }
        if sim.map == crate::maps::Map::Resort {
            let key = cfg.label(Action::Ski);
            if w.rules.skis {
                self.banner(
                    bottom - 41.0,
                    &format!(
                        "SKI   /   {} {} Carve   {} Brake   {key} Walk",
                        cfg.label(Action::Left),
                        cfg.label(Action::Right),
                        cfg.label(Action::Back)
                    ),
                    MINT,
                );
            } else if sim.step_count < 850 {
                self.banner(
                    bottom - 41.0,
                    &format!("{key} Skis   /   LMB Pulse   /   ESC Menu"),
                    INK,
                );
            }
        } else if sim.step_count < 850 {
            self.banner(
                bottom - 41.0,
                &format!(
                    "LMB Pulse   {} Dash   {} Hop   ESC Menu",
                    cfg.label(Action::Dash),
                    cfg.label(Action::Jump)
                ),
                INK,
            );
        }
    }
    fn menu(&mut self, sim: &Sim, menu: &Menu) {
        let panel = PANEL;
        self.boxed(
            0.0,
            0.0,
            self.w,
            self.h,
            DARK,
            if menu.preview(sim).is_some() || menu.page == Page::Tools {
                0.0
            } else {
                0.26
            },
        );
        self.boxed(0.0, 0.0, panel, self.h, DARK, 0.96);
        let line = (menu.open_time * 7.0).min(1.0);
        self.boxed(panel - 2.0, 0.0, 2.0, self.h * line, MINT, 0.71);
        self.text(
            36.0,
            26.0,
            &format!("HR   /   {}", sim.map.label()),
            1.75,
            MINT,
        );
        self.text(35.0, 56.0, menu.page.title(), 5.17, INK);
        self.boxed(36.0, 122.0, 363.0 * line, 2.0, ASH, 1.0);
        for (n, row) in menu.rows.iter().enumerate().skip(menu.scroll).take(VISIBLE) {
            let top = TOP + (n - menu.scroll) as f32 * ROW;
            let active = menu.selected == n;
            if active {
                self.round(25.0, top, panel - 54.0, ROW - 2.0, 6.0, MINT, 1.0);
            }
            let label = row.name.chars().take(25).collect::<String>();
            self.text(
                39.0,
                top + 8.0,
                &label,
                1.88,
                if active { DARK } else { INK },
            );
            let mut value = row.value.clone();
            let max = (340.0 - self.width(&label, 1.88)).max(28.0);
            while !value.is_empty() && self.width(&value, 1.72) > max {
                value.pop();
            }
            self.right(
                panel - 46.0,
                top + 9.0,
                &value,
                1.72,
                if active { DARK } else { MUTED },
            );
            if let Some(tint) = row.color {
                self.round(259.0, top + 8.0, 20.0, 19.0, 4.0, tint, 1.0);
            }
        }
        if menu.rows.len() > VISIBLE {
            let step = ROW * VISIBLE as f32 / menu.rows.len() as f32;
            self.boxed(
                panel - 18.0,
                TOP + step * menu.scroll as f32,
                3.0,
                step * VISIBLE as f32,
                MINT,
                0.8,
            );
        }
        self.text(
            36.0,
            648.0,
            "LMB / RMB   + / -      ARROWS   Navigate",
            1.51,
            MUTED,
        );
        self.text(36.0, 676.0, "ENTER   Select        ESC   Back", 1.51, INK);
        let cfg = &menu.profile.settings;
        let mut card = |title: &str, lines: &[String]| {
            let w = if menu.page == Page::Mods {
                596.0
            } else {
                426.0
            };
            let h = 64.0 + 27.0 * lines.len() as f32;
            let x = self.w - w - 30.0;
            let y = self.h - h - 31.0;
            self.round(x, y, w, h, 10.0, DARK, 0.87);
            self.text(x + 20.0, y + 16.0, title, 2.14, MINT);
            for (i, l) in lines.iter().enumerate() {
                let scale = 1.61 * ((w - 40.0) / self.width(l, 1.61).max(1.0)).min(1.0);
                self.text(x + 20.0, y + 51.0 + 27.0 * i as f32, l, scale, INK);
            }
        };
        match menu.page {
            Page::Hub => card(
                "SIGNAL   /   LIVE",
                &[
                    "Hold LMB to pulse. Dodge glowing motes.".into(),
                    "Reset in midair for double points.".into(),
                    format!(
                        "{} dash   /   {} carry   /   1-3 voices",
                        cfg.label(Action::Dash),
                        cfg.label(Action::Use)
                    ),
                ],
            ),
            Page::Travel => card(
                "TRAVEL   /   FIVE MAPS",
                &[
                    "Choose a map or local stop below.".into(),
                    "Your look and equipment travel.".into(),
                    "Drops and routes stay on their map.".into(),
                ],
            ),
            Page::World => card(
                "SAME MAP   /   NEW RULES",
                &[
                    "Sandbox: open play with carriers".into(),
                    "Movement: routes and speed".into(),
                    "Freeplay: quiet persistent space".into(),
                    "Relay: clear circuits to raise tempo".into(),
                    "Creative: quiet world + edit marker".into(),
                ],
            ),
            Page::Gear => {
                if let Some(ch) = sim.lib.chord(sim.w.bag.gear()) {
                    let g = sim.w.bag.gear();
                    card(
                        &ch.id,
                        &[
                            ch.effect.text().into(),
                            format!(
                                "{:.1} Hz   /   {:.2} strength   /   fits",
                                100.0 / rhythm(g, ch) as f32,
                                power(g, ch)
                            ),
                            if ch.is_fallback(g) {
                                "Voice offline / using shape fallback".into()
                            } else {
                                "Drag to turn   /   Scroll to zoom".into()
                            },
                        ],
                    );
                }
            }
            Page::Keys => card(
                "MOUSE + SYSTEM",
                &[
                    "LMB Pulse   RMB Focus   Wheel Voice".into(),
                    "1-3 Docks    F2 Body    F3 Pulse lab".into(),
                    "F5 Save   F9 Load    F10 Clean HUD".into(),
                    "Arrows look   /   Select row to rebind".into(),
                ],
            ),
            Page::Routes => {
                let gates = match (sim.route.start, sim.route.finish) {
                    (Some(a), Some(b)) => format!(
                        "{:.1} m between gates   /   {}",
                        a.distance(b),
                        sim.route.status()
                    ),
                    _ => sim.route.status(),
                };
                card(
                    &format!("{}   /   {}", sim.map.label(), sim.lines.name()),
                    &[
                        gates,
                        "Select a slot, then Race or Replay.".into(),
                        "Switching stops the current run.".into(),
                        format!(
                            "{} twice: set gates on a free line",
                            cfg.label(Action::Route)
                        ),
                        "Gate setup is practice. F6 starts a PB run.".into(),
                        "First timed finish replaces practice.".into(),
                        format!(
                            "{:.1} min available for this line",
                            sim.lines.capacity() as f32 / 1200.0
                        ),
                        format!(
                            "{} mark   {} recall   {} rewind",
                            cfg.label(Action::Mark),
                            cfg.label(Action::Recall),
                            cfg.label(Action::Reverse)
                        ),
                    ],
                );
            }
            Page::Settings
                if menu.rows.get(menu.selected).is_some_and(|r| {
                    matches!(
                        r.op,
                        menu::Op::Music
                            | menu::Op::MusicRate
                            | menu::Op::MusicVolume
                            | menu::Op::Audition
                            | menu::Op::Preference(
                                crate::content::Choice::Palette | crate::content::Choice::Score
                            )
                    )
                }) =>
            {
                let mut lines = vec![
                    "Simulation keeps music silent.".into(),
                    "Select Atmosphere or Extreme to listen.".into(),
                    "Audition cycles and plays game sounds.".into(),
                ];
                if let Some(s) = menu.modules.score(&sim.lib) {
                    lines.push(format!("{}   /   {:+} semitones", s.id, s.transpose));
                    lines.push(format!(
                        "Rate {:.2}x   /   Organ {:.0}%   Drums {:.0}%",
                        s.rate,
                        s.organ * 100.0,
                        s.drums * 100.0
                    ));
                }
                if let Some(p) = menu.modules.palette(&sim.lib) {
                    lines.push(format!("{}   /   {} custom cues", p.id, p.cues.len()));
                } else {
                    lines.push("Try Modules > Install example".into());
                }
                card("SOUND   /   MIX", &lines);
            }
            Page::Mods
                if menu.rows.get(menu.selected).is_some_and(|r| {
                    matches!(r.op, menu::Op::Variant | menu::Op::ApplyVariant)
                }) =>
            {
                if let Some(v) = sim.lib.levels.get(menu.variant) {
                    card(
                        &v.id,
                        &[
                            format!("workshop/{}/layout-{:02}.ron", v.map.id(), v.slot),
                            "Travel first, then choose Replace layout.".into(),
                            "Replaces props and lights on this base map.".into(),
                            "F5 backs up the current map to its manual slot.".into(),
                            "CTRL Z in Workshop undoes the import.".into(),
                        ],
                    );
                }
            }
            Page::Mods => {
                let mut lines = Vec::new();
                if menu.modules.rejected {
                    lines.push("RELOAD HELD   /   previous catalogue still live".into());
                    lines.push("Rows show proposed order, not live state.".into());
                }
                let entry = menu.rows.get(menu.selected).and_then(|row| match row.op {
                    menu::Op::Modules(crate::content::Action::Toggle(n)) => {
                        menu.modules.entries.get(n)
                    }
                    _ => None,
                });
                if let Some(e) = entry {
                    lines.push(format!(
                        "mods/{}",
                        e.file.chars().take(48).collect::<String>()
                    ));
                    if menu.modules.rejected {
                        lines.push(menu.modules.live_status(e));
                    }
                    if let Some(reason) = &e.error {
                        let mut chars = reason.chars().filter(|c| !c.is_control()).take(220);
                        while let Some(first) = chars.next() {
                            lines.push(
                                std::iter::once(first)
                                    .chain(chars.by_ref().take(43))
                                    .collect(),
                            );
                        }
                    }
                    if !e.requires.is_empty() {
                        lines.push(format!(
                            "Needs: {}",
                            e.requires.join(", ").chars().take(58).collect::<String>()
                        ));
                    }
                } else {
                    lines.push("Install Orbit for Moonwalk + Perihelion.".into());
                    lines.push("Live reload watches mods/*.ron on this page.".into());
                    lines.push("B > Export layout > Register export adds a level.".into());
                }
                lines.push("ENTER   Toggle     SHIFT + LEFT / RIGHT   Move".into());
                lines.push("Left number: priority   /   Right: load order".into());
                lines.push("Dependencies first. Blocked files are skipped".into());
                lines.push("on toggle, move or startup. Reload is atomic.".into());
                let title = entry
                    .map(|e| e.id.as_str())
                    .filter(|id| !id.is_empty())
                    .unwrap_or("MODULES   /   RON");
                card(title, &lines);
            }
            Page::Tools => {
                if menu.rows.get(menu.selected).is_some_and(|row| {
                    matches!(
                        row.op,
                        menu::Op::Sheet
                            | menu::Op::ExportLayout
                            | menu::Op::ImportLayout
                            | menu::Op::Register
                    )
                }) {
                    card(
                        "WORKSHOP   /   SHARE",
                        &[
                            format!("workshop/{}/{}", sim.map.id(), menu.editor.sheet_name()),
                            "Export never replaces an existing file.".into(),
                            "Import replaces props and lights.".into(),
                            "Register links an export in Modules.".into(),
                            "CTRL Z undoes an import.".into(),
                        ],
                    );
                }
                if menu
                    .rows
                    .get(menu.selected)
                    .is_some_and(|r| matches!(r.op, menu::Op::Paint | menu::Op::Texture))
                    && let Some(t) = sim.lib.textures.get(menu.texture)
                {
                    card(
                        &t.id,
                        &[
                            format!("{:?} / {} cells on top", t.mat, t.cells),
                            "Select a newly placed Workshop form.".into(),
                            "Replaces its finish and trim. CTRL Z undoes.".into(),
                        ],
                    );
                }
                self.cross(sim);
                self.round(self.w - 410.0, 22.0, 386.0, 108.0, 8.0, DARK, 0.84);
                for (n, text) in [
                    "RMB drag: aim    LMB: select center",
                    "SHIFT LMB: place at center",
                    "Wheel turn   /   SHIFT wheel scale",
                    "CTRL Z / Y    Undo / redo",
                ]
                .into_iter()
                .enumerate()
                {
                    self.text(self.w - 395.0, 31.0 + n as f32 * 23.0, text, 1.69, INK);
                }
            }
            Page::Face | Page::Wear | Page::Styles => {
                if menu.page == Page::Styles {
                    self.right(
                        self.w - 30.0,
                        self.h - 73.0,
                        "Archive: DEL or Shift+click   /   Enter confirms   /   ESC cancels",
                        1.56,
                        GOLD,
                    );
                }
                self.right(
                    self.w - 30.0,
                    self.h - 42.0,
                    "Drag to turn   /   Scroll to zoom   /   CTRL Z / Y",
                    1.72,
                    INK,
                );
            }
            _ => {}
        }
    }
}

pub fn paint(size: [u32; 2], sim: &Sim, menu: &Menu, cmd: Cmd) -> Paint {
    let mut c = Canvas::new(size, menu.profile.settings.scale);
    if let Some(t) = menu.modules.theme(&sim.lib) {
        c.palette = [t.panel, t.accent, t.highlight, t.text];
    }
    if let Some(review) = menu.review {
        let t = review.ticks;
        let end = sim.route.best as f32;
        let mode = if review.paused { "PAUSED" } else { "PLAY" };
        c.banner(
            24.0,
            &format!(
                "{}  /  {}  /  {}  {:.2}x  /  {:.2}s  of  {}",
                sim.lines.name(),
                review.mode(),
                mode,
                review.rate,
                t * 0.01,
                sim.route.status()
            ),
            MINT,
        );
        if let Some(b) = sim.route.pose(t) {
            let keys = sim
                .route
                .controls
                .get(sim.route.frame(t) as usize)
                .map_or_else(|| "Inputs not recorded".into(), |v| v.label());
            c.banner(
                65.0,
                &format!(
                    "{:.1} m/s   /   Y {:+.1}   /   {}",
                    b.vel.x.hypot(b.vel.z),
                    b.vel.y,
                    keys
                ),
                INK,
            );
        }
        let y = c.h * 0.95;
        c.boxed(0.0, y - 91.0, c.w, c.h - y + 91.0, DARK, 0.89);
        let camera = if review.free.is_some() {
            "V leave free view    RMB look    WASD fly    Q E height    Shift fast    ESC back"
        } else {
            "F POV / orbit    V free    RMB drag or A D turn    Q E tilt    W S zoom    ESC back"
        };
        c.center(y - 77.0, camera, 1.62, INK);
        c.center(
            y - 48.0,
            "P pause    Space restart    Up/Down speed    Left/Right, wheel or drag to scrub",
            1.62,
            MUTED,
        );
        let width = c.w * 0.88;
        let done = width * (t / end.max(1.0)).clamp(0.0, 1.0);
        let x = c.w * 0.06;
        c.round(x, y, width, 5.0, 2.5, ASH, 1.0);
        c.boxed(x, y, done, 5.0, MINT, 1.0);
        c.round(x + done - 5.0, y - 6.0, 10.0, 17.0, 4.0, GOLD, 1.0);
    } else {
        match menu.page {
            Page::Play if !menu.profile.settings.hud => return c.paint,
            Page::Play => c.play(sim, menu, cmd),
            Page::Bag => menu.bag.draw(&mut c, sim),
            Page::Inspect => menu
                .bag
                .inspection(&mut c, sim, menu.zoom, &menu.profile.looks),
            _ => c.menu(sim, menu),
        }
    }
    if sim.notice_time > 0.0 {
        let msg = sim.notice.chars().take(80).collect::<String>();
        c.banner(c.h * 0.2, &msg, GOLD);
    }
    c.paint
}
