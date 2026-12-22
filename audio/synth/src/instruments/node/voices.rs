//! The voices shape: what most families are. A family says what one of its
//! voices is (a [`Player`]: one note at a time) and how its notes share them
//! ([`Family::mono`], [`Family::legato`]); this node does the rest, the same
//! way for all of them:
//!
//! - **A note is its occurrence.** Each voice's owner is the one table of who
//!   holds what: an `On` gives a voice its occurrence; that note's `Off` and
//!   its own values reach that voice and no other. A note whose voice was
//!   taken (stolen, handed on by legato, let go) is no one's: its commands
//!   change nothing.
//! - **Off is the gate.** A note sounds from its `On` until its `Off`, however
//!   long it was written; its written span is a hint for how it is played (a
//!   gesture's length, a short note's damping), and where a sustained note
//!   lands late (`elapsed`) the player enters it at that age; a struck
//!   one-shot strikes from its start ([`Player::start`]).
//! - **Poly** (`mono` false): a voice a note, from the song's pool, all of it
//!   (the written notes never steal). A new note takes a voice that is let go
//!   and silent, else the one let go longest ago, else the oldest held: that
//!   is a steal, counted. A family that says a hit is legato hands the latest
//!   held voice to the new note, which glides there (ownership moves, the
//!   player does not start again).
//! - **Mono** (`mono` true): one player. A new note takes it over: gliding
//!   there where the family says the hit is legato and something sounds,
//!   else starting again. Either way the old note is no longer its own (a
//!   take-over, the rule: not a steal).
//! - **One order a frame:** the frame's events in the engine's order (its
//!   `Off`s and `On`s as written: by start, then by note id); a note's values
//!   on the frame of its `Off` are its release's (read there and kept).
//! - **Per note:** `PITCH` (semitones from the hit's pitch), `GAIN` (dB) and
//!   `TIMBRE` (-1 dark .. 1 bright, what the family makes of it), where the
//!   family has them (found by role and unit), then the
//!   family's own per-note ports;
//!   then its node ports (block rate).
//! - **Honest dormancy, reset in place:** dormant only when every voice is
//!   let go and its player quiet (a sample changes nothing and is silence),
//!   or settled: let go and under -120 dB for [`SETTLE_FRAMES`] frames, it
//!   is put back as made (a voice is never run while free, dormant or not);
//!   a reset puts every player back as it was made ([`Player::restore`]),
//!   allocating nothing.

use super::Outs;
use crate::song::{
    Activity, Curve, Db, Event, Kind, Node, NodeId, NodeRef, Note, Occurrence, Port, PortSpec,
    Prepare, Q, Ratio, Role, Run, Scope, Semitones, SongBuilder, Takes, Value, What, by_role,
};
use std::fmt::Debug;

/// The most per-note values of a family's own, past `PITCH`, `GAIN` and
/// `TIMBRE`; and the most node values.
pub const MOST_EXTRAS: usize = 8;
pub const MOST_SETTINGS: usize = 24;

/// Where a family's own three per-note ports sit, if it has them, found by
/// their role and unit: the first per-note port of role `Pitch` in
/// semitones, of role `Gain` in decibels, of role `Timbre` as a ratio.
#[derive(Clone, Copy, Debug, Default)]
struct Own {
    pitch: Option<u16>,
    gain: Option<u16>,
    timbre: Option<u16>,
}

impl Own {
    fn of(ports: &[PortSpec]) -> Own {
        Own {
            pitch: by_role(ports, Role::Pitch, "Semitones"),
            gain: by_role(ports, Role::Gain, "Db"),
            timbre: by_role(ports, Role::Timbre, "Ratio"),
        }
    }

    fn holds(&self, i: u16) -> bool {
        [self.pitch, self.gain, self.timbre].contains(&Some(i))
    }
}

/// How many of `ports` are per-note and how many node-wide.
const fn scopes(ports: &[PortSpec]) -> (usize, usize) {
    let (mut note, mut node) = (0, 0);
    let mut rest = ports;
    while let [first, tail @ ..] = rest {
        match first.scope {
            Scope::Note => note += 1,
            Scope::Node => node += 1,
        }
        rest = tail;
    }
    (note, node)
}

