//! Physical keys are translated only at the boundary. Callers use the original
//! key as an action name, so changing a binding cannot change a menu shortcut.
use glam::{Vec2, vec2};
use gpu::{Paint, Rect, rgb};
use std::path::Path;
use window::{Button, Input, KeyCode, KeyCode::*, MouseButton, keys};

const ROWS: usize = 9;
const ACTIONS: [(KeyCode, &str); ROWS * 2] = [
    (Space, "FLAP / LAUNCH"),
    (KeyF, "FLARE / CREEP"),
    (KeyA, "YAW / TURN L"),
    (KeyD, "YAW / TURN R"),
    (KeyW, "NOSE DOWN / WALK"),
    (KeyS, "NOSE UP / BACK"),
    (ShiftLeft, "TUCK"),
    (KeyQ, "BANK LEFT"),
    (KeyE, "BANK RIGHT"),
    (Comma, "HOP"),
    (Period, "CALL"),
    (ArrowLeft, "LOOK LEFT"),
    (ArrowRight, "LOOK RIGHT"),
    (ArrowUp, "LOOK UP"),
    (ArrowDown, "LOOK DOWN"),
    (KeyX, "CENTER GAZE"),
    (KeyV, "EYE VIEW"),
    (KeyC, "CYCLE CAMERA"),
];
// Store actions, not device IDs. Keyboard-only builds retain pad preferences.
const PAD: [(KeyCode, &str); 8] = [
    (Space, "RB"),
    (KeyF, "LB"),
    (ShiftLeft, "WEST"),
    (Period, "NORTH"),
    (ArrowUp, "D-UP"),
    (ArrowDown, "D-DOWN"),
    (ArrowLeft, "D-LEFT"),
    (ArrowRight, "D-RIGHT"),
];
#[cfg(feature = "pads")]
const BUTTONS: [window::gilrs::Button; PAD.len()] = {
    use window::gilrs::Button as B;
    [
        B::RightTrigger,
        B::LeftTrigger,
        B::West,
        B::North,
        B::DPadUp,
        B::DPadDown,
        B::DPadLeft,
        B::DPadRight,
    ]
};

// Row label, minimum, maximum, step, default. Only whole percentages and switches.
const OPTIONS: [(&str, u8, u8, u8, u8); 7] = [
    ("LOOK SPEED", 25, 200, 25, 100),
    ("INVERT LOOK X", 0, 1, 1, 0),
    ("INVERT LOOK Y", 0, 1, 1, 0),
    ("LOW MOTION", 0, 1, 1, 0),
    ("HUD SIZE", 80, 150, 10, 100),
    ("HIGH CONTRAST", 0, 1, 1, 0),
    ("MASTER VOLUME", 0, 100, 10, 100),
];

const GRAPHICS: usize = OPTIONS.len();
const RESET: usize = GRAPHICS + 1;
const REMEMBER: usize = RESET + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Graphics {
    Full,
    Balanced,
    Economy,
}

#[derive(Debug, PartialEq)]
struct Profile {
    graphics: Graphics,
    keys: [KeyCode; ACTIONS.len()],
    pad: [KeyCode; PAD.len()],
    values: [u8; OPTIONS.len()],
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            graphics: Graphics::Balanced,
            keys: ACTIONS.map(|a| a.0),
            pad: PAD.map(|a| a.0),
            values: OPTIONS.map(|o| o.4),
        }
    }
}

fn allowed(key: KeyCode) -> bool {
    ACTIONS.iter().any(|a| a.0 == key)
        || matches!(
            key,
            ShiftRight
                | ControlLeft
                | ControlRight
                | Home
                | End
                | Insert
                | Delete
                | PageUp
                | PageDown
                | Semicolon
                | Quote
                | Slash
                | Backslash
                | Backquote
                | Digit0
                | Digit8
                | Digit9
                | KeyU
                | KeyZ
        )
        || keys::name(key).is_some_and(|n| n.starts_with("Numpad"))
}

