//! How often gaze's chords rub against the tune, repeat, and stand still.
use compose::vau::{
    self,
    read::{Node, read},
};
use std::hash::{DefaultHasher, Hash, Hasher};

fn said(list: &Node) -> Vec<(Option<i64>, f64)> {
    let long = |n: &Node| {
        let t = n.to_string();
        let (a, b) = t.split_once('/').unwrap_or((&t, "1"));
        a.parse::<f64>().unwrap() / b.parse::<f64>().unwrap()
    };
    let all = list.list().unwrap().iter().skip(1);
    all.map(|n| {
        let n = n.list().unwrap();
        (n[0].to_string().parse().ok(), long(&n[1]))
    })
    .collect()
}

fn main() -> Result<(), String> {
    for (g, s) in [
        ("breakcore", "gaze"),
        ("black metal", "raw"),
        ("black metal", "atmospheric"),
        ("black metal", "depressive"),
    ] {
        for n in 0..100 {
            let p = vau::styled(g, s, n)?;
            let mut h = DefaultHasher::new();
            for b in &p.beats {
                format!("{} {:.4} {:?}", b.who, b.at, b.what).hash(&mut h);
            }
            let (mut bars, mut rubs, mut chords, mut again) = (0, 0, 0, 0);
            let steps: [i64; 7] = match p.page.contains(" lydian)") {
                true => [0, 2, 4, 6, 7, 9, 11],
                false => [0, 2, 4, 5, 7, 9, 11],
            };
            let pitch = |d: i64| steps[(d - 1).rem_euclid(7) as usize];
            for w in p
                .versions
                .iter()
                .filter(|w| w.phrase == "way" && s == "gaze")
            {
                let of = |v: &&vau::Version| v.phrase == "theme" && v.from <= w.from + 1e-6;
                let Some(tune) = p.versions.iter().rfind(of) else {
                    continue;
                };
                let one = |t: &str| read("v", t).unwrap().remove(0);
                let (tune, way) = (one(&tune.text), said(&one(&w.text)));
                let roots: Vec<i64> = way.iter().map(|c| c.0.unwrap()).collect();
                chords += roots.len();
                again += (0..roots.len())
                    .filter(|k| roots[*k] == roots[(k + 1) % roots.len()])
                    .count();
                let under: Vec<i64> = (way.iter())
                    .flat_map(|c| vec![c.0.unwrap(); c.1 as usize])
                    .collect();
                for (k, bar) in tune.list().unwrap().iter().skip(1).enumerate() {
                    bars += 1;
                    let Some(note) = said(bar)[0].0.map(pitch) else {
                        continue;
                    };
                    let chord = [0, 2, 4].map(|u| pitch(under[k % under.len()] + u));
                    let near = |c: &i64| matches!((note - c).rem_euclid(12), 1 | 11);
                    rubs += usize::from(!chord.contains(&note) && chord.iter().any(near));
                }
            }
            // (The longest it stands on one chord, in bars, and from where.)
            let (mut from, mut most, mut last) = (0.0, (0.0, 0.0), None);
            let end = p.score.chart.end.to_f64();
            let all = p
                .chords
                .iter()
                .map(|c| (c.at.to_f64(), Some((c.root, c.tones))));
            for (at, c) in all.chain([(end, None)]) {
                if c != last {
                    if at - from > most.0 {
                        most = (at - from, from);
                    }
                    (from, last) = (at, c);
                }
            }
            println!(
                "@@ {s} {n} {:016x} {rubs} {bars} {again} {chords} {:.2} {:.2}",
                h.finish(),
                most.0,
                most.1
            );
        }
    }
    Ok(())
}