/// One voice of a family: plays one note at a time.
pub trait Player: Send + 'static {
    type Hit: Copy + PartialEq + Debug + Send + Sync + 'static;

    /// Starts `hit` as hard as `vel` (0..1). Three things, kept apart:
    /// the gate is [`Player::release`] (it sounds until then, whatever was
    /// written); `span` is the written gesture's length (a turn turns
    /// halfway through it, a slide lands at its end, a swell opens two
    /// thirds through: 0 when not known); `elapsed` is how far into the
    /// note it lands (a seek): a sustained player enters there, with no
    /// attack; a struck one-shot may strike from its start.
    fn start(&mut self, hit: &Self::Hit, vel: f32, span: u64, elapsed: u64);

    /// Takes the note it sounds over to `hit` without starting again (a
    /// legato: its pitch glides there, its envelopes carry on). A family
    /// that slides nothing starts again.
    fn slide(&mut self, hit: &Self::Hit, vel: f32, span: u64) {
        self.start(hit, vel, span, 0);
    }

    /// The note is let go: it dies away as the instrument does.
    fn release(&mut self);

    /// From this sample: `pitch` semitones from the hit's pitch, `timbre`
    /// (-1 .. 1), and the family's own per-note values, in port order. Called
    /// every frame for a held voice, and on the frame of its `Off`.
    fn express(&mut self, pitch: f32, timbre: f32, extras: &[f32]);

    /// The family's node values, in port order: given when they change,
    /// and again whenever the voice is put back as made (a voice put to rest
    /// keeps its settings). A family with none needs none.
    fn set(&mut self, _settings: &[f32]) {}

    /// The next sample, left and right.
    fn run(&mut self) -> [f32; 2];

    /// Whether it is silent and nothing in it moves until it is started: a
    /// sample is exact silence and changes nothing.
    fn quiet(&self) -> bool;

    /// Put back exactly as `made` is, allocating nothing.
    fn restore(&mut self, made: &Self);

    /// Told, just before it starts a note, how many other notes are held
    /// (an organ's percussion sounds only on a key struck alone).
    fn joins(&mut self, _held: usize) {}
}

/// What all of a family's voices sound through, summed: an instrument's
/// body, a cabinet. `()` is none (its voices as they are).
pub trait Room: Send + 'static {
    /// The family's node values, in port order: when they change, and again
    /// whenever the room is put back as made.
    fn set(&mut self, settings: &[f32]);

    /// The next sample of it, given its voices' sum and how many notes are
    /// held (a Leslie that speeds up under held chords).
    fn run(&mut self, x: [f32; 2], held: usize) -> [f32; 2];

    /// Put back exactly as `made` is, allocating nothing.
    fn restore(&mut self, made: &Self);
}

impl Room for () {
    fn set(&mut self, _settings: &[f32]) {}

    fn run(&mut self, x: [f32; 2], _held: usize) -> [f32; 2] {
        x
    }

    fn restore(&mut self, _made: &()) {}
}

/// A family on the voices shape: its presets are its recipes.
pub trait Family: Kind<Hit: Copy> + Clone + Debug + PartialEq {
    type Player: Player<Hit = Self::Hit>;
    type Room: Room;

    /// What its voices sound through, at `rate`.
    fn room(&self, rate: f32) -> Self::Room;

    /// One player for its notes (true), or a voice a note (false).
    fn mono(&self) -> bool;

    /// Voice `index` as made, at `rate`.
    fn player(&self, rate: f32, index: usize) -> Self::Player;

    /// Whether `hit` is played legato: taking over the sounding note.
    fn legato(&self, hit: &<Self::Player as Player>::Hit) -> bool {
        is_legato(hit)
    }

    /// The string (bar, course, note area) `hit` sounds on, where the
    /// instrument has one a pitch: a note at a pitch already sounding
    /// strikes that string again and takes it over (no steal), as a
    /// clavinet's or a kora's does. None: each note its own voice.
    fn string(&self, _hit: &<Self::Player as Player>::Hit) -> Option<i32> {
        None
    }

