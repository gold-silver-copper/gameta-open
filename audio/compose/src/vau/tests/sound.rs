//! What a song sounds like as a whole, measured: its loudness and peak, its
//! arc, its low end, and every player heard in it.

use crate::pattern::lower::RATE;
use crate::pattern::measure::{frame, render};
use crate::pattern::score::{Out, Part, Role, Score};
use crate::pattern::time::{Q, Span};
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

fn heard(song: &Song) -> Vec<f32> {
    let mut s = play::score(song).unwrap().0;
    transparent(&mut s);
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
    let started = Instant::now();
    let audio = render(&score, 0.0).unwrap();
    let secs = started.elapsed().as_secs_f64();
    let mut out = format!("SURVEY v {genre} {n} {}", master(&score, &audio, secs));
    let bpm = score.chart.bpm.get();
    let bars = score.chart.end.to_f64();
    let has = |f: &dyn Fn(&Player) -> bool| song.players.iter().any(f);
    if has(&kicks) && has(&subs) {
        let k = heard(&only(&song, kicks));
        let s = heard(&only(&song, subs));
        let b = heard(&only(&song, |p| kicks(p) || subs(p)));
        let [c, p, w, e] = low_pair(&k, &s, &b, bpm, bars);
        out += &format!(" cancel {c:.2} plain {p:.2} wander {w:.2} pair {e:.2}");
    }
    if players {
        let whole = heard(&song);
        for p in &song.players {
            let alone = heard(&only(&song, |q| q.name == p.name));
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

/// The control: a song's leans at random places; and what the song costs
/// to render with no meeting of its kick and its sub.
fn vau_control(genre: &str, n: u64) -> String {
    let song = vau_song(genre, n);
    let score = play::scored(&song, &|l| shuffled(l, n), true).unwrap().0;
    let started = Instant::now();
    let audio = render(&score, 0.0).unwrap();
    let secs = started.elapsed().as_secs_f64();
    let mut out = format!("SURVEY c {genre} {n} {}", master(&score, &audio, secs));
    let plain = play::scored(&song, &|l| l, false).unwrap().0;
    let started = Instant::now();
    let audio = render(&plain, 0.0).unwrap();
    let secs = started.elapsed().as_secs_f64();
    out += &format!("\nSURVEY x {genre} {n} {}", master(&plain, &audio, secs));
    let whole = play::score(&song).unwrap().0;
    let started = Instant::now();
    let audio = render(&whole, 0.0).unwrap();
    let secs = started.elapsed().as_secs_f64();
    out += &format!("\nSURVEY w {genre} {n} {}", master(&whole, &audio, secs));
    out
}

/// A part of a score made silent (where it can be).
fn hush(s: &mut Score, keep: impl Fn(&str) -> bool) -> Result<(), String> {
    let whole = Span::new(Q::ZERO, s.chart.end.plus(Q::bars(8)).unwrap()).unwrap();
    for (name, p) in s.parts_mut() {
        if keep(*name) {
            continue;
        }
        let out = match p {
            Part::Kit(k) => {
                k.notes.clear();
                None
            }
            Part::Guitars(g) => {
                g.notes.clear();
                None
            }
            Part::Wobble(w) => {
                w.notes.clear();
                None
            }
            Part::Pads(p) => {
                p.notes.clear();
                None
            }
            Part::Tape { tape, out } => {
                tape.take.players.clear();
                tape.phrases.clear();
                Some(out)
            }
            Part::Voiced { out, .. } => Some(out),
        };
        match out {
            Some(Out::Strip(strip)) => strip.silent = vec![whole],
            Some(Out::Bus { .. }) => return Err(format!("{name} goes to a bus")),
            None => {}
        }
    }
    Ok(())
}

fn a_kick(name: &str) -> bool {
    ["kick", "barrage", "kit", "drum", "break"]
        .iter()
        .any(|k| name.contains(k))
}

fn a_sub(name: &str) -> bool {
    ["sub", "bass", "808", "wobble", "reese"]
        .iter()
        .any(|k| name.contains(k))
}

/// One of breakcore-a's songs measured the same way.
fn a_survey(genre: &str, n: u64) -> String {
    let g = crate::pattern::Genre::named(genre).unwrap();
    let score = crate::pattern::write(g, n).unwrap();
    let started = Instant::now();
    let audio = render(&score, 0.0).unwrap();
    let secs = started.elapsed().as_secs_f64();
    let mut out = format!("SURVEY a {genre} {n} {}", master(&score, &audio, secs));
    let names: Vec<&str> = score.parts().iter().map(|p| p.0).collect();
    let bpm = score.chart.bpm.get();
    let bars = score.chart.end.to_f64();
    let low = |keep: &dyn Fn(&str) -> bool| -> Result<Vec<f32>, String> {
        let mut s = score.clone();
        hush(&mut s, keep)?;
        transparent(&mut s);
        render(&s, 0.0).map_err(|e| e.0)
    };
    let three = (low(&a_kick), low(&a_sub), low(&|n| a_kick(n) || a_sub(n)));
    match three {
        (Ok(k), Ok(s), Ok(b))
            if names.iter().any(|n| a_kick(n)) && names.iter().any(|n| a_sub(n)) =>
        {
            let [c, p, w, e] = low_pair(&k, &s, &b, bpm, bars);
            out += &format!(" cancel {c:.2} plain {p:.2} wander {w:.2} pair {e:.2}");
        }
        (k, s, _) => out += &format!(" low? {:?} {:?}", k.err(), s.err()),
    }
    out += &format!(" parts {}", names.join("|").replace(' ', "_"));
    out
}

/// Each of `jobs` in its own thread, four at a time.
type Job = Box<dyn FnOnce() -> String + Send>;

fn each(jobs: Vec<Job>) -> String {
    let jobs = std::sync::Mutex::new(jobs.into_iter().enumerate());
    let done = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(|| {
                loop {
                    let Some((i, job)) = jobs.lock().unwrap().next() else {
                        break;
                    };
                    let line = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job))
                        .unwrap_or_else(|e| format!("FAILED {:?}", e.downcast_ref::<String>()));
                    done.lock().unwrap().push((i, line));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort();
    done.into_iter().map(|d| d.1).collect::<Vec<_>>().join("\n")
}

const SURVEYED: std::ops::RangeInclusive<u64> = 500..=505;

fn survey(genre: &'static str, side: char) -> ! {
    let jobs: Vec<Job> = match side {
        'v' => SURVEYED
            .map(|n| Box::new(move || vau_survey(genre, n, false)) as Job)
            .collect(),
        'p' => [500, 501]
            .into_iter()
            .map(|n| Box::new(move || vau_survey(genre, n, true)) as Job)
            .collect(),
        'c' => SURVEYED
            .map(|n| Box::new(move || vau_control(genre, n)) as Job)
            .collect(),
        _ => SURVEYED
            .map(|n| Box::new(move || a_survey(genre, n)) as Job)
            .collect(),
    };
    panic!("\n{}\n", each(jobs));
}

macro_rules! surveys {
    ($($name:ident $genre:literal $side:literal;)*) => {$(
        #[test]
        #[ignore = "an instrument: it fails to print what it measured"]
        fn $name() {
            survey($genre, $side);
        }
    )*};
}

surveys! {
    survey_breakcore_v "breakcore" 'v';
    survey_breakcore_p "breakcore" 'p';
    survey_breakcore_a "breakcore" 'a';
    survey_breakcore_c "breakcore" 'c';
    survey_trap_v "trap" 'v';
    survey_trap_p "trap" 'p';
    survey_trap_a "trap" 'a';
    survey_trap_c "trap" 'c';
    survey_dubstep_v "dubstep" 'v';
    survey_dubstep_p "dubstep" 'p';
    survey_dubstep_a "dubstep" 'a';
    survey_dubstep_c "dubstep" 'c';
    survey_thall_v "thall" 'v';
    survey_thall_p "thall" 'p';
    survey_thall_a "thall" 'a';
    survey_thall_c "thall" 'c';
    survey_black_metal_v "black metal" 'v';
    survey_black_metal_p "black metal" 'p';
    survey_black_metal_a "black metal" 'a';
    survey_black_metal_c "black metal" 'c';
    survey_dungeon_synth_v "dungeon synth" 'v';
    survey_dungeon_synth_p "dungeon synth" 'p';
    survey_dungeon_synth_a "dungeon synth" 'a';
    survey_dungeon_synth_c "dungeon synth" 'c';
}

/// The leans a page's sections are given.
fn leaned(sections: &[(&str, Option<f64>)]) -> Vec<play::Lean> {
    let body: Vec<String> = (sections.iter())
        .map(|(role, heat)| match heat {
            Some(h) => format!("(section 2 {role} {h})"),
            None => format!("(section 2 {role})"),
        })
        .collect();
    let text = format!("(song t (bpm 120) (key d minor)\n{})", body.join("\n"));
    let song = crate::vau::song("t", &text, |_| None).unwrap();
    let seen = std::cell::RefCell::new(Vec::new());
    play::scored(
        &song,
        &|l| {
            seen.replace(l.clone());
            l
        },
        false,
    )
    .unwrap();
    seen.into_inner()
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
    for _ in 0..200 {
        let len = 2 + draw(9) as usize;
        let form: Vec<(&str, Option<f64>)> = (0..len)
            .map(|_| {
                let role = roles[draw(6) as usize];
                let heat = (draw(3) == 0).then(|| draw(101) as f64 / 100.0);
                (role, heat)
            })
            .collect();
        let leans = leaned(&form);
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
                // As hot, as loud (a climb aside).
                let plain = |k: usize| form[k].0 != "full" && form[k].0 != "rise";
                if plain(i) && plain(j) && heat(i) < heat(j) {
                    assert!(l.level.0 <= m.level.0, "{form:?} {i} {j}");
                }
            }
        }
        // Every hard section after the first as loud as the one before it,
        // where they are as hot.
        for w in hard.windows(2) {
            let (a, b) = (w[0], w[1]);
            if heat(a) == heat(b) {
                assert!(leans[b].level.0 > leans[a].level.0, "{form:?} {a} {b}");
            }
        }
    }
}
