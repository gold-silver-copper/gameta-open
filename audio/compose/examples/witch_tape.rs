//! Scratch: each lead off static's tape and by itself: how loud (LUFS), how far its
//! peaks stand over that (dB), and its colour (thirds of the ear's bands, dB under
//! all of it). And that what is meant to be quieter still is.
use compose::pattern::measure;
use compose::vau;

const EDGES: [f32; 9] = [60., 150., 300., 600., 1200., 2400., 4800., 9600., 19200.];

fn colour(a: &[f32], rate: f32) -> Vec<f32> {
    let mono: Vec<f32> = a.chunks_exact(2).map(|x| (x[0] + x[1]) / 2.0).collect();
    let band = |lo: f32, hi: f32| -> f32 {
        let (mut l, mut h) = (0.0f32, 0.0f32);
        let k = |f: f32| 1.0 - (-std::f32::consts::TAU * f / rate).exp();
        let (kl, kh) = (k(lo), k(hi.min(rate * 0.45)));
        let mut sum = 0.0f64;
        for x in &mono {
            h += kh * (x - h);
            l += kl * (h - l);
            sum += f64::from((h - l) * (h - l));
        }
        sum as f32
    };
    let all: Vec<f32> = EDGES.windows(2).map(|w| band(w[0], w[1])).collect();
    let sum: f32 = all.iter().sum::<f32>().max(1e-20);
    all.iter()
        .map(|x| 10.0 * (x / sum).max(1e-9).log10())
        .collect()
}

fn main() {
    let rate = compose::pattern::lower::RATE as f32;
    // (No press on the song: what is measured is before the master.)
    let play = |who: &str,
                set: &str,
                mark: &str,
                heat: &str,
                line: &str|
     -> Result<Vec<f32>, String> {
        // (Off the tape it is the deck that is turned down; by itself, who plays.)
        let taped = line.starts_with("(deck (");
        let (lead, deck) = if taped { ("", set) } else { (set, "") };
        let page = format!(
            "(use \"forms\") (use \"witching\")
(phrase theme (seq (tune (3 1 {mark}) (2 1 {mark}) (1 2 {mark})) (tune (4 2 {mark}) (5 1 {mark}) (4 1 {mark})) (tune (3 1 {mark}) (2 1 {mark}) (1 2 {mark})) (tune (4 1 {mark}) (2 1 {mark}) (1 2 {mark}))))
(song tape (bpm 118) (key g phrygian) (press 0 0) (players (lead {who} {lead}) (deck tape-deck {deck}))
(section 4 still {heat} {line}))"
        );
        let song = vau::song("page", &page, vau::shelf).map_err(|e| e.to_string())?;
        (vau::play::score(&song).and_then(|s| measure::render(&s.0, 1.0))).map_err(|e| e.0)
    };
    let worn =
        |wear: &str, m: &str| format!("(deck (loop (crush 10 2 (reel 118 {wear} (lead {m})))))");
    let tape = |m: &str| worn("0.6", m);
    let live = |m: &str| format!("(lead (loop {m}))");
    let plain = "(low (free theme))";
    let said = |a: &Result<Vec<f32>, String>| match a {
        Ok(a) => {
            let l = dsp::measure::loudness(a, rate);
            let peak = 20.0 * dsp::measure::true_peak(a).log10() - l;
            let c: Vec<String> = colour(a, rate).iter().map(|x| format!("{x:.0}")).collect();
            format!("{l:.1}\t{peak:.1}\t{}", c.join(","))
        }
        Err(e) => format!("refused: {e}\t\t"),
    };
    for who in std::env::args().skip(1) {
        for wear in ["0.3", "0.6", "0.85"] {
            let a = play(&who, "", "", "0.4", &worn(wear, plain));
            println!("TAPE {who}\ttape {wear}\t{}", said(&a));
        }
        println!(
            "TAPE {who}\tlive\t{}",
            said(&play(&who, "", "", "0.4", &live(plain)))
        );
        // One that is held and one that is struck.
        if !matches!(&*who, "cello" | "epiano") {
            continue;
        }
        // 1. Softer on the page, after the tape: nine stay nine, within one.
        // 2. Softer in the phrase, through the tape, which squeezes it: fewer.
        let quieter = "(loud -9 (low (free theme)))";
        // (And nine less on who is recorded, before the tape: said, and no more.)
        let line = tape(plain).replace("(deck (loop", "(deck  (loop");
        println!(
            "TAPE {who}\tlead -9 tape\t{}",
            said(&play(&who, "(level -9)", "", "0.4", &line))
        );
        for (what, set, mark, heat, m) in [
            ("page -9", "(level -9)", "", "0.4", plain),
            ("phrase -9", "", "", "0.4", quieter),
            ("soft notes", "", "soft", "0.4", plain),
            ("cool scene", "", "", "0.15", plain),
        ] {
            println!(
                "TAPE {who}\t{what} tape\t{}",
                said(&play(&who, set, mark, heat, &tape(m)))
            );
            println!(
                "TAPE {who}\t{what} live\t{}",
                said(&play(&who, set, mark, heat, &live(m)))
            );
        }
    }
}