    /// Every kind of hit it plays, by name, at MIDI `pitch` (a pitch inside
    /// [`Family::range`]): what a list of the catalogue shows.
    fn hits(&self, pitch: f32) -> Vec<(&'static str, Self::Hit)>;

    /// The lowest and highest pitch it plays (MIDI).
    fn range(&self) -> (f32, f32);
}

/// A family's hit, as its player takes it.
type HitOf<F> = <<F as Family>::Player as Player>::Hit;

/// One voice: its player, as made, and who has it.
struct Slot<P> {
    player: P,
    made: P,
    owner: Option<Occurrence>,
    held: bool,
    /// When it was struck or let go (a count of the node's events).
    since: u64,
    /// Its note's level (its `GAIN`, kept from its `Off`).
    gain: f32,
    /// Frames it has been let go and under [`SETTLE_LEVEL`]; and whether it
    /// has settled: put back as made, silent until it is struck.
    silent: u32,
    settled: bool,
    /// The string it sounds on ([`Family::string`]).
    string: Option<i32>,
}

/// A voice let go that stays under this (-120 dB) for [`SETTLE_FRAMES`]
/// frames has rung out: it is put back as it was made, and is free. (So a
/// player with no exact silence of its own still falls to one, and what it
/// would have played under that is nothing anyone hears.)
pub const SETTLE_LEVEL: f32 = 1e-6;
pub const SETTLE_FRAMES: u32 = 4_096;

impl<P: Player> Slot<P> {
    fn free(&self) -> bool {
        !self.held && (self.settled || self.player.quiet())
    }

    fn sounding(&self) -> bool {
        !self.free()
    }
}

/// The node of a family on the voices shape.
pub struct Voices<F: Family> {
    slots: Vec<Slot<F::Player>>,
    /// Its room, as made, and how long its voices have been silent and it
    /// under [`SETTLE_LEVEL`]; settled: put back as made, it is not run
    /// (nothing in, nothing out) until a voice sounds again.
    room: F::Room,
    room_made: F::Room,
    room_silent: u32,
    room_settled: bool,
    family: F,
    clock: u64,
    /// The node values last given the players (none: give them again).
    applied: Option<[f32; MOST_SETTINGS]>,
    /// Which of the kind's ports are per-note extras, and which node values.
    extras: [u16; MOST_EXTRAS],
    extra_count: usize,
    settings: [u16; MOST_SETTINGS],
    setting_count: usize,
    /// Where its own three per-note ports are.
    own: Own,
    out: Outs<2>,
}

/// A port of `F` by index (its unit does not matter for reading it).
fn port<F>(i: u16) -> Port<F, Ratio> {
    Port::new(i)
}

impl<F: Family> Voices<F> {
    /// A family whose own per-note ports (past `PITCH`, `GAIN`, `TIMBRE`)
    /// or node ports do not fit is refused when it is compiled, not cut
    /// short.
    const FITS: () = {
        let (note, node) = scopes(F::PORTS);
        assert!(
            note <= MOST_EXTRAS + 3 && node <= MOST_SETTINGS,
            "a voices family has at most 8 per-note ports of its own and 24 node ports"
        );
    };

