//! Scratch: every sung row on one timeline (48 kHz, 24 bit), for measuring.
use dsp::sung::{Manner, Part};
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

type Row = (&'static str, &'static [Part], usize, Vowel, (f32, f32), bool, f32, f32, Manner, u32);

fn main() -> std::io::Result<()> {
    use Vowel::{Aah, Eeh, Oh, Ooh};
    let (b, t, a, s, m) = (Part::BASS, Part::TENOR, Part::ALTO, Part::SOPRANO, Part::MEN);
    let all: &'static [Part] = Box::leak(Box::new([b, t, a, s]));
    let one = |p: Part| -> &'static [Part] { Box::leak(Box::new([p])) };
    let two = |p: Part, q: Part| -> &'static [Part] { Box::leak(Box::new([p, q])) };
    let (choir, chant, solo) = (Manner::CHOIR, Manner::CHANT, Manner::SOLO);
    let slowed = Part { long: 0.228, ..Part::MEN };
    let mut rows: Vec<Row> = vec![
        ("choir", all, 3, Aah, (0.25, 0.9), false, 0.0, 2.5, choir, 7),
        ("choir-pads", all, 3, Ooh, (0.15, 0.55), false, 0.08, 1.14, choir, 7),
        ("chant", one(m), 3, Oh, (0.3, 0.8), true, 0.0, 2.6, chant, 7),
        ("diva", one(s), 1, Aah, (0.4, 1.0), true, 0.0, 3.2, solo, 7),
        ("deejay", one(t), 1, Eeh, (0.4, 0.9), true, 0.05, 3.2, Manner { swing: 0.4, ..solo }, 7),
        ("dark-choir", two(b, t), 4, Oh, (0.2, 0.7), false, 0.0, 2.5, choir, 7),
        ("dub-vocal", one(a), 4, Ooh, (0.25, 0.75), true, 0.03, 3.2, choir, 7),
        ("howl", one(m), 1, Aah, (0.4, 1.0), true, 0.0, 3.2, Manner { scoop: 2.5, growl: 0.35, ..solo }, 7),
        ("monks", one(b), 5, Ooh, (0.2, 0.6), true, 0.05, 2.5, chant, 7),
        ("monks-growl", one(b), 5, Ooh, (0.2, 0.6), true, 0.05, 2.5, Manner { growl: 0.9, ..chant }, 7),
        ("witch-voice", one(slowed), 1, Ooh, (0.2, 0.6), true, 0.08, 3.2, Manner { swing: 0.7, air: 0.35, age: 0.6, ..solo }, 7),
    ];
    for (k, name) in ["solo-men-1", "solo-men-2", "solo-men-3", "solo-men-4", "solo-men-5", "solo-men-6"].into_iter().enumerate() {
        rows.push((name, one(m), 1, Aah, (0.25, 0.9), false, 0.0, 2.5, solo, 2 * k as u32 + 1));
    }
    for (name, p) in [("solo-bass", b), ("solo-tenor", t), ("solo-alto", a), ("solo-soprano", s)] {
        rows.push((name, one(p), 1, Aah, (0.25, 0.9), false, 0.0, 2.5, solo, 7));
    }
    for (name, parts, n, v, eff, glides, nose, gain, manner, seed) in rows {
        let choir = Choir::of(parts, n, v, eff, glides, nose, gain).manner(manner);
        let (lo, hi) = choir.range();
        let mid = (0.5 * (lo + hi)).round();
        let mut x = Tape(Singers::new(R, choir, seed), Vec::new());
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