impl Profile {
    fn binding(&self, action: KeyCode) -> KeyCode {
        ACTIONS
            .iter()
            .zip(&self.keys)
            .find(|(a, _)| a.0 == action)
            .map_or(action, |a| *a.1)
    }
    fn check(&self, index: usize, key: KeyCode) -> Result<(), &'static str> {
        if !allowed(key) {
            return Err("RESERVED KEY / TRY ANOTHER");
        }
        if self
            .keys
            .iter()
            .enumerate()
            .any(|(i, &k)| i != index && k == key)
        {
            return Err("ALREADY BOUND / TRY ANOTHER");
        }
        Ok(())
    }
    fn text(&self) -> String {
        let mut text = String::from("wingwild-settings 1");
        for v in self.values {
            text.push(' ');
            text.push_str(&v.to_string());
        }
        for key in self.keys {
            text.push(' ');
            text.push_str(keys::name(key).unwrap_or("invalid"));
        }
        if self.pad != PAD.map(|a| a.0) {
            text.push_str(" pad");
            for action in self.pad {
                text.push(' ');
                text.push_str(keys::name(action).unwrap_or("invalid"));
            }
        }
        text.push_str(match self.graphics {
            Graphics::Full => " full",
            Graphics::Balanced => "",
            Graphics::Economy => " economy",
        });
        text.push_str(" end\n");
        text
    }
    fn parse(text: &str) -> Option<Self> {
        let mut words = text
            .strip_prefix("wingwild-settings 1 ")?
            .split_whitespace();
        let mut p = Self::default();
        for (v, (_, min, max, step, _)) in p.values.iter_mut().zip(OPTIONS) {
            *v = words.next()?.parse().ok()?;
            if !(min..=max).contains(v) || !(*v - min).is_multiple_of(step) {
                return None;
            }
        }
        // Check the final permutation, not intermediate assignments during a swap.
        for key in &mut p.keys {
            *key = keys::by_name(words.next()?)?;
        }
        for (i, key) in p.keys.into_iter().enumerate() {
            p.check(i, key).ok()?;
        }
        let mut end = words.next()?;
        if end == "pad" {
            for slot in &mut p.pad {
                *slot = keys::by_name(words.next()?)?;
            }
            for (i, action) in p.pad.into_iter().enumerate() {
                if !ACTIONS.iter().any(|a| a.0 == action)
                    || p.pad.iter().position(|&k| k == action) != Some(i)
                {
                    return None;
                }
            }
            end = words.next()?;
        }
        p.graphics = match end {
            "end" => Graphics::Balanced,
            "full" if words.next()? == "end" => Graphics::Full,
            "economy" if words.next()? == "end" => Graphics::Economy,
            _ => return None,
        };
        words.next().is_none().then_some(p)
    }
    fn read(path: &Path) -> Result<Option<Self>, &'static str> {
        match path.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Ok(m) if m.is_file() && m.len() <= 1024 => (),
            _ => return Err("SETTINGS FILE NOT SAFE / LEFT UNCHANGED"),
        }
        let text = window::data::read_known(path).map_err(|_| "CANNOT READ SETTINGS")?;
        text.map(|s| Self::parse(&s).ok_or("INVALID SETTINGS / FILE LEFT UNCHANGED"))
            .transpose()
    }
    fn remember(&self) -> Result<(), &'static str> {
        let dir = window::data_dir("wingwild").ok_or("NO LOCAL DATA FOLDER")?;
        let path = dir.join("settings.txt");
        Self::read(&path)?;
        window::data::write_whole(&path, self.text().as_bytes()).map_err(|_| "SAVE FAILED")
    }
}

#[derive(Default)]
pub(crate) struct Settings {
    profile: Profile,
    open: bool,
    page: usize,
    row: usize,
    capture: Option<usize>,
    note: &'static str,
    blocked: Vec<Button>,
    hop: bool,
    beat: bool,
    steer: Vec2,
    gaze: Vec2,
    #[cfg(feature = "pads")]
    pad: Option<window::PadId>,
}

