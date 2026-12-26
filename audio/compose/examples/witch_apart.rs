//! Scratch: what sets witch house apart, in what is played: twenty songs a style.
use compose::pattern::score::Role;
use compose::vau::{self, Sound};
fn middle(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(f64::NAN)
}
fn main() {
    let all: [(&str, &str); 11] = [
        ("witch house", "drag"),
        ("witch house", "chapel"),
        ("witch house", "static"),
        ("witch house", "hex"),
        ("living", "night"),
        ("breakcore", "witch"),
        ("trap", "atlanta"),
        ("trap", "ukdrill"),
        ("trap", "phonk"),
        ("trap", "pluggnb"),
        ("trap", "rage"),
    ];
    println!(
        "APART style | bpm | kicks a second in hard scenes | snares a second | hats and other drums a second | tune notes a second | tune's middle pitch | lowest note | hard scenes % of the song | hard scenes on end at most"
    );
    for (genre, style) in all {
        let (mut n, mut songs) = (96000u64, Vec::new());
        while songs.len() < 20 && n < 96400 {
            if let Ok(p) = vau::styled(genre, style, n) {
                songs.push(p);
            }
            n += 1;
        }
        let mut col: Vec<Vec<f64>> = vec![Vec::new(); 9];
        for p in &songs {
            let bpm = p.score.chart.bpm.get();
            let sec = 240.0 / bpm;
            let hard: Vec<(f64, f64)> = p
                .score
                .chart
                .sections
                .iter()
                .filter(|s| s.role == Role::Hard)
                .map(|s| (s.span.from().to_f64(), s.span.to().to_f64()))
                .collect();
            let long: f64 = hard.iter().map(|h| h.1 - h.0).sum::<f64>() * sec;
            let count = |f: &dyn Fn(&vau::Beat) -> bool| {
                p.beats
                    .iter()
                    .filter(|b| hard.iter().any(|h| h.0 <= b.at && b.at < h.1) && f(b))
                    .count() as f64
                    / long.max(1.0)
            };
            let mut run = 0;
            let mut most = 0;
            for s in &p.score.chart.sections {
                if s.role == Role::Hard {
                    run += 1;
                    most = most.max(run)
                } else {
                    run = 0
                }
            }
            let lead: Vec<f64> = p
                .beats
                .iter()
                .filter(|b| b.who == "lead")
                .filter_map(|b| match b.what {
                    Sound::Note(m) => Some(f64::from(m)),
                    _ => None,
                })
                .collect();
            let low = p
                .beats
                .iter()
                .filter_map(|b| match b.what {
                    Sound::Note(m) => Some(f64::from(m)),
                    _ => None,
                })
                .fold(200.0, f64::min);
            let v = [
                bpm,
                count(&|b| b.what == Sound::Kick),
                count(&|b| b.what == Sound::Snare),
                count(&|b| b.what == Sound::Drum),
                count(&|b| b.who == "lead" && matches!(b.what, Sound::Note(_))),
                middle(lead),
                low,
                100.0 * long / (p.score.chart.end.to_f64() * sec),
                f64::from(most),
            ];
            for (c, x) in col.iter_mut().zip(v) {
                if x.is_finite() {
                    c.push(x)
                }
            }
        }
        let row: Vec<String> = col
            .into_iter()
            .map(|c| format!("{:.2}", middle(c)))
            .collect();
        println!(
            "APART {genre}/{style} ({}) | {}",
            songs.len(),
            row.join(" | ")
        );
    }
}
