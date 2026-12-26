//! Scratch: three players, each answering the bar it just heard by a rule of
//! its own. Do such conversations stay alive, and is each another?
use compose::vau;
use std::collections::{BTreeMap, BTreeSet};
const RULES: &[&str] = &["(moved 1)", "(moved -1)", "(moved 2)", "(moved -2)", "mirrored", "turned-round", "retrograde", "inverted", "fuller", "emptier", "bare", "(lifted 1)", "(lifted -1)", "crowned", "(climbing 1)"];
const TUNES: &[&str] = &["(tune (1 1) (3 1) (5 3/2) (4 1/2))", "(tune (5 3/2) (3 1/2) (1 2))", "(tune (1 1/2) (2 1/2) (3 1) (6 2))", "(tune (8 1) (7 1/2) (5 1/2) (3 2))", "(tune (- 1) (5 1) (6 1/2) (5 1/2) (2 1))"];
const WHO: [&str; 3] = ["lead", "upper", "third"];
struct Dice(u64);
impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % n as u64) as usize
    }
}
/// (Degrees and beats of a written tune; none if it is not one.)
fn notes(t: &str) -> Vec<(i64, f64)> {
    let inner = t.trim().trim_start_matches("(tune").trim_end_matches(')');
    inner.split('(').filter_map(|n| {
        let mut w = n.trim().trim_end_matches(')').split_whitespace();
        let d = w.next()?.parse().ok()?;
        let long = w.next().unwrap_or("1");
        let long = match long.split_once('/') { Some((a, b)) => a.parse::<f64>().ok()? / b.parse::<f64>().ok()?, None => long.parse().ok()? };
        Some((d, long))
    }).collect()
}
/// (How it is heard: the end of what the other said, and then one's own last
/// thought, changed by one's own rule; or the other way about. `sizes` keeps
/// it from withering or swelling, and `reach` from wandering off.)
const WORDS: &str = "
(op of-size (m) here
  (let many (count m))
  (if (< many 4) (fuller m) (if (< 8 many) (emptier m) m)))
(op in-reach (m) here
  (let peak (highest m 1 -99))
  (let floor-of (lowest m 1 99))
  (if (< 9 peak) (in-reach (octaved -7 m)) (if (< floor-of -3) (octaved 7 m) m)))
