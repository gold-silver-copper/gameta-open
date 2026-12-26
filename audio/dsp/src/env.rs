//! Envelopes: ADSR. Times are in seconds and exact to the sample at the
//! rate they were built for.

/// Where an [`Adsr`] is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

/// Attack, decay, sustain, release. The attack rises in a straight line
/// from wherever the level is to 1 (taking `attack` for the whole way), so
/// a retrigger never clicks; the decay falls to `sustain` in `decay`, which
/// holds while the gate is on, and the release falls to 0 in `release` from
/// wherever the level was when the gate went off.
///
/// Linear by default; with [`Adsr::exponential`] the decay and release
/// fall like a real sound does, 60 dB in their time. Times can change
/// between notes ([`Adsr::set`]), and [`Adsr::level`] reads where it is.
#[derive(Clone, Copy, Debug)]
pub struct Adsr {
    rate: f32,
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
    stage: Stage,
    /// Where it was when its gate went off.
    left_off: Stage,
    level: f32,
    step: f32,
    /// Samples left in this stage.
    left: u32,
    /// Exponential decay and release, and their per-sample multiplier.
    exp: bool,
    mult: f32,
}

impl Adsr {
    pub fn new(rate: f32, attack: f32, decay: f32, sustain: f32, release: f32) -> Adsr {
        Adsr {
            rate,
            attack,
            decay,
            sustain: crate::unit(sustain),
            release,
            stage: Stage::Idle,
            left_off: Stage::Idle,
            level: 0.0,
            step: 0.0,
            left: 0,
            exp: false,
            mult: 1.0,
        }
    }

    /// Decay and release fall exponentially (60 dB over their times).
    pub fn exponential(mut self) -> Adsr {
        self.exp = true;
        self
    }

    /// New times and sustain, used from the next stage on.
    pub fn set(&mut self, attack: f32, decay: f32, sustain: f32, release: f32) {
        self.attack = attack;
        self.decay = decay;
        self.sustain = crate::unit(sustain);
        self.release = release;
    }

    /// Where it is now, 0..1.
    pub fn level(&self) -> f32 {
        self.level
    }

    /// Enters `stage`, heading for `to` over `seconds` (at least a sample).
    fn begin(&mut self, stage: Stage, to: f32, seconds: f32) {
        let n = (seconds * self.rate).round().max(1.0);
        self.stage = stage;
        self.left = n as u32;
        self.step = (to - self.level) / n;
        // 60 dB in `seconds` toward the target.
        self.mult = 0.001f32.powf(1.0 / n);
    }

    /// The gate going on starts the attack (from the current level, so a
    /// retrigger doesn't click); going off starts the release.
    pub fn gate(&mut self, on: bool) {
        if on {
            self.begin(Stage::Attack, 1.0, self.attack * (1.0 - self.level));
        } else if self.stage != Stage::Idle {
            if self.stage != Stage::Release {
                self.left_off = self.stage;
            }
            self.begin(Stage::Release, 0.0, self.release);
        }
    }

    /// A gate that went off comes on again as if it never had (a note joined
    /// to one let go just now): no new attack, but on from where it is to
    /// where it was going. One that is not in its release goes on as it was.
    pub fn resume(&mut self) {
        if self.stage != Stage::Release {
            return;
        }
        match self.left_off {
            Stage::Attack => self.begin(Stage::Attack, 1.0, self.attack * (1.0 - self.level)),
            _ => self.begin(Stage::Decay, self.sustain, self.decay),
        }
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// Idle: finished its release (or its decay, with sustain 0), or never
    /// started.
    pub fn done(&self) -> bool {
        self.stage == Stage::Idle
    }

    /// Where it would be `frames` samples on, with its gate as it is,
    /// reached in a few steps (a note entered late: its attack and decay
    /// are past or partly past, never run sample by sample).
    pub fn advance(&mut self, frames: u64) {
        let mut left = frames;
        // (At most three stages to cross: attack, decay, into sustain.)
        for _ in 0..4 {
            let (to, then) = match self.stage {
                Stage::Idle | Stage::Sustain => return,
                Stage::Attack => (1.0, Stage::Decay),
                Stage::Decay => (self.sustain, Stage::Sustain),
                Stage::Release => (0.0, Stage::Idle),
            };
            if left == 0 {
                return;
            }
            let here = u64::from(self.left);
            if left < here {
                let falling = matches!(self.stage, Stage::Decay | Stage::Release);
                if self.exp && falling {
                    let n = i32::try_from(left).unwrap_or(i32::MAX);
                    self.level = to + (self.level - to) * self.mult.powi(n);
                } else {
                    self.level += self.step * left as f32;
                }
                self.left -= left as u32;
                return;
            }
            left -= here;
            self.level = to;
            match then {
                Stage::Decay => self.begin(Stage::Decay, self.sustain, self.decay),
                Stage::Sustain if self.sustain <= 0.0 => self.stage = Stage::Idle,
                other => self.stage = other,
            }
        }
    }

    pub fn sample(&mut self) -> f32 {
        let (to, then) = match self.stage {
            Stage::Idle | Stage::Sustain => return self.level,
            Stage::Attack => (1.0, Stage::Decay),
            Stage::Decay => (self.sustain, Stage::Sustain),
            Stage::Release => (0.0, Stage::Idle),
        };
        let falling = matches!(self.stage, Stage::Decay | Stage::Release);
        if self.exp && falling {
            self.level = to + (self.level - to) * self.mult;
        } else {
            self.level += self.step;
        }
        self.left = self.left.saturating_sub(1);
        if self.left == 0 {
            self.level = to;
            match then {
                Stage::Decay => self.begin(Stage::Decay, self.sustain, self.decay),
                // Nothing left to hold: a percussive envelope is done.
                Stage::Sustain if self.sustain <= 0.0 => self.stage = Stage::Idle,
                other => self.stage = other,
            }
        }
        self.level
    }
}
crate::restore_copy!(Adsr);
