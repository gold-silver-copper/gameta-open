//! What is played of a song, for the laws that go round all genres: chords,
//! tunes and strokes, scene by scene, whoever's names they have on the page
//! and whether it has them ready or writes them as it goes.

use super::super::books::shelf;
use super::super::music::What;
use super::super::play::{Instrument, Song};
use super::super::{Beat, Sound, as_written, sounds};
use super::{Scene, scenes};
use crate::pattern::tower::genre::Sound as Voice;
use synth::instruments::Kind;

/// A bar in ticks: sixteenths and triplets are whole.
const BAR: f64 = 96.0;

pub struct Heard {
    pub page: String,
    pub scenes: Vec<Scene>,
    pub beats: Vec<Beat>,
    song: Song,
}

impl Heard {
    pub fn of(genre: &str, n: u64) -> Self {
        Self::read(super::super::page(genre, n).unwrap())
    }

    pub fn read(page: String) -> Self {
        let song = as_written("page", &page, shelf).unwrap_or_else(|f| panic!("{f}"));
        Self {
            scenes: scenes(&page),
            beats: sounds(&song).unwrap(),
            song,
            page,
        }
    }

    /// Whether its page writes anything anew as it goes.
    pub fn rewrites(&self) -> bool {
        !self.song.versions.is_empty()
    }

    fn keep(&self) -> f64 {
        self.song.meter.to_f64()
    }

    /// Where a scene begins and ends, in bars as they sound.
    pub fn span(&self, s: &Scene) -> (f64, f64) {
        (s.from, s.from + s.bars * self.keep())
    }

    /// The degree of the scale (from 1) the chord of each of a scene's first
    /// eight bars has for its root; 0 where it stands on nothing.
    pub fn chords(&self, s: &Scene) -> Vec<i32> {
        let steps = self.song.mode.steps();
        let on = |at: f64| {
            let events = self.song.music.events.iter();
            let mut on = events.filter_map(|e| match &e.what {
                What::Stands(c) if e.at.to_f64() <= at && at < e.at.to_f64() + e.len.to_f64() => {
                    Some(c.root)
                }
                _ => None,
            });
            on.next().map_or(0, |root| {
                let up = (root - self.song.key).rem_euclid(12);
                // (A root between two degrees is the lower, a half on.)
                steps
                    .iter()
                    .rposition(|x| *x <= up)
                    .map_or(0, |k| k as i32 + 1)
            })
        };
        (0..(s.bars as i64).min(8))
            .map(|k| on(s.from + (k as f64 + 0.01) * self.keep()))
            .collect()
    }

    fn chair(&self, who: &str) -> Option<Kind> {
        let p = self.song.players.iter().find(|p| &*p.name == who)?;
        Some(p.chair)
    }

    pub fn guitars(&self) -> Vec<&str> {
        let is = |i: &Instrument| matches!(i, Instrument::Sound(Voice::Guitar(_)));
        let all = self.song.players.iter().filter(|p| is(&p.instrument));
        all.map(|p| &*p.name).collect()
    }

