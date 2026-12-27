//! Level-driven parts: a gate, an envelope follower, and a ducker driven by
//! onsets.

use crate::filter::TINY;
use crate::part::{Part, Table};
use crate::rest::squarable;
use crate::smooth::coef;

/// Decibels to a linear gain.
fn gain_of(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Frames in `seconds` at `rate`, at least 1.
fn frames(rate: f32, seconds: f32) -> f32 {
    (seconds * rate).max(1.0)
}

/// A stereo noise gate, sample-true. It opens on the frame its key's
/// magnitude (the louder side's) reaches `THRESHOLD`, stays open while the
/// key stays within `HYSTERESIS` dB under that, and starts to close `HOLD`
/// seconds after it last did. Its gain moves in straight lines, over `ATTACK`
/// seconds opening and `RELEASE` closing (by default 2 ms and 3 ms: a cut
/// with no click; 0: at once), so shut is exact silence. `THRESHOLD` is audio rate: a step curve on it chops on the exact
/// frame. Its key is what it gates, unless a sidechain gives another.
#[derive(Clone, Debug)]
pub struct Gate {
    rate: f32,
    open_at: f32,
    close_at: f32,
    hold: u32,
    rise: f32,
    fall: f32,
    open: bool,
    /// Frames the key has been under the closing level while open.
    under: u32,
    gain: f32,
}

crate::params!(Gate {
    THRESHOLD: Db = Audio(-96.0, 6.0, -40.0),
    HYSTERESIS: Db = Block(0.0, 24.0, 6.0),
    HOLD: Seconds = Block(0.0, 2.0, 0.02),
    ATTACK: Seconds = Block(0.0, 0.1, 0.002),
    RELEASE: Seconds = Block(0.0, 2.0, 0.003),
});

impl Gate {
    pub fn new(rate: f32) -> Gate {
        let mut g = Gate {
            rate: crate::rate(rate),
            open_at: 0.0,
            close_at: 0.0,
            hold: 0,
            rise: 1.0,
            fall: 1.0,
            open: false,
            under: 0,
            gain: 0.0,
        };
        let d = Gate::TABLE.defaults();
        g.set(&d);
        g
    }

    /// The gain it applies now.
    pub fn gain(&self) -> f32 {
        self.gain
    }

    fn levels(&mut self, threshold: f32, hysteresis: f32) {
        self.open_at = gain_of(threshold);
        self.close_at = gain_of(threshold - hysteresis);
    }
}

impl Part for Gate {
    type Frame = [f32; 2];
    const PARAMS: Table = Gate::TABLE;
    const KEYED: bool = true;

    fn set(&mut self, p: &[f32]) {
        if let [threshold, hysteresis, hold, attack, release, ..] = *p {
            self.levels(threshold, hysteresis);
            self.hold = (hold * self.rate) as u32;
            self.rise = if attack > 0.0 {
                1.0 / frames(self.rate, attack)
            } else {
                1.0
            };
            self.fall = if release > 0.0 {
                1.0 / frames(self.rate, release)
            } else {
                1.0
            };
        }
    }

    fn track(&mut self, p: &[f32]) {
        if let [threshold, hysteresis, ..] = *p {
            self.levels(threshold, hysteresis);
        }
    }

    #[inline]
    fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        self.run_keyed(x, x)
    }

    fn run_keyed(&mut self, [l, r]: [f32; 2], [kl, kr]: [f32; 2]) -> [f32; 2] {
        let k = kl.abs().max(kr.abs());
        if !self.open && k >= self.open_at {
            self.open = true;
            self.under = 0;
        } else if self.open {
            if k >= self.close_at {
                self.under = 0;
            } else if self.under >= self.hold {
                self.open = false;
            } else {
                self.under += 1;
            }
        }
        self.gain = if self.open {
            (self.gain + self.rise).min(1.0)
        } else {
            (self.gain - self.fall).max(0.0)
        };
        let g = self.gain;
        [l * g, r * g]
    }

    fn reset(&mut self) {
        self.open = false;
        self.under = 0;
        self.gain = 0.0;
    }

    fn quiet(&self) -> bool {
        !self.open && self.gain == 0.0
    }
}