(op octaved (by m) here (item-by-item (vau (n k all) there (if (note-stays n) n '(,(+ by (eval (called n) here)) ,(note-beats n)))) m))
(op highest (m k so-far) here (if (< (count m) k) so-far
  (highest m (+ k 1) (if (note-stays (nth m k)) so-far (if (< so-far (eval (called (nth m k)) here)) (eval (called (nth m k)) here) so-far)))))
(op lowest (m k so-far) here (if (< (count m) k) so-far
  (lowest m (+ k 1) (if (note-stays (nth m k)) so-far (if (< (eval (called (nth m k)) here) so-far) (eval (called (nth m k)) here) so-far)))))
(op answering-tail ('who 'how m) here
  (let heard (written-out (eval '(just-played ,who 1) here) here))
  (let own (written-out (eval (handed how '(quote ,(written-out m here))) here) here))
  (of-size (in-reach (two-in-one (window 2 4 heard) (window 0 2 own)))))
(op answering-head ('who 'how m) here
  (let heard (written-out (eval '(just-played ,who 1) here) here))
  (let own (written-out (eval (handed how '(quote ,(written-out heard here))) here) here))
  (of-size (in-reach (two-in-one (window 0 2 own) (window 2 4 (written-out m here))))))
(op answering-both ('who 'how m) here
  (let heard (written-out (eval '(just-played ,who 1) here) here))
  (let own (written-out (eval (handed how '(quote ,(two-in-one (window 2 4 heard) (window 0 2 (written-out m here))))) here) here))
  (of-size (in-reach own)))
";
fn main() {
    const CHANGES: &[&str] = &["(moved 1)", "(moved -1)", "(moved 2)", "(moved -2)", "(mirrored)", "(turned-round)", "(retrograde)", "(inverted)", "(lifted 1)", "(lifted -1)", "(crowned)", "(climbing 1)", "(fuller)"];
    for (mode, word, many) in [("tail, one rule", "answering-tail", 1usize), ("head, one rule", "answering-head", 1), ("both, one rule", "answering-both", 1), ("tail, two by turns", "answering-tail", 2), ("head, two by turns", "answering-head", 2), ("both, two by turns", "answering-both", 2), ("both, three by turns", "answering-both", 3)] {
        let mut why: BTreeMap<&str, usize> = BTreeMap::new();
        let (mut alive, mut ends, mut slow, mut shown) = (0, BTreeSet::new(), 0u128, 0);
        for seed in 0..200u64 {
            let mut d = Dice(seed * 7919 + 17);
            for _ in 0..5 { d.roll(2); }
            let rules: Vec<Vec<&str>> = (0..3).map(|_| {
                let mut own: Vec<&str> = Vec::new();
                while own.len() < many { let r = CHANGES[d.roll(CHANGES.len())]; if !own.contains(&r) { own.push(r); } }
                own
            }).collect();
            let first: Vec<&str> = (0..3).map(|_| TUNES[d.roll(TUNES.len())]).collect();
            let mut page = format!("(use \"rewriting\") {WORDS} (phrase p-lead {}) (phrase p-upper {}) (phrase p-third {})\n(song t (bpm 120) (key d minor) (seed {seed}) (players (lead viola) (upper violin) (third cello))\n(section 1 full (lead (free p-lead)))", first[0], first[1], first[2]);
            for k in 1..48usize {
                let (me, heard) = (WHO[k % 3], WHO[(k + 2) % 3]);
                let own = rules[k % 3][(k / 3) % many];
                page += &format!("\n(rewrite p-{me} ({word} {heard} {own})) (section 1 full ({me} (free p-{me})))");
            }
            page += ")";
            let from = std::time::Instant::now();
            let p = match vau::piece_of("test", seed, page) { Ok(p) => p, Err(e) => {
                *why.entry("refused").or_default() += 1;
                if shown < 2 { println!("  REFUSED {mode} {seed}: {}", e.chars().take(200).collect::<String>()); shown += 1; }
                continue } };
            slow = slow.max(from.elapsed().as_millis());
            let said: Vec<String> = p.versions.iter().map(|v| v.text.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
            let all: Vec<Vec<(i64, f64)>> = said.iter().map(|s| notes(s)).collect();
            let distinct: BTreeSet<&String> = said.iter().collect();
            let late: BTreeSet<&String> = said.iter().rev().take(12).collect();
            let sizes = all.iter().map(Vec::len);
            let (few, much) = (sizes.clone().min().unwrap_or(0), sizes.max().unwrap_or(0));
            let ds = all.iter().flatten().map(|n| n.0);
            let span = ds.clone().max().unwrap_or(0) - ds.min().unwrap_or(0);
            let fault = if said.len() < 47 { Some("fewer edits") } else if few < 2 { Some("withers") } else if much > 14 { Some("swells") } else if span > 21 { Some("wanders off") } else if distinct.len() < 24 { Some("goes round") } else if late.len() < 8 { Some("gets stuck") } else { None };
            match fault {
                Some(f) => *why.entry(f).or_default() += 1,
                None => { alive += 1; }
            }
            ends.insert(said.iter().rev().take(6).cloned().collect::<Vec<_>>().join("|"));
            if seed < 3 { println!("  TALK {mode} {seed} {rules:?} {fault:?} distinct {} span {span} notes {few}..{much}: {}", distinct.len(), said.iter().take(9).cloned().collect::<Vec<_>>().join(" / ")); }
        }
        println!("MODE {mode}: alive {alive} of 200, {} endings, slowest {slow} ms, else {why:?}", ends.len());
    }
}
