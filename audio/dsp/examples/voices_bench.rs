//! Scratch: every sung row on one timeline (48 kHz, 24 bit), for measuring.
use dsp::sung::Part;
use dsp::{Choir, Sing, Singers, Vowel, hz};

const R: f32 = 48_000.0;

fn wav(path: &str, x: &[f32]) -> std::io::Result<()> {
    let mut b: Vec<u8> = Vec::new();
    let n = (x.len() * 3) as u32;
    b.extend(b"RIFF");
    b.extend((36 + n).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(48_000u32.to_le_bytes());
    b.extend(144_000u32.to_le_bytes());
    b.extend(3u16.to_le_bytes());
    b.extend(24u16.to_le_bytes());
    b.extend(b"data");
    b.extend(n.to_le_bytes());
    for s in x {
        let v = (s.clamp(-1.0, 1.0) * 8_388_607.0) as i32;
        b.extend(v.to_le_bytes().iter().take(3));
    }
    std::fs::write(path, b)
}

struct Tape(Singers, Vec<f32>);
impl Tape {
    fn sing(&mut self, sing: Sing, n: f32, vel: f32, held: f32, whole: f32) {
        self.0.play(sing, hz(n), vel, (held * R) as u64);
        for _ in 0..(whole * R) as usize {
            self.1.push(self.0.run());
        }
    }
}

type Row = (
    &'static str,
    &'static [Part],
    usize,
    Vowel,
    (f32, f32),
    bool,
    f32,
    f32,
);

fn main() -> std::io::Result<()> {
    use Vowel::{Aah, Eeh, Oh, Ooh};
    let (b, t, a, s, m) = (
        Part::BASS,
        Part::TENOR,
        Part::ALTO,
        Part::SOPRANO,
        Part::MEN,
    );
    let all: &'static [Part] = Box::leak(Box::new([b, t, a, s]));
    let one = |p: Part| -> &'static [Part] { Box::leak(Box::new([p])) };
    let two = |p: Part, q: Part| -> &'static [Part] { Box::leak(Box::new([p, q])) };
    let rows: Vec<Row> = vec![
        ("choir", all, 3, Aah, (0.25, 0.9), false, 0.0, 2.5),
        ("choir-pads", all, 3, Ooh, (0.15, 0.55), false, 0.08, 1.14),
        ("chant", one(m), 3, Oh, (0.3, 0.8), true, 0.0, 2.6),
        ("diva", one(s), 2, Aah, (0.4, 1.0), true, 0.0, 3.2),
        ("ghetto-chant", one(m), 2, Eeh, (0.4, 0.9), false, 0.04, 2.9),
        (
            "girl-group",
            two(a, s),
            2,
            Aah,
            (0.35, 0.85),
            false,
            0.0,
            2.6,
        ),
        ("bass-shout", one(m), 4, Aah, (0.4, 1.0), false, 0.0, 2.6),
        ("funk-mc", one(m), 2, Eeh, (0.4, 0.95), false, 0.06, 3.2),
        ("deejay", one(t), 2, Eeh, (0.4, 0.9), true, 0.05, 3.2),
        ("dark-choir", two(b, t), 3, Oh, (0.2, 0.7), false, 0.0, 2.5),
        ("dub-vocal", one(a), 2, Ooh, (0.25, 0.75), true, 0.03, 3.2),
        ("ebm-shout", one(m), 2, Aah, (0.4, 1.0), false, 0.0, 3.2),
        ("vocal-chop", one(a), 2, Eeh, (0.4, 0.9), false, 0.02, 3.2),
        ("ewe-call", two(t, a), 3, Aah, (0.35, 0.85), false, 0.0, 2.6),
        ("rnb-vocal", one(s), 2, Ooh, (0.3, 0.85), true, 0.06, 3.2),
        ("gqom-chant", one(m), 3, Aah, (0.4, 0.95), false, 0.0, 2.6),
        ("pitched-vocal", one(s), 2, Eeh, (0.35, 0.9), true, 0.1, 3.2),
        ("jersey-chop", one(a), 2, Oh, (0.4, 0.95), false, 0.0, 2.9),
        ("juke-loop", one(m), 2, Oh, (0.4, 0.9), false, 0.03, 3.2),
        ("kuduro-mc", one(t), 2, Eeh, (0.4, 1.0), false, 0.05, 2.9),
        ("howl", one(m), 2, Aah, (0.4, 1.0), true, 0.0, 3.2),
        ("memphis-chant", one(b), 2, Ooh, (0.3, 0.7), false, 0.1, 2.9),
        (
            "funky-vocal",
            two(a, s),
            2,
            Aah,
            (0.3, 0.85),
            true,
            0.02,
            2.6,
        ),
        ("loa", one(m), 2, Aah, (0.4, 0.9), true, 0.0, 3.2),
        ("coro", two(t, a), 4, Aah, (0.35, 0.8), false, 0.0, 2.6),
        ("hardcore-mc", one(m), 2, Eeh, (0.4, 1.0), false, 0.04, 3.2),
        ("monks", one(b), 3, Ooh, (0.2, 0.6), true, 0.05, 2.5),
        ("witch-voice", one(m), 2, Ooh, (0.2, 0.6), true, 0.08, 3.2),
        ("puxador", one(t), 2, Aah, (0.4, 0.95), true, 0.02, 3.2),
        (
            "perreo-chant",
            one(m),
            2,
            Eeh,
            (0.4, 0.95),
            false,
            0.05,
            2.9,
        ),
        // (One singer of each part, all else the same: for the solo voice.)
        ("solo-bass", one(b), 1, Aah, (0.25, 0.9), false, 0.0, 2.5),
        ("solo-men", one(m), 1, Aah, (0.25, 0.9), false, 0.0, 2.5),
        ("solo-tenor", one(t), 1, Aah, (0.25, 0.9), false, 0.0, 2.5),
        ("solo-alto", one(a), 1, Aah, (0.25, 0.9), false, 0.0, 2.5),
        ("solo-soprano", one(s), 1, Aah, (0.25, 0.9), false, 0.0, 2.5),
    ];
    for (name, parts, n, v, eff, glides, nose, gain) in rows {
        let choir = Choir::of(parts, n, v, eff, glides, nose, gain);
        let (lo, hi) = choir.range();
        let mid = (0.5 * (lo + hi)).round();
        let mut x = Tape(Singers::new(R, choir, 7), Vec::new());
        // 0: held 4 of 5 s.
        x.sing(Sing::Note, mid, 0.7, 4.0, 5.0);
        // 5, 8, 11: three efforts, 2 of 3 s.
        for vel in [0.2, 0.5, 0.95] {
            x.sing(Sing::Note, mid, vel, 2.0, 3.0);
        }
        // 14, 17, 20, 23: four vowels, 2 of 3 s.
        for v in [Aah, Oh, Ooh, Eeh] {
            x.sing(Sing::On(v), mid, 0.7, 2.0, 3.0);
        }
        // 26: a line that touches, 0.6 s a note, 1 s more.
        for d in [0.0, 2.0, 3.0, 7.0, 5.0] {
            x.sing(Sing::Note, mid - 3.0 + d, 0.7, 0.6, 0.6);
        }
        x.1.extend(vec![0.0; 0]);
        for _ in 0..R as usize {
            let y = x.0.run();
            x.1.push(y);
        }
        // 30: the same note four times, 0.4 of 1 s.
        for _ in 0..4 {
            x.sing(Sing::Note, mid, 0.7, 0.4, 1.0);
        }
        let top = x.1.iter().fold(0.0f32, |a, y| a.max(y.abs()));
        println!("{name} mid {mid} peak {top:.4}");
        wav(&format!("{name}.wav"), &x.1)?;
    }
    Ok(())
}
