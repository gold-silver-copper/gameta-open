//! What a song sounds like as a whole, measured: its loudness and peak, its
//! arc, its low end, and every player heard in it.

use crate::pattern::lower::RATE;
use crate::pattern::measure::{frame, render};
use crate::pattern::score::{Role, Score};
use crate::pattern::time::Q;
use crate::vau::play::{self, Instrument, Player, Song};
use dsp::Part as _;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::Instant;
use synth::instruments::Kind;

const RATE_F: f32 = RATE as f32;

fn db(x: f64) -> f64 {
    10.0 * x.max(1e-20).log10()
}

fn median(mut v: Vec<f64>) -> f64 {
    v.retain(|x| x.is_finite());
    v.sort_by(f64::total_cmp);
    match v.len() {
        0 => f64::NAN,
        n if n % 2 == 1 => v[n / 2],
        n => 0.5 * (v[n / 2 - 1] + v[n / 2]),
    }
}

/// The frames of bars `a..b`, held to the render.
fn frames(audio: &[f32], bpm: f64, (a, b): (f64, f64)) -> (usize, usize) {
    let n = audio.len() / 2;
    let i = frame(a, bpm, RATE_F).min(n);
    (i, frame(b, bpm, RATE_F).min(n).max(i))
}

fn lufs(audio: &[f32], bpm: f64, bars: (f64, f64)) -> f64 {
    let (i, j) = frames(audio, bpm, bars);
    f64::from(dsp::measure::loudness(&audio[2 * i..2 * j], RATE_F))
}

/// The mono sum between 30 and 120 Hz, fourth order each side.
fn bottom(audio: &[f32]) -> Vec<f32> {
    let mut f = [
        dsp::Biquad::highpass(RATE_F, 30.0, 0.707),
        dsp::Biquad::highpass(RATE_F, 30.0, 0.707),
        dsp::Biquad::lowpass(RATE_F, 120.0, 0.707),
        dsp::Biquad::lowpass(RATE_F, 120.0, 0.707),
    ];
    (audio.chunks(2))
        .map(|x| {
            let m = 0.5 * x.iter().sum::<f32>();
            f.iter_mut().fold(m, |y, b| b.run(y))
        })
        .collect()
}

/// Energy of `x` in each window of `step` bars.
fn windows(x: &[f32], bpm: f64, bars: f64, step: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let mut at = 0.0;
    while at < bars {
        let (i, j) = (frame(at, bpm, RATE_F), frame(at + step, bpm, RATE_F));
        let w = x.get(i..j.min(x.len())).unwrap_or(&[]);
        out.push(w.iter().map(|v| f64::from(*v).powi(2)).sum());
        at += step;
    }
    out
}

/// The master made a plain sum: what goes in comes out, 12 dB down.
fn transparent(s: &mut Score) {
    let m = &mut s.chart.desk.master;
    (m.ratio, m.makeup_db, m.drive, m.ceiling_db) = (1.0, -12.0, 0.0, 0.0);
}

/// What the pair loses where both sound: (cancel, plain, wander, pair).
fn low_pair(kick: &[f32], sub: &[f32], both: &[f32], bpm: f64, bars: f64) -> [f64; 4] {
    let step = 1.0 / 16.0;
    let [k, s, b] = [kick, sub, both].map(|x| windows(&bottom(x), bpm, bars, step));
    let top = |v: &[f64]| v.iter().copied().fold(0.0, f64::max);
    let (kt, st) = (top(&k), top(&s));
    let (mut louder, mut kept, mut power, mut sum) = (0.0, 0.0, 0.0, 0.0);
    let mut ratios = Vec::new();
    for ((k, s), b) in k.iter().zip(&s).zip(&b) {
        if *k < kt * 1e-3 || *s < st * 1e-3 || kt <= 0.0 || st <= 0.0 {
            continue;
        }
        louder += k.max(*s);
        kept += b.min(k.max(*s));
        power += k + s;
        sum += b;
        ratios.push(db(b / (k + s)));
    }
    let mean = ratios.iter().sum::<f64>() / ratios.len().max(1) as f64;
    let wander = (ratios.iter().map(|r| (r - mean).powi(2)).sum::<f64>()
        / ratios.len().max(1) as f64)
        .sqrt();
    if ratios.is_empty() {
        return [f64::NAN; 4];
    }
    [db(louder / kept), db(power / sum), wander, db(sum)]
}

/// Side over middle under 120 Hz (dB) in bars `spans`.
fn low_side(audio: &[f32], bpm: f64, spans: &[(f64, f64)]) -> f64 {
    let mut f = [0; 4].map(|_| dsp::Biquad::lowpass(RATE_F, 120.0, 0.707));
    let (mut mid, mut side) = (0.0f64, 0.0f64);
    let mut held = vec![(0.0f32, 0.0f32); audio.len() / 2];
    for (i, x) in audio.chunks(2).enumerate() {
        let (l, r) = (x[0], x.get(1).copied().unwrap_or(0.0));
        let [a, b, c, d] = &mut f;
        held[i] = (b.run(a.run(l)), d.run(c.run(r)));
    }
    for s in spans {
        let (i, j) = frames(audio, bpm, *s);
        for (l, r) in &held[i..j] {
            mid += f64::from(0.5 * (l + r)).powi(2);
            side += f64::from(0.5 * (l - r)).powi(2);
        }
    }
    db(side / mid.max(1e-20))
}

/// What the whole of a song measures through its master.
fn master(score: &Score, audio: &[f32], secs: f64) -> String {
    let bpm = score.chart.bpm.get();
    let s = &score.chart.sections;
    let bars = |x: &crate::pattern::score::Section| (x.span.from().to_f64(), x.span.to().to_f64());
    let of = |want: &[Role]| -> Vec<f64> {
        (s.iter().filter(|x| want.contains(&x.role)))
            .map(|x| lufs(audio, bpm, bars(x)))
            .collect()
    };
    let hard: Vec<(f64, f64)> = s
        .iter()
        .filter(|x| x.role == Role::Hard)
        .map(bars)
        .collect();
    let mut drops = Vec::new();
    for w in s.windows(2) {
        if w[1].role == Role::Hard && w[0].role != Role::Hard {
            let at = w[1].span.from().to_f64();
            let after = lufs(audio, bpm, (at, (at + 4.0).min(bars(&w[1]).1)));
            let before = lufs(audio, bpm, ((at - 4.0).max(bars(&w[0]).0), at));
            drops.push(after - before);
        }
    }
    let hards = of(&[Role::Hard]);
    let climb = match (hards.first(), hards.last()) {
        (Some(a), Some(b)) if hards.len() > 1 => b - a,
        _ => f64::NAN,
    };
    let crest: Vec<f64> = (hard.iter())
        .map(|h| {
            let (i, j) = frames(audio, bpm, *h);
            let x = &audio[2 * i..2 * j];
            let tp = 20.0 * f64::from(dsp::measure::true_peak(x)).max(1e-9).log10();
            let rms = 20.0 * f64::from(dsp::measure::rms(x)).max(1e-9).log10();
            tp - rms
        })
        .collect();
    let nan = audio.iter().filter(|x| !x.is_finite()).count();
    let tp = 20.0 * f64::from(dsp::measure::true_peak(audio)).max(1e-9).log10();
    let length = audio.len() as f64 / 2.0 / f64::from(RATE_F);
    let form: Vec<String> = (s.iter())
        .map(|x| format!("{:?}{:.0}", x.role, lufs(audio, bpm, bars(x))))
        .collect();
    format!(
        "lufs {:.2} tp {tp:.2} hard {:.2} quiet {:.2} arc {:.2} drop {:.2} climb {climb:.2} crest {:.2} \
         least_hard {:.2} side {:.2} nan {nan} cost {:.4} len {length:.0} form {}",
        f64::from(dsp::measure::loudness(audio, RATE_F)),
        median(hards.clone()),
        median(of(&[Role::Quiet, Role::Open])),
        median(hards.clone()) - median(of(&[Role::Quiet, Role::Open])),
        median(drops),
        median(crest),
        hards.iter().copied().fold(f64::INFINITY, f64::min),
        low_side(audio, bpm, &hard),
        secs / length,
        form.join(","),
    )
}

/// The song with only the players `keep` holds (and what belongs to none).
fn only(song: &Song, keep: impl Fn(&Player) -> bool) -> Song {
    let names: BTreeSet<Rc<str>> = (song.players.iter())
        .filter(|p| keep(p))
        .map(|p| p.name.clone())
        .collect();
    let mut s = song.clone();
    (s.music.events).retain(|e| e.part.as_ref().is_none_or(|n| names.contains(n)));
    s
}

fn kicks(p: &Player) -> bool {
    matches!(
        p.instrument,
        Instrument::Kit(_) | Instrument::Gabber(_) | Instrument::Deck
    )
}

fn subs(p: &Player) -> bool {
    p.chair == Kind::Bass && !matches!(p.instrument, Instrument::Gabber(_))
}

/// How many bars of a song its low pair and its players are heard over.
const LOW_BARS: i64 = 64;
const PLAYER_BARS: i64 = 48;

/// The score heard to bar `bars` at most.
fn cut(s: &mut Score, bars: i64) {
    s.chart.end = s.chart.end.min(Q::bars(bars));
}

fn heard(song: &Song, bars: i64) -> Vec<f32> {
    let mut s = play::score(song).unwrap().0;
    transparent(&mut s);
    cut(&mut s, bars);
    render(&s, 0.0).unwrap()
}

fn vau_song(genre: &str, n: u64) -> Song {
    let page = crate::vau::page(genre, n).unwrap();
    crate::vau::song("page", &page, crate::vau::books::shelf).unwrap()
}

/// One vau song measured: its master, its low pair, and (`players`) each
/// player alone against the whole.
fn vau_survey(genre: &str, n: u64, players: bool) -> String {
    let song = vau_song(genre, n);
    let score = play::score(&song).unwrap().0;
    let bpm = score.chart.bpm.get();
    if players {
        return vau_players(genre, n, &song, bpm);
    }
    let started = Instant::now();
    let audio = render(&score, 0.0).unwrap();
    let secs = started.elapsed().as_secs_f64();
    let mut out = format!("SURVEY v {genre} {n} {}", master(&score, &audio, secs));
    let bars = score.chart.end.to_f64().min(LOW_BARS as f64);
    let has = |f: &dyn Fn(&Player) -> bool| song.players.iter().any(f);
    if has(&kicks) && has(&subs) {
        let k = heard(&only(&song, kicks), LOW_BARS);
        let s = heard(&only(&song, subs), LOW_BARS);
        let b = heard(&only(&song, |p| kicks(p) || subs(p)), LOW_BARS);
        let [c, p, w, e] = low_pair(&k, &s, &b, bpm, bars);
        out += &format!(" cancel {c:.2} plain {p:.2} wander {w:.2} pair {e:.2}");
    }
    out
}

/// Each player of a song alone, against the whole, over its first bars.
fn vau_players(genre: &str, n: u64, song: &Song, bpm: f64) -> String {
    let mut out = String::new();
    let bars = play::score(song)
        .unwrap()
        .0
        .chart
        .end
        .to_f64()
        .min(PLAYER_BARS as f64);
    {
        let whole = heard(song, PLAYER_BARS);
        for p in &song.players {
            let alone = heard(&only(song, |q| q.name == p.name), PLAYER_BARS);
            // (Over the bars it sounds in: those a sixteenth of whose
            // windows are within 40 dB of its loudest.)
            let w = windows(
                &alone.chunks(2).map(|x| x[0] + x[1]).collect::<Vec<_>>(),
                bpm,
                bars,
                1.0,
            );
            let top = w.iter().copied().fold(0.0, f64::max);
            let (mut a, mut m) = (Vec::new(), Vec::new());
            for (bar, e) in w.iter().enumerate() {
                if top > 0.0 && *e > top * 1e-4 {
                    let at = (bar as f64, bar as f64 + 1.0);
                    let (i, j) = frames(&alone, bpm, at);
                    a.extend_from_slice(&alone[2 * i..2 * j]);
                    m.extend_from_slice(&whole[2 * i..2 * j.min(whole.len() / 2)]);
                }
            }
            let own = f64::from(dsp::measure::loudness(&a, RATE_F));
            let all = f64::from(dsp::measure::loudness(&m, RATE_F));
            out += &format!(
                "\nPLAYER v {genre} {n} {} {:?} rel {:.2} abs {own:.2} level {:.1}",
                p.name,
                p.chair,
                own - all,
                p.channel.level
            );
        }
    }
    out
}

