//! Renders each case of the graph proof alone, and the band of all of them,
//! as WAV files a person can listen to (32-bit float stereo at the one rate,
//! through play's one writer). They are not fixtures: nothing compares against
//! them.
//!
//! Run: `cargo run --release -p fx --example listen -- DIR` (default:
//! `$TMPDIR/fx-listen`).

use std::path::PathBuf;

#[path = "shared/band.rs"]
mod band;

/// Seconds rendered: the band's four bars and the tails after them.
const SECONDS: usize = 10;

fn main() {
    let dir = std::env::args()
        .nth(1)
        .map_or_else(|| std::env::temp_dir().join("fx-listen"), PathBuf::from);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("{}: {e}", dir.display());
        return;
    }
    let rate = dsp::SR as u32;
    let mut songs = band::cases(rate);
    songs.push(("band", band::song(rate)));
    for (name, song) in songs {
        let Ok(song) = song else {
            eprintln!("{name}: refused: {:?}", song.err());
            continue;
        };
        let Ok(out) = mixer::render(&song, SECONDS * rate as usize, 2) else {
            eprintln!("{name}: the engine refused it");
            continue;
        };
        let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let path = dir.join(format!("{name}.wav"));
        match play::wav::write_f32(&path, &out) {
            Ok(()) => println!("{} (peak {peak:.3})", path.display()),
            Err(e) => eprintln!("{}: {e}", path.display()),
        }
    }
}
