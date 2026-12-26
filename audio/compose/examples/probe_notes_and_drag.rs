//! 1. Exact note-equality verification across ALL styles/worlds (40 songs each):
//!    hashes and counts every note/hit (part, at, len, vel, drum+tune/pitch) across
//!    all parts (Voiced, Tape, Guitars, Wobble, Pads, Kit) so two SHAs can be diffed.
//! 2. Measures witch house/drag taped drums (`Part::Tape`) kick timing against
//!    `low808` (`Kind::Bass`) across 40 songs.

use compose::pattern::score::{Mark, Part, Voiced};
use compose::vau;
use compose::vau::music::{Music, What};
use compose::vau::play::score;
use std::collections::{BTreeMap, BTreeSet};
use synth::instruments::Kind;
use synth::instruments::node::Kit;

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

fn hash_voice(h: &mut Hasher, v: &dyn compose::pattern::score::Voice) -> (usize, usize) {
    if let Some(kv) = v.any().downcast_ref::<Voiced<Kit>>() {
        h.str("KIT");
        for n in &kv.notes {
            h.q(n.at);
            h.q(n.len);
            h.f32(n.v.vel.get() as f32);
            h.mix(n.v.hit.drum as u64);
            h.f32(n.v.hit.tune);
        }
        (0, kv.notes.len())
    } else {
        let pl = v.placed();
        h.str("VOICED");
        for (at, len, vel) in &pl {
            h.q(*at);
            h.q(*len);
            h.f32(*vel);
        }
        (pl.len(), 0)
    }
}