impl Settings {
    /// Call once inside window::launch, never when replacing an outing.
    pub(crate) fn load() -> Self {
        let mut s = Self::default();
        if let Some(dir) = window::data_dir("wingwild") {
            match Profile::read(&dir.join("settings.txt")) {
                Ok(Some(p)) => s.profile = p,
                Ok(None) => (),
                Err(e) => s.note = e,
            }
        }
        s
    }
    pub(crate) fn graphics(&self) -> Graphics {
        self.profile.graphics
    }
    fn rows(&self) -> usize {
        if self.page == 0 { REMEMBER + 1 } else { ROWS }
    }
    pub(crate) fn low_motion(&self) -> bool {
        let [_, _, _, low, ..] = self.profile.values;
        low != 0
    }
    pub(crate) fn hud_scale(&self) -> f32 {
        let [.., size, _, _] = self.profile.values;
        f32::from(size) / 100.
    }
    pub(crate) fn contrast(&self) -> bool {
        let [.., contrast, _] = self.profile.values;
        contrast != 0
    }
    pub(crate) fn volume(&self) -> f32 {
        let [.., volume] = self.profile.values;
        f32::from(volume) / 100.
    }
    pub(crate) fn label(&self, action: KeyCode) -> String {
        let key = self.profile.binding(action);
        let mut label: String = match key {
            ArrowLeft => "LEFT".into(),
            ArrowRight => "RIGHT".into(),
            ArrowUp => "UP".into(),
            ArrowDown => "DOWN".into(),
            _ => keys::label(key)
                .replace("Numpad", "Pad ")
                .to_ascii_uppercase(),
        };
        if cfg!(feature = "pads")
            && let Some(i) = self.profile.pad.iter().position(|&k| k == action)
            && let Some(&(_, name)) = PAD.get(i)
        {
            label.push_str(" / ");
            label.push_str(name);
        }
        label
    }
    /// Add to the persistent mouse offset. Stick travel is a rate, not pixels.
    pub(crate) fn look(&self, delta: [f32; 2], dt: f32) -> Vec2 {
        let [speed, x, y, ..] = self.profile.values;
        let sign = |invert| if invert == 0 { 1. } else { -1. };
        (self.gaze * (2.4 * dt) - Vec2::from_array(delta) * 0.003)
            * vec2(sign(x), sign(y))
            * (f32::from(speed) / 100.)
    }
    #[cfg(feature = "pads")]
    fn sample(&mut self, input: &Input) {
        self.steer = Vec2::ZERO;
        self.gaze = Vec2::ZERO;
        let Some(p) = input.pads.first() else {
            self.pad = None;
            return;
        };
        let clean = |v: f32| if v.is_finite() { v.clamp(-1., 1.) } else { 0. };
        let [x, y] = p.left.map(clean);
        let [rx, ry] = p.right.map(clean);
        if self.pad != Some(p.id) {
            self.pad = None;
            let down = |b: &Button| matches!(b, Button::Pad(id, _) if *id == p.id);
            if [x, y, rx, ry].into_iter().all(|a| a == 0.)
                && !input.held_all().any(down)
                && !input.pressed_all().iter().any(down)
            {
                self.pad = Some(p.id);
            }
            return;
        }
        self.steer = vec2(x, -y);
        self.gaze = vec2(-rx, ry);
    }
    fn pad_button(&self, key: KeyCode) -> Option<Button> {
        #[cfg(feature = "pads")]
        {
            use window::gilrs::Button as B;
            Some(Button::Pad(
                self.pad?,
                match key {
                    F2 => B::Start,
                    Enter => B::South,
                    Escape => B::East,
                    _ => *BUTTONS.get(self.profile.pad.iter().position(|&k| k == key)?)?,
                },
            ))
        }
        #[cfg(not(feature = "pads"))]
        {
            let _ = key;
            None
        }
    }
    /// Arrows and D-pad always navigate in their physical direction.
    /// Glances on other keys or buttons remain additional shortcuts.
    pub(crate) fn nav(&self, input: &Input, key: KeyCode) -> bool {
        if !input.focused {
            return false;
        }
        let pressed = |b| input.pressed(b) && !self.blocked.contains(&b);
        let directions = [ArrowUp, ArrowDown, ArrowLeft, ArrowRight];
        if !directions.contains(&key) {
            return pressed(Button::Key(key)) || self.pad_button(key).is_some_and(pressed);
        }
        let bound = self.profile.binding(key);
        let key_hit = pressed(Button::Key(key))
            || (!directions.contains(&bound) && pressed(Button::Key(bound)));
        #[cfg(feature = "pads")]
        if !key_hit
            && let Some(id) = self.pad
        {
            return PAD
                .iter()
                .zip(BUTTONS)
                .zip(self.profile.pad)
                .any(|((default, b), action)| {
                    let direction = if directions.contains(&default.0) {
                        default.0
                    } else {
                        action
                    };
                    direction == key && pressed(Button::Pad(id, b))
                });
        }
        key_hit
    }
    pub(crate) fn tap(&self, input: &Input, action: KeyCode) -> bool {
        let key = Button::Key(self.profile.binding(action));
        input.focused
            && !self.open
            && ((!self.blocked.contains(&key) && input.pressed(key))
                || (action != Escape
                    && self
                        .pad_button(action)
                        .is_some_and(|b| !self.blocked.contains(&b) && input.pressed(b))))
    }
    pub(crate) fn held(&self, input: &Input, action: KeyCode) -> bool {
        let active = |b| input.held(b) && !self.blocked.contains(&b);
        input.focused
            && !self.open
            && (active(Button::Key(self.profile.binding(action)))
                || self.pad_button(action).is_some_and(active)
                || (action == Space && active(Button::Mouse(MouseButton::Left))))
    }
    pub(crate) fn axis(&self, input: &Input, plus: KeyCode, minus: KeyCode) -> f32 {
        let keyboard = f32::from(self.held(input, plus)) - f32::from(self.held(input, minus));
        let stick = match (plus, minus) {
            (KeyD, KeyA) => self.steer.x,
            (KeyS, KeyW) => self.steer.y,
            _ => 0.,
        };
        if input.focused && !self.open {
            (keyboard + stick).clamp(-1., 1.)
        } else {
            0.
        }
    }
    /// Only live frames contribute edges. A frame may have zero physics steps.
    pub(crate) fn queue_flight(&mut self, input: &Input) {
        self.hop |= self.tap(input, Comma);
        self.beat |= self.tap(input, Space);
    }
    pub(crate) fn take_hop(&mut self) -> bool {
        std::mem::take(&mut self.hop)
    }
    pub(crate) fn flap(&mut self, input: &Input) -> bool {
        std::mem::take(&mut self.beat) || self.held(input, Space)
    }
    /// On either side of a modal transition, reset, load or loss of focus.
    pub(crate) fn release(&mut self, input: &Input) {
        self.hop = false;
        self.beat = false;
        self.blocked.clear();
        self.blocked.extend(input.held_all().copied());
        self.steer = Vec2::ZERO;
        self.gaze = Vec2::ZERO;
        #[cfg(feature = "pads")]
        {
            self.pad = None;
        }
    }
    /// Keep fresh keyboard chords (including the launch key) on the resume
    /// frame, but never use the click that dismissed a menu as a wingbeat.
    pub(crate) fn resume(&mut self, input: &Input) {
        // An analog stick has no fresh press edge. Require neutral again
        // if either was deflected while the opening screen was up.
        #[cfg(feature = "pads")]
        if self.steer != Vec2::ZERO || self.gaze != Vec2::ZERO {
            self.steer = Vec2::ZERO;
            self.gaze = Vec2::ZERO;
            self.pad = None;
        }
        self.blocked.clear();
        self.blocked.extend(
            input
                .held_all()
                .copied()
                .filter(|b| !input.pressed(*b) || *b == Button::Mouse(MouseButton::Left)),
        );
    }
    pub(crate) fn open(&self) -> bool {
        self.open
    }
    /// First call in Game::frame. True consumes this frame, including close.
    pub(crate) fn frame(&mut self, input: &Input) -> bool {
        if !input.focused {
            self.release(input);
            self.capture = None;
            return self.open;
        }
        self.blocked
            .retain(|b| input.held(*b) && !input.pressed(*b));
        #[cfg(feature = "pads")]
        self.sample(input);
        if self.nav(input, F2) {
            self.open = !self.open;
            self.capture = None;
            self.release(input);
            return true;
        }
        if !self.open {
            return false;
        }
        let rows = self.rows();
        let layout = Layout::new(input.size.map(|v| v as f32), rows);
        let click = input
            .clicks
            .iter()
            .find(|c| c.down && c.button == MouseButton::Left)
            .and_then(|c| c.at);
        let hit = |r: Rect| click.is_some_and(|[x, y]| r.contains((x, y)));
        if self.nav(input, Escape) || hit(layout.back()) {
            self.open = self.capture.take().is_some();
            self.note = "";
            self.release(input);
        } else if let Some(index) = self.capture {
            for button in input.pressed_all() {
                #[cfg(feature = "pads")]
                if let Button::Pad(id, b) = *button
                    && self.pad == Some(id)
                {
                    let Some(slot) = BUTTONS.iter().position(|&v| v == b) else {
                        self.note = "RESERVED BUTTON / TRY ANOTHER";
                        break;
                    };
                    if let Some(&(action, _)) = ACTIONS.get(index) {
                        let bindings = &mut self.profile.pad;
                        if let Some(old) = bindings.iter().position(|&k| k == action) {
                            bindings.swap(old, slot);
                        } else if let Some(target) = bindings.get_mut(slot) {
                            *target = action;
                        }
                        self.capture = None;
                        self.note = "PAD SET";
                    }
                    break;
                }
                if let Button::Key(key) = *button {
                    if let Err(e) = self.profile.check(index, key) {
                        self.note = e;
                    } else if let Some(slot) = self.profile.keys.get_mut(index) {
                        *slot = key;
                        self.capture = None;
                        self.note = "KEY SET";
                    }
                    break;
                }
            }
        } else if let Some(tab) = (0..3).find(|&i| hit(layout.tab(i))) {
            self.select(tab, 0);
        } else if input.key_pressed(Tab) {
            self.select((self.page + 1) % 3, 0);
        } else if let Some(row) = (0..rows).find(|&i| hit(layout.line(i))) {
            self.select(self.page, row);
            self.change(hit(layout.minus(row)));
        } else if self.nav(input, ArrowUp) || self.nav(input, ArrowDown) {
            let step = if self.nav(input, ArrowUp) {
                rows - 1
            } else {
                1
            };
            self.select(self.page, (self.row + step) % rows);
        } else if self.nav(input, Enter) {
            self.change(false);
        } else if self.nav(input, ArrowLeft) || self.nav(input, ArrowRight) {
            let left = self.nav(input, ArrowLeft);
            if self.page == 0 && self.row < RESET {
                self.change(left);
            } else {
                self.select((self.page + if left { 2 } else { 1 }) % 3, 0);
            }
        }
        true
    }
    fn select(&mut self, page: usize, row: usize) {
        self.page = page;
        self.row = row;
        self.note = "";
    }
    fn change(&mut self, less: bool) {
        self.note = "";
        if self.page != 0 {
            self.capture = Some((self.page - 1) * ROWS + self.row);
        } else if let Some((_, min, max, step, _)) = OPTIONS.get(self.row).copied()
            && let Some(v) = self.profile.values.get_mut(self.row)
        {
            *v = if max == 1 {
                1 - *v
            } else if less {
                v.saturating_sub(step).max(min)
            } else {
                v.saturating_add(step).min(max)
            };
        } else if self.row == GRAPHICS {
            use Graphics::{Balanced, Economy, Full};
            self.profile.graphics = match (self.graphics(), less) {
                (Balanced, true) | (Economy, false) => Full,
                (Full, false) | (Economy, true) => Balanced,
                (Balanced, false) | (Full, true) => Economy,
            };
        } else if self.row == RESET {
            self.profile = Profile::default();
            self.note = "DEFAULTS RESTORED / NOT SAVED";
        } else if self.row == REMEMBER {
            self.note = match self.profile.remember() {
                Ok(()) => "SAVED ON THIS DEVICE",
                Err(e) => e,
            };
        }
    }
    fn item(&self, row: usize) -> (&'static str, String) {
        if self.page != 0 {
            let index = (self.page - 1) * ROWS + row;
            if let Some(&(key, name)) = ACTIONS.get(index) {
                return (
                    name,
                    if self.capture == Some(index) {
                        if cfg!(feature = "pads") {
                            "KEY OR PAD"
                        } else {
                            "PRESS KEY"
                        }
                        .into()
                    } else {
                        self.label(key)
                    },
                );
            }
        }
        if let Some((name, _, max, ..)) = OPTIONS.get(row).copied()
            && let Some(&value) = self.profile.values.get(row)
        {
            let label = if max > 1 {
                format!("{value}%")
            } else if value == 0 {
                "OFF".into()
            } else {
                "ON".into()
            };
            (name, label)
        } else if row == GRAPHICS {
            let quality = match self.graphics() {
                Graphics::Full => "FULL",
                Graphics::Balanced => "BALANCED",
                Graphics::Economy => "ECONOMY",
            };
            ("GRAPHICS", quality.into())
        } else if row == RESET {
            ("RESET ALL", "DEFAULTS".into())
        } else {
            ("REMEMBER", "SAVE LOCALLY".into())
        }
    }
    pub(crate) fn draw(&self, p: &mut Paint, size: [f32; 2]) {
        let l = Layout::new(size, self.rows());
        let ink = rgb(0x071c27);
        let gold = rgb(0xffd585);
        let light = rgb(0xfff8e5);
        let slate = rgb(0x153643);
        let u = l.unit;
        let center = |p: &mut Paint, r: Rect, s: &str, color| {
            let width = p.measure_styled(s, 1.48 * u, 0.).0;
            let scale = 1.48 * u * (r.w / width.max(1.)).min(1.);
            let (w, h) = p.measure_styled(s, scale, 0.);
            p.text_styled(
                (r.x + (r.w - w) * 0.5, r.y + (r.h - h) * 0.5),
                s,
                scale,
                color,
                0.,
            );
        };
        let [w, h] = size;
        p.rect(Rect::new(0., 0., w, h), ink.with_alpha(0.72));
        p.round_rect(l.rect(5., 4., 630., 352.), 8. * u, ink);
        // A pocket field plate: the last sun behind two ridges and a soaring pair.
        let at = |x, y| (l.x + x * u, l.y + y * u);
        p.round_rect(l.rect(69., 106., 51., 51.), 25. * u, gold);
        p.poly(
            &[
                at(16., 174.),
                at(56., 116.),
                at(123., 170.),
                at(170., 132.),
                at(170., 206.),
                at(16., 206.),
            ],
            rgb(0x46757a),
        );
        p.poly(
            &[
                at(16., 193.),
                at(105., 150.),
                at(170., 186.),
                at(170., 221.),
                at(16., 221.),
            ],
            slate,
        );
        for (x, y, span) in [(112., 95., 35.), (49., 87., 16.)] {
            for d in [-span, span] {
                p.poly(
                    &[
                        at(x, y),
                        at(x + d * 0.42, y - 9.),
                        at(x + d, y - 11.),
                        at(x + d * 0.42, y - 5.),
                        at(x, y + 5.),
                    ],
                    light,
                );
            }
        }
        center(p, l.rect(15., 15., 155., 30.), "SETTINGS", gold);
        center(p, l.rect(15., 231., 155., 26.), "F2 / CLOSE", light);
        #[cfg(feature = "pads")]
        for (i, text) in [
            "PAD   L FLY   R LOOK",
            "SOUTH OK   EAST BACK",
            "START PREFS",
        ]
        .into_iter()
        .enumerate()
        {
            let y = 135. + i as f32 * 14.;
            let r = l.rect(16., y, 154., 14.);
            p.rect(r, slate);
            let scale = 1.12 * u;
            let (width, _) = p.measure_styled(text, scale, 0.);
            p.text_styled(
                (r.x + (r.w - width) * 0.5, r.y + 2. * u),
                text,
                scale,
                light,
                0.,
            );
        }
        p.round_rect(l.back(), 4. * u, slate);
        center(
            p,
            l.back(),
            if self.capture.is_some() {
                "CANCEL"
            } else {
                "BACK"
            },
            light,
        );
        for (i, title) in ["COMFORT", "FLIGHT", "GAZE + CALL"].into_iter().enumerate() {
            let r = l.tab(i);
            p.round_rect(r, 3. * u, if self.page == i { gold } else { slate });
            center(p, r, title, if self.page == i { ink } else { light });
        }
        for row in 0..self.rows() {
            let r = l.line(row);
            let active = row == self.row;
            let color = if active { ink } else { light };
            let (name, value) = self.item(row);
            p.round_rect(r, 3. * u, if active { gold } else { slate });
            let y = r.y + r.h * 0.5 - 6. * u;
            p.text_styled((r.x + 12. * u, y), name, 1.5 * u, color, 0.);
            center(p, l.cell(row, 397., 191.), &value, color);
            if self.page == 0 && row < RESET {
                center(p, l.minus(row), "-", color);
                center(p, l.cell(row, 588., 32.), "+", color);
            }
        }
        let hint = if !self.note.is_empty() {
            self.note
        } else if self.capture.is_some() {
            if cfg!(feature = "pads") {
                "PRESS A FREE KEY OR PAD BUTTON TO REASSIGN / ESC CANCELS"
            } else {
                "PRESS A FREE KEY / ESC CANCELS"
            }
        } else {
            "TAB PAGE   ARROWS ADJUST   ENTER CHOOSE   ESC BACK"
        };
        center(p, l.rect(12., 318., 616., 28.), hint, gold);
    }
}