    pub fn new(family: &F, prep: Prepare) -> Voices<F> {
        let rate = prep.rate as f32;
        let n = if family.mono() { 1 } else { prep.pool.max(1) };
        let slots = (0..n)
            .map(|i| Slot {
                player: family.player(rate, i),
                made: family.player(rate, i),
                owner: None,
                held: false,
                since: 0,
                gain: 1.0,
                silent: 0,
                // (As made, it is put back as made: free.)
                settled: true,
                string: None,
            })
            .collect();
        let () = Self::FITS;
        let own = Own::of(F::PORTS);
        let mut extras = [0u16; MOST_EXTRAS];
        let mut settings = [0u16; MOST_SETTINGS];
        let (mut extra_count, mut setting_count) = (0, 0);
        for (i, p) in F::PORTS.iter().enumerate() {
            let i = i as u16;
            match p.scope {
                Scope::Note if own.holds(i) => {}
                Scope::Note => {
                    if let Some(x) = extras.get_mut(extra_count) {
                        *x = i;
                        extra_count += 1;
                    }
                }
                Scope::Node => {
                    if let Some(x) = settings.get_mut(setting_count) {
                        *x = i;
                        setting_count += 1;
                    }
                }
            }
        }
        Voices {
            slots,
            room: family.room(rate),
            room_made: family.room(rate),
            room_silent: 0,
            room_settled: true,
            family: family.clone(),
            clock: 0,
            applied: None,
            extras,
            extra_count,
            settings,
            setting_count,
            own,
            out: Outs::new(),
        }
    }
}

/// A level in decibels as a gain (1 for no number).
fn level(db: f32) -> f32 {
    super::gain(db)
}

/// A note's own values over a slice: each looked up once (a lookup is the
/// engine's), read a frame at a time.
struct Reads<'a> {
    pitch: Option<Value<'a>>,
    gain: Option<Value<'a>>,
    timbre: Option<Value<'a>>,
    extras: [Option<Value<'a>>; MOST_EXTRAS],
}

impl<'a> Reads<'a> {
    fn of<F: Family>(cx: &Run<'a>, occ: Occurrence, own: Own, extras: &[u16]) -> Reads<'a> {
        let look = |p: Option<u16>| p.map(|p| cx.note_value(occ, port::<F>(p)));
        let mut all = [None; MOST_EXTRAS];
        for (v, p) in all.iter_mut().zip(extras) {
            *v = look(Some(*p));
        }
        Reads {
            pitch: look(own.pitch),
            gain: look(own.gain),
            timbre: look(own.timbre),
            extras: all,
        }
    }

    /// Frame `i`'s: pitch, gain, timbre, and the extras into `into`.
    fn at(&self, i: usize, into: &mut [f32; MOST_EXTRAS]) -> (f32, f32, f32) {
        for (x, v) in into.iter_mut().zip(&self.extras) {
            if let Some(v) = v {
                *x = v.at(i);
            }
        }
        let read = |v: Option<Value<'a>>, none: f32| v.map_or(none, |v| v.at(i));
        (
            read(self.pitch, 0.0),
            self.gain.map_or(1.0, |v| level(v.at(i))),
            read(self.timbre, 0.0),
        )
    }
}

/// A note's own values at frame `i`: pitch, gain, timbre, extras.
fn values<F: Family>(
    cx: &Run<'_>,
    occ: Occurrence,
    i: usize,
    own: Own,
    extras: &[u16],
    into: &mut [f32; MOST_EXTRAS],
) -> (f32, f32, f32) {
    Reads::of::<F>(cx, occ, own, extras).at(i, into)
}

/// The voice for a new note in a pool: a free one, else the one let go
/// longest ago, else the oldest held (a steal: true).
fn take<P: Player>(slots: &[Slot<P>]) -> (usize, bool) {
    if let Some(i) = slots.iter().position(Slot::free) {
        return (i, false);
    }
    let oldest = |held: bool| {
        slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.held == held)
            .min_by_key(|(_, s)| s.since)
            .map(|(i, _)| i)
    };
    match oldest(false) {
        Some(i) => (i, false),
        None => (oldest(true).unwrap_or(0), true),
    }
}

impl<F: Family> Voices<F> {
    /// An `On` of `hit` for `occ`. Where it goes, in order: the string it
    /// sounds on, if that string sounds (taken over: a legato hit sliding
    /// on the note held there, any other striking it again: no steal); a
    /// mono family's one voice; a legato hit's latest held voice (handed
    /// on, sliding there); else a free voice, the one let go longest
    /// ago, or the oldest held (a steal). A voice that is resting is put back
    /// as made, with the node's settings, before it is struck.
    fn strike(&mut self, e: &Event, hit: &HitOf<F>, vel: f32, span: u64, elapsed: u64) -> bool {
        self.clock += 1;
        let legato = self.family.legato(hit);
        let string = self.family.string(hit);
        let mut stole = false;
        let mut handoff = false;
        let same_string = string
            .and_then(|k| (self.slots.iter()).position(|s| s.string == Some(k) && s.sounding()));
        let i = if let Some(i) = same_string {
            // (Its string's voice: a legato hit slides on the note held
            // there, any other strikes the string again.)
            handoff = legato && self.slots.get(i).is_some_and(|s| s.held);
            i
        } else if self.family.mono() {
            // (The one voice: a legato hit slides on what sounds there,
            // held or ringing: the stated mono take-over.)
            handoff = legato && self.slots.first().is_some_and(Slot::sounding);
            0
        } else {
            // (Polyphonic: only a held note hands on.)
            let latest = (self.slots.iter().enumerate())
                .filter(|(_, s)| legato && s.held)
                .max_by_key(|(_, s)| s.since)
                .map(|(i, _)| i);
            match latest {
                Some(i) => {
                    handoff = true;
                    i
                }
                None => {
                    let (i, s) = take(&self.slots);
                    stole = s;
                    i
                }
            }
        };
        let clock = self.clock;
        let others = (self.slots.iter().enumerate())
            .filter(|(k, s)| *k != i && s.held)
            .count();
        let (given, count) = (self.given(), self.setting_count);
        if let Some(s) = self.slots.get_mut(i) {
            if handoff {
                s.player.slide(hit, vel, span);
            } else {
                if s.free() && !s.settled {
                    // (At rest without having settled: as made, as fresh.)
                    s.player.restore(&s.made);
                    s.player.set(given.get(..count).unwrap_or(&[]));
                }
                s.player.joins(others);
                s.player.start(hit, vel, span, elapsed);
            }
            (s.owner, s.held, s.since, s.gain) = (Some(e.occ), true, clock, 1.0);
            (s.silent, s.settled, s.string) = (0, false, string);
        }
        stole
    }

