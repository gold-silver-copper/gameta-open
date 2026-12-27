//! Real-time and offline multi-track score playback on `audio/dsp`,
//! `audio/instruments`, `audio/song` and `audio/play`.

use crate::score::inst::{Instrument, Voice};
use crate::score::{BAR, Bus, Note, Song, Strip, TICKS};
use dsp::{
    Biquad, Compressor, Echo, Master, MasterSettings, Part, Reverb, SR, Stereo, Tape, coef,
    equal_power, master,
};
use std::path::Path;
use std::sync::Arc;

/// Block size rendered per sequencer sub-step (matches `crate::song::Q`).
const BLOCK: usize = crate::song::Q;

/// The room every track is sent to, as [`Reverb`]'s table has its values.
const ROOM: [f32; 8] = [2.4, 0.42, 1.0, 0.015, 0.35, 180.0, 0.0, 1.0];

/// The echo of a song at `bpm`, as [`Echo`]'s table has its values: a dotted eighth.
fn echoes(bpm: f32) -> [f32; 5] {
    let dotted_eighth = (0.75 * 60.0 / bpm).clamp(0.05, 1.8);
    [dotted_eighth, 0.36, 260.0, 6_000.0, 0.8]
}

fn clamp_finite(v: f32, lo: f32, hi: f32, default: f32) -> f32 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        default
    }
}

/// How a track produces sound: a built-in instrument node or a custom [`Voice`].
pub enum Sounding {
    Built(Instrument),
    Own(Box<dyn Voice>),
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

/// Kick-triggered (or track-triggered) ducking envelope.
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
    set: Duck,
    aim: f32,
    dip: f32,
    fall: f32,
    follow: f32,
}

impl DuckState {
    fn new(set: Duck) -> DuckState {
        let depth = clamp_finite(set.depth, 0.0, 1.0, 0.0);
        let release = clamp_finite(set.release, 0.005, 10.0, 0.15);
        let above = clamp_finite(set.above, 0.0, 1.0, 0.0);
        DuckState {
            set: Duck {
                by: set.by,
                depth,
                release,
                above,
            },
            aim: 0.0,
            dip: 0.0,
            fall: (-3.0 / (release * SR)).exp(),
            follow: coef(SR, 0.002),
        }
    }

    fn hit(&mut self, loud: f32) {
        if loud > 0.0 && loud >= self.set.above {
            self.aim = self.set.depth;
        }
    }

    fn reset(&mut self) {
        self.aim = 0.0;
        self.dip = 0.0;
    }

