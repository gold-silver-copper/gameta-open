//! A beat: the form, the chords and the hook over them from its mood;
//! the 808 and the kicks from its region's pocket, moved by the chords;
//! the hats and the percussion from its hat grammar; then the chords'
//! bed, the answers in the hook's rests and the shadow. A mood, a region
//! and a way with the hats are drawn apart, so two beats share at most
//! some of the three.

use super::harmony::Chord;
use super::hats::{Groove, Mode as Hats};
use super::hook::{
    BAR, BEAT, FLOOR, HookNote, Motif, PHRASE, STEP, Shape, Tuning, breaths, chord_at, seat,
    shadow,
};
use super::mood::{Cast, Colour, MOODS, Mode, Mood, Step, chord};
use super::pocket::{Pocket, Region, glide, strike_pitch};
use crate::pattern::score::Role;
use crate::pattern::time::{Refused, refuse};
use synth::instruments::node::Drum;
use seed::Rng;

/// The seeds a beat is written from, each its own lock group's.
pub(super) struct Seeds {
    /// The song's own number, moved on by each redraw of its form: songs
    /// next to each other take the moods, the regions and the hats in
    /// turn, so no two neighbours share all three.
    pub turn: u64,
    pub form: u64,
    pub harmony: u64,
    pub drums: u64,
    pub bass: u64,
}

/// What is asked of a beat.
pub(super) struct Ask {
    /// The mood and the region, or the form seed's own.
    pub mood: Option<usize>,
    pub region: Option<usize>,
    pub seconds: f64,
    /// 0..1: how busy the hats are, and how many of the pocket's slides
    /// the 808 keeps.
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
    /// A bridge with no drums at all: the bed and the shadow alone.
    bare: bool,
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
            Place::Bridge if self.bare => Drums::None,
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
        bare: false,
    };
    let mut parts = vec![part(Place::Intro, intro, 0.84, Lead::Full)];
    let mut hooks = 0;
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
            _ => Part {
                replies: &[1, 3],
                ..part(place, bars, 0.8, Lead::Calls)
            },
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

/// A beat as it was written.
pub(super) struct Beat {
    pub mood: Mood,
    pub region: Region,
    pub hats: Hats,
    pub shape: Shape,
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

/// The kit and the 808, written bar by bar from the pocket and the
/// grooves. The 808 is written so that a note off the chords cannot be
/// said: a strike is so many semitones over the root of the chord
/// sounding where it falls.
struct Rhythm<'a> {
    harmony: &'a [Chord],
    pocket: Pocket,
    /// The hats of a verse and of a hook.
    grooves: [Groove; 2],
    bass: Rng,
    /// The low E to A are played an octave up (MIDI 40 to 45).
    lifted: bool,
    /// How many of the pocket's slides are kept, 0..1.
    slides: f32,
    /// How hard the hats are played, about 1.
    touch: f32,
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

    /// A strike `over` semitones over the root of the chord at `at`.
    fn strike(&mut self, at: u32, len: u32, over: i32, loud: f32) -> i32 {
        let root = chord_at(self.harmony, at).root;
        let mut midi = strike_pitch(root, over);
        if self.lifted && midi <= 33 {
            midi += 12;
        }
        let bar_end = (at / BAR + 1) * BAR;
        self.sub.push(Strike {
            at,
            len: len.min(bar_end - at).max(1),
            midi,
            loud,
            slide: None,
        });
        midi
    }

    /// The pocket's bar `bar` at `at`: every strike of it, or (`thin`)
    /// the bar's first and those the kick doubles; the kick under those.
    fn low(&mut self, at: u32, bar: u32, thin: bool) {
        let blows: Vec<_> = self.pocket.bar(bar).collect();
        for blow in blows {
            if thin && !(blow.kick || blow.at == 0) {
                continue;
            }
            let tick = at + blow.at;
            let midi = self.strike(tick, blow.len, blow.over, blow.loud);
            if let (Some((wait, span, by)), Some(strike)) = (blow.slide, self.sub.last_mut())
                && self.bass.chance(self.slides)
                && let Some(by) = glide(midi, by)
                && wait + span <= strike.len
            {
                strike.slide = Some((wait, span, by));
            }
            if blow.kick || blow.at == 0 {
                self.hit(Drum::Kick, tick, if blow.at == 0 { 0.95 } else { 0.82 }, 0.0);
            }
        }
    }

    /// The hats and the percussion of `groove` in the bar at `at`,
    /// `place` of its phrase: swung as the pocket is, leaning as the
    /// groove does.
    fn hats(&mut self, at: u32, place: usize, groove: usize, percs: bool) {
        let Some(g) = self.grooves.get(groove) else {
            return;
        };
        let (swing, lean) = (self.pocket.swing, g.hats_lean);
        let mut hits = g.hats(place);
        if percs {
            hits.extend(g.percs(place));
        }
        for h in hits {
            let late = if h.at % (2 * STEP) == STEP { swing } else { 0 };
            let tick = i64::from(at + h.at + late) + i64::from(lean);
            let tick = u32::try_from(tick.max(0)).unwrap_or(at);
            self.hit(h.drum, tick, h.loud * self.touch, h.tune);
        }
    }

