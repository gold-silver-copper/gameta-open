//! A beat, written from the top down: the form, the chords, the hook over
//! them, the rests the hook leaves, then the 808 (its notes the chords',
//! its slides inside those rests), the kit, the chords' bed, the answers
//! and the shadow. One writer for all six moods.

use super::harmony::Chord;
use super::hook::{
    BAR, BEAT, FLOOR, HookNote, Motif, PHRASE, STEP, Tuning, breaths, chord_at, seat, shadow,
};
use super::mood::{Cast, Colour, MOODS, Mode, Mood, Step, chord};
use crate::score::Role;
use crate::time::{Refused, refuse};
use instruments::node::Drum;
use seed::Rng;

/// The seeds a beat is written from, each its own lock group's.
pub(super) struct Seeds {
    pub form: u64,
    pub harmony: u64,
    pub drums: u64,
    pub bass: u64,
}

/// What is asked of a beat.
pub(super) struct Ask {
    /// The mood, or the form seed's own.
    pub mood: Option<usize>,
    pub seconds: f64,
    /// 0..1: how often the hats roll, and how often the 808 slides.
    pub rolls: f32,
    pub slides: f32,
}

/// How much of the hook a part of the form says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lead {
    /// Every cell.
    Full,
    /// Every other cell: the calls, their answers left to someone else.
    Calls,
    Tacet,
}

/// What the kit and the 808 do in a bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drums {
    /// Nothing: the hook alone.
    None,
    /// The 808 alone, a long note every other bar.
    Tail,
    /// The 808 on the bar line and hats on the beat: the bridge.
    Half,
    /// The kit, the 808's pattern thinned.
    Light,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Intro,
    Hook,
    Verse,
    Bridge,
    Outro,
}

/// A part of the form.
#[derive(Clone, Copy, Debug)]
struct Part {
    place: Place,
    bars: u32,
    heat: f32,
    lead: Lead,
    /// The half-time shadow sounds.
    shadow: bool,
    /// The cells of a phrase (0..4) that are answered.
    replies: &'static [usize],
    /// The 808 and the kick play the song's second pair of patterns.
    alt: bool,
}

impl Part {
    fn name(&self) -> &'static str {
        match self.place {
            Place::Intro => "intro",
            Place::Hook => "hook",
            Place::Verse => "verse",
            Place::Bridge => "bridge",
            Place::Outro => "outro",
        }
    }

    fn role(&self) -> Role {
        match self.place {
            Place::Intro => Role::Open,
            Place::Hook | Place::Verse => Role::Hard,
            Place::Bridge => Role::Quiet,
            Place::Outro => Role::Close,
        }
    }

    /// What the kit and the 808 do in its bar `bar`.
    fn drums(&self, bar: u32) -> Drums {
        match self.place {
            Place::Intro if bar >= 4 => Drums::Tail,
            Place::Intro => Drums::None,
            Place::Hook => Drums::Full,
            Place::Verse if bar >= 8 => Drums::Full,
            Place::Verse => Drums::Light,
            Place::Bridge => Drums::Half,
            Place::Outro => Drums::Tail,
        }
    }
}

