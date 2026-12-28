//! A dubstep song from a seed. The song's own seed gives its style
//! ([`styles::Style`]), tempo, key, chords, form and pads; three more
//! seeds, one each, give its bass ([`bass::Part`]: the bank of sounds and
//! their phrases), its drums ([`drums::Groove`]) and its tunes (the hook,
//! the melody and what they are played on), so any one of them can be made
//! again with the rest kept ([`Seeds::reroll`]).
//!
//! The form: an intro of 16 bars (the chords and the hook, the beat coming
//! in halfway), a build, a drop (its two halves split by a stop and a fill,
//! the second half switching up), a break, a build, a second drop, and an
//! outro of 16 bars with the beat (what a DJ mixes the next song in over).
//! The notes go to gameta's sequencer; the cues (every kick, snare, bass
//! note and section, in beats) go to the visuals.


use crate::voices::{Bass, BassKind, BassTone, Pulse, Snare, Supersaw, Sweep, bass_sound};
use super::bass::{self, Ending};
use super::drums::{self, Lane};
use synth::score::seq::{Duck, Glue, Group, Inserts, Seq, Sounding, Track as SeqTrack};
use crate::voices::Voice;
use synth::score::{BAR, Bus, Instrument, Note, Section, Song, Sound, Strip, TICKS, Track};

/// Until dub is on the engine: a voice on the old sequencer.
struct Bridge(Box<dyn Voice>);

fn bridged(sound: synth::sheet::Sound) -> Sound {
    match sound {
        synth::sheet::Sound::Pitch(p) => Sound::Pitch(p),
        synth::sheet::Sound::Stroke(_) => Sound::Stroke(0),
    }
}

impl synth::score::Voice for Bridge {
    fn strike(&mut self, sound: Sound, loud: f32, frames: u64) {
        let sound = match sound {
            Sound::Pitch(p) => synth::sheet::Sound::Pitch(p),
            Sound::Drum(_) | Sound::Stroke(_) => synth::sheet::Sound::Stroke("hit"),
        };
        self.0.strike(sound, loud, frames);
    }
    fn render(&mut self, out: &mut [f32]) {
        self.0.render(out);
    }
    fn hush(&mut self) {
        self.0.hush();
    }
    fn holds(&self) -> bool {
        self.0.holds()
    }
}
use std::sync::Arc;
use super::styles::{Dice, Style, sub_seed};

const S: u32 = TICKS / 4;
const B: u32 = BAR * TICKS;

/// The wobble rates a bass note can have (its stroke picks one).
pub const RATES: [f32; 10] = crate::voices::RATES;

/// The tracks, by id. Drums 1..=5, the bass's bank from 100, its sub 106,
/// the tunes from 200, the pads 300, the risers and impacts 400.
pub const KICK: u64 = 1;
pub const SNARE: u64 = 2;
pub const BIG_SNARE: u64 = 3;
pub const HATS: u64 = 4;
pub const FX: u64 = 5;
pub const BANK: u64 = 100;
pub const BANK_SIZE: u64 = 6;
pub const SUB: u64 = 106;
pub const LEAD: u64 = 200;
pub const CHORDS: u64 = 201;
pub const BELL: u64 = 202;
pub const PLUCK: u64 = 203;
pub const PAD: u64 = 300;
pub const RISER: u64 = 400;
pub const IMPACT: u64 = 401;

/// A part of the form.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Intro,
    Build,
    Drop,
    Break,
    Outro,
}

impl Kind {
    /// How hard it hits, 0..1 (what the visuals swing with).
    pub fn energy(self) -> f32 {
        match self {
            Kind::Intro => 0.25,
            Kind::Build => 0.6,
            Kind::Drop => 1.0,
            Kind::Break => 0.35,
            Kind::Outro => 0.2,
        }
    }
}

/// When things happen, in beats from the song's start.
#[derive(Clone, Default, Debug)]
pub struct Cues {
    pub kicks: Vec<f32>,
    pub snares: Vec<f32>,
    /// (start, end, rate a beat) of every bass note of the drops.
    pub wubs: Vec<(f32, f32, f32)>,
    /// (start beat, kind) of every section; a drop's switch-up starts a
    /// second drop section of its own.
    pub sections: Vec<(f32, Kind)>,
    /// The bank's sounds by name ("growl", "talker", "reese"...), inspected in tests.
    #[cfg(test)]
    pub sounds: Vec<&'static str>,
    /// The beats each drop switches up on.
    pub switches: Vec<f32>,
    /// The style's name, inspected in tests.
    #[cfg(test)]
    pub style: &'static str,
}