/// The leans of a song given to its sections in another order, drawn by
/// `seed`: the same moves as often, at random places.
fn shuffled(mut l: Vec<play::Lean>, seed: u64) -> Vec<play::Lean> {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    for i in (1..l.len()).rev() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        l.swap(i, (x % (i as u64 + 1)) as usize);
    }
    l
}

/// The control: a song's leans at random places.
fn vau_control(genre: &str, n: u64) -> String {
    let song = vau_song(genre, n);
    let score = play::scored(&song, &|l: Vec<play::Lean>| shuffled(l, n))
        .unwrap()
        .0;
    let started = Instant::now();
    let audio = render(&score, 0.0).unwrap();
    let secs = started.elapsed().as_secs_f64();
    let mut out = format!("SURVEY c {genre} {n} {}", master(&score, &audio, secs));
    // (And what the song costs to render with only its basses mono in the
    // bottom, as they were, beside what it costs now, in the same run.)
    let mut was = song.clone();
    for p in &mut was.players {
        p.channel.low_mono = p.chair == Kind::Bass;
    }
    for (side, song) in [('x', &was), ('w', &song)] {
        let score = play::score(song).unwrap().0;
        let started = Instant::now();
        let audio = render(&score, 0.0).unwrap();
        let secs = started.elapsed().as_secs_f64();
        out += &format!(
            "\nSURVEY {side} {genre} {n} {}",
            master(&score, &audio, secs)
        );
    }
    out
}

/// One song measured with its players, on its own, or as a control.
fn one(genre: &str, side: char, n: u64) -> String {
    match side {
        'v' => vau_survey(genre, n, false),
        'p' => vau_survey(genre, n, true),
        'c' => vau_control(genre, n),
        _ => panic!("unknown survey {side}"),
    }
}

macro_rules! songs {
    ($genre:literal; $($name:ident $side:literal $n:literal;)*) => {$(
        #[test]
        #[ignore = "an instrument: it fails to print what it measured"]
        fn $name() {
            panic!("\n{}\n", super::one($genre, $side, $n));
        }
    )*};
}

/// What the players of a genre's songs 500 to 559 could not play as
/// written: each part moved by octaves, each note out of reach.
fn octaves(genre: &str) -> String {
    let mut out = Vec::new();
    for n in 500..=559 {
        let song = vau_song(genre, n);
        play::MOVED.lock().unwrap().clear();
        let said = play::score(&song).unwrap().1;
        let moved = std::mem::take(&mut *play::MOVED.lock().unwrap());
        for s in moved
            .iter()
            .chain(said.iter().filter(|s| s.contains("could not")))
        {
            out.push(format!("OCT {genre} {n} {s}"));
        }
    }
    out.join("\n")
}

/// Leaps of an octave or more between successive onsets inside a phrase
/// (less than a beat of rest), each onset by its highest note.
fn leaps(line: &[(Q, Q, f32)], pitches: &[f32]) -> usize {
    let mut notes: Vec<(Q, Q, f32)> = (line.iter().zip(pitches))
        .map(|(n, p)| (n.0, n.1, *p))
        .collect();
    notes.sort_by(|a, b| a.0.cmp(&b.0).then(b.2.total_cmp(&a.2)));
    let (mut count, mut last, mut end): (usize, Option<(Q, f32)>, Q) = (0, None, Q::ZERO);
    for (at, len, p) in notes {
        if let Some((was, q)) = last {
            if at == was {
                continue;
            }
            let joined = at < end.plus(Q::ratio::<1, 4>()).unwrap();
            if joined && (p - q).abs() >= 12.0 {
                count += 1;
            }
        }
        last = Some((at, p));
        end = end.max(at.plus(len).unwrap());
    }
    count
}

/// Intervals between successive onsets inside a phrase that are not as
/// written: where a fold has bent the tune's shape (flattened or leapt).
fn bent(line: &[(Q, Q, f32)], pitches: &[f32]) -> usize {
    let mut notes: Vec<(Q, Q, f32, f32)> = (line.iter().zip(pitches))
        .map(|(n, p)| (n.0, n.1, n.2, *p))
        .collect();
    notes.sort_by(|a, b| a.0.cmp(&b.0).then(b.2.total_cmp(&a.2)));
    let (mut count, mut last, mut end): (usize, Option<(Q, f32, f32)>, Q) = (0, None, Q::ZERO);
    for (at, len, w, p) in notes {
        if let Some((was, lw, lp)) = last {
            if at == was {
                continue;
            }
            let joined = at < end.plus(Q::ratio::<1, 4>()).unwrap();
            if joined && ((p - lp) - (w - lw)).abs() > 0.5 {
                count += 1;
            }
        }
        last = Some((at, w, p));
        end = end.max(at.plus(len).unwrap());
    }
    count
}

/// The band's old way: the whole line by the octave admitting most notes
/// (ties nearest home), what is still out folded alone.
fn as_the_band(line: &[(Q, Q, f32)], (lo, hi): (f32, f32)) -> (i32, Vec<f32>) {
    let fit = |k: i32| {
        line.iter()
            .filter(|n| (lo..=hi).contains(&(n.2 + 12.0 * k as f32)))
            .count()
    };
    let k = (-10..=10).max_by_key(|k| (fit(*k), -k.abs())).unwrap();
    let out = line.iter().map(|n| {
        let p = n.2 + 12.0 * k as f32;
        if (lo..=hi).contains(&p) {
            p
        } else {
            play::reached(p, (lo, hi))
        }
    });
    (k, out.collect())
}

/// Over a genre's songs 500 to 559: leaps inside phrases as written, as the
/// band played them, folded note by note, and gathered by phrase; and the
/// parts the band moved whole by a minority of their phrases.
fn folds(genre: &str) -> String {
    let mut out = Vec::new();
    for n in 500..=559 {
        let song = vau_song(genre, n);
        play::REACHED.lock().unwrap().clear();
        play::score(&song).unwrap();
        let written = std::mem::take(&mut *play::REACHED.lock().unwrap());
        for (who, reach, low, line) in written {
            let as_written: Vec<f32> = line.iter().map(|n| n.2).collect();
            let (k, band) = as_the_band(&line, reach);
            let alone: Vec<f32> = as_written
                .iter()
                .map(|p| play::reached(*p, reach))
                .collect();
            let gathered = play::gathered(&line, reach, low);
            // (The band moved it whole by a minority: fewer than half its
            // phrases need that move, by the phrase rule's own reckoning.)
            let minority = k != 0 && {
                let moved = (line.iter().zip(&gathered))
                    .filter(|(n, g)| (**g - n.2 - 12.0 * k as f32).abs() < 0.5)
                    .count();
                2 * moved <= line.len()
            };
            let lowest = |v: &[f32]| v.iter().copied().fold(f32::INFINITY, f32::min);
            out.push(format!(
                "FOLD {genre} {n} {who} low {low} notes {} leaps {} {} {} {} minority {} lowest {} {} {} {} bent {} {} {}",
                line.len(),
                leaps(&line, &as_written),
                leaps(&line, &band),
                leaps(&line, &alone),
                leaps(&line, &gathered),
                u8::from(minority),
                lowest(&as_written),
                lowest(&band),
                lowest(&alone),
                lowest(&gathered),
                bent(&line, &band),
                bent(&line, &alone),
                bent(&line, &gathered),
            ));
        }
    }
    out.join("\n")
}

/// A page's own word on its kind (`(style x)` in its song), if it says.
fn style(page: &str) -> Option<String> {
    let trees = crate::vau::read::read("page", page).ok()?;
    let song = trees.iter().find(|t| t.head() == Some("song"))?;
    let said = song.list()?.iter().find(|l| l.head() == Some("style"))?;
    said.list()?.get(1)?.word().map(str::to_owned)
}

/// A timing, not a law.
#[test]
fn what_a_look_costs() {
    let now = std::time::Instant::now;
    let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1e3;
    for genre in crate::vau::GENRES {
        let (mut whole, mut worst, mut draft, mut looks, mut most) = (0.0, 0.0f64, 0.0, 0, 0);
        let mut styles = Vec::new();
        for n in 1..41u64 {
            let t = now();
            let page = crate::vau::page(genre, n).unwrap();
            let one = ms(t);
            whole += one;
            worst = worst.max(one);
            styles.push(style(&page));
            let t = now();
            let _ = crate::vau::books::drafted(genre, n, crate::vau::books::shelf);
            draft += ms(t);
        }
        for k in 0..28 {
            let far = (1..=12).find(|n| styles[k + n] != styles[k]).unwrap_or(12);
            looks += far;
            most = most.max(far);
        }
        println!(
            "LOOK {genre}: page {:.2} ms, worst {worst:.2}; draft {:.2}; looks {:.2}, most {most}",
            whole / 40.0,
            draft / 40.0,
            f64::from(looks as u32) / 28.0
        );
    }
    panic!("timed");
}

/// Whoever looks for a song asks its draft for its style: that is what the finished
/// page says, of every song; and asked of the song beside it, it is not.
#[test]
fn a_draft_says_the_style_its_page_says() {
    for genre in crate::vau::GENRES {
        let said = |n| style(&crate::vau::page(genre, n).unwrap());
        let (mut told, mut beside) = (0, 0);
        for n in 94_000..94_060 {
            let page = said(n);
            assert_eq!(crate::vau::style(genre, n), page, "{genre} {n}");
            told += usize::from(page.is_some());
            beside += usize::from(crate::vau::style(genre, n + 1) != page);
        }
        assert!(
            told > 0 && beside > 0,
            "{genre}: {told} say one, {beside} differ"
        );
    }
}

/// Two breakcore songs of a world (by their style), each through the
/// master: every section's loudness, the arc, and each bass's lowest note
/// as written and as played.
fn world(name: &str) -> String {
    let mut out = Vec::new();
    let numbers = (500..=559u64).filter(|n| {
        crate::vau::page("breakcore", *n).is_ok_and(|p| style(&p).as_deref() == Some(name))
    });
    for n in numbers.take(2) {
        let page = crate::vau::page("breakcore", n).unwrap();
        let song = crate::vau::song("page", &page, crate::vau::books::shelf).unwrap();
        play::REACHED.lock().unwrap().clear();
        let score = play::score(&song).unwrap().0;
        let written = std::mem::take(&mut *play::REACHED.lock().unwrap());
        let started = Instant::now();
        let audio = render(&score, 0.0).unwrap();
        let secs = started.elapsed().as_secs_f64();
        let bpm = score.chart.bpm.get();
        let sections: Vec<String> = (score.chart.sections.iter())
            .map(|s| {
                let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
                format!(
                    "{}@{a:.0}-{b:.0}={:.1}",
                    s.name.replace(' ', "_"),
                    lufs(&audio, bpm, (a, b))
                )
            })
            .collect();
        out.push(format!(
            "WORLD {name} {n} {} sections {}",
            master(&score, &audio, secs),
            sections.join(",")
        ));
        for (who, reach, low, line) in written.iter().filter(|w| w.2) {
            let played = play::gathered(line, *reach, *low);
            let lowest = |v: &mut dyn Iterator<Item = f32>| v.fold(f32::INFINITY, f32::min);
            out.push(format!(
                "BASS {name} {n} {who} reach {:?} written {} played {}",
                reach,
                lowest(&mut line.iter().map(|n| n.2)),
                lowest(&mut played.into_iter())
            ));
        }
    }
    out.join("\n")
}

macro_rules! worlds {
    ($($name:ident)*) => {
        mod survey_worlds {$(
            #[test]
            #[ignore = "an instrument: it fails to print what it measured"]
            fn $name() {
                panic!("\n{}\n", super::world(stringify!($name)));
            }
        )*}
    };
}

worlds! { dark gaze lolicore mashcore melodic metal neurofunk raggacore war witch }

macro_rules! surveys {
    ($($m:ident $genre:literal;)*) => {$(
        mod $m {
            #[test]
            #[ignore = "an instrument: it fails to print what it measured"]
            fn folds() {
                panic!("\n{}\n", super::folds($genre));
            }

            #[test]
            #[ignore = "an instrument: it fails to print what it measured"]
            fn octaves() {
                panic!("\n{}\n", super::octaves($genre));
            }

            songs! { $genre;
                v500 'v' 500; v501 'v' 501; v502 'v' 502; v503 'v' 503; v504 'v' 504; v505 'v' 505;
                c500 'c' 500; c501 'c' 501; c502 'c' 502; c503 'c' 503; c504 'c' 504; c505 'c' 505;
                p500 'p' 500; p501 'p' 501;
            }
        }
    )*};
}

