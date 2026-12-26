//! Per-style note-level diff checker across all 36 styles/worlds (40 songs each):
//! Separately hashes & counts:
//!   1. All pitched notes (Voiced, Tape pitched, Guitars, Wobble, Pads)
//!   2. All non-kick drum hits (at, len, vel, drum, tune) + tape marks/cuts
//!   3. All kick drum hits (count + hash of at, len, vel, tune)
//! Comparing 191992b8 vs 0152a49e proves exactly what moved and what stayed bit-identical.

use compose::pattern::score::{Part, Voiced};
use compose::vau;
use compose::vau::play::score;
use synth::instruments::node::{Drum, Kit};

struct Hasher(u64);
impl Hasher {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
    fn mix(&mut self, v: u64) {
        self.0 ^= v;
        self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
    }
    fn str(&mut self, s: &str) {
        for &b in s.as_bytes() {
            self.mix(u64::from(b));
        }
        self.mix(0xff);
    }
    fn q(&mut self, q: compose::pattern::time::Q) {
        self.mix(q.num() as u64);
        self.mix(q.den() as u64);
    }
    fn f32(&mut self, x: f32) {
        self.mix(u64::from(x.to_bits()));
    }
}

fn hash_voice(
    hn: &mut Hasher,
    ho: &mut Hasher,
    hk: &mut Hasher,
    v: &dyn compose::pattern::score::Voice,
) -> (usize, usize, usize) {
    if let Some(kv) = v.any().downcast_ref::<Voiced<Kit>>() {
        let (mut other, mut kicks) = (0usize, 0usize);
        for n in &kv.notes {
            if n.v.hit.drum == Drum::Kick {
                hk.q(n.at);
                hk.q(n.len);
                hk.f32(n.v.vel.get() as f32);
                hk.f32(n.v.hit.tune);
                kicks += 1;
            } else {
                ho.q(n.at);
                ho.q(n.len);
                ho.f32(n.v.vel.get() as f32);
                ho.mix(n.v.hit.drum as u64);
                ho.f32(n.v.hit.tune);
                other += 1;
            }
        }
        (0, other, kicks)
    } else {
        let pl = v.placed();
        for (at, len, vel) in &pl {
            hn.q(*at);
            hn.q(*len);
            hn.f32(*vel);
        }
        (pl.len(), 0, 0)
    }
}

fn main() {
    let targets: &[(&str, Option<&str>)] = &[
        ("baroque", Some("concerto")),
        ("baroque", Some("fugue")),
        ("black metal", Some("atmospheric")),
        ("black metal", Some("depressive")),
        ("black metal", Some("raw")),
        ("breakcore", Some("dark")),
        ("breakcore", Some("gaze")),
        ("breakcore", Some("lolicore")),
        ("breakcore", Some("mashcore")),
        ("breakcore", Some("melodic")),
        ("breakcore", Some("metal")),
        ("breakcore", Some("neurofunk")),
        ("breakcore", Some("raggacore")),
        ("breakcore", Some("war")),
        ("breakcore", Some("witch")),
        ("dubstep", Some("brostep")),
        ("dubstep", Some("colorbass")),
        ("dubstep", Some("deep")),
        ("dubstep", Some("riddim")),
        ("dubstep", Some("tearout")),
        ("dungeon synth", Some("crypt")),
        ("dungeon synth", Some("procession")),
        ("living", None),
        ("thall", Some("deathcore")),
        ("thall", Some("doom")),
        ("thall", Some("melodeath")),
        ("thall", Some("void")),
        ("trap", Some("atlanta")),
        ("trap", Some("phonk")),
        ("trap", Some("pluggnb")),
        ("trap", Some("rage")),
        ("trap", Some("ukdrill")),
        ("witch house", Some("chapel")),
        ("witch house", Some("drag")),
        ("witch house", Some("hex")),
        ("witch house", Some("static")),
    ];

    println!("style\tnotes_n\tnotes_h\tother_hits_n\tother_hits_h\tkicks_n\tkicks_h");
    for &(genre, style) in targets {
        let (mut hn, mut ho, mut hk) = (Hasher::new(), Hasher::new(), Hasher::new());
        let (mut nn, mut on, mut kn) = (0usize, 0usize, 0usize);
        for seed in 93040..93080u64 {
            let page = match style {
                Some(s) => vau::page_as(genre, s, seed).expect("page_as"),
                None => vau::piece(genre, seed).expect("piece").page,
            };
            let song = vau::song("p", &page, vau::shelf).expect("song");
            let (sc, _) = score(&song).expect("score");
            for (name, part) in sc.parts() {
                hn.str(name);
                ho.str(name);
                hk.str(name);
                match part {
                    Part::Voiced { voice, .. } => {
                        let (a, b, c) = hash_voice(&mut hn, &mut ho, &mut hk, voice.as_ref());
                        nn += a;
                        on += b;
                        kn += c;
                    }
                    Part::Tape { tape, .. } => {
                        for (at, m) in &tape.take.marks {
                            ho.q(*at);
                            ho.mix(*m as u64);
                        }
                        for pl in &tape.take.players {
                            let (a, b, c) = hash_voice(&mut hn, &mut ho, &mut hk, pl.as_ref());
                            nn += a;
                            on += b;
                            kn += c;
                        }
                        for phrase in &tape.phrases {
                            ho.q(phrase.at);
                            ho.q(phrase.step);
                            for &g in &phrase.ground {
                                ho.mix(g as u64);
                            }
                            for play in &phrase.plays {
                                ho.mix(u64::from(play.step));
                                ho.mix(u64::from(play.steps));
                            }
                        }
                    }
                    Part::Guitars(g) => {
                        for n in &g.notes {
                            hn.q(n.at);
                            hn.q(n.len);
                            hn.mix(n.v.pitch.get() as u64);
                            hn.f32(n.v.vel.get() as f32);
                            nn += 1;
                        }
                    }
                    Part::Wobble(w) => {
                        for n in &w.notes {
                            hn.q(n.at);
                            hn.q(n.len);
                            hn.mix(n.v.pitch.get() as u64);
                            hn.f32(n.v.vel.get() as f32);
                            nn += 1;
                        }
                    }
                    Part::Pads(p) => {
                        for n in &p.notes {
                            hn.q(n.at);
                            hn.q(n.len);
                            hn.f32(n.v.vel.get() as f32);
                            nn += 1;
                        }
                    }
                    Part::Kit(k) => {
                        for n in &k.notes {
                            if n.v.drum == Drum::Kick {
                                hk.q(n.at);
                                hk.q(n.len);
                                hk.f32(n.v.vel.get() as f32);
                                kn += 1;
                            } else {
                                ho.q(n.at);
                                ho.q(n.len);
                                ho.f32(n.v.vel.get() as f32);
                                ho.mix(n.v.drum as u64);
                                on += 1;
                            }
                        }
                    }
                }
            }
        }
        let label = match style {
            Some(s) => format!("{genre}/{s}"),
            None => genre.to_string(),
        };
        println!(
            "{label}\t{nn}\t{:016x}\t{on}\t{:016x}\t{kn}\t{:016x}",
            hn.0, ho.0, hk.0
        );
    }
}