impl Cues {
    /// The beats every drop starts on (not its switch-up).
    pub fn drops(&self) -> Vec<f32> {
        let mut out = Vec::new();
        let mut was = Kind::Intro;
        for &(b, k) in &self.sections {
            if k == Kind::Drop && was != Kind::Drop {
                out.push(b);
            }
            was = k;
        }
        out
    }
}

/// The seeds a song is made from: its own, and one for each part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seeds {
    pub song: u64,
    pub bass: u64,
    pub drums: u64,
    pub melody: u64,
}

/// The parts of a song with seeds of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reroll {
    Bass,
    Drums,
    Melody,
}

impl Seeds {
    pub fn of(song: u64) -> Seeds {
        Seeds { song, bass: sub_seed(song, 1), drums: sub_seed(song, 2), melody: sub_seed(song, 3) }
    }

    /// The same, with `part` from a seed of its own.
    pub fn reroll(self, part: Reroll) -> Seeds {
        match part {
            Reroll::Bass => Seeds { bass: sub_seed(self.bass, 77), ..self },
            Reroll::Drums => Seeds { drums: sub_seed(self.drums, 77), ..self },
            Reroll::Melody => Seeds { melody: sub_seed(self.melody, 77), ..self },
        }
    }
}

/// What to make: the seeds, and a tempo and key to keep (the next song of
/// a set, mixed in at the tempo playing, in a key that fits).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub seeds: Seeds,
    pub bpm: Option<f32>,
    pub key: Option<i32>,
}

impl Plan {
    pub fn of(seed: u64) -> Plan {
        Plan { seeds: Seeds::of(seed), bpm: None, key: None }
    }
}

/// A song ready to play: its sequencer, the held build it plays on
/// [`crate::dub::player::Control::Build`], their cues, and what it is.
pub struct Made {
    pub seq: Seq,
    /// Eight bars of build (a snare roll from quarters to thirty-seconds,
    /// the kick coming in, the first chord held): the player holds its
    /// last two bars for as long as the build is held.
    pub tension: Seq,
    pub cues: Arc<Cues>,
    pub tension_cues: Arc<Cues>,
    pub bpm: f32,
    pub seconds: f32,
    pub name: String,
    pub seed: u64,
    pub seeds: Seeds,
    pub key: i32,
    /// The bass's root (MIDI), for the riser.
    pub root: i32,
    /// The beat the outro starts on: from there a set mixes the next song in.
    pub mix_out: f32,
    /// Which song this is to whoever plays it (set by the player's owner).
    pub id: u64,
}

/// A chord: its root (semitones above the key) and whether it is major.
#[derive(Clone, Copy)]
struct Chord(i32, bool);

/// Progressions in a minor key, by scale degree: i VI iv V, i VII VI VII,
/// i iv VII III, i VI III VII, i i VI VII, i III iv VI, i i iv iv (deep).
const PROGRESSIONS: [[Chord; 4]; 7] = [
    [Chord(0, false), Chord(8, true), Chord(5, false), Chord(7, true)],
    [Chord(0, false), Chord(10, true), Chord(8, true), Chord(10, true)],
    [Chord(0, false), Chord(5, false), Chord(10, true), Chord(3, true)],
    [Chord(0, false), Chord(8, true), Chord(3, true), Chord(10, true)],
    [Chord(0, false), Chord(0, false), Chord(8, true), Chord(10, true)],
    [Chord(0, false), Chord(3, true), Chord(5, false), Chord(8, true)],
    [Chord(0, false), Chord(0, false), Chord(5, false), Chord(5, false)],
];
/// The natural minor scale, and the key names.
const MINOR: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];
const NAMES: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];

/// The tunes: the hook (eighths on the chord), the melody (two bars on the
/// scale), and what they are played on.
struct Tunes {
    hook: Vec<(u32, i32)>,
    melody: Vec<(u32, u32, i32)>,
    bell: &'static str,
    pluck: &'static str,
    lead: Lead,
}

#[derive(Clone, Copy)]
enum Lead {
    Chip(f32, f32, bool),
    Saw(f32, f32),
}