surveys! {
    survey_breakcore "breakcore";
    survey_trap "trap";
    survey_dubstep "dubstep";
    survey_thall "thall";
    survey_black_metal "black metal";
    survey_dungeon_synth "dungeon synth";
}

/// The leans a page's sections are given, each section played `played`
/// (dB) as loud as the others. (None where the engine refuses such a form.)
fn leaned(
    sections: &[(&str, Option<f64>)],
    played: &dyn Fn(usize) -> f32,
) -> Option<Vec<play::Lean>> {
    let body: Vec<String> = (sections.iter())
        .map(|(role, heat)| match heat {
            Some(h) => format!("(section 2 {role} {h})"),
            None => format!("(section 2 {role})"),
        })
        .collect();
    let text = format!("(song t (bpm 120) (key d minor)\n{})", body.join("\n"));
    let song = crate::vau::song("t", &text, |_| None).unwrap();
    let plan = play::plan(&song).ok()?;
    let own: Vec<f32> = (0..plan.sections.len()).map(played).collect();
    Some(play::leans(&plan, &own))
}

#[test]
fn a_section_leans_as_hot_as_it_is_and_a_song_climbs_to_its_last() {
    let roles = ["open", "quiet", "rise", "still", "full", "close"];
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let mut draw = |n: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x % n
    };
    let mut formed = 0;
    for _ in 0..300 {
        let len = 2 + draw(9) as usize;
        // (A close only last, a rise never: the engine refuses others.)
        let form: Vec<(&str, Option<f64>)> = (0..len)
            .map(|i| {
                let role = match roles[draw(6) as usize] {
                    "close" if i + 1 < len => "quiet",
                    "rise" if i + 1 == len => "full",
                    r => r,
                };
                let heat = (draw(3) == 0).then(|| draw(101) as f64 / 100.0);
                (role, heat)
            })
            .collect();
        let Some(leans) = leaned(&form, &|_| 0.0) else {
            continue;
        };
        formed += 1;
        assert_eq!(leans.len(), form.len(), "{form:?}");
        let heat = |i: usize| match form[i] {
            (_, Some(h)) => h,
            (role, None) => play::role(role).unwrap().1,
        };
        let hard: Vec<usize> = (0..len).filter(|i| form[*i].0 == "full").collect();
        for (i, l) in leans.iter().enumerate() {
            // Under the master's level, and never so far under it as to be lost.
            assert!(l.level.0 <= 0.0 && l.level.1 <= 0.0, "{form:?} {i}: {l:?}");
            assert!(l.level.0 >= -20.0, "{form:?} {i}: {l:?}");
            // A rise swells, nothing else moves.
            if form[i].0 == "rise" {
                assert!(l.level.1 >= l.level.0, "{form:?} {i}: {l:?}");
            } else {
                assert_eq!(l.level.0, l.level.1, "{form:?} {i}: {l:?}");
            }
            for (j, m) in leans.iter().enumerate() {
                // The cooler, the more room and echo, the longer the tail.
                if heat(i) < heat(j) {
                    assert!(l.room >= m.room && l.echo >= m.echo && l.tail >= m.tail);
                }
                // As hot, as loud (a climb aside), among those that lead to the
                // same hard section: under that they all stay.
                let plain = |k: usize| form[k].0 != "full" && form[k].0 != "rise";
                // (Of a song that names none the hottest is taken for one.)
                let next = |k: usize| hard.iter().find(|h| **h > k);
                let led = !hard.is_empty() && next(i) == next(j);
                if plain(i) && plain(j) && led && heat(i) < heat(j) {
                    assert!(l.level.0 <= m.level.0, "{form:?} {i} {j}");
                }
            }
        }
        // Every hard section after the first louder than the one before it.
        for w in hard.windows(2) {
            let (a, b) = (w[0], w[1]);
            assert!(leans[b].level.0 > leans[a].level.0, "{form:?} {a} {b}");
        }
    }
    assert!(formed >= 250, "only {formed} forms");
}

/// A drop is louder than what it drops from, however hot that is and though
/// its few players play a good deal louder.
#[test]
fn a_drop_is_louder_than_what_it_drops_from() {
    let form = [
        ("open", Some(1.0)),
        ("full", None),
        ("quiet", Some(0.9)),
        ("full", None),
    ];
    // (A rise swells toward its drop, and stops short of it.)
    let rises = [
        ("rise", Some(1.0)),
        ("full", None),
        ("rise", Some(0.8)),
        ("full", None),
    ];
    for loud in [0.0, 2.0, 5.0] {
        let leans = leaned(&rises, &|i| if i % 2 == 0 { loud } else { 0.0 }).unwrap();
        for i in [0, 2] {
            let (before, drop) = (leans[i].level.1 + loud, leans[i + 1].level.0);
            assert!(drop - before > 1.4, "{loud} {i}: {leans:?}");
            assert!(leans[i].level.1 >= leans[i].level.0, "{leans:?}");
        }
        let own = |i: usize| if i % 2 == 0 { loud } else { 0.0 };
        let leans = leaned(&form, &own).unwrap();
        for i in [0, 2] {
            let (before, drop) = (leans[i].level.1 + loud, leans[i + 1].level.0);
            assert!(drop - before > 2.9, "{loud} {i}: {leans:?}");
        }
    }
}

#[test]
fn a_section_its_players_already_play_far_under_is_not_buried() {
    let form = [("quiet", Some(0.1)), ("full", None), ("quiet", Some(0.1))];
    // As loud as the others in itself: taken as far down as its heat says.
    let even = leaned(&form, &|_| 0.0).unwrap();
    assert!(even[0].level.0 < -6.0, "{even:?}");
    // Played the floor's depth under the full section already: left as it is.
    let low = leaned(&form, &|i| if i == 1 { 0.0 } else { -play::FLOOR }).unwrap();
    assert_eq!(low[0].level, (0.0, 0.0), "{low:?}");
    // Halfway there: taken the rest of the way, no further.
    let half = leaned(&form, &|i| if i == 1 { 0.0 } else { -play::FLOOR / 2.0 }).unwrap();
    assert!(
        (half[0].level.0 + play::FLOOR / 2.0).abs() < 1e-3,
        "{half:?}"
    );
}

// ---- Laws -------------------------------------------------------------

/// One bar of a band, the same in every section: whatever differs between
/// them is the desk's.
const BAND: &str = "(phrase beat (grid (kick \"X---X---X---X---\") (snare \"----X-------X---\") (hats \"x-x-x-x-x-x-x-x-\")))";

/// What the band plays in every section.
const ALL: &str = "(drums (loop beat)) (sub (low (low (low (hold 1))))) (lead (hold 5))";

/// A short song of the band: a quiet section, a rise, two full ones.
fn short(settings: &str, sub: &str) -> Song {
    let text = format!(
        "{BAND}\n(song t (bpm 180) (key d minor) (press 3 0.3) {settings}
(players (drums tight-kit) (sub long-808 {sub}) (lead cello))
(section 3 quiet {ALL}) (section 3 rise {ALL}) (section 3 full {ALL}) (section 3 full {ALL}))"
    );
    crate::vau::song("t", &text, |_| None).unwrap()
}

/// What a whole song is held to: its loudness, its peak, its arc and its
/// climb, its bottom one, and every sample a number.
#[derive(Debug)]
struct Heard {
    lufs: f64,
    peak: f64,
    arc: f64,
    climb: f64,
    side: f64,
    nan: usize,
}

fn hear(score: &Score, audio: &[f32]) -> Heard {
    let bpm = score.chart.bpm.get();
    let s = &score.chart.sections;
    let at = |r: Role| -> Vec<f64> {
        (s.iter().filter(|x| x.role == r))
            .map(|x| lufs(audio, bpm, (x.span.from().to_f64(), x.span.to().to_f64())))
            .collect()
    };
    let (hard, quiet) = (at(Role::Hard), at(Role::Quiet));
    let spans: Vec<(f64, f64)> = (s.iter().filter(|x| x.role == Role::Hard))
        .map(|x| (x.span.from().to_f64(), x.span.to().to_f64()))
        .collect();
    Heard {
        lufs: f64::from(dsp::measure::loudness(audio, RATE_F)),
        peak: 20.0 * f64::from(dsp::measure::true_peak(audio)).max(1e-9).log10(),
        arc: median(hard.clone()) - median(quiet),
        climb: hard.last().unwrap_or(&f64::NAN) - hard.first().unwrap_or(&f64::NAN),
        side: low_side(audio, bpm, &spans),
        nan: audio.iter().filter(|x| !x.is_finite()).count(),
    }
}

/// Whether a song is mastered as every song is to be: none of its samples
/// no number, no louder than -9 LUFS, its true peak under -1 dBTP, its hard
/// sections 4 LU over its quiet ones, and nothing to the side under 120 Hz 20 dB under its middle.
fn faults(h: &Heard) -> Vec<&'static str> {
    let mut out = Vec::new();
    for (bad, said) in [
        (h.nan > 0, "not a number"),
        (!(..=-9.0).contains(&h.lufs), "too loud"),
        (!(..=-1.0).contains(&h.peak), "over the ceiling"),
        (!(4.0..).contains(&h.arc), "flat"),
        (!(..=-20.0).contains(&h.side), "wide in the bottom"),
    ] {
        if bad {
            out.push(said);
        }
    }
    out
}

fn mastered(song: &Song, lean: &dyn Fn(Vec<play::Lean>) -> Vec<play::Lean>) -> Heard {
    let score = play::scored(song, lean).unwrap().0;
    hear(&score, &render(&score, 0.0).unwrap())
}

#[test]
fn a_song_is_mastered_with_its_arc_and_a_planted_fault_is_heard() {
    let as_is = mastered(&short("", ""), &|l: Vec<play::Lean>| l);
    assert_eq!(faults(&as_is), Vec::<&str>::new(), "{as_is:?}");
    // Every section at one level: flat.
    let flat = mastered(&short("", ""), &|l: Vec<play::Lean>| {
        let level = (0.0, 0.0);
        l.into_iter().map(|x| play::Lean { level, ..x }).collect()
    });
    // (The band plays a quiet section quieter itself: what the desk adds is
    // what is over that.)
    // Planted: the master pressed 24 dB harder, its ceiling at full scale.
    let mut hot = play::scored(&short("", ""), &|l: Vec<play::Lean>| l)
        .unwrap()
        .0;
    (
        hot.chart.desk.master.makeup_db,
        hot.chart.desk.master.ceiling_db,
    ) = (24.0, 0.0);
    let hot = hear(&hot, &render(&hot, 0.0).unwrap());
    assert!(faults(&hot).contains(&"too loud"), "{hot:?}");
    assert!(faults(&hot).contains(&"over the ceiling"), "{hot:?}");
    assert!(as_is.arc >= flat.arc + 3.0, "{as_is:?} {flat:?}");
    // The last hard section over the first, by more than the same two the
    // other way round (the drummer plays them a little otherwise).
    let back = mastered(&short("", ""), &|mut l: Vec<play::Lean>| {
        l.swap(2, 3);
        l
    });
    assert!(as_is.climb >= back.climb + 1.5, "{as_is:?} {back:?}");
    // A number that is none is found wherever it is.
    let nan = Heard { nan: 1, ..as_is };
    assert!(faults(&nan).contains(&"not a number"));
}

#[test]
fn the_bottom_is_one_and_a_sub_pulled_aside_is_heard() {
    let centred = mastered(&short("", ""), &|l: Vec<play::Lean>| l);
    assert!(centred.side <= -20.0, "{centred:?}");
    // Planted: the sub panned hard to one side. (The desk pans after it
    // makes the bottom one, so a panned bass takes its bottom with it: the
    // page's pan stays true, and is heard.)
    let aside = mastered(&short("", "(pan -1)"), &|l: Vec<play::Lean>| l);
    assert!(faults(&aside).contains(&"wide in the bottom"), "{aside:?}");
}

