//! What is played of a song, for the laws that go round all genres: chords,
//! tunes and strokes, scene by scene, whoever's names they have on the page
//! and whether it has them ready or writes them as it goes.

use super::super::books::shelf;
use super::super::music::What;
use super::super::play::{Instrument, Song};
use super::super::{Beat, Sound, as_written, sounds};
use super::{Scene, scenes_of};
use crate::pattern::tower::genre::Sound as Voice;
use std::collections::BTreeSet;
use synth::instruments::Kind;

/// A bar in ticks: sixteenths and triplets are whole.
const BAR: f64 = 96.0;

/// A tune as it is heard: when (ticks) and how high.
type Tune = Vec<(i64, i32)>;

pub struct Heard {
    scenes: Vec<Scene>,
    beats: Vec<Beat>,
    song: Song,
}

impl Heard {
    /// The first `n` songs of a genre.
    pub fn all(genre: &str, n: u64) -> Vec<Self> {
        (0..n).map(|n| Self::of(genre, n)).collect()
    }

    pub fn of(genre: &str, n: u64) -> Self {
        Self::read(super::super::page(genre, n).unwrap())
    }

    pub fn read(page: String) -> Self {
        let song = as_written("page", &page, shelf).unwrap_or_else(|f| panic!("{f}"));
        Self {
            scenes: scenes_of(&song, &page),
            beats: sounds(&song).unwrap(),
            song,
        }
    }

    fn keep(&self) -> f64 {
        self.song.meter.to_f64()
    }

    /// Where a scene begins and ends, in bars as they sound.
    fn span(&self, s: &Scene) -> (f64, f64) {
        (s.from, s.from + s.bars * self.keep())
    }

    /// The degree of the scale (from 1) that the chord sounding at a bar has for
    /// its root; 0 where nothing is stood on.
    fn chord_at(&self, at: f64) -> i32 {
        let steps = self.song.mode.steps();
        let root = self.song.music.events.iter().find_map(|e| match &e.what {
            What::Stands(c) if e.at.to_f64() <= at && at < e.at.to_f64() + e.len.to_f64() => {
                Some(c.root)
            }
            _ => None,
        });
        root.map_or(0, |root| {
            let up = (root - self.song.key).rem_euclid(12);
            // (A root between two degrees is the lower.)
            (steps.iter().rposition(|x| *x <= up)).map_or(0, |k| k as i32 + 1)
        })
    }

    /// Whether a line of a scene is its chords, broken: one note after another
    /// at one pace, and every one of them in the chord that stands there.
    fn breaks_a_chord(&self, s: &Scene, line: &Tune) -> bool {
        let pace = |w: &[(i64, i32)]| w[1].0 - w[0].0;
        let even = line.windows(2).all(|w| pace(w) == pace(line));
        let in_it = |n: &(i64, i32)| {
            let at = s.from + n.0 as f64 / BAR + 1e-6;
            self.song.music.events.iter().any(|e| match &e.what {
                What::Stands(c) => {
                    let from = e.at.to_f64();
                    from <= at
                        && at < from + e.len.to_f64()
                        && c.tones >> n.1.rem_euclid(12) & 1 != 0
                }
                _ => false,
            })
        };
        line.len() >= 5 && even && line.iter().all(in_it)
    }

    /// That of each of a scene's first eight bars.
    fn chords(&self, s: &Scene) -> Vec<i32> {
        (0..(s.bars as i64).min(8))
            .map(|k| self.chord_at(s.from + (k as f64 + 0.01) * self.keep()))
            .collect()
    }

    fn chair(&self, who: &str) -> Option<Kind> {
        let p = self.song.players.iter().find(|p| &*p.name == who)?;
        Some(p.chair)
    }

    /// The guitars that are the band's wall, not the one that leads.
    fn guitars(&self) -> Vec<&str> {
        let is = |i: &Instrument| matches!(i, Instrument::Sound(Voice::Guitar(_)));
        let all = self.song.players.iter();
        all.filter(|p| is(&p.instrument) && p.chair != Kind::Lead)
            .map(|p| &*p.name)
            .collect()
    }

    fn lows(&self) -> Vec<&str> {
        let all = self.song.players.iter();
        all.filter(|p| p.chair == Kind::Bass)
            .map(|p| &*p.name)
            .collect()
    }

    /// What one player sings in a scene's first `bars`: the top of what is
    /// struck at once, a note struck again and again being one; when
    /// (ticks from the scene's start) and how high.
    fn line(&self, s: &Scene, who: &str, bars: f64) -> Tune {
        let (from, to) = self.span(s);
        let to = to.min(from + bars * self.keep());
        let mut out: Tune = Vec::new();
        for b in self
            .beats
            .iter()
            .filter(|b| b.who == who && from <= b.at && b.at < to)
        {
            let Sound::Note(p) = b.what else { continue };
            let (at, p) = (((b.at - from) * BAR).round() as i64, p.round() as i32);
            match out.last_mut() {
                Some(l) if l.0 == at => l.1 = l.1.max(p),
                _ => out.push((at, p)),
            }
        }
        out.dedup_by_key(|n| n.1);
        out
    }

