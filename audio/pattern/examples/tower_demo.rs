//! Render the four checked arrangements into the current directory. Never
//! replace an existing file. Report the hearing of the exact mixes saved.
use pattern::lower::RATE;
use pattern::measure;
use pattern::tower::listen::{Critique, listen_audio};
use pattern::tower::matrix::FLAGSHIPS;
use std::error::Error;
use std::path::Path;
use std::time::Instant;

fn cpu() -> Option<u64> {
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .ok()?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

fn main() -> Result<(), Box<dyn Error>> {
    for piece in FLAGSHIPS {
        let score = piece.score()?;
        let start = Instant::now();
        let before = cpu();
        let audio = measure::render(&score, 0.0)?;
        let wall = start.elapsed().as_secs_f32();
        let seconds = audio.len() as f32 / (2.0 * RATE as f32);
        let cpu = before
            .zip(cpu())
            .map(|(a, b)| b.saturating_sub(a) as f32 * 1e-9 / seconds);
        let heard = listen_audio(&audio, &score.chart, RATE as f32, wall / seconds);
        let critique = Critique::of(&heard, &score.chart);
        if heard.non_finite_samples > 0
            || heard.silent_hard_sections > 0
            || !heard.integrated_lufs.is_finite()
        {
            return Err(format!("{}: {:?}", piece.name, critique.faults).into());
        }
        let name = format!("{}.wav", piece.name);
        let mut writer = play::wav::Writer::create_new(Path::new(&name))?;
        writer.push(&audio)?;
        writer.finish()?;
        println!(
            "{name}: {seconds:.2} s {:.2} LUFS {:.3} dBTP crest {:.2} dB contrast {:?} LU wall {:.4} CPU {:?} s/s {:?}",
            heard.integrated_lufs,
            heard.true_peak_dbtp,
            heard.crest_db,
            heard.hard_vs_quiet_lu,
            heard.render_cpu_ratio,
            cpu,
            critique.faults
        );
    }
    Ok(())
}
