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

    /// Whether its page writes anything anew as it goes.
    pub fn rewrites(&self) -> bool {
        !self.song.versions.is_empty()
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
            .filter(|(_, l)| {
                let mut pitches: Vec<i32> = l.iter().map(|n| n.1).collect();
                pitches.sort_unstable();
                pitches.dedup();
                l.len() >= 5 && pitches.len() >= 3
            })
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

/// How much of a tune (0 to 1) another line says, at the same times and in
/// whatever octave.
fn likeness(tune: &[(i64, i32)], line: &[(i64, i32)]) -> f64 {
    let same = |a: &(i64, i32)| {
        line.iter()
            .any(|b| (a.0 - b.0).abs() <= 1 && (a.1 - b.1) % 12 == 0)
    };
    let n = tune.iter().filter(|a| same(a)).count();
    n as f64 / tune.len().max(line.len()).max(1) as f64
}

/// What a song sings most: the line most of its other lines are like, the
/// first of them.
fn tune_of(h: &Heard) -> Option<(String, Tune)> {
    let all: Vec<_> = h.scenes.iter().flat_map(|s| h.sung(s)).collect();
    let count = |t: &Tune| all.iter().filter(|(_, l)| likeness(t, l) >= 0.8).count();
    let (mut best, mut most) = (None, 0);
    for x in &all {
        let n = count(&x.1);
        if n > most {
            (best, most) = (Some(x), n);
        }
    }
    best.cloned()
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

/// Of a song's big scenes, how many say its tune (half of it at least) as it
/// was first said, how many from whatever step, and how many there are.
pub fn says_its_tune(h: &Heard) -> [usize; 3] {
    let full: Vec<&Scene> = h.scenes.iter().filter(|s| s.role == "full").collect();
    let Some((_, tune)) = tune_of(h) else {
        return [0, 0, full.len()];
    };
    let says = |like: &dyn Fn(&Tune) -> f64| {
        let said = |s: &&&Scene| h.sung(s).iter().any(|(_, l)| like(l) >= 0.5);
        full.iter().filter(said).count()
    };
    let as_first = says(&|l| likeness(&tune, l));
    let moved = says(&|l| moved_likeness(h, &tune, l));
    [as_first, moved, full.len()]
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
    assert_eq!(walls(&sound), (1, 1));
    assert_eq!(walls(&small("(drums (loop stomp))", "")), (0, 1));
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
    let ends = small(BAND, &tune(over));
    assert_eq!((places(&ends), ends_away(&ends)), ((2, false), true));
    let settles = small(BAND, &tune("(over (chords (4 4) (5 7/2) (1 1/2)))"));
    assert_eq!((places(&settles).1, ends_away(&settles)), (false, false));
    assert!(!ends_away(&stays));
}

// ---- Scratch: do bands and switch-ups repeat, ten songs of a style in a row ----

use std::collections::BTreeMap;

struct Told {
    /// Each instrument, and the share of the song's bars it strikes in.
    band: BTreeMap<String, f64>,
    /// Each switch-up in order: its second, and what happens there.
    turns: Vec<(f64, String)>,
}

fn told_of(page: String) -> Told {
    use super::read::read;
    let trees = read("page", &page).unwrap();
    let song = trees.iter().find(|t| t.head() == Some("song")).unwrap();
    let players = song.list().unwrap().iter().find(|l| l.head() == Some("players")).unwrap();
    let made: BTreeMap<String, String> = players.list().unwrap()[1..].iter().filter_map(|p| {
        let l = p.list()?;
        Some((l[0].to_string(), l[1].to_string()))
    }).collect();
    let h = Heard::read(page);
    let keep = h.keep();
    let end = h.song.music.len.0.to_f64();
    let bars = (end / keep).round().max(1.0);
    let mut in_bars: BTreeMap<String, BTreeSet<i64>> = BTreeMap::new();
    for b in &h.beats {
        let inst = made.get(&b.who).cloned().unwrap_or_else(|| b.who.clone());
        in_bars.entry(inst).or_default().insert((b.at / keep + 1e-6).floor() as i64);
    }
    let band = in_bars.into_iter().map(|(k, v)| (k, v.len() as f64 / bars)).collect();
    let chair = |who: &str| match h.chair(who) {
        Some(Kind::Drums) => 'd',
        Some(Kind::Bass) => 'l',
        Some(Kind::Chords | Kind::Pad) => 'h',
        _ => 't',
    };
    let drum = |b: &&Beat| !matches!(b.what, Sound::Note(_));
    let within = |a: f64, z: f64| h.beats.iter().filter(move |b| a - 1e-6 <= b.at && b.at < z - 1e-6);
    let who = |a: f64, z: f64| -> BTreeSet<char> {
        within(a, z).map(|b| if drum(&b) { 'd' } else { chair(&b.who) }).collect()
    };
    let tune = tune_of(&h).map(|t| t.1).unwrap_or_default();
    let says = |s: &Scene| -> &'static str {
        let all = h.sung(s);
        let best = |f: &dyn Fn(&Tune) -> f64| all.iter().map(|(_, l)| f(l)).fold(0.0, f64::max);
        if all.is_empty() { "none" }
        else if best(&|l| likeness(&tune, l)) >= 0.5 { "home" }
        else if best(&|l| moved_likeness(&h, &tune, l)) >= 0.5 { "moved" }
        else { "other" }
    };
    let secs = 240.0 / f64::from(h.song.bpm);
    let mut turns = Vec::new();
    for w in h.scenes.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        let at = b.from;
        let (before, after) = (who((at - 2.0 * keep).max(a.from), at), who(at, at + 2.0 * keep));
        let mut said = Vec::new();
        let list = |s: Vec<&char>| s.into_iter().collect::<String>();
        let (inn, out) = (list(after.difference(&before).collect()), list(before.difference(&after).collect()));
        if !inn.is_empty() { said.push(format!("+{inn}")); }
        if !out.is_empty() { said.push(format!("-{out}")); }
        let rate = |a: f64, z: f64| within(a, z).filter(drum).count() as f64 / ((z - a) / keep).max(0.01);
        let (r0, r1) = (rate((at - 4.0 * keep).max(a.from), at), rate(at, at + 4.0 * keep));
        if r0 > 0.0 && r1 > 0.0 {
            if r1 < 0.6 * r0 { said.push("thinner".into()); }
            if r1 > 1.6 * r0 { said.push("denser".into()); }
        }
        let last = at - keep;
        let beat = 0.25;
        if within(last, at - beat).count() > 0 && within(at - beat, at).count() == 0 { said.push("stop".into()); }
        let body = rate((at - 4.0 * keep).max(a.from), last);
        if body > 0.0 && rate(last, at) > 1.4 * body { said.push("fill".into()); }
        let swept = h.song.music.events.iter().any(|e| matches!(e.what, What::Sweep { up: true, .. })
            && e.at.to_f64() < at && e.at.to_f64() + e.len.to_f64() > at - 0.5 * keep);
        if swept { said.push("riser".into()); }
        if says(a) != says(b) { said.push(format!("tune:{}", says(b))); }
        if !h.chords(a).iter().zip(&h.chords(b)).all(|(x, y)| x == y) { said.push("chords".into()); }
        if (b.heat - a.heat).abs() > 0.12 { said.push(if b.heat > a.heat { "hotter" } else { "cooler" }.into()); }
        turns.push((at * secs, said.join(" ")));
    }
    Told { band, turns }
}