#[test]
fn a_kick_and_a_sub_that_land_together_lose_nothing_to_each_other() {
    let song = short("", "");
    let bpm = 180.0;
    let k = heard(&only(&song, kicks), 12);
    let s = heard(&only(&song, subs), 12);
    let b = heard(&only(&song, |p| kicks(p) || subs(p)), 12);
    let [cancel, _, _, pair] = low_pair(&k, &s, &b, bpm, 12.0);
    let energy = |x: &[f32]| db(bottom(x).iter().map(|v| f64::from(*v).powi(2)).sum());
    let (ek, es, eb) = (energy(&k), energy(&s), energy(&b));
    assert!(
        cancel <= 1.0,
        "{cancel:.2} dB lost (kick {ek:.1}, sub {es:.1}, both {eb:.1})"
    );
    // What the two leave of the bottom together: no less than the louder alone,
    // 3 dB down.
    let [_, _, _, kick] = low_pair(&k, &s, &k, bpm, 12.0);
    let [_, _, _, sub] = low_pair(&k, &s, &s, bpm, 12.0);
    assert!(
        pair >= kick.max(sub) - 3.0,
        "{pair:.1} of {kick:.1}, {sub:.1}"
    );
    // Planted: a sub turned over against the kick is heard to cancel.
    let turned: Vec<f32> = k.iter().map(|k| -0.9 * k).collect();
    let against: Vec<f32> = k.iter().zip(&turned).map(|(k, s)| k + s).collect();
    let [cancelled, ..] = low_pair(&k, &turned, &against, bpm, 12.0);
    assert!(
        cancelled > cancel + 1.0,
        "{cancelled:.2} against {cancel:.2}"
    );
}

#[test]
fn a_deck_stands_as_loud_as_its_players_would() {
    let text = |stabs: &str| {
        format!(
            "(phrase hook (tune (1 2) (3 2) (5 2) (4 2))) (phrase print (reel 180 0.2 (lead hook)))
(song t (bpm 180) (key d minor) (players (lead cello) (stabs tape-deck {stabs}))
(section 4 full (lead (loop hook))) (section 4 full (stabs (loop print))))"
        )
    };
    let gap = |stabs: &str| {
        let song = crate::vau::song("t", &text(stabs), |_| None).unwrap();
        // (Both sections into the master alike: the desk climbs to the
        // second.)
        let even = |l: Vec<play::Lean>| -> Vec<play::Lean> {
            let level = (0.0, 0.0);
            l.into_iter().map(|x| play::Lean { level, ..x }).collect()
        };
        let mut score = play::scored(&song, &even).unwrap().0;
        transparent(&mut score);
        let audio = render(&score, 0.0).unwrap();
        lufs(&audio, 180.0, (4.0, 8.0)) - lufs(&audio, 180.0, (0.0, 4.0))
    };
    let even = gap("");
    assert!(
        even.abs() <= 4.0,
        "the deck {even:+.1} dB from its player live"
    );
    // Planted: a deck turned down by the noise riser's catalogue level.
    let down = gap("(level -8.5)");
    assert!(down.abs() > 4.0, "{down:+.1}");
}

#[test]
fn a_band_on_a_stage_is_mastered_as_any_and_heard_from_where_it_stands() {
    let staged = short("(stage) (weight 1.5)", "");
    assert!(staged.stage && staged.weight == 1.5);
    assert!(staged.players.iter().all(|p| p.channel.place.is_some()));
    let score = play::score(&staged).unwrap().0;
    let audio = render(&score, 0.0).unwrap();
    let h = hear(&score, &audio);
    assert_eq!(faults(&h), Vec::<&str>::new(), "{h:?}");
    // The room it stands in is heard: the same band in the hall alone
    // differs from it.
    let plain = play::score(&short("(weight 1.5)", "")).unwrap().0;
    let hall = render(&plain, 0.0).unwrap();
    let apart: f64 = (audio.iter().zip(&hall))
        .map(|(a, b)| f64::from(a - b).powi(2))
        .sum();
    assert!(apart > 0.0);
}

#[test]
fn a_note_out_of_reach_moves_alone() {
    let said = |line: &str| -> Vec<String> {
        let text = format!(
            "(song t (bpm 120) (key d minor) (players (sub long-808))
(section 2 full (sub {line})))"
        );
        let song = crate::vau::song("t", &text, |_| None).unwrap();
        play::MOVED.lock().unwrap().clear();
        let said = play::score(&song).unwrap().1;
        let moved = std::mem::take(&mut *play::MOVED.lock().unwrap());
        // (A part played away from where it is written, or a note lost;
        // not the notes moved alone, which this is about.)
        (moved.into_iter().filter(|s| s.contains("is played")))
            .chain(said.into_iter().filter(|s| s.contains("could not")))
            .collect()
    };
    let line = "(low (low (tune (1 1) (5 1) (1 1) (5 1))))";
    let far = "(low (low (low (low (low (tune (1 1)))))))";
    let alone = said(&format!("(seq {line} {line})"));
    // One note five octaves under the rest: it is played where the sub can
    // reach it, and no other note moves for it.
    let with = said(&format!("(seq {line} {far})"));
    assert_eq!(with, alone, "{with:?}");
}

#[test]
fn what_belongs_together_moves_together() {
    let reach = (28.0, 60.0);
    // A line of phrases, each four eighths, a bar apart.
    let phrase = |bar: i64, pitches: [f32; 4]| -> Vec<(Q, Q, f32)> {
        (0..4)
            .map(|k| {
                (
                    Q::bars(bar)
                        .plus(Q::ratio::<1, 8>().times(k).unwrap())
                        .unwrap(),
                    Q::ratio::<1, 8>(),
                    pitches[k as usize],
                )
            })
            .collect()
    };
    // A phrase that lies under the reach moves up as one: its shape is kept.
    let under = phrase(0, [22.0, 26.0, 29.0, 34.0]);
    let moved = play::gathered(&under, reach, false);
    let steps = |v: &[f32]| v.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>();
    assert_eq!(steps(&moved), steps(&[22.0, 26.0, 29.0, 34.0]), "{moved:?}");
    assert!(moved.iter().all(|p| (28.0..=60.0).contains(p)), "{moved:?}");
    // Many phrases in reach and two strays under it: only the strays move.
    let mut line = Vec::new();
    for bar in 0..12 {
        line.extend(phrase(bar, [30.0, 33.0, 35.0, 37.0]));
    }
    line.extend(phrase(12, [17.0, 19.0, 20.0, 22.0]));
    line.extend(phrase(13, [16.0, 18.0, 21.0, 23.0]));
    let played = play::gathered(&line, reach, true);
    // (No interval inside a phrase is other than written: nothing leapt,
    // nothing flattened.)
    assert_eq!(bent(&line, &played), 0, "{played:?}");
    for (n, p) in line.iter().zip(&played) {
        if n.2 >= 28.0 {
            assert_eq!(n.2, *p, "a note in reach moved for strays");
        } else {
            assert_eq!(p - n.2, 12.0, "a stray not moved as one");
        }
    }
    // Most phrases under the reach: the whole part moves, those in reach too.
    let mut most = Vec::new();
    for bar in 0..6 {
        most.extend(phrase(bar, [17.0, 19.0, 20.0, 22.0]));
    }
    most.extend(phrase(6, [30.0, 32.0, 34.0, 36.0]));
    let up = play::gathered(&most, reach, true);
    assert!(
        (most.iter().zip(&up)).all(|(n, p)| p - n.2 == 12.0),
        "{up:?}"
    );
    // A phrase wider than the reach: its outliers alone are folded.
    let wide = phrase(0, [10.0, 30.0, 40.0, 80.0]);
    let folded = play::gathered(&wide, reach, false);
    assert_eq!(&folded[1..3], &[30.0, 40.0], "{folded:?}");
    assert!(
        folded.iter().all(|p| (28.0..=60.0).contains(p)),
        "{folded:?}"
    );
}

/// Three notes too high in a line of eighty do not take the line down with
/// them: they alone are played an octave lower.
#[test]
fn a_stray_note_does_not_move_the_line() {
    let line: Vec<(Q, Q, f32)> = (0..80)
        .map(|k| {
            // (One alone, and one struck twice.)
            let high = matches!(k, 20 | 50 | 51);
            (
                Q::sixteenths(4 * k),
                Q::sixteenths(4),
                if high { 90.0 } else { 72.0 },
            )
        })
        .collect();
    let played = play::gathered(&line, (50.0, 86.0), false);
    for (n, p) in line.iter().zip(&played) {
        assert_eq!(*p, if n.2 > 86.0 { 78.0 } else { n.2 });
    }
}

/// The top of a line that climbs to it is not folded under what leads up to
/// it: the line moves, whole.
#[test]
fn a_line_keeps_the_top_it_climbs_to() {
    let line: Vec<(Q, Q, f32)> = (0..24)
        .map(|k| {
            let up = if k <= 12 { k } else { 24 - k };
            (Q::sixteenths(2 * k), Q::sixteenths(2), 75.0 + up as f32)
        })
        .collect();
    let played = play::gathered(&line, (50.0, 86.0), false);
    let by: Vec<f32> = line.iter().zip(&played).map(|(n, p)| p - n.2).collect();
    assert!(by.iter().all(|b| *b == -12.0), "{by:?}");
}

#[test]
fn the_five_driven_808s_match_long_808_and_stay_mono_and_clean() {
    let make = |bass: &str| {
        let text = format!(
            "(phrase feet (grid (kick \"X---X---X---X---\")))
(phrase bassline (low (low (tune (1 2 hard) (5 1) (1 1 (bend -5))))))
(song t (bpm 140) (key d minor) (press 3 0.3)
  (players (kick tr808 (level 7)) (sub {bass} (level 2)))
  (section 4 full (kick (loop feet)) (sub (loop bassline))))"
        );
        crate::vau::song("t", &text, |_| None).unwrap()
    };
    let ref_song = make("long-808");
    let ref_iso = heard(&only(&ref_song, subs), 4);
    let ref_lufs = lufs(&ref_iso, 140.0, (0.0, 4.0));
    for name in [
        "808-spinz",
        "808-zay",
        "808-glide",
        "808-blown",
        "808-screw",
    ] {
        let song = make(name);
        let iso = heard(&only(&song, subs), 4);
        let iso_lufs = lufs(&iso, 140.0, (0.0, 4.0));
        assert!(
            (iso_lufs - ref_lufs).abs() <= 1.8,
            "{name}: iso {iso_lufs:.1} vs long-808 {ref_lufs:.1}"
        );
        let score = play::score(&song).unwrap().0;
        let full = render(&score, 0.25).unwrap();
        let tp = 20.0 * f64::from(dsp::measure::true_peak(&full)).max(1e-9).log10();
        assert!(tp <= -1.0, "{name}: true peak {tp:.2} dBTP");
        let side = low_side(&full, 140.0, &[(0.0, 4.0)]);
        assert!(side <= -20.0, "{name}: sub side/mid {side:.1} dB");
        let mono: Vec<f32> = iso
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| 0.5 * (c[0] + c[1]))
            .collect();
        let bands =
            dsp::measure::band_power(&mono, RATE_F, 8192, 4096, &[(20.0, 100.0), (100.0, 400.0)]);
        assert!(
            bands[1] > 0.05 * (bands[0] + bands[1]),
            "{name}: 100-400 Hz share too weak ({bands:?})"
        );
    }
}

#[test]
fn smooth_wobble_and_smooth_growl_keep_zero_fold_fm_throat_and_cut_harshness() {
    let make = |bass: &str| {
        let text = format!(
            "(song t (bpm 140) (key d minor) (press 3 0.25)
  (players (b {bass} (level 2)))
  (section 4 full (b (low (low (low (tune (1 16))))))))"
        );
        crate::vau::song("t", &text, |_| None).unwrap()
    };
    let harsh_share = |audio: &[f32]| -> (f64, f64) {
        let mono: Vec<f32> = audio
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| 0.5 * (c[0] + c[1]))
            .collect();
        let b = dsp::measure::band_power(
            &mono,
            RATE_F,
            8192,
            4096,
            &[(20.0, 400.0), (400.0, 2000.0), (2000.0, 5000.0)],
        );
        let tot = f64::from(b[0] + b[1] + b[2]).max(1e-20);
        (100.0 * f64::from(b[1]) / tot, 100.0 * f64::from(b[2]) / tot)
    };

    let bro_iso = heard(&make("brostep-bass"), 4);
    let (_, bro_harsh) = harsh_share(&bro_iso);

    let mut mids = [0.0f64; 2];
    for (i, name) in ["smooth-wobble", "smooth-growl"].iter().enumerate() {
        let song = make(name);
        let score = play::score(&song).unwrap().0;
        let mut saw_wobble = false;
        for (_, part) in score.parts() {
            if let crate::pattern::score::Part::Wobble(w) = part {
                saw_wobble = true;
                assert!(w.fold.is_empty(), "{name}: fold curve must stay empty");
                assert!(w.throat.is_empty(), "{name}: throat curve must stay empty");
                let p = w.preset.patch;
                assert_eq!(p.fold, 0.0, "{name}: patch fold must be 0");
                assert_eq!(p.throat, 0.0, "{name}: patch throat must be 0");
                assert_eq!(p.talk, 0.0, "{name}: patch talk must be 0");
                assert_eq!(p.blend, 0.0, "{name}: patch FM blend must be 0");
                assert_eq!(p.index, (0.0, 0.0), "{name}: patch FM index must be 0");
            }
        }
        assert!(saw_wobble, "{name}: expected Part::Wobble");

        let iso = heard(&song, 4);
        let (mid, harsh) = harsh_share(&iso);
        mids[i] = mid;
        assert!(
            harsh < 0.35 * bro_harsh && harsh < 1.2,
            "{name}: 2-5k share {harsh:.2}% not far below brostep {bro_harsh:.2}%"
        );
        let full = render(&score, 0.1).unwrap();
        let tp = 20.0 * f64::from(dsp::measure::true_peak(&full)).max(1e-9).log10();
        assert!(tp <= -1.0, "{name}: true peak {tp:.2} dBTP");
        let side = low_side(&full, 140.0, &[(0.0, 4.0)]);
        assert!(side <= -20.0, "{name}: sub side/mid {side:.1} dB");
    }
    assert!(
        mids[1] > mids[0] + 8.0,
        "smooth-growl 400-2k ({:.1}%) should contrast clearly above smooth-wobble ({:.1}%)",
        mids[1],
        mids[0]
    );
}

