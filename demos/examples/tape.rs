//! `tape NAME..`: each demo's music to `NAME.wav`, and how long it took to be ready to
//! play, and to go to its middle.
use culture::{celtic, galdr, pysanka, rushnyk, tserkva};
use demos::{voyagers, watershed, weather};
use engine::Demo;
use engine::music::{Pump, Score, Spectrum, length, write_wav};
use std::sync::Arc;
use std::time::Instant;

fn main() -> Result<(), String> {
    for name in std::env::args().skip(1) {
        let score: &'static dyn Score = match name.as_str() {
            "knotwork" => celtic::Knotwork::SCORE,
            "ogham" => celtic::Ogham::SCORE,
            "newgrange" => celtic::Newgrange::SCORE,
            "galdr" => galdr::Galdr::SCORE,
            "pysanka" => pysanka::Pysanka::SCORE,
            "rushnyk" => rushnyk::Rushnyk::SCORE,
            "tserkva" => tserkva::Tserkva::SCORE,
            "voyagers" => voyagers::Voyagers::SCORE,
            "watershed" => watershed::Watershed::SCORE,
            "weather" => weather::Weather::SCORE,
            _ => return Err(format!("no demo {name}")),
        };
        let begun = Instant::now();
        let mut pump = Pump::new(score, Arc::new(Spectrum::default()))?;
        let ready = begun.elapsed();
        let begun = Instant::now();
        pump.seek_seconds(0.5 * length(score))?;
        let sought = begun.elapsed();
        let begun = Instant::now();
        write_wav(score, &format!("{name}.wav"))?;
        println!(
            "{name}: ready in {ready:.0?}, sought in {sought:.0?}, {:.0} s written in {:.0?}",
            length(score),
            begun.elapsed()
        );
    }
    Ok(())
}