struct Layout {
    x: f32,
    y: f32,
    unit: f32,
    pitch: f32,
}
impl Layout {
    fn new([w, h]: [f32; 2], rows: usize) -> Self {
        let unit = (w / 640.).min(h / 360.).max(0.01);
        Self {
            x: (w - 640. * unit) * 0.5,
            y: (h - 360. * unit) * 0.5,
            unit,
            pitch: 261. / rows as f32,
        }
    }
    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let u = self.unit;
        Rect::new(self.x + x * u, self.y + y * u, w * u, h * u)
    }
    fn back(&self) -> Rect {
        self.rect(22., 271., 143., 36.)
    }
    fn tab(&self, i: usize) -> Rect {
        self.rect(182. + i as f32 * 148., 13., 142., 31.)
    }
    fn cell(&self, row: usize, x: f32, width: f32) -> Rect {
        self.rect(x, 52. + row as f32 * self.pitch, width, self.pitch - 3.)
    }
    fn line(&self, row: usize) -> Rect {
        self.cell(row, 182., 438.)
    }
    fn minus(&self, row: usize) -> Rect {
        self.cell(row, 365., 32.)
    }
}

#[test]
fn graphics_round_trips_without_shifting_controls_or_hiding_remember() {
    let mut s = Settings::default();
    let mut input = Input::default();
    input.focused = true;
    let mut press = |s: &mut Settings, key| {
        input.release_all();
        input.press(Button::Key(key));
        assert!(s.frame(&input));
    };
    assert_eq!(s.graphics(), Graphics::Balanced);
    let original = s.profile.text();
    for key in [F2, ArrowUp, ArrowUp, ArrowUp, ArrowRight] {
        press(&mut s, key);
    }
    assert_eq!(s.graphics(), Graphics::Economy);
    assert_eq!(s.profile.text(), original.replace(" end", " economy end"));
    let text = s.profile.text();
    assert_eq!(Profile::parse(&text).as_ref(), Some(&s.profile));
    assert!(Profile::parse(&text.replace("economy", "economy 2")).is_none());
    assert!(Profile::parse(&text.replace("economy", "economy economy")).is_none());
    press(&mut s, ArrowLeft);
    assert_eq!(s.profile.text(), original);
    press(&mut s, ArrowLeft);
    assert_eq!(s.graphics(), Graphics::Full);
    let full = s.profile.text();
    assert_eq!(Profile::parse(&full).as_ref(), Some(&s.profile));
    assert!(Profile::parse(&full.replace("full", "full economy")).is_none());
    for key in [ArrowDown, ArrowDown] {
        press(&mut s, key);
    }
    assert_eq!(s.row, REMEMBER);
    let last = Layout::new([640., 360.], s.rows()).line(s.row);
    assert!(last.y + last.h < 318.);
    press(&mut s, ArrowUp);
    press(&mut s, Enter);
    assert_eq!(s.graphics(), Graphics::Balanced);
    assert_eq!(Profile::parse(&original).as_ref(), Some(&s.profile));
}