    /// Who sings in a scene, and what: not the low end, nor who has too few
    /// notes to be known by.
    fn sung(&self, s: &Scene) -> Vec<(String, Tune)> {
        let mut who: Vec<&str> = self.song.players.iter().map(|p| &*p.name).collect();
        who.retain(|w| self.chair(w) != Some(Kind::Bass));
        (who.into_iter())
            .map(|w| (w.to_owned(), self.line(s, w, 4.0)))
            .filter(|(_, l)| is_a_tune(l))
            .collect()
    }

    /// The strokes of a drum in each written bar of the song, as sixteenths.
    fn bars_of(&self, what: Sound) -> Vec<String> {
        let mut out = Vec::new();
        for s in &self.scenes {
            for k in 0..s.bars as i64 {
                let from = s.from + k as f64 * self.keep();
                let mut bar = ['-'; 16];
                for b in &self.beats {
                    if b.what == what && from - 1e-6 <= b.at && b.at < from + self.keep() - 1e-6 {
                        let at = ((b.at - from) * 16.0 + 1e-3) as usize;
                        bar[at.min(15)] = 'x';
                    }
                }
                out.push(bar.iter().collect());
            }
        }
        out
    }
}

/// Whether a line has notes enough to be known by.
fn is_a_tune(l: &[(i64, i32)]) -> bool {
    l.len() >= 5 && different(l.iter().map(|n| n.1)) >= 3
}

/// How many notes of a tune another line has, at the same times and in whatever
/// octave.
fn in_both(tune: &[(i64, i32)], line: &[(i64, i32)]) -> f64 {
    let same = |a: &(i64, i32)| {
        line.iter()
            .any(|b| (a.0 - b.0).abs() <= 1 && (a.1 - b.1) % 12 == 0)
    };
    tune.iter().filter(|a| same(a)).count() as f64
}

/// How much of a tune (0 to 1) another line says, and nothing else.
fn likeness(tune: &[(i64, i32)], line: &[(i64, i32)]) -> f64 {
    in_both(tune, line) / tune.len().max(line.len()).max(1) as f64
}

/// How much of it, whatever else the line goes on to say.
fn told(tune: &[(i64, i32)], line: &[(i64, i32)]) -> f64 {
    in_both(tune, line) / tune.len().max(1) as f64
}

/// Of these lines, the one most of the others are like, the first of them.
fn commonest(all: &[(String, Tune)]) -> Option<(String, Tune)> {
    let count = |t: &Tune| all.iter().filter(|(_, l)| likeness(t, l) >= 0.8).count();
    let (mut best, mut most) = (None, 0);
    for x in all {
        let n = count(&x.1);
        if n > most {
            (best, most) = (Some(x), n);
        }
    }
    best.cloned()
}

/// What a song sings most, that is no riff.
fn tune_of(h: &Heard) -> Option<(String, Tune)> {
    // (What two of the wall play together is their riff, wherever else it is
    // said.)
    let wall = h.guitars();
    let scenes: Vec<Vec<(String, Tune)>> = h.scenes.iter().map(|s| h.sung(s)).collect();
    let mut riffs: Vec<&Tune> = Vec::new();
    for all in &scenes {
        let theirs: Vec<&Tune> = (all.iter())
            .filter(|(who, _)| wall.contains(&who.as_str()))
            .map(|(_, l)| l)
            .collect();
        for (k, l) in theirs.iter().enumerate() {
            if theirs[..k].iter().any(|o| likeness(o, l) >= 0.8) {
                riffs.push(l);
            }
        }
    }
    let is_riff = |l: &Tune| riffs.iter().any(|r| likeness(r, l) >= 0.8);
    // (Nor is a chord broken evenly the tune, where somebody sings another: it
    // is under all of a song, and so said oftener than what is sung over it.)
    let lines = || {
        let each = h.scenes.iter().zip(&scenes);
        each.flat_map(|(s, all)| all.iter().map(move |x| (s, x)))
    };
    let aside = |s: &Scene, l: &Tune| is_riff(l) || h.breaks_a_chord(s, l);
    let some = lines().any(|(s, x)| !aside(s, &x.1));
    let all: Vec<(String, Tune)> = lines()
        .filter(|(s, x)| !some || !aside(s, &x.1))
        .map(|(_, x)| x.clone())
        .collect();
    commonest(&all)
}

impl Heard {
    /// Its home: the eight bars of chords most of its scenes stand on, the
    /// first of them (a song of short scenes only: what they say, again).
    pub fn home(&self) -> Vec<i32> {
        let mut all: Vec<Vec<i32>> = self.scenes.iter().map(|s| self.chords(s)).collect();
        all.retain(|c| c.iter().any(|d| *d != 0));
        let long = all.iter().map(Vec::len).max().unwrap_or(0);
        all.retain(|c| c.len() == long);
        let count = |c: &Vec<i32>| all.iter().filter(|x| *x == c).count();
        let mut best: Option<&Vec<i32>> = None;
        for c in &all {
            if best.is_none_or(|b| count(c) > count(b)) {
                best = Some(c);
            }
        }
        best.map_or(Vec::new(), |b| b.iter().copied().cycle().take(8).collect())
    }

    /// The two bars its drummers play oftenest, of one drum.
    fn beat(&self, what: Sound) -> String {
        let bars = self.bars_of(what);
        let two: Vec<String> = bars
            .chunks(2)
            .map(|c| c.concat())
            .filter(|c| c.contains('x'))
            .collect();
        let count = |c: &String| two.iter().filter(|x| *x == c).count();
        let mut best: Option<&String> = None;
        for c in &two {
            if best.is_none_or(|b| count(c) > count(b)) {
                best = Some(c);
            }
        }
        best.cloned().unwrap_or_default()
    }