fn band_likeness(a: &Told, b: &Told) -> f64 {
    let all: BTreeSet<&String> = a.band.keys().chain(b.band.keys()).collect();
    let (mut lo, mut hi) = (0.0, 0.0);
    for k in all {
        let (x, y) = (a.band.get(k).copied().unwrap_or(0.0), b.band.get(k).copied().unwrap_or(0.0));
        lo += x.min(y);
        hi += x.max(y);
    }
    if hi > 0.0 { lo / hi } else { 0.0 }
}

/// The longest run of switch-ups two songs have in the same order, of the
/// longer song's.
fn order_likeness(a: &Told, b: &Told) -> f64 {
    let (x, y) = (&a.turns, &b.turns);
    let mut t = vec![vec![0usize; y.len() + 1]; x.len() + 1];
    for i in 0..x.len() {
        for j in 0..y.len() {
            t[i + 1][j + 1] = if x[i].1 == y[j].1 { t[i][j] + 1 } else { t[i][j + 1].max(t[i + 1][j]) };
        }
    }
    t[x.len()][y.len()] as f64 / x.len().max(y.len()).max(1) as f64
}

/// The share of switch-ups of one that come within a second of one of the other.
fn when_likeness(a: &Told, b: &Told) -> f64 {
    let near = |t: &(f64, String)| b.turns.iter().any(|u| (u.0 - t.0).abs() <= 1.0);
    a.turns.iter().filter(|t| near(t)).count() as f64 / a.turns.len().max(1) as f64
}