#[test]
fn bindings_are_unique_persistent_and_require_a_fresh_press_after_menus() {
    let mut s = Settings::default();
    let mut input = Input::default();
    input.focused = true;
    for key in [KeyO, KeyJ, KeyN, KeyK, F2, F5, F9] {
        assert!(!allowed(key));
    }
    let mut press = |s: &mut Settings, key| {
        input.release_all();
        input.press(Button::Key(key));
        assert!(s.frame(&input));
    };
    for key in [F2, Tab, Enter, KeyF, KeyK, F5] {
        press(&mut s, key);
    }
    assert_eq!(s.profile.binding(Space), Space);
    press(&mut s, KeyZ);
    assert_eq!(s.profile.binding(Space), KeyZ);
    let text = s.profile.text();
    assert_eq!(Profile::parse(&text).as_ref(), Some(&s.profile));
    assert!(Profile::parse(&text.replace("KeyZ", "KeyF")).is_none());
    assert!(Profile::parse(&text.replace("end", "")).is_none());
    input.seen();
    input.press(Button::Key(Escape));
    assert!(s.frame(&input));
    assert!(!s.held(&input, Space));
    input.release_all();
    input.press(Button::Key(KeyZ));
    assert!(!s.frame(&input));
    assert!(s.held(&input, Space) && s.tap(&input, Space));
    s.queue_flight(&input);
    input.release_all();
    assert!(s.flap(&input));
    assert!(!s.flap(&input));
    input.press(Button::Key(Comma));
    s.queue_flight(&input);
    input.focused = false;
    s.frame(&input);
    assert!(!s.take_hop());
    assert!(!s.held(&input, Space));
}

