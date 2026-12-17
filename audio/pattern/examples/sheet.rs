//! The milestone's contact sheet: for each genre the approved etude, three
//! generated songs that differ, and the first of them with its drums drawn
//! again (its riff or bass kept); each clip level-matched, with a table of
//! what each measures.
//!
//! ```text
//! cargo run -p pattern --example pattern-sheet -- OUT_DIR THALL_ETUDE.wav DUBSTEP_ETUDE.wav
//! ```
//!
//! Writes OUT_DIR/contact-sheet.wav, each clip on its own, and
//! OUT_DIR/measures.txt; refuses to write over a file that is there.

use pattern::draw::{Group, Takes};
use pattern::dubstep::{self, DubGroup, DubSettings};
use pattern::lower::RATE;
use pattern::measure;
use pattern::score::Score;
use pattern::thall::{self, ThallGroup, ThallSettings};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The loudness every clip is brought to (LUFS), and the true peak none may
/// pass (dBTP): the lab's sheet's.
const TARGET: f32 = -20.0;
const CEILING: f32 = -1.0;

fn render<G: Group>(score: &Score<G>) -> Result<Vec<f32>, String> {
    measure::render(score, 2.0).map_err(|e| e.to_string())
}

/// `clip` brought to the target loudness, lowered further under the ceiling.
fn matched(mut clip: Vec<f32>) -> (Vec<f32>, f32) {
    let rate = RATE as f32;
    let l = dsp::measure::loudness(&clip, rate);
    let peak = dsp::measure::true_peak(&clip).max(1e-9);
    let gain = 10f32
        .powf((TARGET - l) / 20.0)
        .min(10f32.powf(CEILING / 20.0) / peak);
    for v in &mut clip {
        *v *= gain;
    }
    let n = (0.004 * rate) as usize;
    let frames = clip.len() / 2;
    for i in 0..n.min(frames / 2) {
        let w = i as f32 / n as f32;
        for at in [i, frames - 1 - i] {
            for c in 0..2 {
                if let Some(v) = clip.get_mut(2 * at + c) {
                    *v *= w;
                }
            }
        }
    }
    (clip, 20.0 * gain.log10())
}

