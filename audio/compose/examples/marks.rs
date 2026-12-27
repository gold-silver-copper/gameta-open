//! Every mark of the hands' law, unrounded, over many songs, and by twelves.
use compose::vau::hands::Manner;
use compose::vau::music::{Music, Pull, What};
use compose::vau::play::{Song, held};
use compose::vau::read::{Node, read};
use compose::vau::{self, shelf};
#[path = "../src/vau/tests/count.rs"]
mod count;
use count::{Count, Tone, mean, share};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const STYLES: &[(&str, &str)] = &[
    ("breakcore", "metal"),
    ("breakcore", "gaze"),
    ("breakcore", "war"),
    ("breakcore", "witch"),
    ("breakcore", "dark"),
    ("breakcore", "melodic"),
    ("breakcore", "mashcore"),
    ("breakcore", "lolicore"),
    ("breakcore", "neurofunk"),
    ("breakcore", "raggacore"),
    ("black metal", "depressive"),
    ("black metal", "atmospheric"),
    ("black metal", "raw"),
    ("thall", "void"),
    ("thall", "doom"),
    ("thall", "deathcore"),
    ("thall", "melodeath"),
    ("dungeon synth", "procession"),
    ("dungeon synth", "crypt"),
    ("baroque", "fugue"),
    ("baroque", "concerto"),
    ("dubstep", "brostep"),
    ("dubstep", "riddim"),
    ("dubstep", "tearout"),
    ("dubstep", "deep"),
    ("dubstep", "colorbass"),
    ("trap", "atlanta"),
    ("trap", "ukdrill"),
    ("trap", "phonk"),
    ("trap", "pluggnb"),
    ("trap", "rage"),
    ("witch house", "drag"),
    ("witch house", "chapel"),
    ("witch house", "static"),
    ("witch house", "hex"),
];

fn tones(m: &Music) -> Vec<Tone> {
    let lines: Vec<_> = m
        .events
        .iter()
        .filter(|e| matches!(e.what, What::Section { .. }))
        .map(|e| e.at)
        .collect();
    m.events
        .iter()
        .filter_map(|e| match (&e.what, &e.part) {
            (What::Note { pitch, .. }, Some(who)) => Some(Tone {
                who: who.to_string(),
                at: e.at.to_f64(),
                end: e.at.plus(e.len).unwrap().to_f64(),
                pitch: pitch.round() as i32,
                chord: e.pull == Pull::Chord,
                scene: lines.partition_point(|l| *l <= e.at),
            }),
            _ => None,
        })
        .collect()
}

/// What each player is on the page.
fn instruments(page: &str) -> BTreeMap<String, String> {
    fn walk(n: &Node, out: &mut BTreeMap<String, String>) {
        let Some(l) = n.list() else { return };
        if n.head() == Some("players") {
            for p in l.iter().skip(1) {
                if let Some([a, b, ..]) = p.list() {
                    out.insert(a.to_string(), b.to_string());
                }
            }
        } else {
            for x in l {
                walk(x, out);
            }
        }
    }
    let mut out = BTreeMap::new();
    for n in read("page", page).unwrap() {
        walk(&n, &mut out);
    }
    out
}

struct One {
    n: u64,
    was: Count,
    is: Count,
    by: Vec<(String, String, String, Count)>,
    jumps: Vec<(f64, String)>,
}

