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

#[test]
fn survey() {
    use super::super::GENRES;
    use std::collections::BTreeSet;
    std::thread::scope(|sc| {
        for genre in GENRES {
            sc.spawn(move || {
                let mut out = String::new();
                let mut loops = Vec::new();
                let (mut eq, mut has) = (0, 0);
                let mut kinds: [BTreeSet<String>; 4] = Default::default();
                let mut most: [Vec<usize>; 2] = Default::default();
                let (mut away_text, mut away_heard, mut back_text, mut back_heard) = (0, 0, 0, 0);
                let (mut agree, mut of) = (0, 0);
                let (mut tune_away, mut tune_back) = (0, 0);
                let mut runs = Vec::new();
                let mut lows = Vec::new();
                let mut whos: std::collections::BTreeMap<String, usize> = Default::default();
                let mut sings = 0;
                let mut fulls: [Vec<f64>; 2] = Default::default();
                let mut drops: BTreeSet<Vec<(String, i64, String)>> = BTreeSet::new();
                let mut feet = Vec::new();
                for n in 0..40 {
                    let h = Heard::of(genre, n);
                    let long: Vec<Vec<i32>> = h.scenes.iter().map(|s| h.chords(s)).collect();
                    let home = long.iter().find(|c| c.len() == 8).cloned().unwrap_or_default();
                    if h.page.contains("(phrase way (chords") {
                        has += 1;
                        let w: Vec<i32> = super::loop_of(genre, n).iter().map(|d| (d.parse::<i32>().unwrap_or(99) - 1).rem_euclid(7) + 1).collect();
                        if w == home { eq += 1; } else if has - eq < 4 { out += &format!("  {genre} {n}: way {w:?} heard {home:?}\n"); }
                    }
                    loops.push(home.clone());
                    for (k, d) in [Sound::Kick, Sound::Snare].into_iter().enumerate() {
                        let b = h.bars_of(d);
                        let two: BTreeSet<String> = b.chunks(2).map(|c| c.concat()).filter(|c| c.contains('x')).collect();
                        most[k].push(two.len());
                        kinds[k].extend(two);
                    }
                    for (k, d) in ["kick", "snare"].into_iter().enumerate() {
                        kinds[2 + k].extend(super::patterns(genre, n, d));
                    }
                    let like = |a: &[i32], b: &[i32]| a.iter().zip(b).all(|(x, y)| x == y);
                    let a_h: Vec<bool> = long.iter().map(|c| !like(c, &home)).collect();
                    let a_t: Vec<bool> = h.scenes.iter().map(|s| s.written.to_string().contains("(over other-way)")).collect();
                    let wide: Vec<bool> = h.scenes.iter().map(|s| s.written.to_string().contains("other-")).collect();
                    of += a_h.len();
                    agree += a_h.iter().zip(&a_t).filter(|(a, b)| a == b).count();
                    let went = |v: &[bool]| v.iter().any(|x| *x);
                    let came = |v: &[bool]| v.iter().rposition(|x| *x).is_some_and(|k| k + 1 < v.len());
                    away_text += usize::from(went(&wide)); back_text += usize::from(came(&wide));
                    away_heard += usize::from(went(&a_h)); back_heard += usize::from(came(&a_h));
                    if let Some((who, t)) = tune_of(&h) {
                        *whos.entry(who).or_default() += 1;
                        let says: Vec<Option<f64>> = h.scenes.iter().map(|s| {
                            h.sung(s).iter().map(|(_, l)| likeness(&t, l)).max_by(f64::total_cmp)
                        }).collect();
                        let other: Vec<bool> = says.iter().flatten().map(|x| *x < 0.5).collect();
                        tune_away += usize::from(went(&other));
                        tune_back += usize::from(came(&other));
                        let f: Vec<f64> = h.scenes.iter().zip(&says).filter(|(s, _)| s.role == "full").map(|(_, x)| x.unwrap_or(0.0)).collect();
                        if !f.is_empty() {
                            for (k, least) in [0.8, 0.5].into_iter().enumerate() {
                                fulls[k].push(f.iter().filter(|x| **x >= least).count() as f64 / f.len() as f64);
                            }
                        }
                        let g = h.guitars();
                        let picked = h.scenes.iter().any(|s| g.iter().any(|w| h.sung(s).iter().any(|(x, l)| x == w && likeness(&t, l) >= 0.5)));
                        sings += usize::from(picked);
                    }
                    let both: Vec<bool> = a_h.iter().copied().collect();
                    let mut run = 0; let mut worst = 0;
                    for x in both { run = if x { run + 1 } else { 0 }; worst = worst.max(run); }
                    runs.push(worst);
                    if let Some(s) = h.scenes.iter().find(|s| s.role == "full") {
                        let (a, b) = h.span(s);
                        let first = h.beats.iter().find_map(|b| match b.what { Sound::Note(p) if b.at >= a => Some(p), _ => None }).unwrap_or(0.0);
                        drops.insert(h.beats.iter().filter(|x| a <= x.at && x.at < b.min(a + 4.0)).map(|x| {
                            let w = match x.what { Sound::Note(p) => format!("{}", p - first), o => format!("{o:?}") };
                            (x.who.clone(), ((x.at - a) * 96.0).round() as i64, w)
                        }).collect());
                    }
                    if genre == "thall" || genre == "living" {
                        let g = h.guitars();
                        let (mut on, mut all, mut hit, mut gs) = (0, 0, 0, 0);
                        for s in &h.scenes {
                            let (a, b) = h.span(s);
                            let in_it = |x: &&Beat| a <= x.at && x.at < b;
                            let gt: BTreeSet<i64> = h.beats.iter().filter(in_it).filter(|x| g.contains(&x.who.as_str())).map(|x| (x.at * 96.0).round() as i64).collect();
                            let kt: BTreeSet<i64> = h.beats.iter().filter(in_it).filter(|x| x.what == Sound::Kick).map(|x| (x.at * 96.0).round() as i64).collect();
                            if gt.is_empty() || kt.is_empty() { continue; }
                            all += kt.len(); on += kt.intersection(&gt).count();
                            gs += gt.len(); hit += gt.intersection(&kt).count();
                        }
                        feet.push((on as f64 / all.max(1) as f64, hit as f64 / gs.max(1) as f64));
                    }
                    if genre == "thall" {
                        let mut same = 0; let mut all = 0;
                        for s in &h.scenes {
                            let (a, b) = h.span(s);
                            let of = |w: &str| -> BTreeSet<i64> { h.beats.iter().filter(|x| x.who == w && a <= x.at && x.at < b).map(|x| (x.at * 96.0).round() as i64).collect() };
                            let (x, y) = (of("bass"), of("sub"));
                            if !x.is_empty() || !y.is_empty() { all += 1; same += usize::from(x == y); }
                        }
                        lows.push((same, all));
                    }
                }
                let mut d = loops.clone(); d.sort(); d.dedup();
                let (mut same, mut pairs) = (0, 0);
                for (i, a) in loops.iter().enumerate() { for b in &loops[..i] { same += a.iter().zip(b).filter(|(x, y)| x == y).count(); pairs += 8; } }
                let low = |v: &[f64]| { let mut v = v.to_vec(); v.sort_by(f64::total_cmp); format!("{:.2} {:.2} {:.2}", v.first().unwrap_or(&-1.), v.get(v.len() / 10).unwrap_or(&-1.), v.get(v.len() / 2).unwrap_or(&-1.)) };
                out += &format!("{genre} CHORDS heard {} loops share {:.3}, equal to `way` in {eq} of {has}\n", d.len(), same as f64 / f64::from(pairs));
                out += &format!("{genre} BEATS heard two-bars kick {} snare {}; written kick {} snare {}; per song {:?}\n", kinds[0].len(), kinds[1].len(), kinds[2].len(), kinds[3].len(), most.iter().map(|m| m.iter().sum::<usize>() / 40).collect::<Vec<_>>());
                out += &format!("{genre} AWAY other- {away_text} back {back_text}; chords heard {away_heard} back {back_heard}; scenes agree with (over other-way) {agree} of {of}; tune away {tune_away} back {tune_back}; longest runs {runs:?}\n");
                out += &format!("{genre} TUNE by {whos:?}; share of fulls saying it (min, tenth, median) >=.8 {} >=.5 {}; a guitar sings it in {sings}\n", low(&fulls[0]), low(&fulls[1]));
                out += &format!("{genre} DROPS {} different of 40\n", drops.len());
                if !feet.is_empty() { out += &format!("{genre} FEET kicks on a guitar's stroke {}; strokes with a kick {}\n", low(&feet.iter().map(|x| x.0).collect::<Vec<_>>()), low(&feet.iter().map(|x| x.1).collect::<Vec<_>>())); }
                if !lows.is_empty() { out += &format!("{genre} LOWS {lows:?}\n"); }
                println!("{out}");
            });
        }
    });
    panic!("(so that it is printed)");
}