    /// Where these strike in a scene, in ticks from its start.
    fn strikes(&self, s: &Scene, is: impl Fn(&Beat) -> bool) -> BTreeSet<i64> {
        let (a, b) = self.span(s);
        self.beats
            .iter()
            .filter(|x| a <= x.at && x.at < b && is(x))
            .map(|x| ((x.at - a) * BAR).round() as i64)
            .collect()
    }
}

impl Heard {
    /// How many of its scenes go on just as the one before: the same players,
    /// notes and strokes, for as long as both last.
    pub fn goes_on(&self) -> usize {
        let played = |s: &Scene, bars: f64| -> Vec<(i64, &str, String)> {
            let (from, _) = self.span(s);
            let mut all: Vec<_> = (self.beats.iter())
                .filter(|b| from <= b.at && b.at < from + bars * self.keep())
                .map(|b| {
                    let at = ((b.at - from) * BAR).round() as i64;
                    (at, b.who.as_str(), format!("{:?}", b.what))
                })
                .collect();
            all.sort();
            all
        };
        let same = |w: &&[Scene]| {
            let bars = w[0].bars.min(w[1].bars);
            played(&w[0], bars) == played(&w[1], bars)
        };
        self.scenes.windows(2).filter(same).count()
    }

    /// Whether it goes anywhere but home, in its chords, its tune or whatever
    /// it says most (which may be a riff), and whether it is home again after.
    /// (A guard against a page that forgets to come home, and no measure of how
    /// well one does: every page that brings its tune and its chords back passes.)
    pub fn goes(&self) -> (bool, bool) {
        let home = self.home();
        let chords = self.scenes.iter().map(|s| {
            let c = self.chords(s);
            !c.iter().zip(&home).all(|(a, b)| a == b)
        });
        let lines: Vec<Vec<(String, Tune)>> = self.scenes.iter().map(|s| self.sung(s)).collect();
        let sung = |tune: &Tune| -> Vec<bool> {
            let best = |all: &Vec<(String, Tune)>| {
                let like = all.iter().map(|(_, l)| likeness(tune, l));
                like.max_by(f64::total_cmp).map(|most| most < 0.5)
            };
            lines.iter().filter_map(best).collect()
        };
        let of = |away: Vec<bool>| {
            let last = away.iter().rposition(|x| *x);
            (last.is_some(), last.is_some_and(|k| k + 1 < away.len()))
        };
        let mut all = vec![of(chords.collect())];
        for line in [tune_of(self), commonest(&lines.concat())] {
            all.extend(line.map(|(_, t)| of(sung(&t))));
        }
        let home =
            all.iter().any(|x| x.1) || self.ends_on_a_cadence(&lines) || self.closes_at_home();
        (all.iter().any(|x| x.0), home)
    }

    /// What everybody plays in a scene's first four bars, the bass as well.
    fn anyone(&self, s: &Scene) -> Vec<Tune> {
        let all = self.song.players.iter();
        all.map(|p| self.line(s, &p.name, 4.0)).collect()
    }

    /// Whether it ends in a `close` on the home chord, straight after a scene
    /// that was home with the tune in it, whoever had it: such a close is a
    /// cadence, and goes nowhere.
    fn closes_at_home(&self) -> bool {
        let [.., before, end] = &self.scenes[..] else {
            return false;
        };
        let last_bar = end.from + (end.bars - 0.99) * self.keep();
        end.role == "close" && self.chord_at(last_bar) == 1 && self.is_home(before)
    }

    fn is_home(&self, s: &Scene) -> bool {
        let there = self.chords(s).iter().zip(&self.home()).all(|(a, b)| a == b);
        let sung = |(_, tune): (String, Tune)| {
            let all = self.anyone(s);
            all.iter().any(|l| likeness(&tune, l) >= 0.5)
        };
        // (The chords most scenes stand on can be an episode's: the tune the song
        // began with, all of it and at its own height, is home over any.)
        let again = |tune: Tune| self.anyone(s).iter().any(|l| told(&tune, l) >= 0.8);
        (there && tune_of(self).is_some_and(sung)) || self.opening().is_some_and(again)
    }

    /// The tune it begins with: the first that is sung, be it by the bass if
    /// nobody else sings there.
    fn opening(&self) -> Option<Tune> {
        self.scenes.iter().find_map(|s| {
            let sung = self.sung(s).into_iter().next().map(|(_, l)| l);
            sung.or_else(|| {
                let mut lows = self.lows().into_iter().map(|w| self.line(s, w, 4.0));
                lows.find(|l| is_a_tune(l))
            })
        })
    }

    /// What the bass begins with where nobody else sings, if somebody sings it
    /// after: a tune, then, and no riff.
    fn begun_by_the_bass(&self) -> Option<Tune> {
        let first = (self.scenes.iter()).find(|s| self.anyone(s).iter().any(|l| is_a_tune(l)))?;
        let tune = self.opening().filter(|_| self.sung(first).is_empty())?;
        let mut after = self.scenes.iter().flat_map(|s| self.sung(s));
        after
            .any(|(_, l)| in_any_key(&tune, &l) >= 0.8)
            .then_some(tune)
    }