/// The form of a beat `seconds` long at `bpm`: the hook alone, then the
/// drop; verses of eight or sixteen bars that leave the hook's answers
/// out; a bridge past the middle of a long one; a last hook; the hook
/// alone again over the 808's tail. Every part is whole phrases of four
/// bars, but the outro, which takes what is left over.
fn form(seconds: f64, bpm: u32) -> Vec<Part> {
    let bars = seconds * f64::from(bpm) / 240.0;
    let total = (((bars / 2.0).round() as u32) * 2).max(24);
    let outro = 4 + total % 4;
    let mut body = total - 4 - outro;
    let intro = if body % 8 == 4 {
        body -= 4;
        8
    } else {
        4
    };
    let units = (body / 8) as usize;
    let bridge = (units >= 5).then(|| (units * 3).div_ceil(5));
    let mut places = Vec::with_capacity(units);
    let mut run = 0;
    for i in 0..units {
        let after_bridge = i > 0 && bridge == Some(i - 1);
        let place = if i == 0 || i + 1 == units || after_bridge {
            run = 0;
            Place::Hook
        } else if bridge == Some(i) {
            Place::Bridge
        } else {
            run += 1;
            if run % 3 == 0 {
                Place::Hook
            } else {
                Place::Verse
            }
        };
        places.push(place);
    }
    let part = |place, bars, heat, lead| Part {
        place,
        bars,
        heat,
        lead,
        shadow: false,
        replies: &[],
        alt: false,
    };
    let mut parts = vec![part(Place::Intro, intro, 0.84, Lead::Full)];
    let (mut hooks, mut verses) = (0, 0);
    let mut i = 0;
    while let Some(&place) = places.get(i) {
        let same = places.iter().skip(i).take_while(|p| **p == place).count();
        // (A verse is sixteen bars at most; a hook may be doubled.)
        let same = same.min(2);
        let bars = 8 * same as u32;
        parts.push(match place {
            Place::Hook => {
                hooks += 1;
                Part {
                    shadow: hooks > 1,
                    replies: if hooks > 1 { &[1, 3] } else { &[3] },
                    ..part(place, bars, 1.0, Lead::Full)
                }
            }
            Place::Bridge => Part {
                shadow: true,
                ..part(place, bars, 0.7, Lead::Tacet)
            },
            _ => {
                verses += 1;
                Part {
                    replies: &[1, 3],
                    alt: verses % 2 == 0,
                    ..part(place, bars, 0.8, Lead::Calls)
                }
            }
        });
        i += same;
    }
    parts.push(Part {
        replies: &[3],
        ..part(Place::Outro, outro, 0.72, Lead::Full)
    });
    parts
}

/// A section of the form, as a chart says it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Sect {
    pub name: &'static str,
    pub role: Role,
    pub bars: u32,
    pub heat: f32,
}

/// A stroke of the kit: ticks from the song's start.
#[derive(Clone, Copy, Debug)]
pub(super) struct Hit {
    pub at: u32,
    pub drum: Drum,
    pub loud: f32,
    /// Semitones: a hat rolled up in pitch.
    pub tune: f32,
}

/// One 808 note. Its slide is a part of it: the ticks into it that the
/// slide begins, the ticks it takes and the semitones it goes.
#[derive(Clone, Copy, Debug)]
pub(super) struct Strike {
    pub at: u32,
    pub len: u32,
    pub midi: i32,
    pub loud: f32,
    pub slide: Option<(u32, u32, i32)>,
}

/// Where an 808 slide goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Glide {
    Fifth,
    OctaveUp,
    OctaveDown,
}

/// The 808's patterns, in sixteenths of a bar.
const PATTERNS: [&[u32]; 6] = [
    &[0, 6, 10],
    &[0, 3, 10],
    &[0, 7, 10],
    &[0, 10, 14],
    &[0, 6, 11],
    &[0, 8, 11],
];

/// A beat as it was written.
pub(super) struct Beat {
    pub mood: Mood,
    pub bpm: u32,
    pub key: i32,
    pub mode: Mode,
    pub lead: Cast,
    pub reply: Cast,
    pub sections: Vec<Sect>,
    /// The chord of every bar.
    pub chords: Vec<Chord>,
    pub kit: Vec<Hit>,
    pub sub: Vec<Strike>,
    pub hook: Vec<HookNote>,
    pub answers: Vec<HookNote>,
    pub bed: Vec<HookNote>,
    /// The second hand's chords, and the hook's half-time shadow.
    pub under: Vec<HookNote>,
}

