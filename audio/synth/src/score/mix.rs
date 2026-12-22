//! A score's mix as graph nodes: a track's [`Channel`] (inserts, ducking,
//! fader, sends, meter), a bus [`Group`] (glue, level, sends), the
//! [`Mixdown`] (the room and echo returns, tape, master) and a custom
//! [`Voice`] as a node ([`Own`]). [`crate::score::graph`] wires them.

use crate::score::inst::{Sound, Voice};
use crate::song::{Activity, Class, Gain, NoNotes, Node, Q, Run, Shape, What};
use dsp::{
    Biquad, Compressor, Echo, Master, MasterSettings, Part, Reverb, SR, Stereo, Tape, coef,
    equal_power, master,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

pub(crate) fn clamp_finite(v: f32, lo: f32, hi: f32, default: f32) -> f32 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        default
    }
}

/// A peak level a node writes once a quantum (decaying by 0.82 a quantum)
/// and any thread reads.
#[derive(Clone, Debug, Default)]
pub struct Meter(Arc<AtomicU32>);

impl Meter {
    /// The peak level, 0..1+.
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }

    fn set(&self, v: f32) {
        self.0.store(v.to_bits(), Ordering::Relaxed);
    }
}

impl PartialEq for Meter {
    fn eq(&self, o: &Meter) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}

/// Per-track insert chain (high-pass, soft drive, bit/rate crush, low-pass).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Inserts {
    /// High-pass cutoff in Hz (0 disables).
    pub low_cut: f32,
    /// Soft clip drive 0..1 (0 disables).
    pub drive: f32,
    /// Bit depth 1..24 (0 disables).
    pub bits: f32,
    /// Sample-and-hold rate in Hz (0 disables).
    pub hold: f32,
    /// Low-pass cutoff in Hz (0 disables).
    pub high_cut: f32,
}

struct InsertState {
    set: Inserts,
    low: [Biquad; 2],
    high: [Biquad; 2],
    hold_step: f32,
    hold_phase: f32,
    held: [f32; 2],
    levels: f32,
    inv_levels: f32,
    push: f32,
    norm: f32,
}

impl InsertState {
    fn new(set: Inserts) -> InsertState {
        let mut s = InsertState {
            set: Inserts::default(),
            low: [Biquad::identity(); 2],
            high: [Biquad::identity(); 2],
            hold_step: 0.0,
            hold_phase: 0.0,
            held: [0.0; 2],
            levels: 0.0,
            inv_levels: 0.0,
            push: 1.0,
            norm: 1.0,
        };
        s.apply(set);
        s
    }

    fn apply(&mut self, set: Inserts) {
        let low_cut = clamp_finite(set.low_cut, 0.0, 20_000.0, 0.0);
        let high_cut = clamp_finite(set.high_cut, 0.0, 20_000.0, 0.0);
        let drive = clamp_finite(set.drive, 0.0, 1.0, 0.0);
        let bits = clamp_finite(set.bits, 0.0, 24.0, 0.0);
        let hold = clamp_finite(set.hold, 0.0, SR, 0.0);
        if (low_cut - self.set.low_cut).abs() > 0.5 {
            self.low = if low_cut > 10.0 {
                [Biquad::highpass(SR, low_cut, 0.707); 2]
            } else {
                [Biquad::identity(); 2]
            };
        }
        if (high_cut - self.set.high_cut).abs() > 0.5 {
            self.high = if high_cut > 20.0 {
                [Biquad::lowpass(SR, high_cut, 0.707); 2]
            } else {
                [Biquad::identity(); 2]
            };
        }
        self.hold_step = if hold > 1.0 { hold / SR } else { 0.0 };
        self.levels = if bits > 0.0 { 2.0f32.powf(bits - 1.0) } else { 0.0 };
        self.inv_levels = if self.levels > 0.0 { 1.0 / self.levels } else { 0.0 };
        self.push = 1.0 + 4.0 * drive;
        self.norm = if drive > 0.0 {
            1.0 / (0.5 * self.push).tanh().max(0.1) * 0.5
        } else {
            1.0
        };
        self.set = Inserts {
            low_cut,
            drive,
            bits,
            hold,
            high_cut,
        };
    }