    /// Whether its last scene is home but for a last bar or more on the tonic,
    /// which is how a song ends and not where it goes; and its tune (`lines`
    /// are what is sung in each scene) has come back since it was away.
    fn ends_on_a_cadence(&self, lines: &[Vec<(String, Tune)>]) -> bool {
        let home = self.home();
        let away = |c: &[i32]| c.iter().zip(&home).any(|(a, b)| a != b);
        let chords: Vec<Vec<i32>> = self.scenes.iter().map(|s| self.chords(s)).collect();
        let (Some((end, before)), Some((_, tune))) = (chords.split_last(), tune_of(self)) else {
            return false;
        };
        let left = end.iter().rposition(|d| *d != 1).map_or(0, |k| k + 1);
        let Some(last) = before.iter().rposition(|c| away(c)) else {
            return false;
        };
        let said = |all: &Vec<(String, Tune)>| all.iter().any(|(_, l)| likeness(&tune, l) >= 0.5);
        left < end.len() && !away(&end[..left]) && lines[last + 1..].iter().any(said)
    }
}

/// How many of these differ.
fn different<T: Ord>(all: impl IntoIterator<Item = T>) -> usize {
    all.into_iter().collect::<BTreeSet<T>>().len()
}

/// The share of the bars in which two songs are on one chord, over all pairs.
pub fn on_one_chord<T: PartialEq>(loops: &[Vec<T>]) -> f64 {
    let (mut same, mut of) = (0u32, 0u32);
    for (i, a) in loops.iter().enumerate() {
        for b in &loops[..i] {
            same += a.iter().zip(b).filter(|(x, y)| x == y).count() as u32;
            of += 8;
        }
    }
    f64::from(same) / f64::from(of.max(1))
}

/// Songs with one beat between them: how many main beats there are.
pub fn beats_apart(all: &[Heard], drum: Sound) -> usize {
    different(all.iter().map(|h| h.beat(drum)))
}

/// Who a drop is told by.
#[derive(Clone, Copy, Debug)]
pub enum Of {
    Drums,
    Lows,
    Guitars,
}

/// The first four bars of a song's first big scene, as these play them.
fn drop_of(h: &Heard, of: Of) -> Tune {
    let Some(s) = h.scenes.iter().find(|s| s.role == "full") else {
        return Vec::new();
    };
    let (from, to) = h.span(s);
    let who = match of {
        Of::Drums => Vec::new(),
        Of::Lows => h.lows(),
        Of::Guitars => h.guitars(),
    };
    (h.beats.iter())
        .filter(|b| from <= b.at && b.at < to.min(from + 4.0 * h.keep()))
        .filter_map(|b| {
            let what = match (b.what, of) {
                (Sound::Kick, Of::Drums) => 0,
                (Sound::Snare, Of::Drums) => 1,
                (Sound::Drum, Of::Drums) => 2,
                (Sound::Note(p), Of::Lows | Of::Guitars) if who.contains(&b.who.as_str()) => {
                    (p.round() as i32 - h.song.key).rem_euclid(12)
                }
                _ => return None,
            };
            Some((((b.at - from) * BAR).round() as i64, what))
        })
        .collect()
}

pub fn drops_apart(all: &[Heard], of: Of) -> usize {
    different(all.iter().map(|h| drop_of(h, of)).filter(|d| !d.is_empty()))
}

/// In a song's big scenes with guitars, the share of the kicks that fall on a
/// guitar's stroke; and on those of another song, bar for bar.
pub fn feet_on(h: &Heard, guitars: &Heard) -> Option<f64> {
    let big = |h: &Heard| -> Vec<(BTreeSet<i64>, BTreeSet<i64>)> {
        let g = h.guitars();
        (h.scenes.iter().filter(|s| s.role == "full"))
            .map(|s| {
                (
                    h.strikes(s, |b| b.what == Sound::Kick),
                    h.strikes(s, |b| g.contains(&b.who.as_str())),
                )
            })
            .filter(|(k, g)| !k.is_empty() && !g.is_empty())
            .collect()
    };
    let (own, theirs) = (big(h), big(guitars));
    let (mut on, mut of) = (0, 0);
    for ((k, _), (_, g)) in own.iter().zip(theirs.iter().cycle()) {
        on += k.intersection(g).count();
        of += k.len();
    }
    (of > 0).then_some(on as f64 / of as f64)
}

/// Whether a guitar of the wall has a tune somewhere: at least eight notes in
/// four bars, going mostly by a third or less.
pub fn a_guitar_sings(h: &Heard) -> bool {
    let g = h.guitars();
    h.scenes.iter().any(|s| {
        g.iter().any(|who| {
            let l = h.line(s, who, 4.0);
            let near = l
                .windows(2)
                .filter(|w| (w[1].1 - w[0].1).abs() <= 4)
                .count();
            l.len() >= 8 && different(l.iter().map(|n| n.1)) >= 4 && 3 * near >= 2 * (l.len() - 1)
        })
    })
}

/// A line on the steps of its song's scale, two to a step: a note between two
/// steps has a place of its own.
fn on_steps(h: &Heard, line: &Tune) -> Tune {
    let steps = h.song.mode.steps();
    let place = |p: i32| {
        let (octave, up) = (
            (p - h.song.key).div_euclid(12),
            (p - h.song.key).rem_euclid(12),
        );
        let k = steps.iter().rposition(|s| *s <= up).unwrap_or(0);
        let between = i32::from(steps[k] != up);
        2 * (octave * steps.len() as i32 + k as i32) + between
    };
    line.iter().map(|n| (n.0, place(n.1))).collect()
}

