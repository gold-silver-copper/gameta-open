//! `led_render GENRE STYLE NUMBER FROM SECS NAME ...` : a song as blocks and as held.
use compose::pattern::{lower::RATE, measure};
use compose::vau;
use compose::vau::read::{Form, Node, page, read};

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

/// Chord changes of the players with hands: (seconds, who).
fn changes(s: &vau::play::Song) -> Vec<f64> {
    use compose::vau::music::{Pull, What};
    let mut out = Vec::new();
    let bar = 240.0 / f64::from(s.bpm);
    for p in s
        .players
        .iter()
        .filter(|p| p.hands != vau::hands::Manner::Block)
    {
        let mut own: Vec<(f64, i32)> = s
            .music
            .events
            .iter()
            .filter(|e| e.part.as_deref() == Some(&*p.name) && e.pull == Pull::Chord)
            .filter_map(|e| match e.what {
                What::Note { pitch, .. } => Some((e.at.to_f64(), pitch as i32)),
                _ => None,
            })
            .collect();
        own.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mut last = 0u16;
        for c in own.chunk_by(|a, b| a.0 == b.0) {
            let is = c.iter().fold(0u16, |t, n| t | 1 << n.1.rem_euclid(12));
            if c.len() >= 3 && is != last {
                out.push(c[0].0 * bar);
            }
            if c.len() >= 3 {
                last = is;
            }
        }
    }
    out.sort_by(f64::total_cmp);
    out
}

/// The 40 seconds with the most changes, and how many.
fn window(all: &[f64]) -> (usize, f64) {
    all.iter()
        .map(|t| {
            (
                all.iter().filter(|x| **x >= *t && **x < t + 40.0).count(),
                (t - 1.0).max(0.0),
            )
        })
        .fold((0, 0.0), |a, b| if b.0 > a.0 { b } else { a })
}

fn alone(text: &str) -> Vec<f32> {
    use compose::vau::music::What;
    let mut s = vau::song("page", text, vau::shelf).unwrap();
    let hands: Vec<_> = s
        .players
        .iter()
        .filter(|p| ["held", "pad", "organ", "monks", "keys", "violas"].contains(&&*p.name))
        .map(|p| p.name.clone())
        .collect();
    s.music.events.retain(|e| match &e.part {
        Some(p) => hands.contains(p) && !matches!(e.what, What::Read(_)),
        None => true,
    });
    s.press = (0.0, 0.0);
    measure::render(&vau::play::score(&s).unwrap().0, 2.0).unwrap()
}

fn main() {
    // GENRE STYLE NAME, `_` for a space, `-` for any style: the first songs of the app.
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `solo GENRE..`: the chord players alone, eight songs of each, a minute and a half of it.
    if args.first().map(String::as_str) == Some("solo") {
        for genre in &args[1..] {
            let genre = genre.replace('_', " ");
            let mut all = Vec::new();
            for n in 1..=8u64 {
                let text = vau::page(&genre, n).unwrap();
                let s = vau::song("page", &text, vau::shelf).unwrap();
                let who: Vec<String> = s
                    .players
                    .iter()
                    .filter(|p| p.hands != vau::hands::Manner::Block)
                    .filter(|p| {
                        s.music.events.iter().any(|e| {
                            e.pull == compose::vau::music::Pull::Chord
                                && e.part.as_ref() == Some(&p.name)
                        })
                    })
                    .map(|p| format!("{} {:?}", p.name, p.hands))
                    .collect();
                let l: Vec<f32> = [blocked(&text), text.clone()]
                    .iter()
                    .map(|t| dsp::measure::loudness(&alone(t), RATE as f32))
                    .collect();
                all.push(l[1] - l[0]);
                println!(
                    "{genre} {n} ({}) {who:?}: {:.1} as blocks, {:.1} held, {:+.1} dB",
                    vau::style(&genre, n).unwrap_or_default(),
                    l[0],
                    l[1],
                    l[1] - l[0]
                );
            }
            println!(
                "== {genre}: mean {:+.1} dB",
                all.iter().sum::<f32>() / all.len() as f32
            );
        }
        return;
    }
    let rate = RATE as f32;
    for a in args.chunks(3) {
        let [genre, style, name] = a else { continue };
        let genre = genre.replace('_', " ");
        let mut best = (0, 0.0, 0, String::new());
        let mut seen = 0;
        for n in 1..400u64 {
            if style != "-" && vau::style(&genre, n).as_deref() != Some(style) {
                continue;
            }
            seen += 1;
            if seen > 12 {
                break;
            }
            let text = vau::page(&genre, n).unwrap();
            let (many, from) = window(&changes(&vau::song("page", &text, vau::shelf).unwrap()));
            if many > best.0 {
                best = (many, from, n, text);
            }
        }
        let (many, from, n, text) = best;
        println!(
            "{name}: song {n} ({}), from {from:.1} s, {many} changes in it, of 12 looked at",
            vau::style(&genre, n).unwrap_or_default()
        );
        let texts = [blocked(&text), text.clone()];
        let cut_at = |all: &[f32]| {
            let a = ((from * rate as f64) as usize * 2).min(all.len());
            all[a..(a + 40 * RATE as usize * 2).min(all.len())].to_vec()
        };
        let solo: Vec<f32> = texts
            .iter()
            .map(|t| dsp::measure::loudness(&cut_at(&alone(t)), rate))
            .collect();
        println!(
            "  the chords alone: {:.1} LUFS as blocks, {:.1} held",
            solo[0], solo[1]
        );
        let mut cuts: Vec<Vec<f32>> = texts
            .iter()
            .map(|t| {
                let mut cut = cut_at(
                    &measure::render(&vau::score("page", t, vau::shelf).unwrap().0, 2.0).unwrap(),
                );
                let fade = 0.4 * rate;
                let frames = cut.len() / 2;
                for i in 0..frames {
                    let g =
                        (i as f32 / fade).min(1.0) * ((frames - i) as f32 / (3.0 * fade)).min(1.0);
                    cut[2 * i] *= g;
                    cut[2 * i + 1] *= g;
                }
                cut
            })
            .collect();
        let loud: Vec<f32> = cuts
            .iter()
            .map(|c| dsp::measure::loudness(c, rate))
            .collect();
        // (Both as loud, and neither's true peak over -1 dBTP.)
        let room = cuts
            .iter()
            .zip(&loud)
            .map(|(c, l)| -1.0 - 20.0 * dsp::measure::true_peak(c).log10() + l);
        let to = room.fold(-14.0, f32::min);
        for ((c, l), side) in cuts.iter_mut().zip(&loud).zip(["1_before", "2_after"]) {
            let g = 10f32.powf((to - l) / 20.0);
            c.iter_mut().for_each(|x| *x *= g);
            let out = format!("{name}_{n}_-_{side}.wav");
            let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&out)).unwrap();
            w.push(c).and_then(|()| w.finish()).unwrap();
            println!(
                "  {out}: was {l:.1} LUFS, is {:.1}, peak {:.1}",
                dsp::measure::loudness(c, rate),
                20.0 * dsp::measure::true_peak(c).log10()
            );
        }
    }
}