    /// The node values the players and the room have now (none yet: none).
    fn given(&self) -> [f32; MOST_SETTINGS] {
        self.applied.unwrap_or([0.0; MOST_SETTINGS])
    }

    /// An `Off` for `occ` at frame `at`: its voice, if it still has one, takes
    /// that frame's values and is let go.
    fn let_go(&mut self, cx: &Run<'_>, occ: Occurrence, at: usize) {
        self.clock += 1;
        let clock = self.clock;
        let (own, extras) = (self.own, self.extras);
        let n = self.extra_count;
        let Some(s) = self
            .slots
            .iter_mut()
            .find(|s| s.held && s.owner == Some(occ))
        else {
            return;
        };
        let mut x = [0.0; MOST_EXTRAS];
        let (pitch, gain, timbre) =
            values::<F>(cx, occ, at, own, extras.get(..n).unwrap_or(&[]), &mut x);
        s.player.express(pitch, timbre, x.get(..n).unwrap_or(&[]));
        s.gain = gain;
        s.player.release();
        (s.owner, s.held, s.since) = (None, false, clock);
    }
}

impl<F: Family> Voices<F> {
    /// The room's next sample for its voices' sum `x`: not run while it is
    /// settled and nothing comes in; settled once it and they have been
    /// under [`SETTLE_LEVEL`] for [`SETTLE_FRAMES`] frames (put back as
    /// made, so it is as it would be had it never been run since).
    /// The room's sample of `x`, every voice `free` (as each was left
    /// after this frame) or not.
    fn room_run(&mut self, x: [f32; 2], free: bool) -> [f32; 2] {
        let silent_in = x == [0.0; 2];
        if self.room_settled && silent_in {
            return x;
        }
        self.room_settled = false;
        let held = self.slots.iter().filter(|s| s.held).count();
        let y = self.room.run(x, held);
        let under = |v: [f32; 2]| v.iter().all(|s| s.abs() < SETTLE_LEVEL);
        let quiet = under(x) && under(y) && free;
        self.room_silent = if quiet {
            self.room_silent.saturating_add(1)
        } else {
            0
        };
        if self.room_silent >= SETTLE_FRAMES {
            // (As made, and still set as the song has it.)
            self.room.restore(&self.room_made);
            if let Some(a) = self.applied {
                self.room.set(a.get(..self.setting_count).unwrap_or(&[]));
            }
            (self.room_silent, self.room_settled) = (0, true);
        }
        y
    }
}

impl<F: Family> Node for Voices<F> {
    fn reset(&mut self) {
        for s in &mut self.slots {
            s.player.restore(&s.made);
            (s.owner, s.held, s.since, s.gain) = (None, false, 0, 1.0);
            (s.silent, s.settled, s.string) = (0, true, None);
        }
        self.room.restore(&self.room_made);
        (self.room_silent, self.room_settled) = (0, true);
        self.clock = 0;
        self.applied = None;
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        // The node values (block rate: read on the slice's first frame).
        let mut settings = [0.0f32; MOST_SETTINGS];
        let count = self.setting_count;
        for (v, p) in settings.iter_mut().zip(self.settings.iter().take(count)) {
            *v = cx.value(port::<F>(*p)).at(0);
        }
        let changed = match self.applied {
            Some(a) => a.map(f32::to_bits) != settings.map(f32::to_bits),
            None => true,
        };
        if changed {
            self.applied = Some(settings);
            let given = settings.get(..count).unwrap_or(&[]);
            for s in &mut self.slots {
                s.player.set(given);
            }
            self.room.set(given);
        }
        let n = cx.frames();
        let events = cx.events();
        let mut next = 0;
        let mut steals = 0u32;
        let (own, extras, extra_count) = (self.own, self.extras, self.extra_count);
        let extras = extras.get(..extra_count).unwrap_or(&[]);
        let given = settings;
        let mut i = 0;
        while i < n {
            // This frame's events, in the engine's order.
            while let Some(e) = events.get(next).filter(|e| e.at as usize <= i) {
                next += 1;
                match e.what {
                    What::On {
                        hit,
                        velocity,
                        elapsed,
                        span,
                    } => {
                        if let Some(h) = cx.hit::<HitOf<F>>(hit) {
                            let h = *h;
                            steals += u32::from(self.strike(e, &h, velocity, span, elapsed));
                        }
                    }
                    What::Off => self.let_go(cx, e.occ, i),
                    What::Onset { .. } => {}
                }
            }
            // Up to the next event no voice changes hands: each held
            // note's values are looked up once for these frames, and each
            // voice is run through them, added in at each frame in the
            // voices' order.
            let end = events
                .get(next)
                .map_or(n, |e| (e.at as usize).clamp(i + 1, n));
            let mut sum = [[0.0f32; Q]; 2];
            let mut busy = [false; Q];
            for s in &mut self.slots {
                let reads = match (s.owner, s.held) {
                    (Some(occ), true) => Some(Reads::of::<F>(cx, occ, own, extras)),
                    _ => None,
                };
                for f in i..end {
                    if let Some(reads) = &reads {
                        let mut x = [0.0; MOST_EXTRAS];
                        let (pitch, gain, timbre) = reads.at(f, &mut x);
                        s.player
                            .express(pitch, timbre, x.get(..extras.len()).unwrap_or(&[]));
                        s.gain = gain;
                    }
                    if s.sounding() {
                        let [a, b] = s.player.run();
                        let [sl, sr] = &mut sum;
                        if let (Some(l), Some(r)) = (sl.get_mut(f - i), sr.get_mut(f - i)) {
                            (*l, *r) = (*l + a * s.gain, *r + b * s.gain);
                        }
                        if !s.held {
                            let under = a.abs() < SETTLE_LEVEL && b.abs() < SETTLE_LEVEL;
                            s.silent = if under { s.silent.saturating_add(1) } else { 0 };
                            if s.silent >= SETTLE_FRAMES {
                                // (As made, and still set as the song has it.)
                                s.player.restore(&s.made);
                                s.player.set(given.get(..count).unwrap_or(&[]));
                                (s.settled, s.string) = (true, None);
                            }
                        }
                    }
                    if !s.free()
                        && let Some(b) = busy.get_mut(f - i)
                    {
                        *b = true;
                    }
                }
            }
            let [sl, sr] = sum;
            for (f, ((l, r), busy)) in (i..end).zip(sl.into_iter().zip(sr).zip(busy)) {
                let [l, r] = self.room_run([l, r], !busy);
                self.out.put(0, f, l);
                self.out.put(1, f, r);
            }
            i = end;
        }
        for _ in 0..steals {
            cx.steal();
        }
        self.out.send(cx);
        if self.room_settled && self.slots.iter().all(Slot::free) {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}

/// What a pitched instrument is asked to play: a pitch (MIDI, fractional
/// for microtones) and how it is played. What moves over the note (a bend,
/// a swell of its level, its colour, its mouth) is a curve on it
/// ([`Note::pitch`], [`Note::gain`], [`Note::timbre`], [`Note::mouth`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub pitch: f32,
    pub art: Art,
}

/// How a note is played: one way at a time, so none contradicts another (a
/// note cannot be both legato and muted). What each is is the instrument's
/// own; one it does nothing with is refused when the song is built
/// ([`crate::song::Cannot::Art`]), never silently played plain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Art {
    /// Struck, picked, bowed or sung afresh.
    #[default]
    Plain,
    /// Taking over the note that sounds: glided, slurred, hammered on.
    Legato,
    /// Cut short however long it is written: palm-muted, a sung "ha".
    Short,
    /// Bitten harder at its start.
    Accent,
    /// A stroke of tremolo picking.
    Tremolo,
    /// An upstroke.
    Up,
    /// A dead stroke: the pick and a thud, no note to speak of.
    Dead,
    /// A harmonic, touched on the string.
    Harmonic,
    /// Plucked with a fingertip.
    Finger,
    /// Begun softly and sung harder as it goes.
    Swell,
    /// Begun on one vowel, turned to another halfway.
    Turn,
}

impl Tone {
    /// A pitch, struck afresh.
    pub const fn at(pitch: f32) -> Tone {
        Tone {
            pitch,
            art: Art::Plain,
        }
    }