#[test]
fn sidechain_pump_ducks_on_live_and_taped_kicks_within_12_db_and_recovers() {
    let make = |drums_phrase: &str, pump_setting: &str| {
        let text = format!(
            "(phrase groove (grid (kick \"X---X---X---X---\")))
{drums_phrase}
(phrase chordsline (chords (1 4) (6 4)))
(song t (bpm 120) (key d minor)
  (players
    (drums tr808 (level -80) (room -80))
    (pad dark-pads (level 0) (room -80) {pump_setting}))
  (section 4 full (drums (loop beat)) (pad (loop chordsline))))"
        );
        crate::vau::song("t", &text, |_| None).unwrap()
    };

    // Default off: no gain curve attached on an unpumped pad.
    let plain = make("(phrase beat groove)", "");
    let plain_score = play::score(&plain).unwrap().0;
    for (name, part) in plain_score.parts() {
        if *name == "pad"
            && let crate::pattern::score::Part::Pads(p) = part
            && let crate::pattern::score::Out::Strip(s) = &p.out
        {
            assert!(s.gain.is_none(), "unpumped pad must keep strip.gain None");
        }
    }

    // Both live kit kicks and taped (reel) kicks duck cleanly up to 12 dB and
    // recover before the next beat (at 120 BPM, beat = 0.50 s).
    for (tag, phrase) in [
        ("live", "(phrase beat groove)"),
        ("tape", "(phrase beat (reel 150 0.4 groove))"),
    ] {
        let song = make(phrase, "(pump 0.95 0.90)");
        let mut score = play::score(&song).unwrap().0;
        let mut min_db = 0.0f32;
        let mut max_db = f32::NEG_INFINITY;
        let mut saw_pad = false;
        for (name, part) in score.parts() {
            if *name == "pad"
                && let crate::pattern::score::Part::Pads(p) = part
                && let crate::pattern::score::Out::Strip(s) = &p.out
            {
                saw_pad = true;
                let g = s.gain.as_ref().expect("pumped pad must have gain curve");
                for &(_, v) in g.points() {
                    min_db = min_db.min(v);
                    max_db = max_db.max(v);
                }
            }
        }
        assert!(saw_pad, "{tag}: missing pad part");
        assert!(
            (-12.05..=-10.0).contains(&min_db),
            "{tag}: pump dip {min_db:.2} dB should clamp <= 12 dB"
        );
        assert!(max_db <= 0.01, "{tag}: pump must never boost ({max_db:.2})");

        transparent(&mut score);
        let audio = render(&score, 0.0).unwrap();
        // Check bar 2 beat 1 (t = 2.0 bars = 4.0 s): ducked right after kick
        // (10..55 ms) vs recovered right before beat 2 (410..480 ms).
        let kick_frame = frame(2.0, 120.0, RATE_F);
        let dip_a = kick_frame + (0.010 * RATE_F) as usize;
        let dip_b = kick_frame + (0.055 * RATE_F) as usize;
        let rec_a = kick_frame + (0.410 * RATE_F) as usize;
        let rec_b = kick_frame + (0.480 * RATE_F) as usize;
        let dip_rms = f64::from(dsp::measure::rms(&audio[2 * dip_a..2 * dip_b]));
        let rec_rms = f64::from(dsp::measure::rms(&audio[2 * rec_a..2 * rec_b]));
        let drop_db = 20.0 * (rec_rms / dip_rms.max(1e-9)).log10();
        assert!(
            drop_db >= 6.0,
            "{tag}: expected >= 6 dB pump contrast across beat, got {drop_db:.2} dB"
        );
    }
}

#[test]
fn dark_long_hall_damps_tail_and_raises_room_low_cut_without_moving_old_songs() {
    let make = |hall_expr: &str| {
        let text = format!(
            "(phrase drumline (grid (kick \"X-------X-------\") (snare \"--------X-------\") (clap \"--------X-------\") (hats \"x-x-x-x-x-x-x-x-\")))
(phrase subline (low (low (tune (1 4 hard) (1 2) (6 2)))))
(phrase padline (chords (1 4) (6 4)))
(song t (bpm 128) (key d minor) {hall_expr} (press 3 0.25)
  (players
    (drums tr808 (level 6) (room -8))
    (sub 808-screw (level 3) (room -36))
    (pad dark-pads (level -6) (room -5)))
  (section 4 full (drums (loop drumline)) (sub (loop subline)) (pad (loop padline))))"
        );
        crate::vau::song("t", &text, |_| None).unwrap()
    };

    let old_score = play::score(&make("(hall 6.0 2.0)")).unwrap().0;
    assert_eq!(
        old_score.chart.desk.space.damp,
        synth::fx::desk::Space::default().damp
    );
    assert_eq!(old_score.chart.desk.room_low_cut, Some(240.0));

    let dark_score = play::score(&make("(hall 6.0 2.0 0.85)")).unwrap().0;
    assert_eq!(dark_score.chart.desk.space.damp, 0.85);
    assert_eq!(dark_score.chart.desk.room_low_cut, Some(400.0));

    let old_audio = render(&old_score, 4.5).unwrap();
    let dark_audio = render(&dark_score, 4.5).unwrap();

    let centroid = |stereo: &[f32]| -> f64 {
        let mono: Vec<f32> = stereo
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| 0.5 * (c[0] + c[1]))
            .collect();
        let n = 8192usize;
        let bin_hz = f64::from(RATE_F) / n as f64;
        let (mut mf, mut ms) = (0.0f64, 0.0f64);
        dsp::measure::spectra(&mono, n, 4096, |bins| {
            for (k, &p) in bins.iter().enumerate().skip(1) {
                let mag = f64::from(p).sqrt();
                mf += k as f64 * bin_hz * mag;
                ms += mag;
            }
        });
        mf / ms.max(1e-20)
    };

    let end_f = frame(4.0, 128.0, RATE_F);
    let t0 = end_f + (0.3 * RATE_F) as usize;
    let t1 = (end_f + (4.0 * RATE_F) as usize).min(old_audio.len() / 2);
    let old_cent = centroid(old_audio.get(2 * t0..2 * t1).unwrap_or_default());
    let dark_cent = centroid(dark_audio.get(2 * t0..2 * t1).unwrap_or_default());
    assert!(
        dark_cent + 400.0 < old_cent,
        "dark hall tail centroid ({dark_cent:.0} Hz) should be far below plain ({old_cent:.0} Hz)"
    );
    let old_sm = low_side(&old_audio, 128.0, &[(0.0, 4.0)]);
    let dark_sm = low_side(&dark_audio, 128.0, &[(0.0, 4.0)]);
    assert!(
        dark_sm <= -20.0 && dark_sm < old_sm,
        "dark hall S/M120 ({dark_sm:.1} dB) should stay mono and beat plain ({old_sm:.1} dB)"
    );
    let tp = 20.0
        * f64::from(dsp::measure::true_peak(&dark_audio))
            .max(1e-9)
            .log10();
    assert!(tp <= -1.0, "dark hall true peak {tp:.2} dBTP");
}

#[test]
fn low_clap_and_dull_hat_darken_spectrum_and_register() {
    let names = crate::vau::play::instruments();
    assert!(names.iter().any(|n| n == "low-clap"));
    assert!(names.iter().any(|n| n == "dull-hat"));

    let bands = |audio: &[f32]| -> (f64, f64, f64) {
        let mono: Vec<f32> = audio
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| 0.5 * (c[0] + c[1]))
            .collect();
        let n = 4096usize;
        let bin_hz = f64::from(RATE_F) / n as f64;
        let (mut tot, mut low_mid, mut high, mut mf, mut ms) = (0.0, 0.0, 0.0, 0.0, 0.0);
        dsp::measure::spectra(&mono, n, 2048, |bins| {
            for (k, &p) in bins.iter().enumerate().skip(1) {
                let hz = k as f64 * bin_hz;
                let pf = f64::from(p);
                tot += pf;
                if (200.0..1000.0).contains(&hz) {
                    low_mid += pf;
                }
                if hz >= 7000.0 {
                    high += pf;
                }
                let mag = pf.sqrt();
                mf += hz * mag;
                ms += mag;
            }
        });
        (
            mf / ms.max(1e-20),
            100.0 * low_mid / tot.max(1e-20),
            100.0 * high / tot.max(1e-20),
        )
    };

    let render_kit = |kit: &str, line: &str| -> Vec<f32> {
        let text = format!(
            "(phrase p (grid {line}))
(song t (bpm 128) (key d minor)
  (players (d {kit} (level 0)))
  (section 2 full (d (loop p))))"
        );
        let song = crate::vau::song("t", &text, |_| None).unwrap();
        heard(&song, 2)
    };

    let clap_808 = render_kit("tr808", r#"(clap "----X-------X---")"#);
    let clap_low = render_kit("low-clap", r#"(clap "----X-------X---")"#);
    let (cent_808_c, mid_808_c, _) = bands(&clap_808);
    let (cent_low_c, mid_low_c, _) = bands(&clap_low);
    assert!(
        mid_low_c > 55.0 && mid_low_c > mid_808_c + 35.0,
        "low-clap 200-1k share ({mid_low_c:.1}%) should far exceed tr808 ({mid_808_c:.1}%)"
    );
    assert!(
        cent_low_c < cent_808_c,
        "low-clap centroid ({cent_low_c:.0} Hz) should sit below tr808 ({cent_808_c:.0} Hz)"
    );
    let lufs_diff = (lufs(&clap_low, 128.0, (0.0, 2.0)) - lufs(&clap_808, 128.0, (0.0, 2.0))).abs();
    assert!(
        lufs_diff <= 2.5,
        "low-clap loudness delta vs tr808 ({lufs_diff:.1} dB) too wide"
    );

    let hat_808 = render_kit("tr808", r#"(hats "x-x-x-x-x-x-xox-")"#);
    let hat_dull = render_kit("dull-hat", r#"(hats "x-x-x-x-x-x-xox-")"#);
    let (cent_808_h, _, hi_808_h) = bands(&hat_808);
    let (cent_dull_h, _, hi_dull_h) = bands(&hat_dull);
    assert!(
        cent_dull_h + 2500.0 < cent_808_h,
        "dull-hat centroid ({cent_dull_h:.0} Hz) should sit well below tr808 ({cent_808_h:.0} Hz)"
    );
    assert!(
        hi_dull_h < 35.0 && hi_dull_h + 30.0 < hi_808_h,
        "dull-hat >7k share ({hi_dull_h:.1}%) should drop sharply vs tr808 ({hi_808_h:.1}%)"
    );
}

#[test]
fn worn_keys_sits_darker_than_epiano_at_matched_level() {
    assert!(
        crate::vau::play::instruments()
            .iter()
            .any(|n| n == "worn-keys")
    );

    let measure = |voice: &str| -> (f64, f64, f64, f64) {
        let text = format!(
            "(song t (bpm 110) (key d minor)
  (players (v {voice} (level 0)))
  (section 4 full (v (chords (1 4) (6 4) (4 4) (5 4)))))"
        );
        let song = crate::vau::song("t", &text, |_| None).unwrap();
        let audio = heard(&song, 4);
        let l = lufs(&audio, 110.0, (0.0, 4.0));
        let tp = 20.0 * f64::from(dsp::measure::true_peak(&audio)).max(1e-9).log10();
        let mono: Vec<f32> = audio
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| 0.5 * (c[0] + c[1]))
            .collect();
        let n = 4096usize;
        let bin_hz = f64::from(RATE_F) / n as f64;
        let (mut tot, mut hi3k, mut mf, mut ms) = (0.0, 0.0, 0.0, 0.0);
        dsp::measure::spectra(&mono, n, 2048, |bins| {
            for (k, &p) in bins.iter().enumerate().skip(1) {
                let hz = k as f64 * bin_hz;
                let pf = f64::from(p);
                tot += pf;
                if hz >= 3000.0 {
                    hi3k += pf;
                }
                let mag = pf.sqrt();
                mf += hz * mag;
                ms += mag;
            }
        });
        (l, tp, mf / ms.max(1e-20), 100.0 * hi3k / tot.max(1e-20))
    };

    let (ep_lufs, _, ep_cent, _) = measure("epiano");
    let (wk_lufs, wk_tp, wk_cent, wk_hi3k) = measure("worn-keys");
    assert!(
        wk_cent + 80.0 < ep_cent,
        "worn-keys centroid ({wk_cent:.0} Hz) should sit clearly below epiano ({ep_cent:.0} Hz)"
    );
    assert!(
        wk_hi3k < 0.1,
        "worn-keys >3k share ({wk_hi3k:.2}%) should stay near zero"
    );
    assert!(
        (wk_lufs - ep_lufs).abs() <= 2.0,
        "worn-keys loudness ({wk_lufs:.1}) should match epiano ({ep_lufs:.1})"
    );
    assert!(wk_tp <= -1.0, "worn-keys true peak {wk_tp:.2} dBTP");
}

#[test]
fn supersaw_pad_and_lead_hire_and_render_finite_audio() {
    let names = crate::vau::play::instruments();
    assert!(names.iter().any(|n| n == "supersaw-pad"));
    assert!(names.iter().any(|n| n == "supersaw-lead"));

    let render_line = |voice: &str, pat: &str| -> (f64, f64) {
        let text = format!(
            "(song t (bpm 110) (key d minor)
  (players (v {voice} (level 0)))
  (section 4 full (v {pat})))"
        );
        let song = crate::vau::song("t", &text, |_| None).unwrap();
        let audio = heard(&song, 4);
        assert!(
            audio.iter().all(|s| s.is_finite()),
            "{voice} rendered non-finite sample"
        );
        let l = lufs(&audio, 110.0, (0.0, 4.0));
        let tp = 20.0 * f64::from(dsp::measure::true_peak(&audio)).max(1e-9).log10();
        (l, tp)
    };

    let (pad_lufs, pad_tp) = render_line("supersaw-pad", "(chords (1 4) (6 4) (4 4) (5 4))");
    let (ref_lufs, _) = render_line("dark-pads", "(chords (1 4) (6 4) (4 4) (5 4))");
    let (lead_lufs, lead_tp) = render_line("supersaw-lead", "(tune (1 2) (3 2) (5 2) (4 2))");

    assert!(
        pad_lufs.is_finite() && pad_lufs > -40.0,
        "supersaw-pad loudness {pad_lufs:.1} LUFS"
    );
    assert!(
        (pad_lufs - ref_lufs).abs() <= 4.5,
        "supersaw-pad ({pad_lufs:.1}) should sit near dark-pads ({ref_lufs:.1})"
    );
    assert!(pad_tp <= -1.0, "supersaw-pad true peak {pad_tp:.2} dBTP");
    assert!(
        lead_lufs.is_finite() && lead_lufs > -40.0,
        "supersaw-lead loudness {lead_lufs:.1} LUFS"
    );
    assert!(lead_tp <= -1.0, "supersaw-lead true peak {lead_tp:.2} dBTP");
}