#[test]
fn replacing_an_outing_keeps_bindings_but_not_held_or_queued_actions() {
    let outing = || crate::Flight::outing(47, crate::chorus::Mix::default());
    let mut f = outing();
    let mut input = Input::default();
    input.focused = true;
    for key in [F2, Tab, Enter, KeyZ, F2] {
        input.press(Button::Key(key));
        assert!(f.settings.frame(&input));
        input.release_all();
    }
    input.press(Button::Key(KeyZ));
    input.press(Button::Key(Comma));
    assert!(!f.settings.frame(&input));
    f.settings.queue_flight(&input);
    f.replace_outing(outing(), &input);
    assert!(!f.settings.flap(&input));
    assert!(!f.settings.take_hop());
    input.release_all();
    input.press(Button::Key(KeyZ));
    assert!(!f.settings.frame(&input));
    assert!(f.settings.tap(&input, Space));
}

#[cfg(feature = "pads")]
#[test]
fn pad_rebinding_changes_flight_and_navigation_but_never_leaks_a_menu_press() {
    let mut s = Settings::default();
    let mut input = Input::default();
    input.focused = true;
    let id = window::PadId(1);
    input.pads.push(window::Pad {
        id,
        left: [0.; 2],
        right: [0.; 2],
        triggers: [0.; 2],
    });
    let up = Button::Pad(id, window::gilrs::Button::DPadUp);
    let rb = Button::Pad(id, window::gilrs::Button::RightTrigger);
    for button in [Button::Key(F2), Button::Key(Tab), Button::Key(Enter), up] {
        input.press(button);
        assert!(s.frame(&input));
        input.release_all();
    }
    assert_eq!(Profile::parse(&s.profile.text()).as_ref(), Some(&s.profile));
    input.press(up);
    input.press(Button::Key(F2));
    assert!(s.frame(&input));
    assert!(!s.flap(&input));
    input.release_all();
    assert!(!s.frame(&input));
    input.press(up);
    assert!(s.flap(&input));
    input.release_all();
    input.press(rb);
    assert!(s.nav(&input, ArrowUp));
    assert!(!s.flap(&input));
}

