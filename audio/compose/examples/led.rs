//! Counts the hands of songs: `led FIRST COUNT`. Each song as it is and with
//! every player told `(hands block)`.
use compose::vau::music::{Pull, What};
use compose::vau::read::{Form, Node, page, read};
use compose::vau::{self, play::Song};
#[path = "../src/vau/tests/count.rs"]
mod count;
use count::{Count, Tone};
use std::collections::BTreeMap;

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

fn blocked(text: &str) -> String {
    fn walk(n: &Node) -> Node {
        let Some(l) = n.list() else { return n.clone() };
        let of = if n.head() == Some("players") {
            l.iter()
                .map(|p| match p.list() {
                    Some(x) => {
                        let mut x: Vec<Node> = x
                            .iter()
                            .filter(|s| s.head() != Some("hands"))
                            .cloned()
                            .collect();
                        x.extend(read("h", "(hands block)").unwrap());
                        Node {
                            at: p.at.clone(),
                            form: Form::List(x.into()),
                        }
                    }
                    None => p.clone(),
                })
                .collect::<Vec<_>>()
        } else {
            l.iter().map(walk).collect()
        };
        Node {
            at: n.at.clone(),
            form: Form::List(of.into()),
        }
    }
    page(
        &read("page", text)
            .unwrap()
            .iter()
            .map(walk)
            .collect::<Vec<_>>(),
    )
}

fn tones(s: &Song) -> Vec<Tone> {
    let lines: Vec<_> = s
        .music
        .events
        .iter()
        .filter(|e| matches!(e.what, What::Section { .. }))
        .map(|e| e.at)
        .collect();
    s.music
        .events
        .iter()
        .filter_map(|e| match (&e.what, &e.part) {
            (What::Note { pitch, .. }, Some(who)) => Some(Tone {
                who: who.to_string(),
                at: e.at.to_f64(),
                end: e.at.to_f64() + e.len.to_f64(),
                pitch: pitch.round() as i32,
                chord: e.pull == Pull::Chord,
                scene: lines.partition_point(|l| *l <= e.at),
            }),
            _ => None,
        })
        .collect()
}

/// How much of each of the app's first songs is other than it was: `songs N`.
fn moved_songs(n: u64) {
    use std::collections::BTreeSet;
    for g in vau::GENRES {
        for k in 0..n {
            let text = vau::page(g, k).unwrap();
            let (a, b) = (
                vau::song("page", &blocked(&text), vau::shelf).unwrap(),
                vau::song("page", &text, vau::shelf).unwrap(),
            );
            let set = |s: &Song| -> BTreeSet<(String, i64, i32)> {
                tones(s)
                    .into_iter()
                    .map(|t| (t.who, (t.at * 1536.0).round() as i64, t.pitch))
                    .collect()
            };
            let (x, y) = (set(&a), set(&b));
            let chords = tones(&b).iter().filter(|t| t.chord).count();
            let gone = x.difference(&y).count();
            println!(
                "MOVED {} {k} {} {:.0} {gone} of {} notes ({chords} in chords)",
                g.replace(' ', "_"),
                vau::style(g, k).unwrap_or_default(),
                100.0 * gone as f64 / x.len().max(1) as f64,
                x.len()
            );
        }
    }
}

/// Who holds chords, but for blocks.
fn hands_of(s: &Song) -> Vec<String> {
    let own = s
        .players
        .iter()
        .filter(|p| p.hands != vau::hands::Manner::Block);
    own.map(|p| p.name.to_string()).collect()
}