#[test]
fn every_listed_instrument_is_hireable_and_speaks() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let names = crate::vau::play::instruments();
    let next = AtomicUsize::new(0);
    let failures = std::sync::Mutex::new(Vec::<String>::new());
    let threads = std::thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(2)
        .min(8);

    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(name) = names.get(i) else {
                        break;
                    };
                    let text = match name.as_str() {
                        "noise" | "air-raid-siren" | "rave-siren" => format!("(song t (bpm 120) (key d minor) \
                            (players (v {name} (level 0))) \
                            (section 1 full (v (rise 4))))"),
                        "tape-deck" => "(phrase hook (tune (1 2) (3 2) (5 2) (4 2))) \
                            (phrase print (reel 120 0.2 (lead hook))) \
                            (song t (bpm 120) (key d minor) \
                            (players (lead cello) (v tape-deck (level 0))) \
                            (section 4 full (v (loop print))))"
                            .to_owned(),
                        _ => format!(
                            "(song t (bpm 120) (key d minor) \
                            (players (v {name} (level 0))) \
                            (section 1 full (v (tune (1 4)))))"
                        ),
                    };
                    let song = match crate::vau::song("t", &text, |_| None) {
                        Ok(song) => song,
                        Err(e) => {
                            failures.lock().unwrap().push(format!("{name}: parse {e:?}"));
                            continue;
                        }
                    };
                    let scored = match play::score(&song) {
                        Ok((sc, _)) => sc,
                        Err(e) if e.0.contains("is a kit") => {
                            let kit_text = format!(
                                "(phrase p (grid (kick \"X---\") (snare \"-X--\") (clap \"--X-\") (hats \"---X\"))) \
                                (song t (bpm 120) (key d minor) \
                                (players (v {name} (level 0))) \
                                (section 1 full (v (loop p))))"
                            );
                            let kit_song = match crate::vau::song("t", &kit_text, |_| None) {
                                Ok(s) => s,
                                Err(e2) => {
                                    failures
                                        .lock()
                                        .unwrap()
                                        .push(format!("{name}: kit parse {e2:?}"));
                                    continue;
                                }
                            };
                            match play::score(&kit_song) {
                                Ok((sc, _)) => sc,
                                Err(e2) => {
                                    failures
                                        .lock()
                                        .unwrap()
                                        .push(format!("{name}: kit score {e2:?}"));
                                    continue;
                                }
                            }
                        }
                        Err(e) => {
                            failures.lock().unwrap().push(format!("{name}: score {e:?}"));
                            continue;
                        }
                    };
                    let mut sc = scored;
                    transparent(&mut sc);
                    cut(&mut sc, 1);
                    let audio = match render(&sc, 0.0) {
                        Ok(a) => a,
                        Err(e) => {
                            failures
                                .lock()
                                .unwrap()
                                .push(format!("{name}: render {e:?}"));
                            continue;
                        }
                    };
                    if !audio.iter().all(|x| x.is_finite()) {
                        failures
                            .lock()
                            .unwrap()
                            .push(format!("{name}: non-finite sample"));
                        continue;
                    }
                    let peak = audio.iter().map(|x| x.abs()).fold(0.0f32, f32::max);
                    if peak <= 1e-4 {
                        failures
                            .lock()
                            .unwrap()
                            .push(format!("{name}: silent (peak {peak:.2e})"));
                    }
                }
            });
        }
    });

    let bad = failures.into_inner().unwrap();
    assert!(
        bad.is_empty(),
        "unhireable/silent/non-finite instruments:\n{}",
        bad.join("\n")
    );
}

#[test]
fn bowed_low_holds_low_chords_dark_and_matched_to_dark_pads() {
    assert!(
        crate::vau::play::instruments()
            .iter()
            .any(|n| n == "bowed-low")
    );

    let measure = |voice: &str| -> (f64, f64, f64, f64, f64) {
        let text = format!(
            "(song t (bpm 110) (key d minor)
  (players (v {voice} (level 0) (hands block)))
  (section 4 full (v (low (chords (1 4) (6 4) (4 4) (5 4))))))"
        );
        let song = crate::vau::song("t", &text, |_| None).unwrap();
        let audio = heard(&song, 4);
        assert!(
            audio.iter().all(|s| s.is_finite()),
            "{voice} rendered non-finite sample"
        );
        let l = lufs(&audio, 110.0, (0.0, 4.0));
        let tp = 20.0 * f64::from(dsp::measure::true_peak(&audio)).max(1e-9).log10();
        let sm = low_side(&audio, 110.0, &[(0.0, 4.0)]);
        let mono: Vec<f32> = audio
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| 0.5 * (c[0] + c[1]))
            .collect();
        let n = 4096usize;
        let bin_hz = f64::from(RATE_F) / n as f64;
        let (mut tot, mut low200, mut hi3k) = (0.0, 0.0, 0.0);
        dsp::measure::spectra(&mono, n, 2048, |bins| {
            for (k, &p) in bins.iter().enumerate().skip(1) {
                let hz = k as f64 * bin_hz;
                let pf = f64::from(p);
                tot += pf;
                if hz < 200.0 {
                    low200 += pf;
                }
                if hz >= 3000.0 {
                    hi3k += pf;
                }
            }
        });
        (
            l,
            tp,
            sm,
            100.0 * low200 / tot.max(1e-20),
            100.0 * hi3k / tot.max(1e-20),
        )
    };

    let (pad_lufs, _, _, _, _) = measure("dark-pads");
    let (bow_lufs, bow_tp, bow_sm, bow_low, bow_hi3k) = measure("bowed-low");

    assert!(
        bow_low > 40.0,
        "bowed-low <200 Hz share ({bow_low:.1}%) should carry deep low-register weight"
    );
    assert!(
        bow_hi3k < 0.5,
        "bowed-low >=3 kHz share ({bow_hi3k:.2}%) should stay free of rosin harshness"
    );
    assert!(
        (bow_lufs - pad_lufs).abs() <= 2.5,
        "bowed-low loudness ({bow_lufs:.1}) should match dark-pads ({pad_lufs:.1})"
    );
    assert!(bow_tp <= -1.0, "bowed-low true peak {bow_tp:.2} dBTP");
    assert!(bow_sm <= -20.0, "bowed-low S/M120 {bow_sm:.1} dB");
}

#[test]
fn dark_bell_tolls_darker_than_bell_at_matched_level() {
    assert!(
        crate::vau::play::instruments()
            .iter()
            .any(|n| n == "dark-bell")
    );

    let measure = |voice: &str| -> (f64, f64, f64, f64, f64) {
        let text = format!(
            "(song t (bpm 110) (key d minor)
  (players (v {voice} (level 0)))
  (section 4 full (v (tune (1 4) (6 4) (5 4) (1 4)))))"
        );
        let song = crate::vau::song("t", &text, |_| None).unwrap();
        let audio = heard(&song, 4);
        assert!(
            audio.iter().all(|s| s.is_finite()),
            "{voice} rendered non-finite sample"
        );
        let l = lufs(&audio, 110.0, (0.0, 4.0));
        let tp = 20.0 * f64::from(dsp::measure::true_peak(&audio)).max(1e-9).log10();
        let mono: Vec<f32> = audio
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| 0.5 * (c[0] + c[1]))
            .collect();
        let n = 4096usize;
        let bin_hz = f64::from(RATE_F) / n as f64;
        let (mut tot, mut low200, mut hi1k, mut mf, mut ms) = (0.0, 0.0, 0.0, 0.0, 0.0);
        dsp::measure::spectra(&mono, n, 2048, |bins| {
            for (k, &p) in bins.iter().enumerate().skip(1) {
                let hz = k as f64 * bin_hz;
                let pf = f64::from(p);
                tot += pf;
                if hz < 200.0 {
                    low200 += pf;
                }
                if hz >= 1000.0 {
                    hi1k += pf;
                }
                let mag = pf.sqrt();
                mf += hz * mag;
                ms += mag;
            }
        });
        (
            l,
            tp,
            mf / ms.max(1e-20),
            100.0 * low200 / tot.max(1e-20),
            100.0 * hi1k / tot.max(1e-20),
        )
    };

    let (bell_lufs, _, bell_cent, bell_low, _) = measure("bell");
    let (dark_lufs, dark_tp, dark_cent, dark_low, dark_hi1k) = measure("dark-bell");

    assert!(
        dark_cent + 150.0 < bell_cent,
        "dark-bell centroid ({dark_cent:.0} Hz) should sit well below bell ({bell_cent:.0} Hz)"
    );
    assert!(
        dark_low > bell_low + 5.0,
        "dark-bell <200 Hz share ({dark_low:.1}%) should carry deeper hum than bell ({bell_low:.1}%)"
    );
    assert!(
        dark_hi1k < 0.5,
        "dark-bell >=1 kHz share ({dark_hi1k:.2}%) should stay free of upper clang"
    );
    assert!(
        (dark_lufs - bell_lufs).abs() <= 2.5,
        "dark-bell loudness ({dark_lufs:.1}) should match bell ({bell_lufs:.1})"
    );
    assert!(dark_tp <= -1.0, "dark-bell true peak {dark_tp:.2} dBTP");
}

