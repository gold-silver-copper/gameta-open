//! Scratch: what a song costs to write, and where it goes.
//!   prof COUNT GENRE:STYLE...
use compose::vau;
use std::time::Instant;

fn without(text: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(at) = rest.find("(seam ") {
        let mut deep = 0;
        let end = (rest[at..].char_indices())
            .find(|(_, c)| {
                deep += i32::from(*c == '(') - i32::from(*c == ')');
                deep == 0
            })
            .map_or(rest.len(), |(i, _)| at + i + 1);
        out.push_str(&rest[..at]);
        rest = &rest[end..];
    }
    out + rest
}
fn best<T>(times: usize, mut f: impl FnMut() -> T) -> f64 {
    (0..times)
        .map(|_| {
            let began = Instant::now();
            std::hint::black_box(f());
            began.elapsed().as_secs_f64() * 1e3
        })
        .fold(f64::MAX, f64::min)
}
fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}
fn table(what: &str, count: f64) {
    let by = vau::eval::TALLY.with(|t| {
        let mut t = t.borrow_mut();
        t.on = false;
        std::mem::take(&mut t.by)
    });
    let mut all: Vec<_> = by.into_iter().collect();
    for (how, k) in [("own", 3), ("with all under it", 4)] {
        all.sort_by_key(|x| std::cmp::Reverse(x.1[k]));
        for (w, x) in all
            .iter()
            .filter(|x| what.ends_with(" book") && SEAMS.contains(&&*x.0) && x.1[k] > 0)
        {
            let per = |i: usize| x[i] as f64 / count;
            println!(
                "TOP|{what}|{how}|{w}|{:.0} calls|{:.0} steps|{:.0} under|{:.2} ms|{:.2} ms under",
                per(0),
                per(1),
                per(2),
                per(3) / 1e6,
                per(4) / 1e6
            );
        }
    }
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let count: u64 = a[0].parse().unwrap();
    for spec in &a[1..] {
        let (genre, style) = spec.split_once(':').unwrap();
        let mut numbers: Vec<u64> = Vec::new();
        for n in 93_040.. {
            if genre != "living" || vau::style(genre, n).as_deref() == Some(style) {
                numbers.push(n);
            }
            if numbers.len() as u64 == count {
                break;
            }
        }
        let pages: Vec<String> = (numbers.iter())
            .map(|n| vau::page_as(genre, style, *n).unwrap())
            .collect();
        let mut t: [Vec<f64>; 5] = Default::default();
        for (n, page) in numbers.iter().zip(&pages) {
            let bare = without(page);
            t[0].push(best(3, || vau::page_as(genre, style, *n)));
            t[1].push(best(3, || vau::song("page", page, vau::shelf)));
            t[2].push(best(3, || vau::song("page", &bare, vau::shelf)));
            t[3].push(best(3, || vau::styled(genre, style, *n)));
            println!("PRINT|{style}|{n}|{:016x}", vau::fingerprint(page).unwrap());
        }
        let worst = t[3].iter().copied().fold(0.0, f64::max);
        let extra: Vec<f64> = t[1].iter().zip(&t[2]).map(|(a, b)| a - b).collect();
        t[4] = extra;
        let [page, song, bare, all, extra] = t.each_mut().map(|v| median(v));
        println!(
            "TIME|{style}|all {all:.0} ms, worst {worst:.0}|book {page:.0}|played {song:.0}|without seams {bare:.0}|seams played {extra:.0}"
        );
        let on = || vau::eval::TALLY.with(|t| t.borrow_mut().on = true);
        on();
        for n in &numbers {
            vau::page_as(genre, style, *n).unwrap();
        }
        table(&format!("{style} book"), count as f64);
        on();
        for page in &pages {
            vau::song("page", page, vau::shelf).unwrap();
        }
        table(&format!("{style} played"), count as f64);
    }
}

const SEAMS: &[&str] = &[
    "seam",
    "no-longer",
    "fewer-of",
    "beats-in",
    "line-of",
    "line-from",
    "heat-of",
    "those-in",
    "those-but",
    "who-comes",
    "who-goes",
    "begins-on",
    "first-step",
    "put-for",
    "upbeat",
    "upbeat-of",
    "tune-in",
    "wrapped-as",
    "sung-word",
    "sung-from",
    "only-from",
    "backwards-into",
    "taken-from",
    "who-sings",
    "sings-it",
    "already",
    "goes-ahead",
    "closing-in",
    "broken-off",
    "swells",
    "winds-down",
    "spins-back",
    "calls",
    "leans",
    "a-chord-leant",
    "stop-short",
    "leaves-early",
    "hanging-on",
    "hinge",
    "runs-down",
    "lands",
    "stays-on",
    "seamed",
    "named-scenes",
    "edges-gone",
    "a-section",
    "scenes-found",
    "scene-among",
    "names-for",
    "first-free",
    "edge-gone",
    "edgeless",
    "seams-along",
    "seam-at",
    "until-in",
    "some-lines",
    "long-is",
    "bars-until",
    "ends-at",
    "last-of-rounds",
    "with-guests",
    "phrase-in",
    "the-scenes",
    "called-if",
    "scene-is",
    "place-of",
    "ways-along",
    "ways-on",
    "scene-of",
    "said-between",
    "ways-for",
    "fits-in",
    "what-is",
    "kind-now",
    "ways-between",
    "way-that",
    "who-has-it",
    "tune-of",
    "players-of",
    "as-cast",
    "at-once",
    "is-player",
    "edits-of",
    "cast-of",
    "recast",
    "recast-by",
    "joined-all",
    "gone-all",
    "cast-but",
    "fitted-ways",
    "gist-of",
    "all-but-first",
    "with-singers",
    "fitted-way",
    "nobody-new",
    "can-go",
    "way-needs",
];