/// The kit and the 808, written bar by bar. The 808 is written so that a
/// note off the chord cannot be said: a strike is given a tick and takes
/// its pitch from the root of the chord sounding there, and a slide is
/// given only where the hook rests.
struct Rhythm<'a> {
    harmony: &'a [Chord],
    breaths: &'a [(u32, u32)],
    drums: Rng,
    bass: Rng,
    /// The low E to A are played an octave up (MIDI 40 to 45).
    lifted: bool,
    /// Two pairs of patterns: a bar's and its answer's, for the song and
    /// for its second verse.
    patterns: [[&'static [u32]; 2]; 2],
    rolls: f32,
    slides: f32,
    sub: Vec<Strike>,
    kit: Vec<Hit>,
}

impl Rhythm<'_> {
    fn hit(&mut self, drum: Drum, at: u32, loud: f32, tune: f32) {
        self.kit.push(Hit {
            at,
            drum,
            loud: loud.clamp(0.05, 1.0),
            tune,
        });
    }

    /// The MIDI note of the 808 at `tick`: the chord's root, in 28..=45.
    fn anchor(&self, tick: u32) -> i32 {
        let root = chord_at(self.harmony, tick).root;
        // (E1 is the lowest: twelve classes from 28 to 39.)
        let low = 28 + (root - 4).rem_euclid(12);
        if self.lifted && low <= 33 {
            low + 12
        } else {
            low
        }
    }

    /// A strike at `at`, `len` ticks long or to its bar's end, where the
    /// chord may change.
    fn strike(&mut self, at: u32, len: u32, loud: f32) {
        let bar_end = (at / BAR + 1) * BAR;
        let midi = self.anchor(at);
        self.sub.push(Strike {
            at,
            len: len.min(bar_end - at).max(1),
            midi,
            loud,
            slide: None,
        });
    }

    /// Slides the last strike by `glide`, if the hook rests while it
    /// rings: the slide begins and ends inside one rest, a sixteenth or
    /// more after the strike.
    fn answer(&mut self, glide: Glide) {
        let Some(strike) = self.sub.last_mut() else {
            return;
        };
        let (rings_from, rings_to) = (strike.at + STEP, strike.at + strike.len);
        let room = |(from, to): &(u32, u32)| {
            let start = (*from).max(rings_from).next_multiple_of(STEP);
            let end = (*to).min(rings_to);
            (start + STEP <= end).then(|| (start, (end - start).min(2 * STEP)))
        };
        let Some((start, span)) = self.breaths.iter().find_map(room) else {
            return;
        };
        let by = match glide {
            Glide::Fifth => 7,
            Glide::OctaveDown if strike.midi >= 40 => -12,
            Glide::OctaveUp | Glide::OctaveDown => 12,
        };
        strike.slide = Some((start.saturating_sub(strike.at), span, by));
    }

    /// The 808 on `steps` (sixteenths of the bar at `at`), each ringing
    /// to the next, sliding where the hook rests; the kick under each.
    fn low(&mut self, at: u32, steps: &[u32], loud: f32, kick: bool) {
        for (i, step) in steps.iter().enumerate() {
            let next = steps.get(i + 1).copied().unwrap_or(16);
            let tick = at + step * STEP;
            let first = i == 0;
            let rings = next.saturating_sub(*step);
            self.strike(tick, rings * STEP, if first { loud } else { loud * 0.86 });
            if rings >= 3 && self.bass.chance(self.slides) {
                let glides = [Glide::Fifth, Glide::OctaveUp, Glide::OctaveDown];
                let glide = self.bass.pick(&glides).copied().unwrap_or(Glide::Fifth);
                self.answer(glide);
            }
            if kick {
                self.hit(Drum::Kick, tick, if first { 0.95 } else { 0.8 }, 0.0);
            }
        }
    }

    /// Hats every `every` ticks over the bar's first `beats` beats.
    fn hats(&mut self, at: u32, every: u32, beats: u32, loud: f32) {
        for tick in (0..beats * BEAT).step_by(every.max(1) as usize) {
            let on = tick.is_multiple_of(BEAT);
            let touch = loud * if on { 1.0 } else { 0.7 } + 0.05 * self.drums.bipolar();
            self.hit(Drum::Hat, at + tick, touch, 0.0);
        }
    }

    /// A hat roll over the beat at `at`: `divisions` hits spread evenly,
    /// their loudness rising and their tuning going to `bend` semitones.
    fn roll(&mut self, at: u32, divisions: u32, bend: f32) {
        let last = divisions.saturating_sub(1).max(1) as f32;
        for i in 0..divisions {
            let t = i as f32 / last;
            let tick = at + BEAT * i / divisions.max(1);
            self.hit(Drum::Hat, tick, 0.34 + (0.72 - 0.34) * t, bend * t);
        }
    }

    /// One bar of `drums`: bar `bar` of its part, which is `bars` long.
    fn bar(&mut self, drums: Drums, at: u32, (bar, bars): (u32, u32), alt: bool) {
        let pair = self.patterns.get(usize::from(alt)).copied();
        let pattern = pair
            .and_then(|p| p.get(bar as usize % 2).copied())
            .unwrap_or(&[0]);
        match drums {
            Drums::None => {}
            Drums::Tail => {
                if bar.is_multiple_of(2) {
                    self.low(at, &[0], 0.74, false);
                }
            }
            Drums::Half => {
                self.low(at, &[0], 0.78, false);
                self.hats(at, BEAT, 4, 0.36);
            }
            Drums::Light | Drums::Full => {
                let full = drums == Drums::Full;
                let thin = [0, pattern.last().copied().unwrap_or(10)];
                self.low(at, if full { pattern } else { &thin }, 0.92, true);
                if bar == 0 && full {
                    self.hit(Drum::Crash, at, 0.6, 0.0);
                }
                self.hit(Drum::Clap, at + 2 * BEAT, 0.9, 0.0);
                if full {
                    self.hit(Drum::Snare, at + 2 * BEAT, 0.62, 0.0);
                }
                // A roll over the last beat, at the end of a phrase more
                // often than inside it.
                let ends = bar % 4 == 3 || bar + 1 == bars;
                let odds = if ends { 0.9 } else { 0.35 } * self.rolls;
                let rolled = bar % 2 == 1 && self.drums.chance(odds.min(1.0));
                self.hats(at, BEAT / 2, if rolled { 3 } else { 4 }, 0.6);
                if rolled {
                    let divisions = self.drums.pick(&[3, 4, 6, 8]).copied().unwrap_or(4);
                    let bend = if self.drums.chance(0.5) { 4.0 } else { -3.0 };
                    self.roll(at + 3 * BEAT, divisions, bend);
                } else if full && self.drums.chance(0.25) {
                    // An open hat, choked by a closed one.
                    self.hit(Drum::OpenHat, at + 14 * STEP, 0.5, 0.0);
                    self.hit(Drum::Hat, at + 16 * STEP - 1, 0.4, 0.0);
                }
                if self.drums.chance(0.2) {
                    self.hit(Drum::Ghost, at + 15 * STEP, 0.4, 0.0);
                }
            }
        }
    }
}

