//! Scratch, never merged: whole bands with the guitars in front, to be heard.
use compose::pattern::measure;
use compose::vau;

fn main() -> Result<(), String> {
    for (genre, style, number) in [
        ("thall", "doom", 3),
        ("thall", "melodeath", 3),
        ("thall", "melodeath", 5),
        ("black metal", "raw", 1),
        ("black metal", "depressive", 14),
    ] {
        let piece = vau::styled(genre, style, number)?;
        let (score, _) = vau::score("page", &piece.page, vau::shelf)?;
        let bar = 240.0 / f64::from(score.chart.bpm.get());
        let name = format!("{}-{style}-{number}", genre.replace(' ', "-"));
        for s in &score.chart.sections {
            println!("@T {name} {} {:.1} {:.1}", s.name, s.span.from().to_f64() * bar, s.span.to().to_f64() * bar);
        }
        for line in piece.page.lines().filter(|l| l.contains("sound-of-") || l.contains("(players") || l.trim_start().starts_with("(guitars") || l.contains("lead")) {
            println!("@L {name} {}", line.trim().chars().take(170).collect::<String>());
        }
        let audio = measure::first(&score, 110 * 44_100).map_err(|e| e.0)?;
        let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&format!("{name}.wav"))).map_err(|e| e.to_string())?;
        w.push(&audio).and_then(|()| w.finish()).map_err(|e| e.to_string())?;
    }
    Ok(())
}