fn write_new(path: &Path, samples: &[f32]) -> Result<(), String> {
    let mut w =
        play::wav::Writer::create_new(path).map_err(|e| format!("{}: {e}", path.display()))?;
    w.push(samples)
        .and_then(|()| w.finish())
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// What the sheet holds of one clip.
struct Clip {
    name: String,
    audio: Vec<f32>,
    says: String,
}

/// Measures of a thall render over its riff bars and riff-and-breakdown bars.
fn thall_measures(audio: &[f32], bpm: f64, riff: (f64, f64), all: (f64, f64)) -> String {
    let rate = RATE as f32;
    format!(
        "riff: rests {:.1} dB, spread {:.1} dB, range {:.1} dB; breakdown range {:.1} dB; {:.1} LUFS",
        measure::rests(audio, rate, bpm, riff),
        measure::spread(audio, rate, bpm, riff),
        measure::range(audio, rate, bpm, riff),
        measure::range(audio, rate, bpm, (riff.1, all.1)),
        dsp::measure::loudness(audio, rate)
    )
}

fn sections<G: Group>(s: &Score<G>, name: &str) -> Vec<(f64, f64)> {
    s.chart
        .sections
        .iter()
        .filter(|x| x.name == name)
        .map(|x| (x.span.from().to_f64(), x.span.to().to_f64()))
        .collect()
}

/// A song's identity in the four things two seeds must differ in.
fn thall_identity(s: &Score<ThallGroup>) -> [String; 4] {
    let form: Vec<String> = s
        .chart
        .sections
        .iter()
        .map(|x| format!("{}{}", x.name, x.span.len().map_or(0.0, |l| l.to_f64())))
        .collect();
    let band = if s.chart.bpm.get() < 116.0 {
        "slow"
    } else {
        "etude"
    };
    let cell: Vec<String> = s
        .parts()
        .first()
        .map(|(_, _, p)| match p {
            pattern::score::Part::Guitars(g) => g
                .notes
                .iter()
                .take(8)
                .map(|n| format!("{:?}", n.at))
                .collect(),
            _ => Vec::new(),
        })
        .unwrap_or_default();
    [
        form.join(" "),
        s.chart.key.to_string(),
        band.to_string(),
        cell.join(","),
    ]
}

fn differ(a: &[String; 4], b: &[String; 4]) -> usize {
    a.iter().zip(b).filter(|(x, y)| x != y).count()
}

fn thall_clips(etude: &Path) -> Result<Vec<Clip>, String> {
    let bytes = std::fs::read(etude).map_err(|e| format!("{}: {e}", etude.display()))?;
    let e = play::wav::decode(&bytes)?;
    let mut clips = vec![Clip {
        name: "thall-etude".into(),
        says: format!(
            "the approved etude (125 bpm, F#1): {}",
            thall_measures(&e, 125.0, (1.0, 5.0), (1.0, 8.0))
        ),
        audio: e,
    }];
    let set = ThallSettings::default();
    let mut chosen: Vec<(u64, Score<ThallGroup>)> = Vec::new();
    for seed in 1..200u64 {
        if chosen.len() == 3 {
            break;
        }
        let s = thall::thall(&Takes::of(seed), &set).map_err(|e| e.to_string())?;
        let id = thall_identity(&s);
        if chosen
            .iter()
            .any(|(_, c)| differ(&thall_identity(c), &id) < 2)
        {
            continue;
        }
        // (Among the three: one slow, one near the etude, a tuning not E.)
        let slow = s.chart.bpm.get() < 116.0;
        let slows = chosen
            .iter()
            .filter(|(_, c)| c.chart.bpm.get() < 116.0)
            .count();
        let need_slow = chosen.len() == 2 && slows == 0 && !slow;
        let need_fast = chosen.len() == 2 && slows == 2 && slow;
        let need_tuning =
            chosen.len() == 2 && chosen.iter().all(|(_, c)| c.chart.key == 28) && s.chart.key == 28;
        if need_slow || need_fast || need_tuning {
            continue;
        }
        chosen.push((seed, s));
    }
    let redrawn = match chosen.first() {
        Some((seed, _)) => Some((
            *seed,
            Takes::<ThallGroup>::of(*seed)
                .redraw(ThallGroup::Drums)
                .map_err(|e| e.to_string())?,
        )),
        None => None,
    };
    let mut all: Vec<(String, Score<ThallGroup>)> = chosen
        .into_iter()
        .map(|(seed, s)| (format!("thall-seed{seed}"), s))
        .collect();
    if let Some((seed, t)) = redrawn {
        all.push((
            format!("thall-seed{seed}-drums-redrawn"),
            thall::thall(&t, &set).map_err(|e| e.to_string())?,
        ));
    }
    for (name, s) in all {
        let audio = render(&s)?;
        let riff = sections(&s, "riff");
        let first = riff.first().copied().unwrap_or((0.0, 2.0));
        let lastb = sections(&s, "breakdown").first().map_or(first.1, |b| b.1);
        let says = format!(
            "{:.0} bpm, tuned {}, form [{}]: {}",
            s.chart.bpm.get(),
            s.chart.key,
            thall_identity(&s)[0],
            thall_measures(&audio, s.chart.bpm.get(), first, (first.0, lastb))
        );
        clips.push(Clip { name, audio, says });
    }
    Ok(clips)
}

fn dub_identity(s: &Score<DubGroup>) -> [String; 4] {
    let form: Vec<String> = s
        .chart
        .sections
        .iter()
        .map(|x| format!("{}{}", x.name, x.span.len().map_or(0.0, |l| l.to_f64())))
        .collect();
    let band = if s.chart.bpm.get() < 144.0 {
        "140"
    } else {
        "148"
    };
    let bass: Vec<String> = s
        .parts()
        .iter()
        .find(|(n, _, _)| *n == "bass")
        .map(|(_, _, p)| match p {
            pattern::score::Part::Wobble(w) => w
                .notes
                .iter()
                .rev()
                .take(10)
                .map(|n| format!("{}", n.v.pitch.get()))
                .collect(),
            _ => Vec::new(),
        })
        .unwrap_or_default();
    [
        form.join(" "),
        s.chart.key.to_string(),
        band.to_string(),
        bass.join(","),
    ]
}

fn dub_clips(etude: &Path) -> Result<Vec<Clip>, String> {
    let rate = RATE as f32;
    let bytes = std::fs::read(etude).map_err(|e| format!("{}: {e}", etude.display()))?;
    let e = play::wav::decode(&bytes)?;
    let mut clips = vec![Clip {
        name: "dubstep-etude".into(),
        says: format!(
            "the approved etude (140 bpm, F1): build {:.1} LUFS, drop {:.1} LUFS",
            measure::loudness(&e, rate, 140.0, (2.0, 3.5)),
            measure::loudness(&e, rate, 140.0, (4.0, 10.0))
        ),
        audio: e,
    }];
    let set = DubSettings::default();
    let mut chosen: Vec<(u64, Score<DubGroup>)> = Vec::new();
    for seed in 1..200u64 {
        if chosen.len() == 3 {
            break;
        }
        let s = dubstep::dubstep(&Takes::of(seed), &set).map_err(|e| e.to_string())?;
        let id = dub_identity(&s);
        if chosen
            .iter()
            .any(|(_, c)| differ(&dub_identity(c), &id) < 2)
        {
            continue;
        }
        // (Among the three, both tempo bands.)
        let slow = s.chart.bpm.get() < 144.0;
        let slows = chosen
            .iter()
            .filter(|(_, c)| c.chart.bpm.get() < 144.0)
            .count();
        if chosen.len() == 2 && ((slows == 0 && !slow) || (slows == 2 && slow)) {
            continue;
        }
        chosen.push((seed, s));
    }
    let redrawn = match chosen.first() {
        Some((seed, _)) => Some((
            *seed,
            Takes::<DubGroup>::of(*seed)
                .redraw(DubGroup::Drums)
                .map_err(|e| e.to_string())?,
        )),
        None => None,
    };
    let mut all: Vec<(String, Score<DubGroup>)> = chosen
        .into_iter()
        .map(|(seed, s)| (format!("dubstep-seed{seed}"), s))
        .collect();
    if let Some((seed, t)) = redrawn {
        all.push((
            format!("dubstep-seed{seed}-drums-redrawn"),
            dubstep::dubstep(&t, &set).map_err(|e| e.to_string())?,
        ));
    }
    for (name, s) in all {
        let audio = render(&s)?;
        let bpm = s.chart.bpm.get();
        let at = |n: &str| sections(&s, n).first().copied().unwrap_or((0.0, 0.0));
        let says = format!(
            "{:.0} bpm, key {}, form [{}]: intro {:.1} LUFS, build {:.1} LUFS, gap {:.1} LUFS, drop {:.1} LUFS",
            bpm,
            s.chart.key,
            dub_identity(&s)[0],
            measure::loudness(&audio, rate, bpm, at("intro")),
            measure::loudness(&audio, rate, bpm, at("build")),
            measure::loudness(&audio, rate, bpm, at("gap")),
            measure::loudness(&audio, rate, bpm, at("drop")),
        );
        clips.push(Clip { name, audio, says });
    }
    Ok(clips)
}

fn run(args: &[String]) -> Result<(), String> {
    let [out, thall_etude, dub_etude] = args else {
        return Err("sheet OUT_DIR THALL_ETUDE.wav DUBSTEP_ETUDE.wav".into());
    };
    let out = PathBuf::from(out);
    let rate = RATE as f32;
    let gap = |s: f32| vec![0.0f32; 2 * (s * rate) as usize];
    let mut sheet = Vec::new();
    let mut table = String::from("clip\tstart_s\tduration_s\tgain_db\tmeasures\n");
    for genre in [
        thall_clips(Path::new(thall_etude))?,
        dub_clips(Path::new(dub_etude))?,
    ] {
        for c in genre {
            let (audio, gain) = matched(c.audio);
            write_new(&out.join(format!("{}.wav", c.name)), &audio)?;
            table += &format!(
                "{}\t{:.2}\t{:.2}\t{:+.1}\t{}\n",
                c.name,
                sheet.len() as f32 / 2.0 / rate,
                audio.len() as f32 / 2.0 / rate,
                gain,
                c.says
            );
            sheet.extend(audio);
            sheet.extend(gap(0.7));
        }
        sheet.extend(gap(1.5));
    }
    write_new(&out.join("contact-sheet.wav"), &sheet)?;
    std::fs::write(out.join("measures.txt"), &table).map_err(|e| e.to_string())?;
    print!("{table}");
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("sheet: {e}");
            ExitCode::FAILURE
        }
    }
}
