//! Scratch: the two black metal songs whose high tunes drilled, whole and their guitars alone.
use compose::pattern::measure;
use compose::vau;

fn main() -> Result<(), String> {
    for (style, n) in [("depressive", 14), ("atmospheric", 17)] {
        let page = vau::page_as("black metal", style, n)?;
        let song = vau::song("page", &page, vau::shelf).map_err(|e| format!("{e:?}"))?;
        let mut alone = song.clone();
        alone.music.events.retain(|e| e.part.as_ref().is_none_or(|p| p.starts_with("guitar")));
        alone.press = (0.0, 0.0);
        for (what, song) in [("band", &song), ("guitars", &alone)] {
            let (score, _) = vau::play::score(song).map_err(|e| format!("{e:?}"))?;
            let audio = measure::render(&score, 3.0).map_err(|e| e.0)?;
            let name = format!("{style}-{n}-{what}.wav");
            println!("{name}: {:.2} LUFS", dsp::measure::loudness(&audio, 48_000.0));
            let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&name)).map_err(|e| e.to_string())?;
            w.push(&audio).and_then(|()| w.finish()).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
