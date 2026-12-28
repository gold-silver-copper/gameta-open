use super::*;
use std::sync::{LazyLock, Mutex};
#[path = "../../../../apps/radio/src/lift.rs"]
mod lift;
use lift::{Block, Lift, Lifted, gain};
struct Sample {
    before: Lifted,
    section: usize,
    loud: f32,
    prev: f32,
    start: f32,
    until: usize,
    late: usize,
    audio: Vec<f32>,
}
static SAMPLES: LazyLock<Mutex<HashMap<String, Sample>>> = LazyLock::new(Default::default);
const EDGES: &str = include_str!("next.edges");
pub fn save(id: &str, score: &Score, x: &[f32], late: usize) {
    if !EDGES.split_whitespace().any(|s| s == id) {
        return;
    }
    let r = lower::RATE as usize;
    let frame = |bars| measure::frame(bars, score.chart.bpm.get(), r as f32);
    let (section, &loud) = score
        .loud
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap();
    let span = &score.chart.sections[section].span;
    let from = frame(span.from().to_f64());
    let to = frame(span.to().to_f64());
    let press = late + to - (to - from).min(r) / 2;
    let mut before = Lifted::default();
    for block in x[..2 * press].chunks_exact(2 * Q) {
        before.heard(Block::of(block).power, Q as f64 / r as f64);
    }
    let prev = dsp::measure::loudness(
        &x[2 * press.saturating_sub(8 * r).max(late + from)..2 * press],
        r as f32,
    );
    let first = score.loud.iter().position(|v| *v > loud - 3.).unwrap();
    let until = frame(score.chart.sections[first].span.from().to_f64()).min(8 * r);
    SAMPLES.lock().unwrap().insert(
        id.into(),
        Sample {
            before,
            section,
            loud,
            prev,
            start: score.loud[0],
            until,
            late,
            audio: x[..2 * (late + 9 * r)].to_vec(),
        },
    );
}
pub fn report() {
    let samples = SAMPLES.lock().unwrap();
    let r = lower::RATE as usize;
    for line in EDGES.lines() {
        let (a, b) = line.split_once(' ').unwrap();
        let (Some(old), Some(new)) = (samples.get(a), samples.get(b)) else {
            continue;
        };
        let db = if new.until > 0 {
            (old.loud - new.start - 7.).clamp(0., 4.)
        } else {
            0.
        };
        let mut state = old.before;
        let lift = Lift {
            from: 1,
            until: 1 + (new.late + new.until) as u64,
            db,
        };
        let mut y = new.audio.clone();
        let blocks: Vec<_> = y.chunks_exact(2 * Q).map(Block::of).collect();
        let mut top = 0f32;
        for (i, chunk) in y.chunks_exact_mut(2 * Q).enumerate() {
            let at = 1 + (i * Q) as u64;
            state.hears(lift, at, 6144. / r as f64);
            state.heard(blocks[i].power, Q as f64 / r as f64);
            if state.left > 0. {
                let hand = blocks[i..]
                    .iter()
                    .take(6144 / Q)
                    .enumerate()
                    .map(|(j, b)| (at + (j * Q) as u64, *b));
                let (now, then) = state.over(at, Q as u64, hand);
                top = top.max(now);
                let step = (gain(then) - gain(now)) / Q as f32;
                for (j, v) in chunk.iter_mut().enumerate() {
                    *v *= gain(now) + step * (j / 2) as f32;
                }
            }
        }
        let lu = |x: &[f32], seconds: usize| {
            dsp::measure::loudness(&x[2 * new.late..2 * (new.late + seconds * r)], r as f32)
        };
        println!(
            "PRESS {a} {b} {} {} {db} {top} {} {} {} {} {}",
            old.section,
            old.prev,
            lu(&new.audio, 8),
            lu(&y, 8),
            lu(&new.audio, 2),
            lu(&y, 2),
            20. * dsp::measure::true_peak(&y).log10()
        );
    }
}