/// How much of a tune (0 to 1) a line says from whatever step of the scale it
/// sets out: a tune said again a step up is that tune.
fn moved_likeness(h: &Heard, tune: &Tune, line: &Tune) -> f64 {
    let round = 2 * h.song.mode.steps().len() as i32;
    let (tune, line) = (on_steps(h, tune), on_steps(h, line));
    let from = |by: i32| {
        let same = |a: &(i64, i32)| {
            let there = |b: &(i64, i32)| (a.0 - b.0).abs() <= 1 && (a.1 + by - b.1) % round == 0;
            line.iter().any(there)
        };
        tune.iter().filter(|a| same(a)).count()
    };
    let most = (0..round).step_by(2).map(from).max().unwrap_or(0);
    most as f64 / tune.len().max(line.len()).max(1) as f64
}

/// How much of a tune (0 to 1) a line says, in whatever key and whatever it goes
/// on to say: half step for half step (the answer of a fugue is no line of the
/// home key's).
fn in_any_key(tune: &Tune, line: &Tune) -> f64 {
    let from = |up: i32| {
        let moved: Tune = tune.iter().map(|n| (n.0, n.1 + up)).collect();
        told(&moved, line)
    };
    (0..12).map(from).fold(0.0, f64::max)
}

/// Of a song's big scenes, how many say its tune (half of it at least) as it
/// was first said, how many from whatever step or in another key, be it the
/// bass that has it, and how many there are.
pub fn says_its_tune(h: &Heard) -> [usize; 3] {
    let tune = (h.begun_by_the_bass()).or_else(|| tune_of(h).map(|(_, tune)| tune));
    big_scenes_with(h, &tune.unwrap_or_default())
}

fn big_scenes_with(h: &Heard, tune: &Tune) -> [usize; 3] {
    let full: Vec<&Scene> = h.scenes.iter().filter(|s| s.role == "full").collect();
    let sung =
        |s: &Scene, like: &dyn Fn(&Tune) -> f64| h.sung(s).iter().any(|(_, l)| like(l) >= 0.5);
    let as_first = |s: &&&Scene| sung(s, &|l| likeness(tune, l));
    // (Twelve keys are twelve chances, and a riff of few notes has some of any
    // tune's: there it is asked for nearly whole.)
    let moved = |s: &&&Scene| {
        sung(s, &|l| moved_likeness(h, tune, l))
            || h.anyone(s).iter().any(|l| in_any_key(tune, l) >= 0.8)
    };
    let count = |says: &dyn Fn(&&&Scene) -> bool| full.iter().filter(|s| says(s)).count();
    [count(&as_first), count(&moved), full.len()]
}

/// Of the big scenes, how many have the wall of guitars in them.
pub fn walls(h: &Heard) -> (usize, usize) {
    let g = h.guitars();
    let full: Vec<&Scene> = h.scenes.iter().filter(|s| s.role == "full").collect();
    let has = |s: &&&Scene| !h.strikes(s, |b| g.contains(&b.who.as_str())).is_empty();
    (full.iter().filter(has).count(), full.len())
}

/// Of the bars in which two players both strike, the share in which they
/// strike together.
pub fn as_one(h: &Heard, a: &str, b: &str) -> f64 {
    let (mut same, mut of) = (0, 0);
    for s in &h.scenes {
        let strikes = |who: &str| h.strikes(s, |b| b.who == who);
        let (x, y) = (strikes(a), strikes(b));
        for k in 0..s.bars as i64 {
            let long = BAR * h.keep();
            let bar = |t: &&i64| (**t as f64 / long + 1e-6).floor() as i64 == k;
            let (x, y): (Vec<_>, Vec<_>) = (
                x.iter().filter(bar).collect(),
                y.iter().filter(bar).collect(),
            );
            if !x.is_empty() && !y.is_empty() {
                of += 1;
                same += usize::from(x == y);
            }
        }
    }
    f64::from(same as u32) / f64::from(of.max(1) as u32)
}

/// The chords of the first four bars of each scene that has them: how many
/// different, and whether the last scene is where the first was.
pub fn places(h: &Heard) -> (usize, bool) {
    let mut all: Vec<Vec<i32>> = h.scenes.iter().map(|s| h.chords(s)).collect();
    all.retain(|c| c.len() >= 4 && c.iter().any(|d| *d != 0));
    let all: Vec<&[i32]> = all.iter().map(|c| &c[..4]).collect();
    (different(all.iter().copied()), all.first() == all.last())
}

/// Whether it ends elsewhere than at home: neither on the chords it began on
/// nor on the first of its key. (A fugue settles on that, and began on its
/// subject's.)
pub fn ends_away(h: &Heard) -> bool {
    let rests = (h.scenes.last()).is_some_and(|s| h.chord_at(h.span(s).1 - 0.01) == 1);
    !places(h).1 && !rests
}

/// Whether the first chord it stands on is the first of its key; none if it
/// stands on no chord at all.
pub fn begins_at_home(h: &Heard) -> Option<bool> {
    let first = h.scenes.iter().map(|s| h.chord_at(h.span(s).0 + 0.01));
    first.into_iter().find(|d| *d != 0).map(|d| d == 1)
}