/// The chords of the bar at `at` on the bed: held, or stabbed.
fn bed_bar(chord: &Chord, at: u32, heat: f32, stabs: bool, out: &mut Vec<HookNote>) {
    let hits: &[(u32, u32)] = if stabs { &[(0, 2), (6, 2)] } else { &[(0, 16)] };
    for (step, len) in hits {
        // (Rootless: the root is the 808's.)
        out.extend(chord.rootless(FLOOR + 2, 4).into_iter().map(|midi| HookNote {
            at: at + step * STEP,
            len: len * STEP,
            midi,
            loud: 0.4 + 0.18 * heat,
        }));
    }
}

/// The second hand's chord at `at`: three notes rolled upward.
fn comp_bar(chord: &Chord, at: u32, heat: f32, out: &mut Vec<HookNote>) {
    let rolled = chord.rootless(FLOOR + 5, 3).into_iter().enumerate();
    out.extend(rolled.map(|(i, midi)| HookNote {
        at: at + i as u32 * STEP / 4,
        len: 2 * BEAT,
        midi,
        loud: 0.36 + 0.14 * heat,
    }));
}

/// An answer in the longest rest of the cell `from..to`: up to three
/// short notes of the chord, climbing, off the beat.
fn reply_in((from, to): (u32, u32), rests: &[(u32, u32)], tune: &Tuning, out: &mut Vec<HookNote>) {
    let inside = |(a, b): &(u32, u32)| ((*a).max(from).next_multiple_of(STEP), (*b).min(to));
    let rest = rests.iter().map(inside).filter(|(a, b)| b > a);
    let Some((start, end)) = rest.max_by_key(|(a, b)| b - a) else {
        return;
    };
    let steps = (end - start) / STEP;
    if steps < 3 {
        return;
    }
    let count = ((steps - 1) / 2).clamp(1, 3) as usize;
    let chord = chord_at(tune.harmony, start);
    let climb = chord.rootless(tune.home + 5, count);
    out.extend(climb.into_iter().enumerate().map(|(i, midi)| HookNote {
        at: start + STEP + 2 * STEP * i as u32,
        len: STEP,
        midi,
        loud: 0.5 + 0.06 * i as f32,
    }));
}