fn mean(v: impl Iterator<Item = f64>) -> f64 {
    let v: Vec<f64> = v.collect();
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

#[test]
fn repeats() {
    use super::super::{GENRES, page, style};
    std::thread::scope(|sc| {
        for genre in GENRES {
            sc.spawn(move || {
                let mut by: BTreeMap<String, Vec<u64>> = BTreeMap::new();
                for n in 94000..94400 {
                    let s = style(genre, n).unwrap_or_default();
                    let v = by.entry(s).or_default();
                    if v.len() < 10 { v.push(n); }
                }
                let mut out = String::new();
                let mut firsts: Vec<Told> = Vec::new();
                for (style, numbers) in &by {
                    let all: Vec<Told> = numbers.iter().map(|n| told_of(page(genre, *n).unwrap())).collect();
                    let new = numbers.iter().filter(|n| page(genre, **n).unwrap().contains("(rewrite ")).count();
                    let pairs = |f: &dyn Fn(&Told, &Told) -> f64| mean((0..all.len()).flat_map(|i| (0..i).map(move |j| (i, j))).map(|(i, j)| f(&all[i], &all[j])));
                    let next = mean(all.windows(2).map(|w| band_likeness(&w[0], &w[1])));
                    let mut heard: BTreeMap<&str, usize> = BTreeMap::new();
                    for t in &all { for (k, w) in &t.band { if *w >= 0.1 { *heard.entry(k).or_default() += 1; } } }
                    let mut always: Vec<String> = heard.iter().filter(|x| *x.1 >= 8).map(|x| format!("{} {}", x.0, x.1)).collect();
                    always.sort();
                    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
                    for t in &all { for u in &t.turns { *kinds.entry(&u.1).or_default() += 1; } }
                    let total: usize = kinds.values().sum();
                    let inner = mean(all.iter().map(|t| {
                        let mut c: BTreeMap<&str, usize> = BTreeMap::new();
                        for u in &t.turns { *c.entry(&u.1).or_default() += 1; }
                        c.values().max().copied().unwrap_or(0) as f64 / t.turns.len().max(1) as f64
                    }));
                    let same = pairs(&|a, b| {
                        let hits = a.turns.iter().map(|x| b.turns.iter().filter(|y| x.1 == y.1).count()).sum::<usize>();
                        hits as f64 / (a.turns.len() * b.turns.len()).max(1) as f64
                    });
                    let mut top: Vec<(usize, &str)> = kinds.iter().map(|k| (*k.1, *k.0)).collect();
                    top.sort_by(|a, b| b.cmp(a));
                    let top: Vec<String> = top.iter().take(3).map(|t| format!("{}x[{}]", t.0, t.1)).collect();
                    out += &format!("REP {genre}|{style}|{}|{new}|{:.2}|{next:.2}|{}|{}|{:.1}|{}|{total}|{same:.3}|{:.2}|{:.2}|{inner:.2}|{}\n",
                        all.len(), pairs(&band_likeness), heard.len(), always.join(", "), total as f64 / all.len().max(1) as f64,
                        kinds.len(), pairs(&order_likeness), pairs(&when_likeness), top.join(" "));
                    firsts.extend(all.into_iter().take(1));
                }
                let across = mean((0..firsts.len()).flat_map(|i| (0..i).map(move |j| (i, j))).map(|(i, j)| band_likeness(&firsts[i], &firsts[j])));
                let order = mean((0..firsts.len()).flat_map(|i| (0..i).map(move |j| (i, j))).map(|(i, j)| order_likeness(&firsts[i], &firsts[j])));
                out += &format!("ACROSS {genre}: two styles' bands {across:.2}, order {order:.2}\n");
                println!("{out}");
            });
        }
    });
    panic!("(printed)");
}
