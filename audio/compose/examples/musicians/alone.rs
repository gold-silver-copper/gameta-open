//! The band without the engine: `alone SONG.grift [TIMES]` writes its notes
//! and says how long it took. (For wasm, where the engine is not needed.)

#[path = "band.rs"]
mod band;

use std::time::Instant;

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let file = args.next().ok_or("alone SONG.grift [TIMES]")?;
    let times: usize = args.next().and_then(|n| n.parse().ok()).unwrap_or(1);
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{file}: {e}"))?;
    let mut took = Vec::new();
    let mut song = band::Played::default();
    for _ in 0..times.max(1) {
        let from = Instant::now();
        song = band::played("song.grift", &text)?;
        took.push(from.elapsed().as_secs_f64() * 1e3);
    }
    took.sort_by(f64::total_cmp);
    print!("{}", band::lines(&song));
    let least = took.first().copied().unwrap_or(0.0);
    let middle = took.get(took.len() / 2).copied().unwrap_or(0.0);
    println!(
        "; {} notes, {} turns, {} said, {} bytes at most; {least:.2} ms at least, {middle:.2} ms in the middle, {:.2} of it to start grift",
        song.notes.len(),
        song.turns,
        song.said.len(),
        song.bytes,
        song.start,
    );
    Ok(())
}
