//! Dubstep survey. Run `dub FIRST LAST SECONDS [write]` to measure every
//! seed in the inclusive range and optionally write the stereo mixes.

use pattern::draw::Takes;
use pattern::dubstep::{DubSettings, dubstep};
use pattern::lower::RATE;
use pattern::settings::Length;
use pattern::{measure, teach};
use std::error::Error;
use std::path::Path;
use std::time::Instant;

// The mixer pulls on the calling thread. Linux charges its execution time
// here in nanoseconds, excluding time spent waiting for the runner.
fn cpu() -> Option<u64> {
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .ok()?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let usage = "dub FIRST LAST SECONDS [write]";
    let from: u64 = args.next().ok_or(usage)?.parse()?;
    let to: u64 = args.next().ok_or(usage)?.parse()?;
    let seconds = args.next().ok_or(usage)?.parse()?;
    let write = args.next().as_deref() == Some("write");
    let set = DubSettings {
        length: Length::new(seconds)?,
        ..DubSettings::default()
    };
    let rate = RATE as f32;
    for seed in from..=to {
        let t = Takes::of(seed);
        let score = dubstep(&t, &set)?;
        let bpm = score.chart.bpm.get();
        let bar = 240.0 / bpm;
        let duration = score.chart.end.to_f64() * bar;
        let mut worst = 0.0_f64;
        for n in (Length::LO as i32..=Length::HI as i32).step_by(10) {
            let asked = f64::from(n);
            let other = DubSettings {
                length: Length::new(asked)?,
                ..set.clone()
            };
            let s = dubstep(&t, &other)?;
            let actual = s.chart.end.to_f64() * 240.0 / s.chart.bpm.get();
            worst = worst.max((actual / asked - 1.0).abs());
        }
        let start = Instant::now();
        let before = cpu();
        let audio = measure::render(&score, 2.0)?;
        let cost = before.zip(cpu()).map_or_else(
            || format!("wall {:.3}", start.elapsed().as_secs_f64() / duration),
            |(a, b)| format!("cpu {:.3}", b.saturating_sub(a) as f64 * 1e-9 / duration),
        );
        let peak = 20.0 * dsp::measure::true_peak(&audio).log10();
        let mono = teach::mono(&audio);
        println!("seed {seed} {bpm} bpm {duration:.2} s max-error {:.2}% {peak:.3} dBTP {cost}", 100.0 * worst);
        for m in &score.chart.sections {
            let (a, b) = (m.span.from().to_f64(), m.span.to().to_f64());
            let lu = measure::loudness(&audio, rate, bpm, (a, b));
            let mut line = format!("{} {:.1} bars {lu:.2} LUFS", m.name, b - a);
            if m.name == "drop" {
                let frame = |x| measure::frame(x, bpm, rate);
                let piece = teach::piece(&mono, frame(a), frame(b));
                let same = teach::sameness(piece, bar * f64::from(rate)).ok_or("short drop")?;
                line.push_str(&format!(" sameness {same:.3}"));
            }
            println!("{line}");
        }
        if write {
            let name = format!("dubstep-{seed}-{seconds}.wav");
            let mut w = play::wav::Writer::create_new(Path::new(&name))?;
            w.push(&audio)?;
            w.finish()?;
        }
    }
    Ok(())
}