    /// One bar of `drums` at `at`: bar `bar` of its part; `hook` in a
    /// hook.
    fn bar(&mut self, drums: Drums, at: u32, bar: u32, hook: bool) {
        match drums {
            Drums::None => {}
            Drums::Tail => {
                if bar.is_multiple_of(2) {
                    self.strike(at, BAR, 0, 0.74);
                }
            }
            Drums::Half => {
                self.strike(at, BAR, 0, 0.78);
                for beat in 0..4 {
                    self.hit(Drum::Hat, at + beat * BEAT, 0.36, 0.0);
                }
            }
            Drums::Light | Drums::Full => {
                let full = drums == Drums::Full;
                self.low(at, bar, !full);
                if bar == 0 && hook {
                    self.hit(Drum::Crash, at, 0.6, 0.0);
                }
                self.hit(Drum::Clap, at + 2 * BEAT, 0.9, 0.0);
                if full {
                    let lean = self.grooves.get(usize::from(hook)).map_or(0, |g| g.snare_lean);
                    let late = u32::try_from(lean.max(0)).unwrap_or(0);
                    self.hit(Drum::Snare, at + 2 * BEAT + late, 0.66, 0.0);
                }
                self.hats(at, bar as usize % 8, usize::from(hook), full);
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
    // (Six moods against five regions: thirty songs in a row before a
    // pair comes round again; the hats step by two, and by one more
    // every fifth song.)
    let turn = seeds.turn;
    let mood_at = (turn % table.len().max(1) as u64) as usize;
    let region_at = (turn % Region::ALL.len() as u64) as usize;
    let hats_at = ((2 * turn + turn / 5) % Hats::ALL.len() as u64) as usize;
    let index = ask.mood.unwrap_or(mood_at) % table.len().max(1);
    let region_at = ask.region.unwrap_or(region_at) % Region::ALL.len();
    let (Some(mood), Some(region), Some(hats)) = (
        table.get(index).copied(),
        Region::ALL.get(region_at).copied(),
        Hats::ALL.get(hats_at).copied(),
    ) else {
        return refuse("no mood to write a beat in");
    };
    let (slow, fast) = region.tempo();
    let bpm = shape.range(slow, fast + 1.0).floor() as u32;
    let mut parts = form(ask.seconds, bpm);
    let bare = shape.chance(0.4);
    for part in &mut parts {
        part.bare = bare && part.place == Place::Bridge;
    }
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
    let hook_shape = rng.pick(mood.hooks).copied().unwrap_or(Shape::Lean);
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
    let motif = Motif::write(&mut rng, cell_bars, hook_shape);
    let (mut hook, mut shade) = (Vec::new(), Vec::new());
    let (mut sections, mut mutes, mut cuts) = (Vec::new(), Vec::new(), Vec::new());
    let mut start_bar = 0;
    for (i, part) in parts.iter().enumerate() {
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
        let into_hook = parts.get(i + 1).is_some_and(|next| next.place == Place::Hook);
        // The breath before the drop: half a beat of nothing after a
        // bridge; after a verse, often, the drums and the 808 cut out
        // and the hook's last notes hang alone.
        if part.place == Place::Bridge {
            mutes.push((to - BEAT / 2, to));
        } else if part.place == Place::Verse && into_hook && shape.chance(0.65) {
            let gap = shape.pick(&[BEAT, 2 * BEAT, 2 * BEAT, BAR]).copied().unwrap_or(BEAT);
            cuts.push((to - gap, to));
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
    let pocket = Pocket::write(region, &mut drums);
    let busy = ask.rolls.clamp(0.0, 1.0);
    let verse = Groove::drawn(hats, bpm, &mut drums, false);
    let dense = drums.chance(0.2 + 0.7 * busy);
    let chorus = Groove::drawn(hats, bpm, &mut drums, dense);
    let lifted = bass.chance(0.3);
    let mut rhythm = Rhythm {
        harmony: &chords,
        pocket,
        grooves: [verse, chorus],
        bass,
        lifted,
        slides: 0.35 + 0.65 * ask.slides.clamp(0.0, 1.0),
        touch: 0.85 + 0.3 * busy,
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
            rhythm.bar(kit, at, bar, part.place == Place::Hook);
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
    // (The kit and the 808 rest through the cuts too.)
    mutes.extend(cuts);
    let silent = |at: u32| mutes.iter().any(|(a, b)| (*a..*b).contains(&at));
    kit.retain(|h| !silent(h.at) && h.at < total);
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
        region,
        hats,
        shape: hook_shape,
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