/// An envelope follower: it passes its input as it is and makes a control
/// signal of its level, 0..1 (the louder side's), rising over `ATTACK` and
/// falling over `RELEASE` seconds (one-pole time constants). `MODE` under a
/// half follows the peak (the magnitude), over it the RMS (the square,
/// followed, then its root).
#[derive(Clone, Debug)]
pub struct Follower {
    rate: f32,
    attack: f32,
    release: f32,
    rms: bool,
    env: f32,
}

crate::params!(Follower {
    ATTACK: Seconds = Block(0.000_1, 1.0, 0.005),
    RELEASE: Seconds = Block(0.001, 4.0, 0.1),
    MODE: Ratio = Block(0.0, 1.0, 0.0),
});

impl Follower {
    pub fn new(rate: f32) -> Follower {
        let mut f = Follower {
            rate: crate::rate(rate),
            attack: 0.0,
            release: 0.0,
            rms: false,
            env: 0.0,
        };
        let d = Follower::TABLE.defaults();
        f.set(&d);
        f
    }
}

impl Part for Follower {
    type Frame = [f32; 2];
    const PARAMS: Table = Follower::TABLE;
    const SIGNAL: Option<(f32, f32)> = Some((0.0, 1.0));

    fn set(&mut self, p: &[f32]) {
        if let [attack, release, mode, ..] = *p {
            self.attack = coef(self.rate, attack);
            self.release = coef(self.rate, release);
            self.rms = mode >= 0.5;
        }
    }

    #[inline]
    fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        let [l, r] = x;
        let level = if self.rms {
            let (l, r) = (squarable(l), squarable(r));
            (l * l).max(r * r)
        } else {
            l.abs().max(r.abs())
        };
        let c = if level > self.env {
            self.attack
        } else {
            self.release
        };
        self.env += c * (level - self.env);
        if self.env < TINY {
            self.env = 0.0;
        }
        x
    }

    #[inline]
    fn signal(&self) -> f32 {
        let e = if self.rms { self.env.sqrt() } else { self.env };
        e.min(1.0)
    }

    fn reset(&mut self) {
        self.env = 0.0;
    }

    fn quiet(&self) -> bool {
        self.env == 0.0
    }
}

/// A ducker driven by onsets (a kick's, through an onset edge): on the frame
/// an onset arrives the gain drops at once by `DEPTH` times its velocity (no
/// lag and no look-ahead: the envelope starts on that frame), and comes back
/// over `RELEASE` seconds (a one-pole time constant), so what it ducks makes
/// room for the hit exactly when it lands.
#[derive(Clone, Debug)]
pub struct Ducker {
    rate: f32,
    depth: f32,
    fall: f32,
    env: f32,
}

crate::params!(Ducker {
    DEPTH: Ratio = Audio(0.0, 1.0, 0.8),
    RELEASE: Seconds = Block(0.005, 2.0, 0.2),
});

impl Ducker {
    pub fn new(rate: f32) -> Ducker {
        let mut d = Ducker {
            rate: crate::rate(rate),
            depth: 0.0,
            fall: 0.0,
            env: 0.0,
        };
        let v = Ducker::TABLE.defaults();
        d.set(&v);
        d
    }

    /// The gain it applies at the next frame.
    pub fn gain(&self) -> f32 {
        1.0 - self.depth * self.env
    }
}

impl Part for Ducker {
    type Frame = [f32; 2];
    const PARAMS: Table = Ducker::TABLE;

    fn set(&mut self, p: &[f32]) {
        if let [depth, release, ..] = *p {
            self.depth = depth;
            self.fall = 1.0 - coef(self.rate, release);
        }
    }

    fn track(&mut self, p: &[f32]) {
        if let [depth, ..] = *p {
            self.depth = depth;
        }
    }

    fn onset(&mut self, velocity: f32) {
        self.env = self.env.max(velocity);
    }

    fn run(&mut self, [l, r]: [f32; 2]) -> [f32; 2] {
        let g = 1.0 - self.depth * self.env;
        self.env *= self.fall;
        if self.env < TINY {
            self.env = 0.0;
        }
        [l * g, r * g]
    }

    fn reset(&mut self) {
        self.env = 0.0;
    }

    fn quiet(&self) -> bool {
        self.env == 0.0
    }
}
