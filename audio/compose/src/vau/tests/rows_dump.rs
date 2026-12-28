//! Scratch: every fact there is of every word a page can say, and of every row of the
//! catalogue, one a line; it fails so that it is printed.
use super::super::{breathe, chairs, play, turned};
use play::{Instrument, instrument, instruments};
use synth::instruments::node::{catalogue, levels};

#[test]
fn every_fact_of_every_row() {
    let rows = chairs::rows();
    for (k, w) in instruments().iter().enumerate() {
        let (i, chair) = instrument(w).unwrap();
        let r = &rows[k];
        assert_eq!(&r.name, w);
        let air = match i {
            Instrument::Brass(b) => breathe::lungs(b.name),
            Instrument::Sound(crate::pattern::tower::genre::Sound::Wood(b)) => breathe::lungs(b.name),
            _ => None,
        };
        let row = play::row_of(i);
        println!(
            "WORD | {k} | {w} | {chair:?} | {row} | {} | {} | {} | {:?} | {} | {} | {} | {:?} | {:?} | {:?} | {:?} | {:?} | {:?} | {:?} | {:?} | {} | {i:?}",
            r.kin, r.quick, r.many, r.reach, r.lasts, r.rings, r.clicks, r.kick,
            play::own_level(i), levels::of(row), levels::raised(row), levels::lifted(row), air,
            play::missing(i), play::bend_reach(i),
            turned::knobs(i).iter().map(|p| p.word).collect::<Vec<_>>().join(","),
        );
    }
    for (k, e) in catalogue().iter().enumerate() {
        println!(
            "ROW | {k} | {} | {} | {:?} | {:?} | {:?} | {:?} | {} | {}",
            e.name(), e.kind(), e.role(), levels::of(e.name()), levels::raised(e.name()), levels::lifted(e.name()), e.lasts(), e.rings()
        );
    }
    panic!("so that it is printed");
}