    fn reset(&mut self) {
        for f in &mut self.low {
            f.reset();
        }
        for f in &mut self.high {
            f.reset();
        }
        self.hold_phase = 0.0;
        self.held = [0.0; 2];
    }

    fn run(&mut self, buf: &mut [f32]) {
        let low_on = self.set.low_cut > 10.0;
        let high_on = self.set.high_cut > 20.0;
        let drive = self.set.drive;
        let bits = self.set.bits;
        let hold_on = self.hold_step > 0.0;
        if !low_on && !high_on && drive <= 0.0 && bits <= 0.0 && !hold_on {
            return;
        }
        let (levels, inv_levels, push, norm) = (self.levels, self.inv_levels, self.push, self.norm);
        for [fl, fr] in buf.as_chunks_mut::<2>().0 {
            let mut l = *fl;
            let mut r = *fr;
            if low_on {
                l = self.low[0].run(l);
                r = self.low[1].run(r);
            }
            if drive > 0.0 {
                l = (l * push).tanh() * norm;
                r = (r * push).tanh() * norm;
            }
            if bits > 0.0 && levels > 0.0 {
                l = (l * levels).round() * inv_levels;
                r = (r * levels).round() * inv_levels;
            }
            if hold_on {
                self.hold_phase += self.hold_step;
                if self.hold_phase >= 1.0 {
                    self.hold_phase -= 1.0;
                    self.held = [l, r];
                }
                l = self.held[0];
                r = self.held[1];
            }
            if high_on {
                l = self.high[0].run(l);
                r = self.high[1].run(r);
            }
            *fl = l;
            *fr = r;
        }
    }
}

/// Ducking triggered by the onsets of another track (track `by`'s notes at
/// least `above` loud).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Duck {
    pub by: u64,
    pub depth: f32,
    pub release: f32,
    pub above: f32,
}

impl Duck {
    pub fn by(by: u64, depth: f32, release: f32) -> Duck {
        Duck {
            by,
            depth: clamp_finite(depth, 0.0, 1.0, 0.0),
            release: clamp_finite(release, 0.005, 10.0, 0.15),
            above: 0.0,
        }
    }

    pub fn above(mut self, min_loud: f32) -> Duck {
        self.above = clamp_finite(min_loud, 0.0, 1.0, 0.0);
        self
    }
}

struct DuckState {
    depth: f32,
    above: f32,
    aim: f32,
    dip: f32,
    fall: f32,
    follow: f32,
}

impl DuckState {
    fn new(set: Duck) -> DuckState {
        let release = clamp_finite(set.release, 0.005, 10.0, 0.15);
        DuckState {
            depth: clamp_finite(set.depth, 0.0, 1.0, 0.0),
            above: clamp_finite(set.above, 0.0, 1.0, 0.0),
            aim: 0.0,
            dip: 0.0,
            fall: (-3.0 / (release * SR)).exp(),
            follow: coef(SR, 0.002),
        }
    }

    fn hit(&mut self, loud: f32) {
        if loud > 0.0 && loud >= self.above {
            self.aim = self.depth;
        }
    }

    fn reset(&mut self) {
        self.aim = 0.0;
        self.dip = 0.0;
    }

    /// Ducks `buf`, each onset entering on its own frame.
    fn run(&mut self, buf: &mut [f32], onsets: &[crate::song::Event]) {
        for (i, [l, r]) in buf.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            for e in onsets.iter().filter(|e| e.at as usize == i) {
                if let What::Onset { velocity } = e.what {
                    self.hit(velocity);
                }
            }
            self.aim *= self.fall;
            self.dip += (self.aim - self.dip) * self.follow;
            let gain = (1.0 - self.dip).clamp(0.0, 1.0);
            *l *= gain;
            *r *= gain;
        }
    }
}