    /// The same pitch, played legato.
    pub const fn legato(self) -> Tone {
        self.art(Art::Legato)
    }

    /// The same pitch, played as `art` says.
    pub const fn art(self, art: Art) -> Tone {
        Tone { art, ..self }
    }

}

/// Whether `hit` is legato: a [`Tone`] says so itself, and a hit of any other
/// type is not (a family whose own hit is says so: [`Family::legato`]).
pub(crate) fn is_legato(hit: &dyn std::any::Any) -> bool {
    hit.downcast_ref::<Tone>().is_some_and(|t| t.art == Art::Legato)
}

/// The four curves every pitched instrument may move over a note, asked by
/// role whatever its kind calls them: refused when the song is built where
/// it has no such port ([`crate::song::BuildError::NoRole`]).
impl<K: Takes<Hit = Tone>> Note<K> {
    /// Semitones from the note's pitch: a bend, a glide, a slide.
    pub fn pitch(self, curve: Curve<Semitones>) -> Note<K> {
        self.by_role(Role::Pitch, curve)
    }

    /// Its level (dB).
    pub fn gain(self, curve: Curve<Db>) -> Note<K> {
        self.by_role(Role::Gain, curve)
    }

    /// Its colour: -1 dark .. 1 bright, what the instrument makes of it.
    pub fn timbre(self, curve: Curve<Ratio>) -> Note<K> {
        self.by_role(Role::Timbre, curve)
    }