fn one(genre: &str, name: &str, n: u64) -> One {
    let text = vau::page_as(genre, name, n).unwrap();
    let s: Song = vau::as_written("page", &text, shelf).unwrap();
    let mut m = s.music.clone();
    held(&mut m, &s).unwrap();
    let (page, heard) = (tones(&s.music), tones(&m));
    let what = instruments(&text);
    let hands: Vec<String> = s
        .players
        .iter()
        .filter(|p| p.hands != Manner::Block)
        .map(|p| p.name.to_string())
        .filter(|p| page.iter().any(|t| t.who == *p && t.chord))
        .collect();
    let bar = s.meter.to_f64();
    let mut out = One {
        n,
        was: Count::default(),
        is: Count::default(),
        by: Vec::new(),
        jumps: Vec::new(),
    };
    for who in &hands {
        out.was.add(&Count::of(&page, &page, &hands, who, bar));
        let c = Count::of(&heard, &page, &hands, who, bar);
        out.is.add(&c);
        let p = s.players.iter().find(|p| *p.name == **who).unwrap();
        let i = what.get(who).cloned().unwrap_or_default();
        if true {
            // Change by change: how far, and where.
            let mut at: BTreeMap<u64, (Vec<i32>, usize, f64)> = BTreeMap::new();
            for t in heard.iter().filter(|t| t.who == *who && t.chord) {
                let e = at.entry(t.at.to_bits()).or_default();
                e.0.push(t.pitch);
                e.1 = t.scene;
                e.2 = e.2.max(t.end);
            }
            let mut all: Vec<(f64, Vec<i32>, usize, f64)> = at
                .into_iter()
                .map(|(k, mut v)| {
                    v.0.sort();
                    (f64::from_bits(k), v.0, v.1, v.2)
                })
                .collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            let root = |at: f64| {
                page.iter()
                    .filter(|t| t.who == *who && t.chord && t.at == at)
                    .map(|t| t.pitch)
                    .min()
                    .unwrap_or(0)
            };
            for w in all.windows(2) {
                let class = |v: &[i32]| v.iter().fold(0u16, |t, p| t | 1 << p.rem_euclid(12));
                if w[0].1.len() < 3
                    || w[1].1.len() < 3
                    || class(&w[0].1) == class(&w[1].1)
                    || w[1].0 - w[0].3 > bar
                {
                    continue;
                }
                if w[0].1.len() != w[1].1.len() {
                    continue;
                }
                let far = w[0]
                    .1
                    .iter()
                    .zip(&w[1].1)
                    .map(|(a, b)| (a - b).abs())
                    .sum::<i32>() as f64
                    / w[1].1.len() as f64;
                let mut low: BTreeMap<&str, (i32, i32)> = BTreeMap::new();
                for t in heard
                    .iter()
                    .filter(|t| t.who != *who && !t.chord && t.at < w[1].3 && t.end > w[1].0)
                {
                    let e = low.entry(&t.who).or_insert((t.pitch, t.pitch));
                    *e = (e.0.min(t.pitch), e.1.max(t.pitch));
                }
                let under = low;
                let line = w[0].2 != w[1].2;
                out.jumps.push((
                    far,
                    format!(
                        "{} {i} {} bar {:.2} {:?} -> {:?} root moves {} page {} others {under:?}",
                        who,
                        if line { "LINE" } else { "scene" },
                        w[1].0,
                        w[0].1,
                        w[1].1,
                        (root(w[1].0) - root(w[0].0)).rem_euclid(12),
                        root(w[1].0)
                    ),
                ));
            }
        }
        out.by.push((who.clone(), i, format!("{:?}", p.hands), c));
    }
    out
}

/// As the law has them: one way, led, mud, more cover, under, rooted, turned.
fn marks(was: &Count, is: &Count) -> [f64; 8] {
    let over = |c: &Count| (c.doubled + c.masked) / c.sung.max(1e-9);
    [
        share(is.one_way, is.changes),
        mean(&is.led),
        share(is.mud, is.strikes),
        if is.sung > 8.0 {
            over(is) - over(was)
        } else {
            -9.0
        },
        if is.based > 8.0 {
            is.under / is.based
        } else {
            0.0
        },
        if is.bare > 8 {
            share(is.rooted, is.bare)
        } else {
            1.0
        },
        share(is.turned, is.strikes),
        (is.first - is.first_rooted) as f64,
    ]
}

fn sum(all: &[&One]) -> (Count, Count) {
    let (mut a, mut b) = (Count::default(), Count::default());
    for o in all {
        a.add(&o.was);
        b.add(&o.is);
    }
    (a, b)
}

fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .filter_map(|x| x.parse().ok())
        .collect();
    let (first, n) = (a[0], a[1]);
    let mut jobs: Vec<(String, String, Vec<u64>)> = STYLES
        .iter()
        .map(|(g, s)| (g.to_string(), s.to_string(), (first..first + n).collect()))
        .collect();
    jobs.push(("thall".into(), "void".into(), (40000..40000 + n).collect()));
    let mut kinds: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for k in first..first + 8 * n {
        kinds
            .entry(vau::style("living", k).unwrap())
            .or_default()
            .push(k);
    }
    jobs.extend(kinds.into_iter().map(|(k, v)| ("living".into(), k, v)));
    // (Names given: only those.)
    let names: Vec<String> = std::env::args()
        .skip(1)
        .filter(|x| x.parse::<u64>().is_err())
        .collect();
    if !names.is_empty() {
        jobs.retain(|j| names.contains(&j.1) && j.2.first() != Some(&40000));
    }
    let next = AtomicUsize::new(0);
    let print = Mutex::new(());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| while let Some((g, name, songs)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
            let all: Vec<One> = songs.iter().map(|n| one(g, name, *n)).collect();
            let refs: Vec<&One> = all.iter().collect();
            let (was, is) = sum(&refs);
            let _p = print.lock().unwrap();
            let m = marks(&was, &is);
            println!("MARK {name} from {} songs {} changes {} | one way {:.4} led {:.4} (all {:.4}) mud {:.4} cover {:+.4} under {:.4} rooted {:.4} turned {:.4} first off {} | blocks one way {:.4} led {:.4}",
                songs[0], songs.len(), is.changes, m[0], m[1], mean(&is.far), m[2], m[3], m[4], m[5], m[6], m[7], share(was.one_way, was.changes), mean(&was.led));
            for size in [12usize, 40, 100] {
                let w: Vec<[f64; 8]> = refs.chunks_exact(size).map(|c| { let (a, b) = sum(c); marks(&a, &b) }).collect();
                if w.is_empty() { continue; }
                let col = |k: usize| w.iter().map(|m| m[k]).collect::<Vec<_>>();
                let hi = |k: usize| col(k).into_iter().fold(f64::MIN, f64::max);
                let lo = |k: usize| col(k).into_iter().fold(f64::MAX, f64::min);
                let led = col(1); let me = mean(&led); let sd = (led.iter().map(|x| (x - me).powi(2)).sum::<f64>() / (led.len().max(2) - 1) as f64).sqrt();
                let sd_of = |k: usize| { let v = col(k); let m = mean(&v); (m, (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len().max(2) - 1) as f64).sqrt()) };
                println!("SPREAD {name} of {size}: one way {:.4} sd {:.4} | led {:.4} sd {:.4} | mud {:.4} sd {:.4} | cover {:.4} sd {:.4} | under {:.4} sd {:.4}", sd_of(0).0, sd_of(0).1, sd_of(1).0, sd_of(1).1, sd_of(2).0, sd_of(2).1, sd_of(3).0, sd_of(3).1, sd_of(4).0, sd_of(4).1);
                println!("SETS {name} from {} of {size}: {} | led {:.4}..{:.4} sd {sd:.4} over 2.5: {} | one way to {:.4} mud to {:.4} cover to {:+.4} under to {:.4} rooted from {:.4} turned to {:.4} first off {} ",
                    songs[0], w.len(), lo(1), hi(1), led.iter().filter(|l| **l > 2.5).count(), hi(0), hi(2), hi(3), hi(4), lo(5), hi(6), hi(7));
            }
            if true {
                let mut by: BTreeMap<String, Count> = BTreeMap::new();
                for o in &all { for (w, i, h, c) in &o.by { by.entry(format!("{w} {i} {h}")).or_default().add(c); } }
                for (k, c) in by { println!("SEAT {} {k}: changes {} led {:.4} all {:.4} one way {:.3} at {:.1}", songs[0], c.changes, mean(&c.led), mean(&c.far), share(c.one_way, c.changes), mean(&c.height)); }
                for o in &all { if o.n < songs[0] + 12 || mean(&o.is.led) > 3.0 { println!("SONG {} changes {} led {:.4} one way {:.3} {:?}", o.n, o.is.changes, mean(&o.is.led), share(o.is.one_way, o.is.changes), o.by.iter().map(|b| format!("{} {} {:.2} of {}", b.0, b.1, mean(&b.3.led), b.3.changes)).collect::<Vec<_>>()); } }
                let js: Vec<&(f64, String)> = all.iter().flat_map(|o| &o.jumps).collect();
                for w in ["LINE", "scene"] { let v: Vec<f64> = js.iter().filter(|j| j.1.contains(w)).map(|j| j.0).collect(); println!("PLACE {} {w}: {} changes far {:.4}", songs[0], v.len(), mean(&v)); }
                let mut hist = [0usize; 13]; for j in &js { hist[(j.0 as usize).min(12)] += 1; } println!("HIST {} {hist:?}", songs[0]);
                for o in all.iter().filter(|o| o.n < songs[0] + 12) { for j in o.jumps.iter().filter(|j| j.0 >= 5.0) { println!("JUMP {} {:.2} {}", o.n, j.0, j.1); } }
            }
        });
        }
    });
}