/// Cuts `notes` out of the spans `mutes`: what starts in one is left
/// out, what rings into one stops where it begins.
fn muted(notes: &mut Vec<HookNote>, mutes: &[(u32, u32)]) {
    notes.retain(|n| !mutes.iter().any(|(a, b)| (*a..*b).contains(&n.at)));
    for n in notes.iter_mut() {
        for (a, _) in mutes {
            if n.at < *a && n.at + n.len > *a {
                n.len = a - n.at;
            }
        }
    }
}

/// The beat of `seeds`, as `ask` asks: the same of both, the same beat.
pub(super) fn compose(seeds: &Seeds, ask: &Ask) -> Result<Beat, Refused> {
    let table: &'static [Mood] = &MOODS;
    let mut shape = Rng::stream(seeds.form, 0xa1c4, 0);
    let drawn = shape.below(table.len());
    let index = ask.mood.unwrap_or(drawn) % table.len().max(1);
    let Some(mood) = table.get(index).copied() else {
        return refuse("no mood to write a beat in");
    };
    let bpm = shape.range(mood.bpm.0, mood.bpm.1 + 1.0).floor() as u32;
    let parts = form(ask.seconds, bpm);
    let total = parts.iter().map(|p| p.bars).sum::<u32>() * BAR;

    let mut rng = Rng::stream(seeds.harmony, 0xa1c4, 1 + index as u64);
    let key = rng.below(12) as i32;
    let mode = rng.pick(mood.modes).copied().unwrap_or(Mode::Natural);
    let plain: &[Step] = &[(0, Colour::M9)];
    let turn = rng.pick(mood.turns).copied().unwrap_or(plain);
    let (Some(lead), Some(reply)) = (
        rng.pick(mood.lead).copied(),
        rng.pick(mood.reply).copied(),
    ) else {
        return refuse("a mood with no one to play its hook");
    };
    // The chord of every bar: the progression begun again with each part.
    let bar_chord = |i: u32| {
        let step = turn.get(i as usize % turn.len().max(1)).copied();
        chord(step.unwrap_or((0, Colour::M9)), key)
    };
    let chords: Vec<Chord> = parts
        .iter()
        .flat_map(|part| (0..part.bars).map(bar_chord))
        .collect();
    let (home, span) = seat(key + mode.home(), mood.centre);
    let tune = Tuning {
        harmony: &chords,
        scale: mode.scale(key),
        home,
        span,
    };
    // The hook first: a motif of one bar, or of two.
    let cell_bars = if rng.chance(0.4) { 2 } else { 1 };
    let motif = Motif::write(&mut rng, cell_bars);
    let (mut hook, mut shade) = (Vec::new(), Vec::new());
    let (mut sections, mut mutes) = (Vec::new(), Vec::new());
    let mut start_bar = 0;
    for part in &parts {
        let (from, to) = (start_bar * BAR, (start_bar + part.bars) * BAR);
        let said = tune.statement(&motif, from, part.bars, part.heat);
        if part.shadow {
            shade.extend(shadow(&said, (from, to), &chords));
        }
        let cell_of = |n: &HookNote| (n.at.saturating_sub(from) / motif.cell_ticks.max(1)) as usize;
        match part.lead {
            Lead::Full => hook.extend(said),
            Lead::Calls => hook.extend(said.into_iter().filter(|n| cell_of(n) % 2 == 0)),
            Lead::Tacet => {}
        }
        sections.push(Sect {
            name: part.name(),
            role: part.role(),
            bars: part.bars,
            heat: part.heat,
        });
        // The breath before the drop: half a beat of nothing.
        if part.place == Place::Bridge {
            mutes.push((to - BEAT / 2, to));
        }
        start_bar += part.bars;
    }
    // (A hook note is sounded for `gate` of its written length.)
    for n in &mut hook {
        n.len = ((n.len as f32 * mood.gate) as u32).max(STEP / 2);
    }
    let rests = breaths(&hook, total);
    // Then what answers it: the 808 and the kit, bar by bar, the bed,
    // and the replies in the rests.
    let mut drums = Rng::stream(seeds.drums, 0xa1c4, 2);
    let mut bass = Rng::stream(seeds.bass, 0xa1c4, 3);
    let mut pattern = || drums.pick(&PATTERNS).copied().unwrap_or(&[0]);
    let patterns = [[pattern(), pattern()], [pattern(), pattern()]];
    let rolls = drums.range(0.6, 1.0) * (0.25 + 1.25 * ask.rolls.clamp(0.0, 1.0));
    let lifted = bass.chance(0.3);
    let mut rhythm = Rhythm {
        harmony: &chords,
        breaths: &rests,
        drums,
        bass,
        lifted,
        patterns,
        rolls,
        slides: ask.slides.clamp(0.0, 1.0),
        sub: Vec::new(),
        kit: Vec::new(),
    };
    let (mut bed, mut under, mut answers) = (Vec::new(), Vec::new(), Vec::new());
    let mut start_bar = 0;
    for part in &parts {
        for bar in 0..part.bars {
            let at = (start_bar + bar) * BAR;
            let chord = chord_at(&chords, at);
            let kit = part.drums(bar);
            rhythm.bar(kit, at, (bar, part.bars), part.alt);
            bed_bar(&chord, at, part.heat, mood.stabs, &mut bed);
            if mood.comp.is_some() && matches!(kit, Drums::Light | Drums::Full) {
                comp_bar(&chord, at, part.heat, &mut under);
            }
        }
        let cell = motif.cell_ticks.max(1);
        for k in 0..part.bars * BAR / cell {
            if part.replies.contains(&(k as usize % PHRASE.len())) {
                let from = start_bar * BAR + k * cell;
                reply_in((from, from + cell), &rests, &tune, &mut answers);
            }
        }
        start_bar += part.bars;
    }
    let Rhythm {
        mut sub, mut kit, ..
    } = rhythm;
    if mood.octaves {
        let doubled: Vec<HookNote> = (hook.iter())
            .map(|n| HookNote {
                midi: (n.midi + 12).min(108),
                loud: n.loud * 0.7,
                ..*n
            })
            .collect();
        hook.extend(doubled);
    }
    under.extend(shade);
    for notes in [&mut hook, &mut answers, &mut bed, &mut under] {
        muted(notes, &mutes);
    }
    let silent = |at: u32| mutes.iter().any(|(a, b)| (*a..*b).contains(&at));
    kit.retain(|h| !silent(h.at));
    sub.retain(|s| !silent(s.at));
    for s in &mut sub {
        for (a, _) in &mutes {
            if s.at < *a && s.at + s.len > *a {
                s.len = a - s.at;
                s.slide = s.slide.filter(|(wait, span, _)| wait + span <= s.len);
            }
        }
    }
    Ok(Beat {
        mood,
        bpm,
        key,
        mode,
        lead,
        reply,
        sections,
        chords,
        kit,
        sub,
        hook,
        answers,
        bed,
        under,
    })
}
