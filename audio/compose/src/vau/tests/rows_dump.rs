//! Scratch: the facts as `dump.rs` prints them, asked of the book of rows.
use super::super::{chairs, play, turned};
use synth::instruments::node::catalogue;
use synth::instruments::node::sounds::{named, word_of};

#[test]
fn every_fact_of_every_row() {
    let rows = chairs::rows();
    let all = catalogue();
    let name = |is: &'static str| all.iter().map(|e| e.name()).find(|n| word_of(n) == is).map_or(is.replace('-', " "), str::to_owned);
    for (k, h) in play::everybody().iter().enumerate() {
        let (r, i, w, chair) = (&rows[k], h.instrument, h.row.word, h.chair);
        assert_eq!(r.name, w);
        println!(
            "WORD | {k} | {w} | {chair:?} | {} | {} | {} | {} | {:?} | {} | {} | {} | {:?} | {:?} | {:?} | {:?} | {:?} | {:?} | {:?} | {:?} | {} | {i:?}",
            name(h.row.is), r.kin, r.quick, r.many, r.reach, r.lasts, r.rings, r.clicks, r.kick,
            h.row.own_level(), Some(h.row.level), h.row.raised, h.row.lifted, h.row.lungs,
            if h.row.made_up { h.row.lacks[0] } else { 0.0 }, play::bend_reach(i),
            turned::knobs(i).iter().map(|p| p.word).collect::<Vec<_>>().join(","),
        );
    }
    for (k, e) in all.iter().enumerate() {
        let r = named(e.name());
        println!(
            "ROW | {k} | {} | {} | {:?} | {:?} | {:?} | {:?} | {} | {}",
            e.name(), e.kind(), e.role(), r.map(|r| r.level), r.map_or(0.0, |r| r.raised), r.map_or(0.0, |r| r.lifted), e.lasts(), e.rings()
        );
    }
    panic!("so that it is printed");
}