impl Tunes {
    fn new(style: Style, seed: u64) -> Tunes {
        let mut d = Dice(seed ^ 0x3e70);
        let mut hook = Vec::new();
        let density = if style == Style::Deep { 0.5 } else { 0.8 };
        for i in 0..8 {
            if i == 0 || d.chance(density) {
                hook.push((i * 2, d.pick(&[0, 3, 7, 12, 10, 15, 7, 5], 7)));
            }
        }
        let mut melody = Vec::new();
        let mut s = 0u32;
        let lens: &[u32] = if style == Style::Melodic { &[2, 4, 4, 6, 8, 8] } else { &[2, 2, 4, 4, 6, 8] };
        while s < 32 {
            let len = d.pick(lens, 4).min(32 - s);
            let deg = d.pick(&[0usize, 2, 4, 4, 6, 3, 1, 0], 0);
            let octave = if d.chance(0.25) { 12 } else { 0 };
            melody.push((s, len, MINOR.get(deg).copied().unwrap_or(0) + octave));
            s += len;
        }
        let lead = match style {
            Style::Melodic => Lead::Saw(d.range(0.006, 0.014), d.range(2500.0, 6000.0)),
            Style::Riddim => Lead::Chip(d.range(0.1, 0.2), 0.1, true),
            _ => Lead::Chip(d.range(0.2, 0.4), d.range(0.1, 0.2), false),
        };
        Tunes { hook, melody, bell: d.pick(style.bells(), "glass"), pluck: d.pick(style.plucks(), "pluck"), lead }
    }
}

/// The song of `seed`.
pub fn make(seed: u64) -> Result<Made, String> {
    make_with(Plan::of(seed))
}

/// A pad chord's notes from `base`: none under G3, so the pads stay out
/// of the bass's way.
fn voiced(base: i32, chord: [i32; 3]) -> [i32; 3] {
    chord.map(|iv| {
        let mut p = base + iv;
        while p < 55 {
            p += 12;
        }
        p
    })
}

/// Everything a song's tracks play, gathered as it is written.
#[derive(Default)]
struct Parts {
    kick: Vec<Note>,
    snare: Vec<Note>,
    big: Vec<Note>,
    hats: Vec<Note>,
    fx: Vec<Note>,
    bank: Vec<Vec<Note>>,
    sub: Vec<Note>,
    lead: Vec<Note>,
    chords: Vec<Note>,
    bells: Vec<Note>,
    plucks: Vec<Note>,
    pads: Vec<Note>,
    riser: Vec<Note>,
    impact: Vec<Note>,
}

fn n(at: u32, len: u32, p: i32, loud: f32) -> Note {
    Note { at, len, sound: Sound::Pitch(p as f32), loud }
}

fn beat_of(t: u32) -> f32 {
    t as f32 / TICKS as f32
}

impl Parts {
    /// A drum hit at `at` (ticks) on its lane's track.
    fn drum(&mut self, cues: &mut Cues, at: u32, d: drums::Drum) {
        let Some(sound) = synth::score::drum(d.word) else { return };
        let note = Note { at: at + d.at, len: S, sound, loud: d.loud.min(1.0) };
        match d.lane {
            Lane::Kick => {
                self.kick.push(note);
                cues.kicks.push(beat_of(note.at));
            }
            Lane::Snare => {
                self.snare.push(note);
                self.big.push(note);
                cues.snares.push(beat_of(note.at));
            }
            Lane::Ghost => {
                self.snare.push(note);
                if d.loud > 0.45 {
                    cues.snares.push(beat_of(note.at));
                }
            }
            Lane::Hats => self.hats.push(note),
            Lane::Fx => self.fx.push(note),
        }
    }
}