/// The app's first songs of each genre, all their hands together: `genres N`.
fn by_genre(n: u64) {
    for g in vau::GENRES {
        let mut sum = [Count::default(), Count::default()];
        let (mut under, mut worst) = (0, (0.0, 0, String::new()));
        for k in 0..n {
            let text = vau::page(g, k).unwrap();
            let (old, new) = (
                vau::song("page", &blocked(&text), vau::shelf).unwrap(),
                vau::song("page", &text, vau::shelf).unwrap(),
            );
            let (a, b) = (tones(&old), tones(&new));
            let mut song = Count::default();
            for p in new
                .players
                .iter()
                .filter(|p| p.hands != vau::hands::Manner::Block)
            {
                if !a.iter().any(|t| t.who == *p.name && t.chord) {
                    continue;
                }
                sum[0].add(&Count::of(
                    &a,
                    &a,
                    &hands_of(&new),
                    &p.name,
                    new.meter.to_f64(),
                ));
                let c = Count::of(&b, &a, &hands_of(&new), &p.name, new.meter.to_f64());
                if c.under > worst.0 {
                    worst = (c.under, k, p.name.to_string());
                }
                song.add(&c);
            }
            under += usize::from(song.under > 0.5);
            sum[1].add(&song);
        }
        println!(
            "GENRE {g} was {}\nGENRE {g} is  {}\nGENRE {g}: under the bass half a bar or more in {under} of {n} songs, most {:.1} bars in {} ({})",
            sum[0], sum[1], worst.0, worst.1, worst.2
        );
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("who") {
        return who_is("dungeon synth", 31);
    }
    if std::env::args().nth(1).as_deref() == Some("genres") {
        return by_genre(40);
    }
    if std::env::args().nth(1).as_deref() == Some("songs") {
        return moved_songs(40);
    }
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .filter_map(|x| x.parse().ok())
        .collect();
    let (first, n) = (
        a.first().copied().unwrap_or(98000),
        a.get(1).copied().unwrap_or(20),
    );
    let mut jobs: Vec<(String, String, Vec<u64>)> = STYLES
        .iter()
        .map(|(g, s)| (g.to_string(), s.to_string(), (first..first + n).collect()))
        .collect();
    let mut kinds: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for k in first..first + 6 * n {
        kinds
            .entry(vau::style("living", k).unwrap())
            .or_default()
            .push(k);
    }
    jobs.extend(kinds.into_iter().map(|(k, v)| ("living".into(), k, v)));
    let (mut told, mut slow) = ([0f64; 2], 0f64);
    let mut songs = 0;
    for (g, s, numbers) in jobs {
        // (By player: what it is like as a block, as it is held.)
        let mut all: BTreeMap<String, [Count; 2]> = BTreeMap::new();
        for k in &numbers {
            let text = vau::page_as(&g, &s, *k).unwrap();
            let is = |t: &str| {
                let at = std::time::Instant::now();
                let r = vau::song("page", t, vau::shelf).unwrap();
                (r, at.elapsed().as_secs_f64())
            };
            let ((old, t0), (new, t1)) = (is(&blocked(&text)), is(&text));
            told[0] += t0;
            told[1] += t1;
            slow = slow.max(t1 - t0);
            songs += 1;
            let (a, b) = (tones(&old), tones(&new));
            for p in &new.players {
                let block = p.hands == vau::hands::Manner::Block;
                if !a.iter().any(|t| t.who == *p.name && t.chord) {
                    continue;
                }
                let name = format!("{}{}", p.name, if block { " (block)" } else { "" });
                let bar = new.meter.to_f64();
                let c = all.entry(name).or_default();
                c[0].add(&Count::of(&a, &a, &hands_of(&new), &p.name, bar));
                c[1].add(&Count::of(&b, &a, &hands_of(&new), &p.name, bar));
            }
            if *k == numbers[0] {
                for p in new
                    .players
                    .iter()
                    .filter(|p| p.hands != vau::hands::Manner::Block)
                {
                    let mut at = -1.0;
                    let mut line = String::new();
                    let mut k = 0;
                    let mut own: Vec<&Tone> =
                        b.iter().filter(|t| t.who == *p.name && t.chord).collect();
                    own.sort_by(|a, b| a.at.total_cmp(&b.at).then(a.pitch.cmp(&b.pitch)));
                    for t in own {
                        if t.at != at {
                            k += 1;
                            if k > 24 {
                                break;
                            }
                            line += &format!(" | {:.2}:", t.at);
                            at = t.at;
                        }
                        line += &format!(" {}", t.pitch);
                    }
                    println!("  EX {s} {} {:?}{line}", p.name, p.hands);
                }
            }
        }
        let mut sum = [Count::default(), Count::default()];
        for (who, c) in &all {
            if c[0].strikes == 0 {
                continue;
            }
            println!("{s} {who}\n   was {}\n   is  {}", c[0], c[1]);
            if !who.ends_with(')') {
                sum[0].add(&c[0]);
                sum[1].add(&c[1]);
            }
        }
        println!("== {s} was {}\n== {s} is  {}", sum[0], sum[1]);
    }
    println!(
        "{songs} songs: {:.4} s each as blocks, {:.4} s held, at most {slow:.4} s more",
        told[0] / songs as f64,
        told[1] / songs as f64
    );
}

/// Who is where in a song, and what a hand holds over whom: `who GENRE N`.
fn who_is(g: &str, k: u64) {
    let text = vau::page(g, k).unwrap();
    println!("{text}");
    let s = vau::song("page", &text, vau::shelf).unwrap();
    let (a, b) = (
        tones(&vau::song("page", &blocked(&text), vau::shelf).unwrap()),
        tones(&s),
    );
    for p in &s.players {
        let own: Vec<&Tone> = a.iter().filter(|t| t.who == *p.name).collect();
        let time: f64 = own.iter().map(|t| t.end - t.at).sum();
        let mean = own
            .iter()
            .map(|t| f64::from(t.pitch) * (t.end - t.at))
            .sum::<f64>()
            / time.max(1e-9);
        let mut at: BTreeMap<u64, usize> = BTreeMap::new();
        for t in &own {
            *at.entry(t.at.to_bits()).or_default() += 1;
        }
        let most = at.values().max().copied().unwrap_or(0);
        let c = Count::of(&b, &a, &hands_of(&s), &p.name, s.meter.to_f64());
        println!(
            "WHO {} {:?} mean {mean:.1} notes {} most at once {most} chord {} under {:.1} of {:.1}",
            p.name,
            p.hands,
            own.len(),
            own.iter().filter(|t| t.chord).count(),
            c.under,
            c.based
        );
    }
    let mut at: Vec<f64> = b.iter().filter(|t| t.chord).map(|t| t.at).collect();
    at.sort_by(f64::total_cmp);
    at.dedup();
    for t in at.iter().take(2000) {
        let mut line = format!("AT {t:.2}");
        for p in &s.players {
            let now: Vec<i32> = b
                .iter()
                .filter(|x| x.who == *p.name && x.at <= t + 1e-6 && x.end > t + 1e-6)
                .map(|x| x.pitch)
                .collect();
            if !now.is_empty() {
                line += &format!(" {} {now:?}", p.name);
            }
        }
        println!("{line}");
    }
}