#[test]
fn live_drums_have_early_strokes_whole_flams_live_mics_and_exact_band_slams() {
    let mono = |audio: &[f32]| -> Vec<f32> {
        audio
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| 0.5 * (c[0] + c[1]))
            .collect()
    };

    // 1. Live (mics ...) actually shapes live acoustic kits and keeps sub mono.
    let kit_mics = |mics: &str| {
        let text = format!(
            "(phrase p (grid (kick \"X-----x---X-----\") (snare \"----X-------X---\") (hats \"x-x-x-x-x-x-x-x-\")))
(song t (bpm 120) (key d minor) (seed 42)
  (players (d kit (level 0) {mics}))
  (section 2 full (d (loop p))))"
        );
        let song = crate::vau::song("t", &text, |_| None).unwrap();
        heard(&song, 2)
    };
    let dry = kit_mics("(mics -20 0.25 6000 0.1)");
    let wet = kit_mics("(mics -6 1.4 15000 0.8)");
    let max_diff = dry
        .iter()
        .zip(&wet)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!(
        max_diff > 1e-3,
        "live (mics ...) should shape live kits (max diff {max_diff:.6})"
    );
    let sm_wet = low_side(&wet, 120.0, &[(0.0, 2.0)]);
    assert!(sm_wet <= -20.0, "live mics sub S/M120 {sm_wet:.1} dB");

    // 2. Early strokes happen, timing SD is natural, and machines stay exact.
    let beat_onsets = |kit: &str, world: &str| -> Vec<f64> {
        let text = format!(
            "(phrase p (grid (hats \"x-x-x-x-x-x-x-x-\")))
(song t (bpm 120) (key d minor) (seed 42) {world}
  (players (d {kit} (level 0)))
  (section 2 full (d (loop p))))"
        );
        let song = crate::vau::song("t", &text, |_| None).unwrap();
        let m = mono(&heard(&song, 2));
        let step_f = (0.25 * RATE_F) as usize; // 8th notes @ 120 BPM = 250 ms
        let mut offs = Vec::new();
        for h in 1..16 {
            let ideal = h * step_f;
            let pre = (0.040 * RATE_F) as usize;
            let post = (0.060 * RATE_F) as usize;
            let s0 = ideal.saturating_sub(pre);
            let s1 = (ideal + post).min(m.len());
            let pk = m[s0..s1].iter().map(|x| x.abs()).fold(0.0f32, f32::max);
            if let Some(rel) = m[s0..s1].iter().position(|x| x.abs() >= pk * 0.05) {
                let dt = ((s0 + rel) as f64 - ideal as f64) * 1000.0 / f64::from(RATE_F);
                offs.push(dt);
            }
        }
        offs
    };
    let live_def = beat_onsets("kit", "");
    assert!(
        live_def.iter().any(|&dt| dt < -0.5),
        "live acoustic drummer should allow early strokes (<0 ms): {live_def:?}"
    );
    let live_mid = beat_onsets("kit", "(world (loose 0.35) (varied 0.65))");
    let mean_m = live_mid.iter().sum::<f64>() / live_mid.len() as f64;
    let sd_m =
        (live_mid.iter().map(|x| (x - mean_m).powi(2)).sum::<f64>() / live_mid.len() as f64).sqrt();
    assert!(
        (3.5..=10.0).contains(&sd_m),
        "live kit middling loose timing SD ({sd_m:.2} ms) out of natural range"
    );
    for machine in ["tr808", "tr909", "dull-hat"] {
        let mach_def = beat_onsets(machine, "");
        let mach_max = mach_def.iter().map(|x| x.abs()).fold(0.0f64, f64::max);
        assert!(
            mach_max < 1.0,
            "{machine} machine should stay locked to grid (max {mach_max:.2} ms)"
        );
    }

    // 3. Flams stay whole (~15–35 ms separation, two distinct attacks) mid-bar,
    //    at song start (step 0), and immediately after a 16-step silent gap.
    let kit_strokes = |sc: &Score, name: &str| -> Vec<(f64, synth::instruments::node::Drum, f32)> {
        let (_, crate::pattern::score::Part::Voiced { voice, .. }) = sc
            .parts()
            .iter()
            .find(|(n, _)| *n == name)
            .expect("drum part")
        else {
            panic!("expected voiced kit for {name}");
        };
        let kv = voice
            .any()
            .downcast_ref::<crate::pattern::score::Voiced<synth::instruments::node::Kit>>()
            .expect("Voiced<Kit>");
        let mut out: Vec<_> = kv
            .notes
            .iter()
            .map(|n| (n.at.to_f64(), n.v.hit.drum, n.v.vel.get()))
            .collect();
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    };
    let snare_pair = |strokes: &[(f64, synth::instruments::node::Drum, f32)],
                      min_bar: f64,
                      max_bar: f64|
     -> ((f64, f32), (f64, f32)) {
        let hits: Vec<(f64, f32)> = strokes
            .iter()
            .filter(|&&(at, d, _)| {
                matches!(
                    d,
                    synth::instruments::node::Drum::Snare | synth::instruments::node::Drum::Ghost
                ) && at >= min_bar
                    && at <= max_bar
            })
            .map(|&(at, _, v)| (at, v))
            .collect();
        assert_eq!(
            hits.len(),
            2,
            "expected grace + main flam pair in {min_bar}..={max_bar}, got {hits:?}"
        );
        (hits[0], hits[1])
    };
    let ms_per_bar = 2000.0; // 120 BPM

    // 3a. Mid-bar flam on beat 2: two compiled strokes AND two attacks in audio.
    let flam_text = "(phrase p (grid (snare \"----X-----------\") (ghost \"----o-----------\")))
(song t (bpm 120) (key d minor) (seed 42)
  (players (d kit (level 0)))
  (section 1 full (d p)))";
    let flam_song = crate::vau::song("t", flam_text, |_| None).unwrap();
    let flam_sc = play::score(&flam_song).unwrap().0;
    let ((g_at, g_v), (m_at, m_v)) = snare_pair(&kit_strokes(&flam_sc, "d"), 0.15, 0.35);
    let sep_ms = (m_at - g_at) * ms_per_bar;
    assert!(
        (10.0..=45.0).contains(&sep_ms) && g_v < m_v,
        "mid-bar flam must keep two separated strokes (grace {g_at:.4} v={g_v:.2}, main {m_at:.4} v={m_v:.2}, sep={sep_ms:.1} ms)"
    );
    let flam_m = mono(&heard(&flam_song, 1));
    let beat2 = (0.5 * RATE_F) as usize;
    let s0 = beat2 - (0.045 * RATE_F) as usize;
    let s1 = beat2 + (0.045 * RATE_F) as usize;
    let win = &flam_m[s0..s1];
    let pk = win.iter().map(|x| x.abs()).fold(0.0f32, f32::max);
    let first = win.iter().position(|x| x.abs() >= pk * 0.04).unwrap();
    let grace_ms = ((s0 + first) as f64 - beat2 as f64) * 1000.0 / f64::from(RATE_F);
    assert!(
        grace_ms < -10.0,
        "flam grace note should land well ahead of beat 2 (got {grace_ms:+.1} ms)"
    );
    // Second louder attack must arrive >= 10 ms after the grace onset.
    let after_grace = (first + (0.010 * RATE_F) as usize).min(win.len());
    let grace_pk = win[first..after_grace]
        .iter()
        .map(|x| x.abs())
        .fold(0.0f32, f32::max);
    let main_pk = win[after_grace..]
        .iter()
        .map(|x| x.abs())
        .fold(0.0f32, f32::max);
    assert!(
        main_pk > grace_pk * 1.4,
        "flam main attack missing or collapsed into grace (grace_pk={grace_pk:.4}, main_pk={main_pk:.4})"
    );

    // 3b. Flam at step 0 (song start): pair shifts together, zero collapse.
    let start_flam = "(phrase p (grid (snare \"X---------------\") (ghost \"o---------------\")))
(song t (bpm 120) (key d minor) (seed 42)
  (players (d kit (level 0)))
  (section 1 full (d p)))";
    let start_sc = play::score(&crate::vau::song("t", start_flam, |_| None).unwrap())
        .unwrap()
        .0;
    let ((sg_at, sg_v), (sm_at, sm_v)) = snare_pair(&kit_strokes(&start_sc, "d"), 0.0, 0.1);
    let start_sep_ms = (sm_at - sg_at) * ms_per_bar;
    assert!(
        sg_at >= 0.0 && (10.0..=45.0).contains(&start_sep_ms) && sg_v < sm_v,
        "step-0 flam collapsed (grace={sg_at:.5}, main={sm_at:.5}, sep={start_sep_ms:.1} ms)"
    );

    // 3c. Flam after a 16-step silent gap: stays out of the silent bar and keeps spacing.
    let gap_flam = "(phrase lead_hit (grid (kick \"X---------------\")))