// ---- That they tell a faulty song from a sound one ----------------------

/// A small song: `lines` in a big scene, `more` after it.
fn small(lines: &str, more: &str) -> Heard {
    Heard::read(format!(
        "(use \"rewriting\")
(phrase way (chords (1 2) (6 2) (4 2) (5 2)))
(phrase theme (tune (5 1) (3 1) (4 1) (6 1) (8 2) (7 1) (5 1) (3 1) (4 1) (2 1) (1 1) (2 2) (1 2)))
(phrase riff (free (pulse \"X--X--X-X--X--X-\" (low (low (tune (1 32)))))))
(phrase stomp (grid (kick \"X--X--X-X--X--X-\") (snare \"--------X-------\")))
(song t (bpm 120) (key d minor)
(players (lead cello) (guitars djent) (bass bassgtr) (sub 808-bass) (drums tight-kit))
(section 8 full 0.9 (over way) {lines}) {more})"
    ))
}

const BAND: &str = "(drums (loop stomp)) (guitars (loop riff)) (bass (loop riff)) (sub (loop riff)) (lead (loop (free theme)))";

#[test]
fn a_faulty_song_is_told_from_a_sound_one() {
    let sound = small(BAND, "");
    let same = [small(BAND, ""), small(BAND, "")];
    // Forty songs that are one: one beat, one drop, one loop of chords.
    assert_eq!(beats_apart(&same, Sound::Kick), 1);
    assert_eq!(drops_apart(&same, Of::Drums), 1);
    assert_eq!(drops_apart(&same, Of::Guitars), 1);
    let loops: Vec<Vec<i32>> = same.iter().map(Heard::home).collect();
    assert_eq!(loops[0], [1, 1, 6, 6, 4, 4, 5, 5]);
    assert!((on_one_chord(&loops) - 1.0).abs() < 1e-9);
    // Feet that follow the guitars, and feet that do not.
    assert_eq!(feet_on(&sound, &sound), Some(1.0));
    let lost = "(drums (loop (grid (kick \"-X--X-----X--X--\")))) (guitars (loop riff))";
    assert_eq!(feet_on(&small(lost, ""), &sound), Some(0.0));
    // A low end of one mind, and of two.
    assert!((as_one(&sound, "bass", "sub") - 1.0).abs() < 1e-9);
    let two = "(bass (loop riff)) (sub (loop (pulse \"X-----X---------\" (roots (low way)))))";
    assert!(as_one(&small(two, ""), "bass", "sub") < 0.1);
    // A guitar that has a riff does not sing; one that has the tune does.
    assert!(!a_guitar_sings(&sound));
    assert!(a_guitar_sings(&small("(guitars (loop (free theme)))", "")));
    // A tune said in the big scenes, and one said everywhere but there.
    assert_eq!(says_its_tune(&sound), [1, 1, 1]);
    let tune = "(section 8 quiet 0.4 (over way) (lead (loop (free theme))))";
    let without = small(
        "(drums (loop stomp)) (guitars (loop riff))",
        &tune.repeat(2),
    );
    assert_eq!(says_its_tune(&without), [0, 0, 1]);
    // Said a step up it is the tune; another in its rhythm is not.
    let up = "(5 1) (4 1) (5 1) (7 1) (9 2) (8 1) (6 1) (4 1) (5 1) (3 1) (2 1) (3 2) (2 2)";
    let up = up.replacen("(5 1)", "(6 1)", 1);
    let other = "(8 1) (1 1) (7 1) (2 1) (6 2) (1 1) (5 1) (8 1) (2 1) (7 1) (1 1) (4 2) (8 2)";
    for (notes, says) in [(up.as_str(), 1), (other, 0)] {
        let line = format!("(lead (loop (free (tune {notes}))))");
        let said = says_its_tune(&small(&line, &tune.repeat(2)));
        assert_eq!(said, [0, says, 1], "{notes}");
    }
    // In another key it is the tune, and so it is in the bass alone, or both; its
    // rhythm is not, nor another song's tune, whoever has them.
    let theme = "(5 1) (3 1) (4 1) (6 1) (8 2) (7 1) (5 1) (3 1) (4 1) (2 1) (1 1) (2 2) (1 2)";
    let strange = "(1 2) (5 1) (6 1) (4 1/2) (3 1/2) (2 3) (7 1) (8 3) (6 1) (3 3)";
    for (notes, says) in [(theme, 1), (other, 0), (strange, 0)] {
        for (who, down) in [("lead", ""), ("bass", "(low (low ")] {
            for key in ["", "(with (key a) ", "(with (key f#) "] {
                let ends = ")".repeat(down.matches('(').count() + key.matches("(with").count());
                let line = format!("({who} (loop {down}{key}(free (tune {notes})){ends}))");
                let [_, said, of] = says_its_tune(&small(&line, &tune.repeat(2)));
                assert_eq!([said, of], [says, 1], "{line}");
            }
        }
    }
    // Whoever has said all of it may go on; who says half of it has not said it.
    let short: Tune = vec![(0, 63), (36, 58), (48, 65), (72, 67), (96, 62), (108, 70)];
    let mut on: Tune = short.iter().map(|n| (n.0, n.1 - 17)).collect();
    on.extend((10..30).map(|k| (12 * k, 40 + k as i32 % 7)));
    assert!((in_any_key(&short, &on) - 1.0).abs() < 1e-9);
    assert!(in_any_key(&short, &on[..3].to_vec()) < 0.8);
    // A bass that begins alone has begun the tune if somebody sings it after,
    // though more is made of its answer; and only a riff if nobody does.
    let quiet = |line: &str| format!("(section 8 quiet 0.4 (over way) {line})");
    let low = |line: &str| format!("(bass (loop (low (low {line}))))");
    let answer = quiet("(lead (loop (with (key a) (free theme))))").repeat(2);
    let begun = |line: &str, then: &str| {
        let big = format!("(section 8 full 0.9 (over way) {})", low(line));
        let page = small(&low(line), &(then.to_owned() + &big));
        (page.begun_by_the_bass().is_some(), says_its_tune(&page))
    };
    let sung = quiet("(lead (loop (free theme)))").repeat(2);
    assert_eq!(begun("(free theme)", &answer), (true, [0, 2, 2]));
    let own = format!("(free (tune {strange}))");
    assert_eq!(begun(&own, &sung), (false, [0, 0, 2]));
    // Nor is a riff that two guitars play together the tune, however often.
    let two = "(guitars (loop (free theme))) (twin (loop (free theme)))";
    let page = |line: &str| {
        format!(
            "(phrase way (chords (1 2) (6 2) (4 2) (5 2)))
(phrase theme (tune (1 2) (2 2) (3 2) (5 2) (4 2) (2 2) (1 2) (3 2)))
(phrase song-of (tune (8 1) (7 1) (5 2) (6 1) (4 1) (3 2) (5 1) (6 1) (8 2) (7 4)))
(song t (bpm 120) (key d minor)
(players (lead cello) (guitars djent) (twin sludge))
(section 8 full 0.8 (over way) {two}) (section 8 full 0.8 (over way) {two})
(section 8 full 0.9 (over way) {two} {line}))"
        )
    };
    let bowed = Heard::read(page("(lead (loop (free song-of)))"));
    assert_eq!(tune_of(&bowed).unwrap().0, "lead");
    assert_eq!(says_its_tune(&bowed), [1, 1, 3]);
    assert_eq!(walls(&sound), (1, 1));
    assert_eq!(walls(&small("(drums (loop stomp))", "")), (0, 1));
}

/// A song whose keys break its chords in every scene, and whose lead has a
/// tune in some: the tune is the lead's, and where it is away it is missed.
#[test]
fn a_broken_chord_is_not_the_tune_of_a_song() {
    let song = |scenes: &str| {
        Heard::read(format!(
            "(phrase way (chords (1 2) (6 2) (4 2) (5 2)))
(phrase theme (tune (5 1) (3 1) (4 1) (6 1) (8 2) (7 1) (5 1) (3 1) (4 1) (2 1) (1 1) (2 2) (1 2)))
(phrase other (tune (1 1/2) (4 3/2) (2 1/2) (7 3/2) (1 1/2) (6 5/2) (2 1/2) (5 1/2) (1 3) (4 1) (7 4)))
(phrase sparkle (arp 1/2 way))
(song t (bpm 120) (key d minor) (players (lead cello) (keys epiano)) {scenes})"
        ))
    };
    let with = |role: &str, lead: &str| {
        format!("(section 8 {role} (over way) (keys (loop sparkle)) {lead})")
    };
    let theme = "(lead (loop (free theme)))";
    let there = song(&(with("full", theme) + &with("still", "") + &with("full", theme)));
    assert_eq!(tune_of(&there).unwrap().0, "lead");
    assert_eq!(says_its_tune(&there), [2, 2, 2]);
    // (With the broken chord for its tune this one had it everywhere.)
    let other = "(lead (loop (free other)))";
    let away = song(&(with("open", theme) + &with("quiet", theme) + &with("full", other)));
    assert_eq!(says_its_tune(&away), [0, 0, 1]);
    // Where nobody sings, it is what there is.
    let alone = song(&(with("full", "") + &with("full", "")));
    assert_eq!(tune_of(&alone).unwrap().0, "keys");
}

/// A song shifted to another degree at its start does not begin at home, though it
/// is home later; one that opens over nothing begins where its chords do.
#[test]
fn where_a_song_begins_is_heard() {
    let song = |scenes: &str| {
        Heard::read(format!(
            "(phrase way (chords (1 2) (6 2) (4 2) (5 2)))
(phrase away (chords (4 2) (6 2) (1 2) (5 2)))
(song t (bpm 120) (key d minor) (players (lead cello)) {scenes})"
        ))
    };
    let on = |role: &str, over: &str| {
        format!("(section 8 {role} {over} (lead (loop (tune (1 4) (5 4)))))")
    };
    let (home, away) = ("(over way)", "(over away)");
    assert_eq!(
        begins_at_home(&song(&(on("open", home) + &on("full", away)))),
        Some(true)
    );
    assert_eq!(
        begins_at_home(&song(&(on("open", away) + &on("full", home)))),
        Some(false)
    );
    assert_eq!(
        begins_at_home(&song(&(on("open", "") + &on("full", home)))),
        Some(true)
    );
    assert_eq!(
        begins_at_home(&song(&(on("open", "") + &on("full", "")))),
        None
    );
}

#[test]
fn whether_a_song_goes_anywhere_is_heard() {
    let tune = |line: &str| format!("(section 8 quiet 0.4 {line})");
    let (home, over) = (
        "(over way) (lead (loop (free theme)))",
        "(over (chords (4 4) (2 4)))",
    );
    let stays = small(BAND, &tune(home).repeat(3));
    assert_eq!(stays.goes(), (false, false));
    assert_eq!(places(&stays), (1, true));
    // On other chords, or with another tune over the same ones; and home.
    for away in [
        format!("{over} (lead (loop (free theme)))"),
        "(over way) (rewrite theme (moved 2) mirrored) (lead (loop (free theme)))".into(),
    ] {
        let gone = small(BAND, &(tune(home) + &tune(&away)));
        assert_eq!(gone.goes(), (true, false), "{away}");
        let back = "(rewrite theme as-written) (over way) (lead (loop (free theme)))";
        let back = small(BAND, &(tune(home) + &tune(&away) + &tune(back)));
        assert_eq!(back.goes(), (true, true), "{away}");
    }
    // A last bar on the tonic is an end, if the tune is back as well.
    let cadence = "(over (seq (take 7 (loop way)) (chords (1 1))))";
    let there = tune(home) + &tune(&format!("{over} (lead (loop (free theme)))"));
    let ended = small(
        BAND,
        &(there.clone() + &tune(&format!("{cadence} (lead (loop (free theme)))"))),
    );
    assert_eq!(ended.goes(), (true, true));
    // One that wanders off and strikes the tonic in its last bar has gone; and
    // so has one whose chords come home to another tune.
    let strikes = "(over (chords (4 4) (2 3) (1 1))) (lead (loop (free theme)))";
    assert_eq!(
        small(BAND, &(tune(home) + &tune(strikes))).goes(),
        (true, false)
    );
    let other = format!("(rewrite theme (moved 2) mirrored) {cadence} (lead (loop (free theme)))");
    assert_eq!(small(BAND, &(there + &tune(&other))).goes(), (true, false));
    // Nor is one home whose tune was sung only before it left, or while it was
    // away, however well its chords end.
    let nobody_sings = tune(&format!("{cadence} (drums (loop stomp)) (sub (loop riff))"));
    let away_unsung = tune(&format!("{over} (drums (loop stomp)) (sub (loop riff))"));
    for left in [
        away_unsung,
        tune(&format!("{over} (lead (loop (free theme)))")),
    ] {
        let long_ago = small(BAND, &(tune(home) + &left + &nobody_sings));
        assert_eq!(long_ago.goes(), (true, false), "{left}");
    }
    // A close on the home chord right after a scene at home goes nowhere, be the
    // tune in the bass; one that ends elsewhere does, and one after a scene in
    // which nobody has the tune, or the bass its own line.
    let there = tune(home) + &tune(&format!("{over} (lead (loop (free theme)))"));
    let closes =
        |chords: &str| format!("(section 4 close 0.3 (over (chords {chords})) (sub (loop riff)))");
    let (cadence, wanders) = (closes("(4 1) (5 1) (1 2)"), closes("(1 1) (5 1) (2 2)"));
    let low = "(over way) (bass (loop (low (low (free theme)))))";
    let own = "(over way) (drums (loop stomp)) (bass (loop riff))";
    for (before, end, is_home) in [
        (home, &cadence, true),
        (low, &cadence, true),
        (home, &wanders, false),
        (own, &cadence, false),
    ] {
        let song = small(BAND, &(there.clone() + &tune(before) + end));
        assert_eq!(song.goes(), (true, is_home), "{before} {end}");
    }
    // Where most of a song stands on an episode's chords, its first tune brings
    // it home on its own, though the bass alone began with it; not without it.
    let episode = "(over (chords (4 4) (2 4))) (drums (loop stomp))";
    for first in [
        "(lead (loop (free theme)))",
        "(bass (loop (low (low (free theme)))))",
    ] {
        for (before, is_home) in [(home, true), (own, false)] {
            let song = small(first, &(tune(episode).repeat(3) + &tune(before) + &cadence));
            assert_eq!(song.goes(), (true, is_home), "{first} {before}");
        }
    }
    let ends = small(BAND, &tune(over));
    assert_eq!((places(&ends), ends_away(&ends)), ((2, false), true));
    let settles = small(BAND, &tune("(over (chords (4 4) (5 7/2) (1 1/2)))"));
    assert_eq!((places(&settles).1, ends_away(&settles)), (false, false));
    assert!(!ends_away(&stays));
}

/// Scratch: the chord each scene begins on, of those that stand on any.
pub fn first_chords(h: &Heard) -> Vec<i32> {
    let all = h.scenes.iter().map(|s| h.chord_at(h.span(s).0 + 0.01));
    all.filter(|d| *d != 0).collect()
}

/// Scratch: whether the first scene that stands on chords stands on the song's
/// own, as most of its scenes do; and how many scenes do.
pub fn begins_on_its_own(h: &Heard) -> Option<(bool, usize, usize)> {
    let home = h.home();
    let all: Vec<Vec<i32>> = (h.scenes.iter().map(|s| h.chords(s)))
        .filter(|c| c.iter().any(|d| *d != 0))
        .collect();
    let own = |c: &Vec<i32>| c.iter().zip(&home).all(|(a, b)| a == b);
    let first = all.first()?;
    Some((own(first), all.iter().filter(|c| own(c)).count(), all.len()))
}