    fn run(&mut self, buf: &mut [f32]) {
        for [l, r] in buf.as_chunks_mut::<2>().0 {
            self.aim *= self.fall;
            self.dip += (self.aim - self.dip) * self.follow;
            let gain = (1.0 - self.dip).clamp(0.0, 1.0);
            *l *= gain;
            *r *= gain;
        }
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

/// A named bus group that sums tracks, optionally glues them, and sends to FX.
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

struct GroupBus {
    name: String,
    set: Group,
    comp: Option<Compressor>,
    buf: Vec<f32>,
    meter: f32,
}

impl GroupBus {
    fn new(name: &str, set: Group) -> GroupBus {
        let comp = set.glue.map(|g| {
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
        });
        GroupBus {
            name: name.to_string(),
            set,
            comp,
            buf: vec![0.0; BLOCK * 2],
            meter: 0.0,
        }
    }

    fn reset(&mut self) {
        if let Some(c) = &mut self.comp {
            c.reset();
        }
        self.meter = 0.0;
    }
}

/// One live track inside [`Seq`].
pub struct Track {
    pub id: u64,
    pub name: String,
    pub pan: f32,
    pub room: f32,
    pub strip: Strip,
    pub notes: Arc<[Note]>,
    voice: Box<dyn Voice>,
    cursor: usize,
    inserts: InsertState,
    duck: Option<DuckState>,
    group: Option<String>,
    group_idx: Option<usize>,
    meter: f32,
}

impl Track {
    /// Creates a track from a built-in instrument or custom [`Voice`].
    pub fn new(id: u64, sounding: Sounding, strip: Strip, notes: Arc<[Note]>) -> Track {
        let voice = match sounding {
            Sounding::Built(inst) => inst.voice(),
            Sounding::Own(v) => v,
        };
        Track {
            id,
            name: String::new(),
            pan: 0.0,
            room: 0.0,
            strip,
            notes,
            voice,
            cursor: 0,
            inserts: InsertState::new(Inserts::default()),
            duck: None,
            group: None,
            group_idx: None,
            meter: 0.0,
        }
    }
}

/// Multi-track real-time score sequencer and mixer.
pub struct Seq {
    pub bpm: f32,
    pub bus: Bus,
    pub beat: f64,
    pub bars: u32,
    pub playing: bool,
    pub looping: bool,
    pub tracks: Vec<Track>,
    groups: Vec<GroupBus>,
    reverb: Reverb,
    echo: Echo,
    tape: Stereo<Tape>,
    master: Master,
    scratch: Vec<f32>,
    mix_buf: Vec<f32>,
    room_buf: Vec<f32>,
    echo_buf: Vec<f32>,
    hits: Vec<(u64, f32)>,
}

impl Seq {
    /// Builds a [`Seq`] from a composed [`Song`].
    pub fn of(song: &Song) -> Seq {
        let bpm = clamp_finite(song.bpm, 20.0, 320.0, 120.0);
        let mut tracks = Vec::with_capacity(song.tracks.len());
        for t in &song.tracks {
            let notes: Arc<[Note]> = t.all_notes().into();
            let mut tr = Track::new(t.id, Sounding::Built(t.instrument), t.strip, notes);
            tr.name = t.name.clone();
            tr.pan = clamp_finite(t.pan, -1.0, 1.0, 0.0);
            tr.room = clamp_finite(t.room, 0.0, 1.0, 0.0);
            tracks.push(tr);
        }

        let mut reverb = Reverb::new(SR);
        reverb.set(&ROOM);

        let mut echo = Echo::new(SR);
        echo.set(&echoes(bpm));

        let mut tape = Stereo::new(|| Tape::new(SR));
        tape.set(&[clamp_finite(song.bus.lofi, 0.0, 1.0, 0.0)]);

        let mut m = master(SR);
        m.set(&MasterSettings::BAND.values());

        Seq {
            bpm,
            bus: song.bus,
            beat: 0.0,
            bars: song.bars().max(1),
            playing: true,
            looping: false,
            tracks,
            groups: Vec::new(),
            reverb,
            echo,
            tape,
            master: m,
            scratch: vec![0.0; BLOCK * 2],
            mix_buf: vec![0.0; BLOCK * 2],
            room_buf: vec![0.0; BLOCK * 2],
            echo_buf: vec![0.0; BLOCK * 2],
            hits: Vec::with_capacity(32),
        }
    }

    /// Mutable access to track `id`'s strip.
    pub fn strip(&mut self, id: u64) -> Option<&mut Strip> {
        self.tracks.iter_mut().find(|t| t.id == id).map(|t| &mut t.strip)
    }

    /// Track `id`'s notes.
    pub fn notes(&self, id: u64) -> Option<&[Note]> {
        self.tracks.iter().find(|t| t.id == id).map(|t| t.notes.as_ref())
    }

    /// Replaces track `id`'s notes and realigns its playback cursor.
    pub fn set_notes(&mut self, id: u64, notes: Arc<[Note]>) {
        let tick = (self.beat.max(0.0) * f64::from(TICKS)) as u32;
        if let Some(t) = self.tracks.iter_mut().find(|t| t.id == id) {
            t.cursor = notes.partition_point(|n| n.at < tick);
            t.notes = notes;
        }
    }

    /// Inserts a track at index `at`.
    pub fn add(&mut self, at: usize, mut track: Track) {
        let tick = (self.beat.max(0.0) * f64::from(TICKS)) as u32;
        track.cursor = track.notes.partition_point(|n| n.at < tick);
        let pos = at.min(self.tracks.len());
        self.tracks.insert(pos, track);
    }

    /// Removes track `id`, returning it and its previous index.
    pub fn remove(&mut self, id: u64) -> Option<(Track, usize)> {
        let pos = self.tracks.iter().position(|t| t.id == id)?;
        Some((self.tracks.remove(pos), pos))
    }

    /// Sets per-track insert FX.
    pub fn inserts(&mut self, id: u64, set: Inserts) {
        if let Some(t) = self.tracks.iter_mut().find(|t| t.id == id) {
            t.inserts.apply(set);
        }
    }

    /// Sets or clears track-triggered ducking on track `id`.
    pub fn duck(&mut self, id: u64, duck: Option<Duck>) {
        if let Some(t) = self.tracks.iter_mut().find(|t| t.id == id) {
            t.duck = duck.map(DuckState::new);
        }
    }

    /// Defines or replaces a named bus group.
    pub fn group(&mut self, name: &str, group: Group) {
        let idx = if let Some(i) = self.groups.iter().position(|g| g.name == name) {
            if let Some(g) = self.groups.get_mut(i) {
                *g = GroupBus::new(name, group);
            }
            i
        } else {
            self.groups.push(GroupBus::new(name, group));
            self.groups.len() - 1
        };
        for t in &mut self.tracks {
            if t.group.as_deref() == Some(name) {
                t.group_idx = Some(idx);
            }
        }
    }

    /// Routes track `id` to a named bus group (or directly to master when `None`).
    pub fn route(&mut self, id: u64, group: Option<&str>) {
        let idx = group.and_then(|name| self.groups.iter().position(|g| g.name == name));
        if let Some(t) = self.tracks.iter_mut().find(|t| t.id == id) {
            t.group = group.map(str::to_string);
            t.group_idx = idx;
        }
    }

    /// Peak level meter for track `id` (0..1+).
    pub fn meter(&self, id: u64) -> Option<f32> {
        self.tracks.iter().find(|t| t.id == id).map(|t| t.meter)
    }

    /// Peak level meter for bus group `name`.
    pub fn group_meter(&self, name: &str) -> Option<f32> {
        self.groups.iter().find(|g| g.name == name).map(|g| g.meter)
    }

    /// Pre-warms DSP buffers (no-op on zero-latency nodes, resets meters).
    pub fn warm(&mut self) {
        self.tape.set(&[clamp_finite(self.bus.lofi, 0.0, 1.0, 0.0)]);
    }

    /// Jumps to `beat`, silencing tails and re-triggering sustaining notes active there.
    pub fn seek(&mut self, beat: f64) {
        let beat = if beat.is_finite() { beat.max(0.0) } else { 0.0 };
        self.beat = beat;
        let tick = (beat * f64::from(TICKS)) as u32;
        let frames_per_tick = f64::from(SR) * 60.0 / (f64::from(self.bpm.max(20.0)) * f64::from(TICKS));

        for t in &mut self.tracks {
            t.voice.hush();
            t.inserts.reset();
            if let Some(d) = &mut t.duck {
                d.reset();
            }
            t.meter = 0.0;
            t.cursor = t.notes.partition_point(|n| n.at < tick);
            if t.voice.holds() {
                for n in t.notes.iter().take(t.cursor) {
                    let end = n.at.saturating_add(n.len);
                    if end > tick {
                        let rem = ((f64::from(end - tick)) * frames_per_tick).max(1.0) as u64;
                        t.voice.strike(n.sound, n.loud, rem);
                    }
                }
            }
        }
        for g in &mut self.groups {
            g.reset();
        }
        self.reverb.reset();
        self.echo.reset();
        self.tape.reset();
        self.master.reset();
    }

    /// Renders interleaved stereo samples into `out`.
    pub fn render(&mut self, out: &mut [f32]) {
        let total_frames = out.len() / 2;
        if let Some(tail) = out.get_mut(total_frames * 2..) {
            tail.fill(0.0);
        }
        if total_frames == 0 {
            return;
        }
        let mut done = 0usize;
        while done < total_frames {
            let frames = (total_frames - done).min(BLOCK);
            if let Some(dst) = out.get_mut(done * 2..(done + frames) * 2) {
                self.render_block(dst, frames);
            }
            done += frames;
        }
    }

    fn render_block(&mut self, out: &mut [f32], frames: usize) {
        let samples = frames * 2;
        let bpm = f64::from(self.bpm.max(20.0));
        let beats_per_frame = bpm / (60.0 * f64::from(SR));
        let frames_per_tick = f64::from(SR) * 60.0 / (bpm * f64::from(TICKS));
        let total_beats = f64::from(self.bars.max(1) * BAR);

        let beat_start = self.beat;
        let beat_end = if self.playing {
            beat_start + beats_per_frame * frames as f64
        } else {
            beat_start
        };

        let tick_end = (beat_end * f64::from(TICKS)) as u32;
        self.hits.clear();

        if self.playing {
            for t in &mut self.tracks {
                while let Some(note) = t.notes.get(t.cursor) {
                    if note.at > tick_end {
                        break;
                    }
                    let dur = (f64::from(note.len.max(1)) * frames_per_tick).max(1.0) as u64;
                    t.voice.strike(note.sound, note.loud, dur);
                    if self.hits.len() < self.hits.capacity() {
                        self.hits.push((t.id, note.loud));
                    }
                    t.cursor += 1;
                }
            }
            // Deliver ducking triggers from this block's note onsets.
            for t in &mut self.tracks {
                if let Some(duck) = &mut t.duck {
                    for &(src_id, loud) in &self.hits {
                        if src_id == duck.set.by {
                            duck.hit(loud);
                        }
                    }
                }
            }
        }

        let any_solo = self.tracks.iter().any(|t| t.strip.solo);

        if let Some(s) = self.mix_buf.get_mut(..samples) {
            s.fill(0.0);
        }
        if let Some(s) = self.room_buf.get_mut(..samples) {
            s.fill(0.0);
        }
        if let Some(s) = self.echo_buf.get_mut(..samples) {
            s.fill(0.0);
        }
        for g in &mut self.groups {
            if let Some(s) = g.buf.get_mut(..samples) {
                s.fill(0.0);
            }
        }

        let echo_send = clamp_finite(self.bus.echo, 0.0, 1.0, 0.0);

        for t in &mut self.tracks {
            let audible = !t.strip.mute && (!any_solo || t.strip.solo);
            let Some(scratch) = self.scratch.get_mut(..samples) else {
                continue;
            };
            scratch.fill(0.0);
            t.voice.render(scratch);
            t.inserts.run(scratch);
            if let Some(duck) = &mut t.duck {
                duck.run(scratch);
            }

            let level = if audible {
                clamp_finite(t.strip.level, 0.0, 4.0, 0.0)
            } else {
                0.0
            };
            if level == 0.0 {
                t.meter *= 0.82;
                continue;
            }
            let (pl, pr) = equal_power(clamp_finite(t.pan, -1.0, 1.0, 0.0));
            let (lg, rg) = (level * pl, level * pr);
            let room_amt = clamp_finite(t.room, 0.0, 1.0, 0.0);
            let mut peak = 0.0f32;

            let group_idx = t.group_idx.filter(|&gi| gi < self.groups.len());
            let direct = group_idx.is_none();
            let dst = match group_idx.and_then(|gi| self.groups.get_mut(gi)) {
                Some(g) => g.buf.get_mut(..samples),
                None => self.mix_buf.get_mut(..samples),
            };
            let echo_amt = if direct { echo_send * 0.35 } else { 0.0 };
            let room_buf = (room_amt > 0.0)
                .then(|| self.room_buf.get_mut(..samples))
                .flatten();
            let echo_buf = (echo_amt > 0.0)
                .then(|| self.echo_buf.get_mut(..samples))
                .flatten();
            if let Some(dst) = dst {
                let mut room_chunks = room_buf.map(|b| b.as_chunks_mut::<2>().0.iter_mut());
                let mut echo_chunks = echo_buf.map(|b| b.as_chunks_mut::<2>().0.iter_mut());
                for ([sl, sr], [dl, dr]) in
                    scratch.as_chunks::<2>().0.iter().zip(dst.as_chunks_mut::<2>().0)
                {
                    let l = *sl * lg;
                    let r = *sr * rg;
                    peak = peak.max(l.abs()).max(r.abs());
                    *dl += l;
                    *dr += r;
                    if let Some([rl, rr]) = room_chunks.as_mut().and_then(Iterator::next) {
                        *rl += l * room_amt;
                        *rr += r * room_amt;
                    }
                    if let Some([el, er]) = echo_chunks.as_mut().and_then(Iterator::next) {
                        *el += l * echo_amt;
                        *er += r * echo_amt;
                    }
                }
            }
            t.meter = (t.meter * 0.82).max(peak);
        }

        // Process named group buses and sum into master mix + sends.
        for g in &mut self.groups {
            let level = clamp_finite(g.set.level, 0.0, 4.0, 1.0);
            let room = clamp_finite(g.set.room, 0.0, 1.0, 0.0);
            let gecho = clamp_finite(g.set.echo, 0.0, 1.0, 0.0);
            let mut peak = 0.0f32;
            for i in 0..frames {
                let mut l = g.buf.get(i * 2).copied().unwrap_or(0.0);
                let mut r = g.buf.get(i * 2 + 1).copied().unwrap_or(0.0);
                if let Some(comp) = &mut g.comp {
                    [l, r] = comp.run([l, r]);
                }
                l *= level;
                r *= level;
                peak = peak.max(l.abs()).max(r.abs());
                if let Some([ml, mr]) = self.mix_buf.get_mut(i * 2..i * 2 + 2) {
                    *ml += l;
                    *mr += r;
                }
                if room > 0.0
                    && let Some([rl, rr]) = self.room_buf.get_mut(i * 2..i * 2 + 2)
                {
                    *rl += l * room;
                    *rr += r * room;
                }
                if gecho > 0.0
                    && let Some([el, er]) = self.echo_buf.get_mut(i * 2..i * 2 + 2)
                {
                    *el += l * gecho;
                    *er += r * gecho;
                }
            }
            g.meter = (g.meter * 0.82).max(peak);
        }

        // Master bus: room return, echo return, optional tape warmth, master limiter.
        let bus_level = clamp_finite(self.bus.level, 0.0, 4.0, 1.0);
        let lofi_on = self.bus.lofi > 0.001;
        for i in 0..frames {
            let dl = self.mix_buf.get(i * 2).copied().unwrap_or(0.0);
            let dr = self.mix_buf.get(i * 2 + 1).copied().unwrap_or(0.0);
            let rl = self.room_buf.get(i * 2).copied().unwrap_or(0.0);
            let rr = self.room_buf.get(i * 2 + 1).copied().unwrap_or(0.0);
            let el = self.echo_buf.get(i * 2).copied().unwrap_or(0.0);
            let er = self.echo_buf.get(i * 2 + 1).copied().unwrap_or(0.0);

            let [wl, wr] = self.reverb.run([rl, rr]);
            let [tl, tr] = self.echo.run([el, er]);
            let mut sum = [(dl + wl * 0.55 + tl * 0.5) * bus_level, (dr + wr * 0.55 + tr * 0.5) * bus_level];
            if lofi_on {
                sum = self.tape.run(sum);
            }
            let [ol, or] = self.master.run(sum);
            if let Some([dst_l, dst_r]) = out.get_mut(i * 2..i * 2 + 2) {
                *dst_l = if ol.is_finite() { ol } else { 0.0 };
                *dst_r = if or.is_finite() { or } else { 0.0 };
            }
        }

        if self.playing {
            self.beat = beat_end;
            if self.beat >= total_beats {
                if self.looping {
                    self.seek(self.beat - total_beats);
                } else {
                    self.playing = false;
                }
            }
        }
    }
}

impl crate::play::Render for Seq {
    fn render(&mut self, out: &mut [f32]) {
        Seq::render(self, out);
    }
}

/// Offline WAV export of `seq` (`mix.wav` plus per-track stems) into `dir`.
pub fn export(seq: &mut Seq, seconds: f64, dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let frames = (seconds.max(0.0) * f64::from(SR)).ceil() as usize;
    let mut buf = vec![0.0f32; frames * 2];
    seq.seek(0.0);
    seq.playing = true;
    seq.render(&mut buf);
    let mix_path = dir.join("mix.wav");
    crate::play::wav::write(&mix_path, &buf).map_err(|e| format!("{}: {e}", mix_path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::score::inst::Sound;

    #[test]
    fn renders_built_in_nodes_with_finite_signal() {
        let mut s = Song {
            bpm: 120.0,
            chords: vec![0; 4],
            ..Song::default()
        };
        let mut tr = crate::score::Track::new(1, "strings", Instrument::Strings);
        tr.set_notes(vec![Note {
            at: 0,
            len: TICKS * 2,
            sound: Sound::Pitch(60.0),
            loud: 0.8,
        }]);
        s.tracks.push(tr);

        let mut kit = crate::score::Track::new(2, "kit", Instrument::Kit);
        if let Some(k) = crate::score::drum("k") {
            kit.set_notes(vec![Note {
                at: 0,
                len: TICKS / 4,
                sound: k,
                loud: 0.9,
            }]);
        }
        s.tracks.push(kit);

        let mut seq = Seq::of(&s);
        let mut out = vec![0.0f32; (SR as usize) * 2];
        seq.render(&mut out);
        assert!(out.iter().all(|v| v.is_finite()));
        let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(peak > 0.01, "expected audible signal, peak was {peak}");
    }

    /// What a part is set to by hand nobody holds to its table. (The echo's top was
    /// 0.45 where Hz are asked: it came back once, and then was gone.)
    #[test]
    fn the_room_and_the_echo_are_set_within_their_tables() {
        let astray = |table: dsp::Table, values: &[f32]| -> Vec<&str> {
            assert_eq!(table.len(), values.len());
            let all = table.slice().iter().zip(values);
            all.filter(|(p, v)| !(p.lo..=p.hi).contains(*v))
                .map(|(p, _)| p.name)
                .collect()
        };
        assert!(astray(Reverb::PARAMS, &ROOM).is_empty());
        for bpm in [30.0, 60.0, 120.0, 240.0] {
            let own = echoes(bpm);
            assert!(astray(Echo::PARAMS, &own).is_empty(), "{bpm}: {own:?}");
            let [time, back, low, _, ping] = own;
            let was = [time, back, low, 0.45, ping];
            assert_eq!(astray(Echo::PARAMS, &was), ["TONE"]);
        }
    }
}
