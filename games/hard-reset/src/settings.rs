use serde::{Deserialize, Serialize};
use surf::body::Convars;
use window::{Button, Input, KeyCode, KeyCode::*, MouseButton, keys};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Sandbox,
    Movement,
    Freeplay,
    Relay,
    Creative,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Motion {
    #[default]
    Classic,
    Grounded,
    Unrestricted,
    Custom,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Rules {
    pub mode: Mode,
    pub motion: Motion,
    pub speed: f32,
    pub gravity: f32,
    pub air: f32,
    pub friction: f32,
    pub jump: f32,
    pub bots: usize,
    pub tempo: f32,
    pub goal: u32,
    pub sun: f32,
    pub rain: f32,
    pub persistent: bool,
    pub skis: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            mode: Mode::Sandbox,
            motion: Motion::Classic,
            speed: 1.0,
            gravity: 800.0,
            air: 150.0,
            friction: 4.0,
            jump: 302.0,
            bots: 5,
            tempo: 1.0,
            goal: 12,
            sun: 0.88,
            rain: 0.0,
            persistent: true,
            skis: false,
        }
    }
}

impl Rules {
    pub fn valid(&self) -> bool {
        (0.25..=2.0).contains(&self.speed)
            && (200.0..=1400.0).contains(&self.gravity)
            && (5.0..=1000.0).contains(&self.air)
            && (0.0..=10.0).contains(&self.friction)
            && (120.0..=650.0).contains(&self.jump)
            && self.bots <= 24
            && (0.3..=3.0).contains(&self.tempo)
            && (1..=999).contains(&self.goal)
            && (0.0..=1.0).contains(&self.sun)
            && (0.0..=1.0).contains(&self.rain)
    }
    pub fn count(&self) -> usize {
        match self.mode {
            Mode::Sandbox | Mode::Relay => self.bots,
            _ => 0,
        }
    }
    pub fn movement(&self) -> Convars {
        let c = Convars::surf();
        match self.motion {
            Motion::Classic => c,
            Motion::Grounded => Convars {
                gravity: 940.0,
                airaccelerate: 17.0,
                run: 205.0,
                friction: 6.0,
                ..c
            },
            Motion::Unrestricted => Convars {
                gravity: 620.0,
                airaccelerate: 900.0,
                run: 310.0,
                maxvelocity: 9000.0,
                jump_impulse: 345.0,
                surf_everything: true,
                ..c
            },
            Motion::Custom => Convars {
                gravity: self.gravity,
                friction: self.friction,
                airaccelerate: self.air,
                jump_impulse: self.jump,
                surf_everything: true,
                ..c
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Forward,
    Back,
    Sprint,
    Walk,
    Left,
    Right,
    LeanL,
    LeanR,
    Jump,
    Duck,
    Prone,
    Use,
    Dash,
    Head,
    Mark,
    Recall,
    Reverse,
    Route,
    Bag,
    Build,
    Home,
    Ski,
}
use Action::{
    Back as MoveBack, Bag, Build, Dash, Duck, Forward as MoveForward, Head, Jump, LeanL, LeanR,
    Left as StrafeLeft, Mark, Prone, Recall, Reverse, Right as StrafeRight, Route, Ski, Sprint,
    Use, Walk,
};
// Saved key vectors follow this table, not the enum declaration order.
pub const BINDS: &[(Action, KeyCode, &str)] = &[
    (MoveForward, KeyW, "Move forward"),
    (MoveBack, KeyS, "Move back"),
    (StrafeLeft, KeyA, "Strafe left"),
    (StrafeRight, KeyD, "Strafe right"),
    (Jump, Space, "Hop / wall kick"),
    (Duck, ControlLeft, "Duck / slide"),
    (Prone, KeyZ, "Prone"),
    (Sprint, ShiftLeft, "Sprint"),
    (Walk, CapsLock, "Walk"),
    (Use, KeyE, "Interact / release"),
    (LeanL, KeyQ, "Lean left"),
    (LeanR, KeyR, "Lean right"),
    (Dash, KeyF, "Dash"),
    (Head, AltLeft, "Free look"),
    (Mark, KeyC, "Checkpoint"),
    (Recall, KeyV, "Restore"),
    (Reverse, Backspace, "Rewind"),
    (Route, KeyT, "Route gate"),
    (Bag, Tab, "Inventory"),
    (Build, KeyB, "Builder"),
    (Action::Home, KeyH, "Home"),
    (Ski, KeyK, "Resort skis"),
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub fov: f32,
    pub sensitivity: f32,
    pub invert: bool,
    pub bob: bool,
    pub hud: bool,
    pub input: bool,
    pub scale: f32,
    pub volume: f32,
    pub music: u8,
    pub keys: Vec<String>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            fov: 78.0,
            sensitivity: 2.4,
            invert: false,
            bob: true,
            hud: true,
            input: false,
            scale: 1.0,
            volume: 0.62,
            music: 0,
            keys: BINDS
                .iter()
                .map(|(_, k, _)| keys::name(*k).unwrap_or_default().into())
                .collect(),
        }
    }
}
impl Settings {
    pub fn valid(&self) -> bool {
        (50.0..=115.0).contains(&self.fov)
            && (0.2..=12.0).contains(&self.sensitivity)
            && (0.75..=1.4).contains(&self.scale)
            && (0.0..=1.0).contains(&self.volume)
            && self.music < 3
            && self.keys.len() == BINDS.len()
            && self.keys.iter().all(|k| {
                keys::by_name(k).is_some_and(allowed)
                    && self.keys.iter().filter(|other| *other == k).count() == 1
            })
    }
    pub fn bind(&mut self, i: usize, k: KeyCode) -> bool {
        let Some(name) = keys::name(k).filter(|_| allowed(k)) else {
            return false;
        };
        let Some(old) = self.keys.get(i).cloned() else {
            return false;
        };
        if let Some(other) = self.keys.iter_mut().find(|v| v.as_str() == name) {
            *other = old;
        }
        if let Some(key) = self.keys.get_mut(i) {
            *key = name.into();
        }
        true
    }
    pub fn key(&self, a: Action) -> KeyCode {
        BINDS
            .iter()
            .zip(&self.keys)
            .find_map(|((act, _, _), name)| (*act == a).then(|| keys::by_name(name)).flatten())
            .unwrap_or(Escape)
    }
    pub fn label(&self, a: Action) -> String {
        keys::label(self.key(a))
    }
}
fn allowed(k: KeyCode) -> bool {
    !matches!(
        k,
        Escape
            | Digit1
            | Digit2
            | Digit3
            | F1
            | F2
            | F3
            | F5
            | F6
            | F9
            | F10
            | ArrowLeft
            | ArrowRight
            | ArrowUp
            | ArrowDown
    )
}

#[derive(Default, Clone, Copy)]
pub struct Cmd {
    pub fwd: f32,
    pub side: f32,
    pub jump: bool,
    pub fresh: bool,
    pub crouch: bool,
    pub prone: bool,
    pub sprint: bool,
    pub walk: bool,
    pub lean: f32,
    pub interact: bool,
    pub pulse: bool,
    pub focus: bool,
    pub ski: bool,
    pub dash: bool,
    pub home: bool,
    pub mark: bool,
    pub recall: bool,
    pub rewind: bool,
    pub route: bool,
    pub slot: Option<u8>,
    pub wheel: i32,
}
impl Cmd {
    pub fn poll(&mut self, cfg: &Settings, i: &Input) {
        let held = |a| i.key(cfg.key(a));
        let edge = |a| i.key_pressed(cfg.key(a));
        // Retain short taps until the next fixed step, even at quarter speed.
        let axis = |a, b, pending| {
            let pos = held(a) || edge(a);
            let neg = held(b) || edge(b);
            if pos || neg {
                (pos as i32 - neg as i32) as f32
            } else {
                pending
            }
        };
        self.fwd = axis(MoveForward, MoveBack, self.fwd);
        self.side = axis(StrafeRight, StrafeLeft, self.side);
        self.lean = axis(LeanR, LeanL, self.lean);
        self.fresh |= edge(Jump);
        self.jump = held(Jump) || self.fresh;
        self.crouch = held(Duck);
        self.prone = held(Prone);
        self.sprint = held(Sprint);
        self.walk = held(Walk);
        self.ski |= edge(Ski);
        self.dash |= edge(Dash);
        self.interact |= edge(Use);
        self.home |= edge(Action::Home);
        self.mark |= edge(Mark);
        self.recall |= edge(Recall);
        self.rewind |= held(Reverse) || edge(Reverse);
        self.route |= edge(Route);
        let fire = Button::Mouse(MouseButton::Left);
        self.pulse |= i.held(fire) || i.pressed(fire);
        self.focus = i.held(Button::Mouse(MouseButton::Right));
        for (n, k) in [Digit1, Digit2, Digit3].into_iter().enumerate() {
            if i.key_pressed(k) {
                self.slot = Some(n as u8);
            }
        }
        let [_, lines] = i.wheel;
        self.wheel = self.wheel.saturating_sub(lines.round() as i32).clamp(-8, 8);
    }
}