(phrase flam (grid (snare \"X---------------\") (ghost \"o---------------\")))
(song t (bpm 120) (key d minor) (seed 42)
  (players (d kit (level 0)))
  (section 2 full (d lead_hit flam)))";
    let gap_sc = play::score(&crate::vau::song("t", gap_flam, |_| None).unwrap())
        .unwrap()
        .0;
    let ((gg_at, gg_v), (gm_at, gm_v)) = snare_pair(&kit_strokes(&gap_sc, "d"), 0.9, 1.1);
    let gap_sep_ms = (gm_at - gg_at) * ms_per_bar;
    assert!(
        gg_at >= 1.0 - 1e-6 && (10.0..=45.0).contains(&gap_sep_ms) && gg_v < gm_v,
        "post-gap flam collapsed or bled into rest (grace={gg_at:.5}, main={gm_at:.5}, sep={gap_sep_ms:.1} ms)"
    );

    // 4. Whole-band slam locks drummer within 3 ms of the beat, verified on the
    //    drum part alone (with a drum stroke < 16 steps earlier so post_gap
    //    cannot mask the lock, and without keys/bass hiding a late kick).
    let slam_text = "(phrase lead_in (grid (hats \"----x-------x---\")))
(phrase slam (grid (kick \"X---------------\")))
(song t (bpm 120) (key d minor) (seed 42)
  (players
    (d kit (level 0))
    (b 808-bass (level -4))
    (g clean-keys (level -4))
    (p dark-pads (level -4)))
  (section 2 full (d lead_in slam) (b (rest 4) (tune (1 4 hard))) (g (rest 4) (tune (1 4 hard))) (p (rest 4) (tune (1 4 hard)))))";
    let slam_song = crate::vau::song("t", slam_text, |_| None).unwrap();
    let slam_sc = play::score(&slam_song).unwrap().0;
    let kick_at = kit_strokes(&slam_sc, "d")
        .into_iter()
        .find(|&(at, d, _)| d == synth::instruments::node::Drum::Kick && (at - 1.0).abs() < 0.1)
        .expect("compiled band-slam kick at bar 1")
        .0;
    let compiled_err_ms = (kick_at - 1.0).abs() * ms_per_bar;
    assert!(
        compiled_err_ms <= 3.0,
        "compiled drum kick on mid-groove band slam must lock within 3 ms (got {compiled_err_ms:.2} ms)"
    );
    // Also render the compiled drum part solo (no keys/bass/pads) and check audio onset.
    let mut solo_drums = Score::new(slam_sc.chart.clone());
    let (_, d_part) = slam_sc
        .parts()
        .iter()
        .find(|(n, _)| *n == "d")
        .expect("drum part");
    solo_drums.push("d", d_part.clone()).unwrap();
    transparent(&mut solo_drums);
    let slam_audio = render(&solo_drums, 0.0).unwrap();
    let sm_m = mono(&slam_audio);
    let bar1 = (2.0 * RATE_F) as usize;
    let pre = (0.030 * RATE_F) as usize;
    let post = (0.030 * RATE_F) as usize;
    let sw = &sm_m[bar1 - pre..bar1 + post];
    let spk = sw.iter().map(|x| x.abs()).fold(0.0f32, f32::max);
    let on = sw.iter().position(|x| x.abs() >= spk * 0.05).unwrap();
    let err_ms = ((bar1 - pre + on) as f64 - bar1 as f64).abs() * 1000.0 / f64::from(RATE_F);
    assert!(
        err_ms <= 3.0,
        "solo drum audio on band slam should be within 3 ms (got {err_ms:.2} ms)"
    );

    // 5. Roll sub-strokes under varied world get distinct tuning/level draws.
    let roll_text = "(phrase p (grid (snare \"4---------------\")))
(song t (bpm 120) (key d minor) (seed 42) (world (varied 0.7))
  (players (d kit (level 0)))
  (section 1 full (d p)))";
    let roll_song = crate::vau::song("t", roll_text, |_| None).unwrap();
    let tunes: Vec<f32> = roll_song
        .music
        .events
        .iter()
        .filter_map(|e| match e.what {
            crate::vau::music::What::Hit { tune, .. } => Some(tune),
            _ => None,
        })
        .collect();
    assert!(tunes.len() >= 4, "expected 4 roll sub-strokes");
    assert!(
        tunes.windows(2).any(|w| (w[0] - w[1]).abs() > 1e-3),
        "roll sub-strokes should have distinct per-stroke draws: {tunes:?}"
    );
}

/// `SOUNDS`-driven drums on `trap/ukdrill`, `trap/pluggnb`, `witch house/static`,
/// `living/night`, and solo `low-clap` vary per song, keep snare/clap crack
/// (`0.8-2.5 kHz` over `120-400 Hz` body) separate from `>6 kHz` darkness, and
/// fail red on six planted regressions (including boxy/over-aged snare).
#[test]
fn drums_vary_and_stay_dark() {
    use crate::vau::music::What;
    use crate::vau::read::{page as write_page, read};
    use crate::vau::sounds::{Song as DrawSong, dressed};

    let erb_hz =
        |i| ((10.0f64.powf((1.4253 + 37.8742 * i as f64 / 24.0) / 21.4) - 1.0) / 0.00437) as f32;
    // 0:tot, 1:sub, 2:kick-body, 3:snare-1-3k, 4:click, 5:2-6k, 6:hats, 7:>6k, 8:body(120-400), 9:crack(0.8-2.5k)
    let lo = [(20., 20e3), (20., 60.), (30., 120.), (1e3, 3e3)];
    let hi = [
        (1500., 8e3),
        (2e3, 6e3),
        (4e3, 12e3),
        (6e3, 20e3),
        (120., 400.),
        (800., 2500.),
    ];
    let mut bands: Vec<(f32, f32)> = lo.into_iter().chain(hi).collect();
    bands.extend((0..24).map(|i| (erb_hz(i), erb_hz(i + 1))));
    let dist = |a: &[f64], b: &[f64]| {
        (a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum::<f64>() / 24.0).sqrt()
    };
    let measure = |song: &Song, bars: i64| -> Vec<f64> {
        let s0 = song
            .music
            .events
            .iter()
            .find_map(|e| {
                matches!(&e.what, What::Section { role, .. } if &**role == "full")
                    .then(|| e.at.to_f64() as i64)
            })
            .unwrap_or(0);
        let mut sc = play::score(song).unwrap().0;
        cut(&mut sc, s0 + bars);
        let audio = render(&sc, 0.2).unwrap();
        let (i, j) = frames(&audio, f64::from(song.bpm), (s0 as f64, (s0 + bars) as f64));
        let seg = &audio[2 * i..2 * j];
        let mono: Vec<_> = seg.chunks(2).map(|c| 0.5 * (c[0] + c[1])).collect();
        let p = dsp::measure::band_power(&mono, RATE_F, 4096, 2048, &bands);
        let tot = f64::from(p[0]).max(1e-24);
        let etot = p[10..]
            .iter()
            .map(|&v| f64::from(v))
            .sum::<f64>()
            .max(1e-24);
        let pct = |k| 100. * f64::from(p[k]) / tot;
        let clk = db(f64::from(p[4]) / f64::from(p[2]).max(1e-24));
        let crk = db(f64::from(p[9]) / f64::from(p[8]).max(1e-24));
        // [0:sub%, 1:1-3k%, 2:2-6k%, 3:>6k%, 4:clk_db, 5:hats_pow, 6:crk/body_db, 7:0.8-2.5k%, 8..32:erb]
        let mut out = vec![
            pct(1),
            pct(3),
            pct(5),
            pct(7),
            clk,
            f64::from(p[6]),
            crk,
            pct(9),
        ];
        out.extend(p[10..].iter().map(|&v| db((f64::from(v) / etot).max(1e-5))));
        out
    };
    let only = |s: &Song, keep: &dyn Fn(&play::Player) -> bool| {
        let mut t = s.clone();
        t.players.retain(|p| keep(p));
        let names: Vec<_> = t.players.iter().map(|p| p.name.clone()).collect();
        t.music.events.retain(|e| {
            e.part
                .as_deref()
                .is_none_or(|n| names.iter().any(|k| &**k == n))
        });
        t
    };
    let kicks = |p: &play::Player| matches!(&*p.name, "kick" | "clap" | "hats" | "drums");
    let solo = |s: &Song, who: &str, bars: i64| {
        let mut t = s.clone();
        t.players.retain(|p| &*p.name == who);
        t.music
            .events
            .retain(|e| e.part.as_deref().is_none_or(|n| n == who));
        measure(&t, bars)
    };
    let lift = |s: &Song, bars: i64| {
        db(measure(&only(s, &kicks), bars)[5]
            / measure(&only(s, &|p| kicks(p) && &*p.name != "hats"), bars)[5].max(1e-24))
    };
    let page = |src: &str| crate::vau::song("p", src, crate::vau::books::shelf).unwrap();

    // 1. trap/ukdrill and trap/pluggnb (6 songs each):
    //    varied, dark (>6 kHz and 2-6 kHz), AND crisp snare/clap crack (0.8-2.5 kHz over body)
    // (genre, style, min_erb, max_26k, max_hi6, min_lift, min_ksub, max_kclk, min_mean_crk, min_each_crk)
    let styles = [
        (
            "trap", "ukdrill", 1.2, 3.80, 2.00, 2.0, 12.0, -18.0, 1.0, -2.5,
        ),
        (
            "trap", "pluggnb", 1.2, 2.80, 2.40, 1.0, 0.0, 0.0, -99.0, -99.0,
        ),
        (
            "witch house",
            "static",
            1.0,
            3.90,
            2.00,
            0.0,
            0.0,
            0.0,
            8.0,
            2.0,
        ),
    ];
    let mut faults = Vec::new();
    for (g, st, pair, hi26, hi6, h_lift, k_sub, k_clk, mean_crk, each_crk) in styles {
        let mut buses = Vec::new();
        let mut crks = Vec::new();
        for seed in 93040..93046u64 {
            let s = page(&crate::vau::page_as(g, st, seed).unwrap());
            if h_lift > 0.0 && lift(&s, 8) < h_lift {
                faults.push(format!("{g}/{st} #{seed}: hats lift {:.2}", lift(&s, 8)));
            }
            if k_sub > 0.0 {
                let km = solo(&s, "kick", 4);
                if km[0] < k_sub || (k_clk < 0.0 && km[4] > k_clk) {
                    faults.push(format!(
                        "{g}/{st} #{seed}: kick sub={:.1}% clk={:.1}dB",
                        km[0], km[4]
                    ));
                }
            }
            if mean_crk > -50.0 {
                let cm = solo(&s, "clap", 4);
                crks.push(cm[6]);
                if cm[6] < each_crk {
                    faults.push(format!(
                        "{g}/{st} #{seed}: clap crack/body={:+.1}dB (<{each_crk:+.1})",
                        cm[6]
                    ));
                }
            }
            buses.push(measure(&only(&s, &kicks), 8));
        }
        let min_c = buses
            .windows(2)
            .map(|w| dist(&w[0][8..], &w[1][8..]))
            .fold(99., f64::min);
        let m26 = buses.iter().map(|b| b[2]).sum::<f64>() / 6.0;
        let m6 = buses.iter().map(|b| b[3]).sum::<f64>() / 6.0;
        if min_c < pair || m26 > hi26 || m6 > hi6 {
            faults.push(format!(
                "{g}/{st}: min={min_c:.2} 2-6={m26:.2}% >6={m6:.2}%"
            ));
        }
        if !crks.is_empty() {
            let mc = crks.iter().sum::<f64>() / crks.len() as f64;
            if mc < mean_crk {
                faults.push(format!(
                    "{g}/{st}: mean clap crack/body={mc:+.1}dB (<{mean_crk:+.1})"
                ));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));

    // 2. living/night (6 songs): varied and dark (>6 kHz)
    let mut night_buses = Vec::new();
    for seed in 93040..93300u64 {
        if crate::vau::style("living", seed).as_deref() == Some("night") {
            let s = page(&crate::vau::page("living", seed).unwrap());
            night_buses.push(measure(&only(&s, &kicks), 8));
            if night_buses.len() == 6 {
                break;
            }
        }
    }
    let night_min = night_buses
        .windows(2)
        .map(|w| dist(&w[0][8..], &w[1][8..]))
        .fold(99., f64::min);
    let night_6 = night_buses.iter().map(|b| b[3]).sum::<f64>() / 6.0;
    assert!(
        night_min >= 1.2 && night_6 <= 2.50,
        "living/night: min={night_min:.2} >6={night_6:.2}"
    );

    // 3. Solo low-clap drawn via SOUNDS stays dark (vs 40% >6k on main)
    let clap_tpl = read("c", r#"(song t (bpm 120) (key d minor) (players (clap low-clap)) (section 1 full (clap (grid (clap "----X-------X---") (snare "----X-------X---")))))"#).unwrap();
    let clap_hi6: f64 = (93040..93046u64)
        .map(|n| {
            let src = write_page(&dressed(&clap_tpl, DrawSong { book: 1, number: n }).unwrap());
            measure(&page(&src), 1)[3]
        })
        .sum::<f64>()
        / 6.0;
    assert!(
        clap_hi6 <= 5.0,
        "low-clap SOUNDS too bright: >6k={clap_hi6:.2}%"
    );

    // 4. Six small-page plants (frozen, bright, buried hats, clicky kick, muffled snare, boxy over-aged snare)
    let kit = |p: &str, k: &str| {
        page(&format!(
            r#"(use "forms") (song t (bpm 140) (key d minor) (swing 50) (seed 1) (players {p}) (section 1 full (kick (grid (kick "{k}"))) (clap (grid (clap "--------X-------") (snare "--------X-------"))) (hats (grid (hats "x-x-x-x-x-x-x-x-")))))"#
        ))
    };
    let k0 = "--X-------X-----";
    let base = "(kick tr808 (level 9)) (clap low-clap (level 8)) (hats dull-hat (level 8))";
    let br = "(kick tr909 (kick-tune 3) (hammer 2.2) (level 9)) (clap tr909 (clap-tune 4) (snare-tune 4) (hammer 2.2) (wires 1.6) (level 8)) (hats tr909 (hats-tune 4) (hammer 2.2) (level 8))";
    let bu = "(kick tr808 (level 9)) (clap tr909 (level 8)) (hats dull-hat (level -10))";
    let ck_p = "(kick tr909 (kick-tune 3) (ring 0.26) (damp 0.66) (hammer 1.8) (strike 0.6) (drive 9) (level 9)) (clap low-clap) (hats dull-hat)";
    let ms_p = "(kick tr808) (clap low-clap (clap-tune -8) (snare-tune -8) (ring 0.44) (damp 0.56) (hammer 0.54) (wires 0.18) (drive 4) (level 8)) (hats dull-hat)";
    let bx_p = "(kick tr808) (clap tr909 (clap-tune 2) (snare-tune 2) (ring 0.30) (damp 0.60) (hammer 0.80) (age 0.80) (wires 0.08) (level 8)) (hats dull-hat)";
    let a = measure(&kit(base, k0), 1);
    let b = measure(&kit(base, "----X-----X-----"), 1);
    assert!(dist(&a[8..], &b[8..]) < 1.2, "plant: frozen");
    assert!(measure(&kit(br, k0), 1)[3] > 2.78, "plant: bright");
    assert!(lift(&kit(bu, k0), 1) < 2.0, "plant: buried");
    let ck = solo(&kit(ck_p, k0), "kick", 1);
    assert!(ck[4] > -18.0 || ck[0] < 12.0, "plant: clicky");
    assert!(solo(&kit(ms_p, k0), "clap", 1)[1] < 25.0, "plant: muffled");
    assert!(
        solo(&kit(bx_p, k0), "clap", 1)[6] < -2.5,
        "plant: boxy over-aged snare"
    );
}