/// A track's strip in the graph: what its instrument plays (inputs 0
/// and 1) times its catalogue gain, through its inserts and ducker, at
/// its fader's level and pan; out dry (outputs 0 and 1, to its group or
/// the mix), to the room (2 and 3) and to the echo (4 and 5). Onsets
/// reaching it press its ducker down.
#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    /// The instrument's catalogue gain, before the inserts.
    pub gain: f32,
    pub inserts: Inserts,
    pub duck: Option<Duck>,
    /// -1 left .. 1 right.
    pub pan: f32,
    /// Room send, 0..1.
    pub room: f32,
    /// Echo send, 0..1.
    pub echo: f32,
    pub meter: Meter,
}

crate::song::kind!(Channel {
    hit: NoNotes,
    ports: { LEVEL: Gain = Block(0.0, 4.0, 0.0) },
    shape: |_| Shape { audio_in: 2, audio_out: 6, class: Class::Mix, ..Shape::default() },
    make: |c, _| ChannelNode {
        set: c.clone(),
        inserts: InsertState::new(c.inserts),
        duck: c.duck.map(DuckState::new),
        scratch: [0.0; 2 * Q],
        meter: 0.0,
    },
    playable: |_| true,
});

struct ChannelNode {
    set: Channel,
    inserts: InsertState,
    duck: Option<DuckState>,
    scratch: [f32; 2 * Q],
    meter: f32,
}

impl Node for ChannelNode {
    fn reset(&mut self) {
        self.inserts.reset();
        if let Some(d) = &mut self.duck {
            d.reset();
        }
        self.meter = 0.0;
        self.set.meter.set(0.0);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let n = cx.frames().min(Q);
        let level = clamp_finite(cx.value(Channel::LEVEL).at(0), 0.0, 4.0, 0.0);
        let Some(scratch) = self.scratch.get_mut(..2 * n) else {
            return Activity::Advance;
        };
        let gain = self.set.gain;
        for (([l, r], a), b) in scratch.as_chunks_mut::<2>().0.iter_mut().zip(cx.input(0)).zip(cx.input(1)) {
            *l = 0.0 + a * gain;
            *r = 0.0 + b * gain;
        }
        self.inserts.run(scratch);
        if let Some(duck) = &mut self.duck {
            duck.run(scratch, cx.events());
        }
        if level == 0.0 {
            self.meter *= 0.82;
            self.set.meter.set(self.meter);
            return Activity::Advance;
        }
        let (pl, pr) = equal_power(clamp_finite(self.set.pan, -1.0, 1.0, 0.0));
        let (lg, rg) = (level * pl, level * pr);
        let room = clamp_finite(self.set.room, 0.0, 1.0, 0.0);
        let echo = self.set.echo;
        let mut peak = 0.0f32;
        for (i, [sl, sr]) in scratch.as_chunks::<2>().0.iter().enumerate() {
            let l = *sl * lg;
            let r = *sr * rg;
            peak = peak.max(l.abs()).max(r.abs());
            for (o, v) in [l, r, l * room, r * room, l * echo, r * echo].into_iter().enumerate() {
                if let Some(x) = cx.output(o).get_mut(i) {
                    *x = v;
                }
            }
        }
        self.meter = (self.meter * 0.82).max(peak);
        self.set.meter.set(self.meter);
        Activity::Advance
    }
}

/// Bus compressor settings for a named [`Group`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glue {
    pub threshold: f32,
    pub ratio: f32,
    pub attack: f32,
    pub release: f32,
    pub makeup: f32,
}

impl Default for Glue {
    fn default() -> Glue {
        Glue {
            threshold: 0.25,
            ratio: 4.0,
            attack: 0.005,
            release: 0.12,
            makeup: 1.0,
        }
    }
}

/// A named bus group that sums tracks (inputs 0 and 1), optionally glues
/// them, and sends on as a [`Channel`] does: dry, room, echo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group {
    pub level: f32,
    pub glue: Option<Glue>,
    pub room: f32,
    pub echo: f32,
}

impl Default for Group {
    fn default() -> Group {
        Group {
            level: 1.0,
            glue: None,
            room: 0.0,
            echo: 0.0,
        }
    }
}