    /// Its mouth: how far a wobble opens, the vowel a choir is shaped to.
    pub fn mouth(self, curve: Curve<Ratio>) -> Note<K> {
        self.by_role(Role::Mouth, curve)
    }
}

/// A node whose hit is a [`Tone`], its kind left behind: a mixed list of
/// instruments is played through these with no match on what each is
/// ([`SongBuilder::tone`]).
#[derive(Clone, Copy, Debug)]
pub struct Toned {
    id: NodeId,
    note: fn(&mut SongBuilder, NodeId, Note<Toned>),
}

impl Takes for Toned {
    type Hit = Tone;
}

impl<K: Kind<Hit = Tone>> From<NodeRef<K>> for Toned {
    fn from(node: NodeRef<K>) -> Toned {
        Toned {
            id: node.id(),
            note: |s, id, note| s.note(NodeRef::<K>::new(id), note.retyped()),
        }
    }
}

impl SongBuilder {
    /// A note for a node whose hit is a [`Tone`], whatever its kind.
    pub fn tone(&mut self, node: Toned, note: Note<Toned>) {
        (node.note)(self, node.id, note)
    }
}

/// A note's timbre where its family has no brightness of its own: its
/// sound tilted about a corner. -1 is the sound low-passed (dark), 0 the
/// sound itself (exactly), 1 its highs doubled (bright). Silence in, it
/// settles to exact zero.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tilt {
    k: f32,
    low: [f32; 2],
    t: f32,
}

impl Tilt {
    /// A tilt about `corner` Hz at `rate`.
    pub fn new(rate: f32, corner: f32) -> Tilt {
        let rate = dsp::rate(rate);
        Tilt {
            k: 1.0 - (-std::f32::consts::TAU * corner / rate).exp(),
            low: [0.0; 2],
            t: 0.0,
        }
    }

    pub fn set(&mut self, timbre: f32) {
        self.t = if timbre.is_finite() {
            timbre.clamp(-1.0, 1.0)
        } else {
            0.0
        };
    }

    pub fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        let mut y = x;
        for ((low, x), y) in self.low.iter_mut().zip(x).zip(y.iter_mut()) {
            *low += self.k * (x - *low);
            if low.abs() < 1e-20 {
                *low = 0.0;
            }
            if self.t != 0.0 {
                *y = *low + (1.0 + self.t) * (x - *low);
            }
        }
        y
    }

    pub fn quiet(&self) -> bool {
        self.low == [0.0; 2]
    }

    /// The same tilt, its memory emptied and its timbre none.
    pub fn fresh(self) -> Tilt {
        Tilt {
            low: [0.0; 2],
            t: 0.0,
            ..self
        }
    }
}