#[cfg(feature = "pads")]
#[test]
fn menu_directions_survive_pad_capture() {
    use window::gilrs::Button as B;
    let mut s = Settings::default();
    let mut input = Input::default();
    input.focused = true;
    let id = window::PadId(1);
    input.pads.push(window::Pad {
        id,
        left: [0.; 2],
        right: [0.; 2],
        triggers: [0.; 2],
    });
    input.press(Button::Key(F2));
    assert!(s.frame(&input));
    input.release_all();
    assert!(s.frame(&input));
    for (action, button) in [
        (ArrowUp, B::DPadLeft),
        (ArrowDown, B::DPadRight),
        (KeyA, B::DPadUp),
        (KeyD, B::DPadDown),
    ] {
        s.capture = ACTIONS.iter().position(|a| a.0 == action);
        input.press(Button::Pad(id, button));
        assert!(s.frame(&input));
        assert_eq!(s.pad_button(action), Some(Button::Pad(id, button)));
        input.release_all();
    }
    input.press(Button::Pad(id, B::Start));
    assert!(s.frame(&input) && !s.open());
    input.release_all();
    assert!(!s.frame(&input));
    let directions = [ArrowLeft, ArrowRight, ArrowUp, ArrowDown];
    let mut steps = Vec::new();
    for button in BUTTONS {
        input.press(Button::Pad(id, button));
        let [left, right, up, down] = directions.map(|key| usize::from(s.nav(&input, key)));
        assert!(left + right + up + down <= 1);
        steps.push((2 * left + right, 2 * up + down));
        input.release_all();
    }
    for step in [(1, 0), (2, 0), (0, 1), (0, 2)] {
        assert!(steps.contains(&step));
    }
}

#[test]
fn resume_keeps_fresh_launch_and_steering_but_not_menu_clicks_or_stale_keys() {
    let mut s = Settings::default();
    let mut input = Input::default();
    input.focused = true;
    input.press(Button::Key(KeyA));
    input.seen();
    input.press(Button::Mouse(MouseButton::Left));
    input.press(Button::Key(KeyD));
    input.press(Button::Key(Space));
    assert!(!s.frame(&input));
    s.resume(&input);
    s.queue_flight(&input);
    assert_eq!(s.axis(&input, KeyD, KeyA), 1.);
    assert!(s.flap(&input));
    input.release(Button::Key(Space));
    assert!(!s.flap(&input));
    input.seen();
    input.release(Button::Key(KeyA));
    input.press(Button::Key(KeyA));
    assert!(!s.frame(&input));
    assert!(s.held(&input, KeyA));
}