/// The song `plan` asks for.
pub fn make_with(plan: Plan) -> Result<Made, String> {
    let seeds = plan.seeds;
    let mut d = Dice(seeds.song.wrapping_mul(0x2545_f491_4f6c_dd1d) ^ 0x7465_726d);
    let style = Style::of(seeds.song);
    let bpm = plan.bpm.unwrap_or_else(|| d.pick(style.tempos(), 140.0));
    let key = plan.key.unwrap_or((d.next() % 12) as i32).rem_euclid(12);
    let progs: &[usize] = match style {
        Style::Deep => &[6, 4, 2, 0],
        Style::Melodic => &[0, 3, 5, 1],
        _ => &[0, 1, 2, 3, 4, 5],
    };
    let prog = PROGRESSIONS.get(d.pick(progs, 0)).copied().unwrap_or(PROGRESSIONS[0]);
    let break_prog = if d.chance(0.5) { PROGRESSIONS.get(d.pick(progs, 0)).copied().unwrap_or(prog) } else { prog };
    // the bass's root: the key's note from E1 to D#2
    let bass_root = 28 + (key - 4).rem_euclid(12);
    let form: Vec<(Kind, u32)> = vec![
        (Kind::Intro, 16),
        (Kind::Build, 8),
        (Kind::Drop, d.pick(&[16, 16, 24], 16)),
        (Kind::Break, if style == Style::Melodic { 16 } else { d.pick(&[8, 16], 8) }),
        (Kind::Build, d.pick(&[4, 8], 8)),
        (Kind::Drop, d.pick(&[16, 24], 16)),
        (Kind::Outro, 16),
    ];
    let pad = d.pick(style.pads(), "dark pads");
    let bass = bass::Part::new(style, seeds.bass);
    let groove = drums::Groove::new(style, seeds.drums);
    let tunes = Tunes::new(style, seeds.melody);

    let mut p = Parts { bank: (0..BANK_SIZE).map(|_| Vec::new()).collect(), ..Parts::default() };
    let mut cues = Cues {
        #[cfg(test)]
        sounds: bass.names(),
        #[cfg(test)]
        style: style.name(),
        ..Cues::default()
    };
    let mut bar0 = 0u32;
    let mut drop_no = 0usize;
    for &(kind, bars) in &form {
        cues.sections.push((bar0 as f32 * 4.0, kind));
        let half = bars / 2;
        if kind == Kind::Drop {
            drop_no += 1;
            let at = (bar0 + half) as f32 * 4.0;
            cues.switches.push(at);
            cues.sections.push((at, Kind::Drop));
        }
        for k in 0..bars {
            let at = (bar0 + k) * B;
            let progression = if kind == Kind::Break { break_prog } else { prog };
            let c = progression.get((k % 4) as usize).copied().unwrap_or(Chord(0, false));
            let mut root = bass_root + c.0;
            if root > 40 {
                root -= 12;
            }
            let chord = [c.0, c.0 + if c.1 { 4 } else { 3 }, c.0 + 7];
            let pads = voiced(bass_root + 24, chord);
            let second = kind == Kind::Drop && k >= half;
            let ending = match kind {
                Kind::Drop if k + 1 == half => Ending::Stop,
                Kind::Drop if k % 8 == 7 => Ending::Big,
                Kind::Drop if k % 4 == 3 => Ending::Fill,
                _ => Ending::Full,
            };
            for hit in groove.bar(kind, k, bars, u32::from(second), ending) {
                p.drum(&mut cues, at, hit);
            }
            // the pads: a chord a bar, in a drop one every four bars, low
            let pad_loud = match kind {
                Kind::Intro => 0.5,
                Kind::Build => 0.45,
                Kind::Drop => if style == Style::Melodic { 0.4 } else { 0.28 },
                Kind::Break => 0.6,
                Kind::Outro => 0.45 * (1.0 - k as f32 / bars as f32 * 0.6),
            };
            if kind != Kind::Drop || k % 4 == 0 {
                let len = if kind == Kind::Drop { 4 * B } else { B };
                for pitch in pads {
                    p.pads.push(n(at, len, pitch, pad_loud));
                }
            }
            // the sub alone, under the intro's second half, the break and the outro
            let sub_on = match kind {
                Kind::Intro => k * 2 >= bars,
                Kind::Break => style != Style::Melodic || k * 2 >= bars,
                Kind::Outro => k * 4 < bars * 3,
                _ => false,
            };
            if sub_on {
                p.sub.push(n(at, B - S / 2, root, 0.4));
            }
            let hook_at = |p: &mut Parts, loud: f32| {
                for &(s, iv) in &tunes.hook {
                    p.bells.push(n(at + s * S, 2 * S, bass_root + 36 + c.0 + iv, loud));
                }
            };
            let melody_bar = |notes: &mut Vec<Note>, base: i32, loud: f32| {
                let from = (k % 2) * 16;
                for &(s, len, iv) in &tunes.melody {
                    if (from..from + 16).contains(&s) {
                        notes.push(n(at + (s - from) * S, len * S - S / 4, base + c.0 + iv, loud));
                    }
                }
            };
            match kind {
                Kind::Intro => {
                    if k >= 4 {
                        hook_at(&mut p, 0.45);
                    }
                }
                Kind::Outro => {
                    if k < bars / 2 {
                        hook_at(&mut p, 0.4);
                    }
                }
                Kind::Build => {
                    hook_at(&mut p, 0.35);
                    if k == 0 {
                        p.riser.push(n(at, bars * B - 4 * S, 60, 0.9));
                    }
                }
                Kind::Break => {
                    hook_at(&mut p, 0.4);
                    melody_bar(&mut p.plucks, bass_root + 24, 0.5);
                    if k * 2 >= bars {
                        match style {
                            Style::Melodic => {
                                melody_bar(&mut p.lead, bass_root + 36, 0.7);
                                for pitch in voiced(bass_root + 36, chord) {
                                    p.chords.push(n(at, B - S, pitch, 0.5));
                                }
                            }
                            Style::Brostep => melody_bar(&mut p.lead, bass_root + 36, 0.45),
                            _ => {}
                        }
                    }
                }
                Kind::Drop => {
                    if k == 0 || k == half {
                        p.impact.push(n(at, 2 * B, 40, if k == 0 { 1.0 } else { 0.7 }));
                    }
                    // the bass: the bank trading phrases
                    let h = (drop_no - 1).min(1) * 2 + usize::from(second);
                    let kb = if second { k - half } else { k };
                    for played in bass.bar(h, kb, ending) {
                        let hit = played.hit;
                        let mut pitch = root + hit.iv;
                        if pitch > 45 {
                            pitch -= 12;
                        }
                        let start = at + hit.at * S;
                        let len = hit.len * S - S / 8;
                        if let Some(lane) = p.bank.get_mut(played.sound) {
                            lane.push(Note { at: start, len, sound: bridged(bass_sound(pitch, hit.rate)), loud: hit.loud });
                        }
                        let rate = RATES.get(usize::from(hit.rate)).copied().unwrap_or(0.0);
                        cues.wubs.push((beat_of(start), beat_of(start + hit.len * S), rate));
                    }
                    // the tunes over it, by style
                    match style {
                        Style::Melodic => {
                            melody_bar(&mut p.lead, bass_root + 36, 0.55);
                            if second {
                                for s in [0u32, 3, 6, 10] {
                                    for pitch in voiced(bass_root + 36, chord) {
                                        p.chords.push(n(at + s * S, 2 * S, pitch, 0.45));
                                    }
                                }
                            }
                        }
                        Style::Brostep if drop_no == 2 => melody_bar(&mut p.lead, bass_root + 24, 0.5),
                        Style::Riddim if second && k % 2 == 0 => hook_at(&mut p, 0.3),
                        Style::Deep if k % 4 == 2 => {
                            for &(s, iv) in tunes.hook.iter().take(3) {
                                p.plucks.push(n(at + s * S, 3 * S, bass_root + 24 + c.0 + iv, 0.4));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        bar0 += bars;
    }
    let bars = bar0;
    let outro = form.last().map_or(16, |f| f.1);
    let mix_out = (bars - outro) as f32 * 4.0;
    cues.kicks.sort_by(f32::total_cmp);
    cues.snares.sort_by(f32::total_cmp);

    let duck = style.duck();
    let seq = band(&p, &groove, &bass.bank, &tunes, pad, bpm, bars, duck, seeds.song)?;
    let (tension, tension_cues) = tension(&groove, pad, bpm, bass_root, prog[0], seeds.song)?;
    let seconds = bars as f32 * 240.0 / bpm;
    let name = format!("{}  {} minor  {} bpm", style.name(), NAMES.get(key as usize).copied().unwrap_or("A"), bpm as u32);
    Ok(Made {
        seq,
        tension,
        cues: Arc::new(cues),
        tension_cues: Arc::new(tension_cues),
        bpm,
        seconds,
        name,
        seed: seeds.song,
        seeds,
        key,
        root: bass_root,
        mix_out,
        id: 0,
    })
}

/// A track for the band: its id, name, instrument, notes, pan and room.
type Member<'a> = (u64, &'a str, &'a str, &'a [Note], f32, f32);

/// The groups the band is mixed in: the drums glued hard, the bass held
/// together, the pads and tunes gently.
fn groups(seq: &mut Seq) {
    let glue = |threshold: f32, ratio: f32, attack: f32, release: f32, makeup: f32| Some(Glue { threshold, ratio, attack, release, makeup });
    seq.group("drums", Group { level: 1.0, glue: glue(0.25, 4.0, 0.003, 0.1, 1.5), room: 0.0, echo: 0.0 });
    seq.group("bass", Group { level: 1.0, glue: glue(0.3, 3.0, 0.005, 0.12, 1.3), room: 0.0, echo: 0.0 });
    seq.group("music", Group { level: 1.0, glue: glue(0.25, 2.0, 0.01, 0.2, 1.2), room: 0.0, echo: 0.0 });
}

/// The song's tracks on one sequencer: the kit's and the pads' on gameta's
/// instruments, the bass, the snare, the leads and the sweeps on the
/// film's own voices; grouped, the kick ducking the bass and the pads.
#[allow(clippy::too_many_arguments)]
fn band(p: &Parts, groove: &drums::Groove, bank: &[BassTone], tunes: &Tunes, pad: &str, bpm: f32, bars: u32, duck: (f32, f32, f32), seed: u64) -> Result<Seq, String> {
    let mut song = Song {
        bpm,
        key: 0,
        root: 40,
        form: vec![Section { name: "dub".into(), bars, energy: 1.0, parts: 0xff, prog: 0, rest: vec![] }],
        chords: vec![0; bars as usize],
        chord_bars: 1,
        bus: Bus { lofi: 0.0, echo: 0.16, level: 0.9 },
        ..Song::default()
    };
    // (the tunes' instruments last: one made again takes their channels only)
    let members: [Member; 7] = [
        (KICK, "kick", "kit", &p.kick, 0.0, 0.05),
        (SNARE, "snare", "kit", &p.snare, 0.0, 0.35),
        (HATS, "hats", "kit", &p.hats, 0.15, 0.2),
        (FX, "fx", "kit", &p.fx, -0.1, 0.45),
        (PAD, "pad", pad, &p.pads, 0.0, 0.7),
        (BELL, "bell", tunes.bell, &p.bells, 0.2, 0.55),
        (PLUCK, "pluck", tunes.pluck, &p.plucks, -0.2, 0.45),
    ];
    for (id, name, inst, notes, pan, room) in members {
        let instrument = Instrument::named(inst).ok_or_else(|| format!("no instrument {inst}"))?;
        let mut track = Track::new(id, name, instrument);
        track.pan = pan;
        track.room = room;
        track.set_notes(notes.to_vec());
        song.tracks.push(track);
    }
    let mut seq = Seq::of(&song);
    let own = |seq: &mut Seq, id: u64, voice: Box<dyn Voice>, notes: &[Note], level: f32, room: f32| {
        let mut notes = notes.to_vec();
        notes.sort_by_key(|n| n.at);
        let strip = Strip { level, ..Strip::default() };
        let mut track = SeqTrack::new(id, Sounding::Own(Box::new(Bridge(voice))), strip, notes.into());
        track.room = room;
        seq.add(seq.tracks.len(), track);
    };
    own(&mut seq, BIG_SNARE, Box::new(Snare::new(groove.snare, (seed as u32) | 3)), &p.big, 0.8, 0.15);
    for (i, lane) in p.bank.iter().enumerate() {
        let tone = bank.get(i).copied().unwrap_or(BassTone::plain(BassKind::Wub));
        own(&mut seq, BANK + i as u64, Box::new(Bass::new(tone, bpm)), lane, 0.9, 0.03);
    }
    let mut sub = BassTone::plain(BassKind::Sub);
    sub.sub = 0.6;
    own(&mut seq, SUB, Box::new(Bass::new(sub, bpm)), &p.sub, 0.85, 0.0);
    let lead: Box<dyn Voice> = match tunes.lead {
        Lead::Chip(w, v, crush) => Box::new(Pulse::new(w, v, crush)),
        Lead::Saw(spread, bright) => Box::new(Supersaw::new(spread, bright)),
    };
    let lead_level = if matches!(tunes.lead, Lead::Saw(..)) { 0.7 } else { 0.4 };
    own(&mut seq, LEAD, lead, &p.lead, lead_level, 0.4);
    own(&mut seq, CHORDS, Box::new(Supersaw::new(0.012, 3500.0)), &p.chords, 0.55, 0.5);
    own(&mut seq, RISER, Box::new(Sweep::new(true, (seed as u32) | 1)), &p.riser, 0.6, 0.5);
    own(&mut seq, IMPACT, Box::new(Sweep::new(false, (seed as u32) ^ 0x55)), &p.impact, 0.8, 0.4);

    groups(&mut seq);
    for id in [KICK, SNARE, BIG_SNARE, HATS, FX] {
        seq.route(id, Some("drums"));
    }
    for id in BANK..=SUB {
        seq.route(id, Some("bass"));
    }
    for id in [PAD, LEAD, CHORDS, BELL, PLUCK] {
        seq.route(id, Some("music"));
    }
    // the kick pushes the bass and the pads down, the tunes a little
    let (bass_depth, pad_depth, release) = duck;
    for id in BANK..=SUB {
        seq.duck(id, Some(Duck::by(KICK, bass_depth, release).above(0.5)));
    }
    seq.duck(PAD, Some(Duck::by(KICK, pad_depth, release * 1.3).above(0.5)));
    for id in [LEAD, CHORDS, PLUCK] {
        seq.duck(id, Some(Duck::by(KICK, 0.25, release).above(0.5)));
    }
    // nothing but the bass and the kick under 200 Hz
    let cut = |low_cut: f32| Inserts { low_cut, ..Inserts::default() };
    seq.inserts(PAD, cut(220.0));
    seq.inserts(BELL, cut(300.0));
    seq.inserts(PLUCK, cut(180.0));
    seq.inserts(LEAD, cut(160.0));
    seq.inserts(CHORDS, cut(200.0));
    seq.inserts(HATS, cut(300.0));
    seq.inserts(BIG_SNARE, cut(110.0));
    seq.inserts(SNARE, cut(90.0));
    seq.inserts(RISER, cut(200.0));
    seq.warm();
    Ok(seq)
}

/// The held build: eight bars of the song's kit and its first chord.
fn tension(groove: &drums::Groove, pad: &str, bpm: f32, bass_root: i32, first: Chord, seed: u64) -> Result<(Seq, Cues), String> {
    let bars = 8u32;
    let mut cues = Cues {
        sections: vec![(0.0, Kind::Build)],
        #[cfg(test)]
        style: "build",
        ..Cues::default()
    };
    let (mut kick, mut snare, mut big, mut pads) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (Some(k), Some(s)) = (synth::score::drum("k"), synth::score::drum("s")) else {
        return Err("no kick or snare".into());
    };
    let chord = [first.0, first.0 + if first.1 { 4 } else { 3 }, first.0 + 7];
    for bar in 0..bars {
        let at = bar * B;
        let step = match bar {
            0 | 1 => 4 * S,
            2 | 3 => 2 * S,
            4 | 5 => S,
            _ => S / 2,
        };
        let mut t = 0;
        while t < B {
            let loud = 0.35 + 0.6 * (at + t) as f32 / (bars * B) as f32;
            snare.push(Note { at: at + t, len: S / 2, sound: s, loud });
            cues.snares.push(beat_of(at + t));
            if bar < 4 && t % TICKS == 0 {
                big.push(Note { at: at + t, len: S, sound: s, loud: loud * 0.8 });
            }
            t += step;
        }
        if bar >= 4 {
            for q in 0..4 {
                kick.push(Note { at: at + q * TICKS, len: S, sound: k, loud: 0.85 });
                cues.kicks.push(beat_of(at + q * TICKS));
            }
        }
        for pitch in voiced(bass_root + 24, chord) {
            pads.push(n(at, B, pitch, 0.4 + 0.03 * bar as f32));
        }
    }
    let mut song = Song {
        bpm,
        key: 0,
        root: 40,
        form: vec![Section { name: "build".into(), bars, energy: 1.0, parts: 0xff, prog: 0, rest: vec![] }],
        chords: vec![0; bars as usize],
        chord_bars: 1,
        bus: Bus { lofi: 0.0, echo: 0.2, level: 0.9 },
        ..Song::default()
    };
    let members: [Member; 3] = [(KICK, "kick", "kit", &kick, 0.0, 0.05), (SNARE, "snare", "kit", &snare, 0.0, 0.4), (PAD, "pad", pad, &pads, 0.0, 0.7)];
    for (id, name, inst, notes, pan, room) in members {
        let instrument = Instrument::named(inst).ok_or_else(|| format!("no instrument {inst}"))?;
        let mut track = Track::new(id, name, instrument);
        track.pan = pan;
        track.room = room;
        track.set_notes(notes.to_vec());
        song.tracks.push(track);
    }
    let mut seq = Seq::of(&song);
    let strip = Strip { level: 0.75, ..Strip::default() };
    let mut track = SeqTrack::new(BIG_SNARE, Sounding::Own(Box::new(Bridge(Box::new(Snare::new(groove.snare, (seed as u32) | 5))))), strip, big.into());
    track.room = 0.2;
    seq.add(seq.tracks.len(), track);
    seq.inserts(PAD, Inserts { low_cut: 220.0, ..Inserts::default() });
    seq.inserts(BIG_SNARE, Inserts { low_cut: 110.0, ..Inserts::default() });
    seq.warm();
    Ok((seq, cues))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(plan: Plan) -> Made {
        make_with(plan).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn a_seed_makes_the_same_song_and_another_seed_another() {
        let a = made(Plan::of(1));
        let b = made(Plan::of(1));
        let c = made(Plan::of(2));
        assert_eq!(a.cues.kicks, b.cues.kicks);
        assert_eq!(a.cues.wubs, b.cues.wubs);
        assert_eq!(a.name, b.name);
        assert!(a.cues.kicks != c.cues.kicks || a.name != c.name);
        assert!(a.seconds > 120.0 && !a.cues.wubs.is_empty());
        assert_eq!(a.cues.switches.len(), 2);
    }

    #[test]
    fn the_styles_differ() {
        // songs 12 and 3, and one of each style
        let styles: Vec<Made> = (0..4).map(|s| made(Plan::of(s + 12))).collect();
        let names: Vec<&str> = styles.iter().map(|m| m.cues.style).collect();
        for s in Style::ALL {
            assert!(names.contains(&s.name()), "{names:?}");
        }
        assert_ne!(made(Plan::of(12)).cues.style, made(Plan::of(3)).cues.style);
        // their basses: different banks or a different number of notes
        for (i, a) in styles.iter().enumerate() {
            for b in styles.iter().skip(i + 1) {
                assert!(a.cues.sounds != b.cues.sounds || a.cues.wubs.len() != b.cues.wubs.len(), "{} and {}", a.name, b.name);
            }
        }
        // brostep is busier than deep 140
        let count = |s: Style| styles.iter().find(|m| m.cues.style == s.name()).map_or(0, |m| m.cues.wubs.len());
        assert!(count(Style::Brostep) > count(Style::Deep));
    }

    #[test]
    fn a_reroll_keeps_the_other_parts() {
        let seeds = Seeds::of(7);
        let a = made(Plan::of(7));
        let bass = made(Plan { seeds: seeds.reroll(Reroll::Bass), ..Plan::of(7) });
        assert_eq!(a.cues.kicks, bass.cues.kicks);
        assert_eq!(a.cues.sections, bass.cues.sections);
        assert_eq!(a.name, bass.name);
        assert_ne!(a.cues.wubs, bass.cues.wubs);
        let drums = made(Plan { seeds: seeds.reroll(Reroll::Drums), ..Plan::of(7) });
        assert_eq!(a.cues.wubs, drums.cues.wubs);
        assert_ne!(a.cues.kicks, drums.cues.kicks);
        let melody = made(Plan { seeds: seeds.reroll(Reroll::Melody), ..Plan::of(7) });
        assert_eq!(a.cues.wubs, melody.cues.wubs);
        assert_eq!(a.cues.kicks, melody.cues.kicks);
    }

    #[test]
    fn a_planned_song_keeps_the_tempo_and_key() {
        let m = made(Plan { bpm: Some(147.0), key: Some(14), ..Plan::of(9) });
        assert_eq!(m.bpm, 147.0);
        assert_eq!(m.key, 2);
        assert!((m.mix_out - (m.seconds * m.bpm / 60.0 - 64.0)).abs() < 1e-3);
    }
}