fn hush_spans(m: &Music) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for e in m.events.iter().filter(|e| e.what == What::Hush) {
        if let Ok(end) = e.at.plus(e.len) {
            out.push((e.at.to_f64(), end.to_f64()));
        }
    }
    out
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

    println!("=== 1. NOTE EQUALITY HASHES (40 songs/style, seeds 93040..93080) ===");
    let (mut grand_songs, mut grand_notes, mut grand_hits) = (0usize, 0usize, 0usize);
    let mut grand_h = Hasher::new();
    for &(genre, style) in targets {
        let mut h = Hasher::new();
        let (mut notes_n, mut hits_n) = (0usize, 0usize);
        for seed in 93040..93080u64 {
            let page = match style {
                Some(s) => vau::page_as(genre, s, seed).expect("page_as"),
                None => vau::piece(genre, seed).expect("piece").page,
            };
            let song = vau::song("p", &page, vau::shelf).expect("song");
            let (sc, _) = score(&song).expect("score");
            h.mix(seed);
            h.mix(u64::from(song.bpm));
            for (name, part) in sc.parts() {
                h.str(name);
                match part {
                    Part::Voiced { voice, .. } => {
                        let (nn, hn) = hash_voice(&mut h, voice.as_ref());
                        notes_n += nn;
                        hits_n += hn;
                    }
                    Part::Tape { tape, .. } => {
                        h.str("TAPE");
                        for (at, m) in &tape.take.marks {
                            h.q(*at);
                            h.mix(*m as u64);
                        }
                        for pl in &tape.take.players {
                            let (nn, hn) = hash_voice(&mut h, pl.as_ref());
                            notes_n += nn;
                            hits_n += hn;
                        }
                        for phrase in &tape.phrases {
                            h.q(phrase.at);
                            h.q(phrase.step);
                            h.mix(phrase.ground.len() as u64);
                            for &g in &phrase.ground {
                                h.mix(g as u64);
                            }
                            for play in &phrase.plays {
                                h.mix(u64::from(play.step));
                                h.mix(u64::from(play.steps));
                            }
                        }
                    }
                    Part::Guitars(g) => {
                        h.str("GUITARS");
                        for n in &g.notes {
                            h.q(n.at);
                            h.q(n.len);
                            h.mix(n.v.pitch.get() as u64);
                            h.f32(n.v.vel.get() as f32);
                            notes_n += 1;
                        }
                    }
                    Part::Wobble(w) => {
                        h.str("WOBBLE");
                        for n in &w.notes {
                            h.q(n.at);
                            h.q(n.len);
                            h.mix(n.v.pitch.get() as u64);
                            h.f32(n.v.vel.get() as f32);
                            notes_n += 1;
                        }
                    }
                    Part::Pads(p) => {
                        h.str("PADS");
                        for n in &p.notes {
                            h.q(n.at);
                            h.q(n.len);
                            h.f32(n.v.vel.get() as f32);
                            notes_n += 1;
                        }
                    }
                    Part::Kit(k) => {
                        h.str("KIT_PART");
                        for n in &k.notes {
                            h.q(n.at);
                            h.q(n.len);
                            h.f32(n.v.vel.get() as f32);
                            h.mix(n.v.drum as u64);
                            hits_n += 1;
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
            "{label:26} songs=40 notes={notes_n:7} hits={hits_n:7} hash={:016x}",
            h.0
        );
        grand_songs += 40;
        grand_notes += notes_n;
        grand_hits += hits_n;
        grand_h.mix(h.0);
    }
    println!(
        "TOTAL                      songs={grand_songs:4} notes={grand_notes:7} hits={grand_hits:7} hash={:016x}",
        grand_h.0
    );

    println!("\n=== 2. WITCH HOUSE / DRAG TAPED KICK vs LOW808 (40 songs, 93040..93080) ===");
    let (mut tape_songs, mut tape_kicks, mut bass_pairs, mut over3_mark, mut over3_play) =
        (0usize, 0usize, 0usize, 0usize, 0usize);
    let mut max_mark_ms = 0.0f64;
    let mut max_play_ms = 0.0f64;
    for seed in 93040..93080u64 {
        let page = vau::page_as("witch house", "drag", seed).expect("drag");
        let song = vau::song("p", &page, vau::shelf).expect("song");
        let (sc, _) = score(&song).expect("score");
        let ms_per_bar = 240_000.0 / f64::from(song.bpm);
        let hushed = hush_spans(&song.music);
        let basses: BTreeSet<&str> = song
            .players
            .iter()
            .filter(|p| p.chair == Kind::Bass)
            .map(|p| &*p.name)
            .collect();
        let mut bass_at: BTreeMap<i64, f64> = BTreeMap::new();
        for e in &song.music.events {
            if matches!(e.what, What::Note { .. })
                && let Some(who) = e.part.as_deref()
                && basses.contains(who)
                && !hushed
                    .iter()
                    .any(|&(a, b)| e.at.to_f64() >= a && e.at.to_f64() < b)
            {
                let sf = (e.at.to_f64() * 16.0).floor() as i64;
                let t = e.at.to_f64();
                bass_at.entry(sf).and_modify(|x| *x = x.min(t)).or_insert(t);
            }
        }
        for (name, part) in sc.parts() {
            if *name != "drums" {
                continue;
            }
            if let Part::Tape { tape, .. } = part {
                tape_songs += 1;
                let take_ms_per_bar = 240_000.0 / f64::from(tape.take.bpm.get());
                let grid = tape.grid.to_f64();
                let mut kick_slice_off: BTreeMap<usize, f64> = BTreeMap::new();
                let n_slices = (tape.take.length.to_f64() / grid).ceil() as usize;
                for k in 0..n_slices {
                    let s0 = k as f64 * grid;
                    let half = s0 + 0.5 * grid;
                    let slice_start = tape
                        .take
                        .marks
                        .iter()
                        .map(|(at, _)| at.to_f64())
                        .filter(|&t| t >= s0 - 1e-9 && t < half)
                        .fold(f64::INFINITY, f64::min);
                    let slice_start = if slice_start.is_finite() {
                        slice_start
                    } else {
                        s0
                    };
                    for (at, m) in &tape.take.marks {
                        if *m == Mark::Kick {
                            let t = at.to_f64();
                            if t >= s0 - 1e-9 && t < s0 + grid - 1e-9 {
                                let off_ms = (t - slice_start) * take_ms_per_bar;
                                tape_kicks += 1;
                                if off_ms.abs() > 3.0 {
                                    over3_mark += 1;
                                }
                                max_mark_ms = max_mark_ms.max(off_ms.abs());
                                kick_slice_off.entry(k).or_insert(off_ms);
                            }
                        }
                    }
                }
                for phrase in &tape.phrases {
                    let p_step = phrase.step.to_f64();
                    for play in &phrase.plays {
                        let cur = phrase.at.to_f64() + f64::from(play.step) * p_step;
                        if let Some(&slice_idx) = phrase.ground.get(play.step as usize)
                            && let Some(&off_ms) = kick_slice_off.get(&slice_idx)
                        {
                            let sf = (cur * 16.0).round() as i64;
                            if let Some(&b_t) = bass_at.get(&sf) {
                                bass_pairs += 1;
                                let d_ms = ((cur - b_t) * ms_per_bar + off_ms).abs();
                                if d_ms > 3.0 {
                                    over3_play += 1;
                                }
                                max_play_ms = max_play_ms.max(d_ms);
                            }
                        }
                    }
                }
            }
        }
    }
    println!(
        "witch house/drag: tape_songs={tape_songs}/40 take_kicks={tape_kicks} kick_offset>3ms={over3_mark} (max={max_mark_ms:.2}ms) | played_kick_vs_808 pairs={bass_pairs} >3ms={over3_play} (max={max_play_ms:.2}ms)"
    );
}