/// A [`Group`] in the graph, and its meter.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GroupBus {
    pub set: Group,
    pub meter: Meter,
}

crate::song::kind!(GroupBus {
    hit: NoNotes,
    ports: {},
    shape: |_| Shape { audio_in: 2, audio_out: 6, class: Class::Mix, ..Shape::default() },
    make: |b, _| BusNode { set: b.clone(), comp: glue(b.set.glue), meter: 0.0 },
    playable: |_| true,
});

fn glue(glue: Option<Glue>) -> Option<Compressor> {
    glue.map(|g| {
        let mut c = Compressor::new(SR);
        let thresh_db = 20.0 * clamp_finite(g.threshold, 1e-4, 1.0, 0.25).log10();
        let makeup_db = 20.0 * clamp_finite(g.makeup, 0.1, 8.0, 1.0).log10();
        c.set(&[
            thresh_db.clamp(-60.0, 0.0),
            clamp_finite(g.ratio, 1.0, 20.0, 4.0),
            clamp_finite(g.attack, 0.0005, 0.5, 0.005),
            clamp_finite(g.release, 0.01, 2.0, 0.12),
            4.0,
            makeup_db.clamp(-12.0, 24.0),
        ]);
        c
    })
}

struct BusNode {
    set: GroupBus,
    comp: Option<Compressor>,
    meter: f32,
}

impl Node for BusNode {
    fn reset(&mut self) {
        if let Some(c) = &mut self.comp {
            c.reset();
        }
        self.meter = 0.0;
        self.set.meter.set(0.0);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let n = cx.frames().min(Q);
        let g = self.set.set;
        let level = clamp_finite(g.level, 0.0, 4.0, 1.0);
        let room = clamp_finite(g.room, 0.0, 1.0, 0.0);
        let echo = clamp_finite(g.echo, 0.0, 1.0, 0.0);
        let (ins_l, ins_r) = (cx.input(0), cx.input(1));
        let mut peak = 0.0f32;
        for i in 0..n {
            let mut l = ins_l.get(i).copied().unwrap_or(0.0);
            let mut r = ins_r.get(i).copied().unwrap_or(0.0);
            if let Some(comp) = &mut self.comp {
                [l, r] = comp.run([l, r]);
            }
            l *= level;
            r *= level;
            peak = peak.max(l.abs()).max(r.abs());
            for (o, v) in [l, r, l * room, r * room, l * echo, r * echo].into_iter().enumerate() {
                if let Some(x) = cx.output(o).get_mut(i) {
                    *x = v;
                }
            }
        }
        self.meter = (self.meter * 0.82).max(peak);
        self.set.meter.set(self.meter);
        Activity::Advance
    }
}

/// The mix bus: the dry mix (inputs 0 and 1), the room's send (2 and 3)
/// through the reverb and the echo's (4 and 5) through a dotted-eighth echo,
/// summed at the bus level, through tape warmth where the song asks for
/// it, then the master; out on 0 and 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Mixdown {
    pub bpm: f32,
    pub bus: crate::score::Bus,
}

crate::song::kind!(Mixdown {
    hit: NoNotes,
    ports: {},
    shape: |_| Shape { audio_in: 6, audio_out: 2, class: Class::Mix, ..Shape::default() },
    make: |m, _| MixdownNode::new(*m),
    playable: |_| true,
});

struct MixdownNode {
    set: Mixdown,
    reverb: Reverb,
    echo: Echo,
    tape: Stereo<Tape>,
    master: Master,
}

impl MixdownNode {
    fn new(set: Mixdown) -> MixdownNode {
        let mut reverb = Reverb::new(SR);
        reverb.set(&[2.4, 0.42, 1.0, 0.015, 0.35, 180.0, 0.0, 1.0]);
        let dotted_eighth = (0.75 * 60.0 / set.bpm).clamp(0.05, 1.8);
        let mut echo = Echo::new(SR);
        echo.set(&[dotted_eighth, 0.36, 260.0, 0.45, 0.8]);
        let mut tape = Stereo::new(|| Tape::new(SR));
        tape.set(&[clamp_finite(set.bus.lofi, 0.0, 1.0, 0.0)]);
        let mut m = master(SR);
        m.set(&MasterSettings::BAND.values());
        MixdownNode {
            set,
            reverb,
            echo,
            tape,
            master: m,
        }
    }
}

