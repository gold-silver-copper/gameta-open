//! Scratch: `witch_count STYLE FROM TO`: how songs open, their valleys, the 808's middle.
use compose::vau::{self, Sound, music::What};
fn middle(mut v: Vec<(f32, f64)>) -> f32 {
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let half = v.iter().map(|x| x.1).sum::<f64>() / 2.0;
    let mut sum = 0.0;
    v.iter()
        .find(|x| {
            sum += x.1;
            sum >= half
        })
        .map_or(0.0, |x| x.0)
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    for n in a[1].parse::<u64>().unwrap()..a[2].parse().unwrap() {
        let p = vau::styled("witch house", &a[0], n).unwrap();
        let song = vau::song("page", &p.page, vau::shelf).unwrap();
        let of = |who: &str| -> Vec<(f32, f64)> {
            (song.music.events.iter())
                .filter(|e| e.part.as_deref() == Some(who))
                .filter_map(|e| match e.what {
                    What::Note { pitch, .. } => Some((pitch, e.len.to_f64())),
                    _ => None,
                })
                .collect()
        };
        let form: Vec<String> = (p.score.chart.sections.iter())
            .map(|s| {
                let (x, y) = (s.span.from().to_f64(), s.span.to().to_f64());
                let kicks = p.beats.iter();
                let kicks = kicks.filter(|b| b.what == Sound::Kick && x <= b.at && b.at < y);
                format!("{}{}k{}", s.name, y - x, kicks.count())
            })
            .collect();
        for l in p.page.lines().scan(false, |on, l| { if l.starts_with("(phrase ") { *on = l.contains("sound-of-low808"); } Some((*on, l)) }).filter(|x| x.0) { println!("LOW808 {n} {}", l.1); }
        let open = p.page.split(" open ").nth(1).unwrap();
        let heat = open.split_whitespace().next().unwrap().trim_matches(')');
        let key = p
            .page
            .split("(key ")
            .nth(1)
            .unwrap()
            .split(')')
            .next()
            .unwrap();
        println!(
            "COUNT {n} open {heat} low {} lead {} bpm {} key {key} : {}",
            middle(of("low808")),
            middle(of("lead")),
            p.score.chart.bpm.get(),
            form.join(" ")
        );
    }
}