    /// What one player sings in a scene's first `bars`: the top of what is
    /// struck at once, a note struck again and again being one; when
    /// (ticks from the scene's start) and how high.
    pub fn line(&self, s: &Scene, who: &str, bars: f64) -> Vec<(i64, i32)> {
        let (from, to) = self.span(s);
        let to = to.min(from + bars * self.keep());
        let mut out: Vec<(i64, i32)> = Vec::new();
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
    pub fn sung(&self, s: &Scene) -> Vec<(String, Vec<(i64, i32)>)> {
        let mut who: Vec<&str> = self.song.players.iter().map(|p| &*p.name).collect();
        who.retain(|w| self.chair(w) != Some(Kind::Bass));
        (who.into_iter())
            .map(|w| (w.to_owned(), self.line(s, w, 4.0)))
            .filter(|(_, l)| {
                let mut pitches: Vec<i32> = l.iter().map(|n| n.1).collect();
                pitches.sort_unstable();
                pitches.dedup();
                l.len() >= 5 && pitches.len() >= 3
            })
            .collect()
    }

    /// The strokes of a drum in each written bar of the song, as sixteenths.
    pub fn bars_of(&self, what: Sound) -> Vec<String> {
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

/// How much of a tune (0 to 1) another line says, at the same times and in
/// whatever octave.
pub fn likeness(tune: &[(i64, i32)], line: &[(i64, i32)]) -> f64 {
    let same = |a: &(i64, i32)| {
        line.iter()
            .any(|b| (a.0 - b.0).abs() <= 1 && (a.1 - b.1) % 12 == 0)
    };
    let n = tune.iter().filter(|a| same(a)).count();
    n as f64 / tune.len().max(line.len()).max(1) as f64
}

/// What a song sings most: the line most of its other lines are like, the
/// first of them.
pub fn tune_of(h: &Heard) -> Option<(String, Vec<(i64, i32)>)> {
    let all: Vec<_> = h.scenes.iter().flat_map(|s| h.sung(s)).collect();
    let count = |t: &Vec<(i64, i32)>| all.iter().filter(|(_, l)| likeness(t, l) >= 0.8).count();
    let mut best: Option<(usize, &(String, Vec<(i64, i32)>))> = None;
    for x in &all {
        let n = count(&x.1);
        if best.is_none_or(|b| n > b.0) {
            best = Some((n, x));
        }
    }
    best.map(|b| b.1.clone())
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
    pub fn beat(&self, what: Sound) -> String {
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
    pub fn strikes(
        &self,
        s: &Scene,
        is: impl Fn(&Beat) -> bool,
    ) -> std::collections::BTreeSet<i64> {
        let (a, b) = self.span(s);
        self.beats
            .iter()
            .filter(|x| a <= x.at && x.at < b && is(x))
            .map(|x| ((x.at - a) * BAR).round() as i64)
            .collect()
    }
}

#[test]
fn survey() {
    use super::super::GENRES;
    use std::collections::BTreeSet;
    std::thread::scope(|sc| {
        for genre in GENRES {
            sc.spawn(move || {
                let mut out = String::new();
                let all: Vec<Heard> = (0..40).map(|n| Heard::of(genre, n)).collect();
                let loops: Vec<Vec<i32>> = all.iter().map(Heard::home).collect();
                let mut d = loops.clone(); d.sort(); d.dedup();
                let (mut same, mut pairs) = (0, 0);
                for (i, a) in loops.iter().enumerate() { for b in &loops[..i] { same += a.iter().zip(b).filter(|(x, y)| x == y).count(); pairs += 8; } }
                out += &format!("{genre} CHORDS {} loops share {:.3} short {:?}\n", d.len(), same as f64 / f64::from(pairs), loops.iter().filter(|l| l.len() != 8).count());
                let mut beats = Vec::new();
                for d in [Sound::Kick, Sound::Snare, Sound::Drum] {
                    let mut b: Vec<String> = all.iter().map(|h| h.beat(d)).collect(); b.sort(); b.dedup(); beats.push(b.len());
                }
                out += &format!("{genre} MAINBEAT different of 40: kick, snare, other {beats:?}\n");
                let low = |v: &[f64]| { let mut v = v.to_vec(); v.sort_by(f64::total_cmp); format!("{:.2} {:.2} {:.2} {:.2}", v.first().unwrap_or(&-1.), v.get(v.len() / 10).unwrap_or(&-1.), v.get(v.len() / 2).unwrap_or(&-1.), v.last().unwrap_or(&-1.)) };
                // A drop by who plays it.
                let mut drops: [BTreeSet<Vec<(i64, i32)>>; 3] = Default::default();
                for h in &all {
                    let Some(s) = h.scenes.iter().find(|s| s.role == "full") else { continue };
                    let g: Vec<String> = h.guitars().iter().map(|x| x.to_string()).collect();
                    let lows: Vec<String> = h.song.players.iter().filter(|p| p.chair == Kind::Bass).map(|p| p.name.to_string()).collect();
                    let (a, b) = h.span(s);
                    for (k, who) in [&g, &lows].into_iter().enumerate() {
                        let v: Vec<(i64, i32)> = h.beats.iter().filter(|x| a <= x.at && x.at < b.min(a + 4.0) && who.contains(&x.who)).filter_map(|x| match x.what { Sound::Note(p) => Some((((x.at - a) * 96.0).round() as i64, (p.round() as i32 - h.song.key).rem_euclid(12))), _ => None }).collect();
                        if !v.is_empty() { drops[k].insert(v); }
                    }
                    let v: Vec<(i64, i32)> = h.beats.iter().filter(|x| a <= x.at && x.at < b.min(a + 4.0)).filter_map(|x| match x.what { Sound::Note(_) => None, Sound::Kick => Some(0), Sound::Snare => Some(1), Sound::Drum => Some(2) }.map(|w| (((x.at - a) * 96.0).round() as i64, w))).collect();
                    if !v.is_empty() { drops[2].insert(v); }
                }
                out += &format!("{genre} DROPS guitars {} low {} drums {}\n", drops[0].len(), drops[1].len(), drops[2].len());
                // Feet and guitars: in the big scenes, own against the next song's.
                let mut own = [vec![], vec![], vec![], vec![]];
                for (n, h) in all.iter().enumerate() {
                    let other = &all[(n + 1) % 40];
                    let guit = |h: &Heard, s: &Scene| { let g = h.guitars(); h.strikes(s, |b| g.contains(&b.who.as_str())) };
                    let mut c = [0usize; 6];
                    for s in h.scenes.iter().filter(|s| s.role == "full") {
                        let g = guit(h, s);
                        let k = h.strikes(s, |b| b.what == Sound::Kick);
                        if g.is_empty() || k.is_empty() { continue; }
                        c[0] += k.len(); c[1] += k.intersection(&g).count(); c[2] += g.len();
                        if let Some(o) = other.scenes.iter().find(|s| s.role == "full" && !guit(other, s).is_empty()) {
                            let og = guit(other, o);
                            c[3] += k.intersection(&og).count(); c[4] += og.len();
                        }
                        c[5] += (s.bars * h.keep() * 16.0) as usize;
                    }
                    if c[0] == 0 { continue; }
                    let r = |a: usize, b: usize| a as f64 / b.max(1) as f64;
                    own[0].push(r(c[1], c[0])); own[1].push(r(c[1], c[2]));
                    own[2].push(r(c[1], c[0]) / r(c[2], c[5]).max(0.01));
                    own[3].push(r(c[3], c[0]) / r(c[4], c[5]).max(0.01));
                }
                out += &format!("{genre} FEET n {} kicks on strokes {}; strokes kicked {}; lift {}; lift on the next song's {}\n", own[0].len(), low(&own[0]), low(&own[1]), low(&own[2]), low(&own[3]));
                if genre == "thall" {
                    let mut v = Vec::new();
                    for h in &all {
                        let (mut same, mut of) = (0, 0);
                        for s in &h.scenes {
                            let (x, y) = (h.strikes(s, |b| b.who == "bass"), h.strikes(s, |b| b.who == "sub"));
                            for bar in 0..s.bars as i64 {
                                let r = |v: &BTreeSet<i64>| -> Vec<i64> { v.iter().copied().filter(|t| (*t as f64 / 96.0 / h.keep()).floor() as i64 == bar).collect() };
                                let (x, y) = (r(&x), r(&y));
                                if !x.is_empty() && !y.is_empty() { of += 1; same += usize::from(x == y); }
                            }
                        }
                        v.push(same as f64 / f64::from(of.max(1)));
                    }
                    out += &format!("{genre} LOWS bars alike {}\n", low(&v));
                }
                // Places: the loops of a song, first and last, and how many.
                let (mut closed, mut places) = (0, Vec::new());
                for h in &all {
                    let mut l: Vec<Vec<i32>> = h.scenes.iter().map(|s| h.chords(s)).filter(|c| c.len() >= 4 && c.iter().any(|x| *x != 0)).map(|c| c[..4].to_vec()).collect();
                    closed += usize::from(l.first() == l.last());
                    l.sort(); l.dedup(); places.push(l.len());
                }
                out += &format!("{genre} PLACES closed {closed}; how many {places:?}\n");
                // Away by tune or chords.
                let (mut went, mut back) = (0, 0);
                for h in &all {
                    let (g, b) = h.goes();
                    went += usize::from(g); back += usize::from(b);
                }
                out += &format!("{genre} GOES {went} back {back}\n");
                println!("{out}");
            });
        }
    });
    panic!("(so that it is printed)");
}

impl Heard {
    /// Whether it goes anywhere but home, in its chords or its tune, and
    /// whether it is home again after.
    pub fn goes(&self) -> (bool, bool) {
        let home = self.home();
        let chords = self.scenes.iter().map(|s| {
            let c = self.chords(s);
            !c.iter().zip(&home).all(|(a, b)| a == b)
        });
        let tune = tune_of(self).map(|t| t.1).unwrap_or_default();
        let sung = self.scenes.iter().filter_map(|s| {
            let all = self.sung(s);
            let most = all
                .iter()
                .map(|(_, l)| likeness(&tune, l))
                .max_by(f64::total_cmp)?;
            Some(most < 0.5)
        });
        let of = |away: Vec<bool>| {
            let last = away.iter().rposition(|x| *x);
            (last.is_some(), last.is_some_and(|k| k + 1 < away.len()))
        };
        let (a, b) = (of(chords.collect()), of(sung.collect()));
        (a.0 || b.0, a.1 || b.1)
    }
}