impl Node for MixdownNode {
    fn reset(&mut self) {
        self.reverb.reset();
        self.echo.reset();
        self.tape.reset();
        self.master.reset();
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let n = cx.frames().min(Q);
        let bus_level = clamp_finite(self.set.bus.level, 0.0, 4.0, 1.0);
        let lofi_on = self.set.bus.lofi > 0.001;
        let ins: [&[f32]; 6] = std::array::from_fn(|c| cx.input(c));
        let at = |c: usize, i: usize| ins.get(c).and_then(|b| b.get(i)).copied().unwrap_or(0.0);
        for i in 0..n {
            let [wl, wr] = self.reverb.run([at(2, i), at(3, i)]);
            let [tl, tr] = self.echo.run([at(4, i), at(5, i)]);
            let mut sum = [
                (at(0, i) + wl * 0.55 + tl * 0.5) * bus_level,
                (at(1, i) + wr * 0.55 + tr * 0.5) * bus_level,
            ];
            if lofi_on {
                sum = self.tape.run(sum);
            }
            let [ol, or] = self.master.run(sum);
            for (o, v) in [ol, or].into_iter().enumerate() {
                if let Some(x) = cx.output(o).get_mut(i) {
                    *x = if v.is_finite() { v } else { 0.0 };
                }
            }
        }
        Activity::Advance
    }
}

/// A custom [`Voice`] as a track's instrument: how to make it afresh (a
/// node is made for every song it plays in). Two are the same where they
/// are one recipe.
#[derive(Clone)]
pub struct Own(Arc<dyn Fn() -> Box<dyn Voice> + Send + Sync>);

impl Own {
    pub fn new(make: impl Fn() -> Box<dyn Voice> + Send + Sync + 'static) -> Own {
        Own(Arc::new(make))
    }
}

impl PartialEq for Own {
    fn eq(&self, o: &Own) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}

impl std::fmt::Debug for Own {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Own")
    }
}

crate::song::kind!(Own {
    hit: Sound,
    ports: {},
    shape: |_| Shape { audio_out: 2, ..Shape::default() },
    make: |o, _| Voiced { voice: (o.0)(), buf: [0.0; 2 * Q] },
    playable: |_| true,
});

struct Voiced {
    voice: Box<dyn Voice>,
    buf: [f32; 2 * Q],
}

impl Node for Voiced {
    fn reset(&mut self) {
        self.voice.hush();
    }

    /// Each strike on its frame, lasting its written frames; a late start
    /// (after a seek) strikes what is left of a note that holds and skips
    /// one that does not.
    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let n = cx.frames().min(Q);
        let Some(buf) = self.buf.get_mut(..2 * n) else {
            return Activity::Advance;
        };
        buf.fill(0.0);
        let mut done = 0;
        for e in cx.events() {
            let What::On { hit, velocity, elapsed, span } = e.what else {
                continue;
            };
            let at = (e.at as usize).min(n);
            if let Some(part) = buf.get_mut(2 * done..2 * at) {
                self.voice.render(part);
                done = at;
            }
            let Some(&sound) = cx.hit::<Sound>(hit) else {
                continue;
            };
            if elapsed == 0 {
                self.voice.strike(sound, velocity, span.max(1));
            } else if self.voice.holds() && span > elapsed {
                self.voice.strike(sound, velocity, span - elapsed);
            }
        }
        if let Some(part) = buf.get_mut(2 * done..) {
            self.voice.render(part);
        }
        for (i, [l, r]) in self.buf.as_chunks::<2>().0.iter().take(n).enumerate() {
            if let Some(x) = cx.output(0).get_mut(i) {
                *x = *l;
            }
            if let Some(x) = cx.output(1).get_mut(i) {
                *x = *r;
            }
        }
        Activity::Advance
    }
}
