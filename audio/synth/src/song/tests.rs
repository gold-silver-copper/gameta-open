//! Laws of time and of `build`.

use crate::song::*;
use std::sync::Arc;

use crate::test_support::b;

fn origin() -> (Beat, SongFrame) {
    (Beat::ZERO, SongFrame(0))
}

/// Exact rational frames of a hold-only map: (num, den), reduced.
fn exact(rate: i128, segs: &[(Beat, u32)], at: Beat) -> (i128, i128) {
    let gcd = |mut a: i128, mut b: i128| {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a.abs().max(1)
    };
    let (mut num, mut den) = (0i128, 1i128);
    for (i, &(s, mbpm)) in segs.iter().enumerate() {
        if s >= at {
            break;
        }
        let end = segs.get(i + 1).map_or(at, |n| n.0.min(at));
        let len = end.checked_sub(s).unwrap();
        // len beats at mbpm: len * 60000 * rate / mbpm frames.
        let (n, d) = (
            i128::from(len.num()) * 60_000 * rate,
            i128::from(len.den()) * i128::from(mbpm),
        );
        (num, den) = (num * d + n * den, den * d);
        let g = gcd(num, den);
        (num, den) = (num / g, den / g);
    }
    (num, den)
}

#[test]
fn holds_are_exact_and_rounded_once_from_the_absolute_beat() {
    let segs = [
        (Beat::ZERO, 120_000),
        (b(13, 3), 97_500),
        (b(29, 4), 133_333),
        (Beat::whole(11), 61_007),
    ];
    let tempos: Vec<(Beat, Tempo)> = segs
        .iter()
        .map(|&(s, m)| (s, Tempo::hold(m).unwrap()))
        .collect();
    let map = TempoMap::anchored(44_100, origin(), &tempos).unwrap();
    for k in 0..=24 * 20 {
        let at = b(k, 24);
        let (n, d) = exact(44_100, &segs, at);
        let rounded = (2 * n + d).div_euclid(2 * d);
        assert_eq!(i128::from(map.frame(at).unwrap().0), rounded, "beat {k}/24");
    }
}

/// The reference: Simpson's rule on 2^16 panels of `rate * 60000 / tempo(x)`.
fn ramp_reference(rate: f64, t0: f64, t1: f64, len: f64, x: f64) -> f64 {
    let f = |u: f64| rate * 60_000.0 / (t0 + (t1 - t0) * u / len);
    let n = 1 << 16;
    let h = x / f64::from(n);
    let mut sum = f(0.0) + f(x);
    for i in 1..n {
        sum += f(h * f64::from(i)) * if i % 2 == 1 { 4.0 } else { 2.0 };
    }
    sum * h / 3.0
}

#[test]
fn a_ramp_is_within_one_frame_of_an_independent_reference_and_does_not_accumulate() {
    let rate = 48_000u32;
    let ramps = [
        (120_000u32, 180_000u32, b(8, 1)),
        (180_000, 60_000, b(3, 1)),
        (90_000, 91_000, b(1, 7)),
    ];
    for (t0, t1, len) in ramps {
        let map = TempoMap::anchored(
            rate,
            origin(),
            &[
                (Beat::ZERO, Tempo::ramp(t0, t1).unwrap()),
                (len, Tempo::hold(t1).unwrap()),
            ],
        )
        .unwrap();
        for k in 0..=64 {
            let x = len.checked_mul(b(k, 64)).unwrap();
            let want = ramp_reference(
                f64::from(rate),
                f64::from(t0),
                f64::from(t1),
                len.to_f64(),
                x.to_f64(),
            );
            let got = map.frame(x).unwrap().0 as f64;
            assert!(
                (got - want).abs() <= 1.0,
                "ramp {t0}->{t1} at {k}/64: {got} vs {want}"
            );
        }
    }
    // 24 chained ramps: the end is rounded once, so it stays within a frame of the summed reference.
    let mut segs = Vec::new();
    let mut want = 0.0;
    for i in 0..24u32 {
        let (t0, t1) = (100_000 + 3_331 * i, 100_000 + 3_331 * (i + 1));
        segs.push((b(i64::from(i) * 5, 3), Tempo::ramp(t0, t1).unwrap()));
        want += ramp_reference(
            f64::from(rate),
            f64::from(t0),
            f64::from(t1),
            5.0 / 3.0,
            5.0 / 3.0,
        );
    }
    segs.push((b(24 * 5, 3), Tempo::hold(179_944).unwrap()));
    let map = TempoMap::anchored(rate, origin(), &segs).unwrap();
    let got = map.frame(b(40, 1)).unwrap().0 as f64;
    assert!((got - want).abs() <= 1.0, "{got} vs {want}");
}

#[test]
fn a_septuplet_is_exactly_even_in_musical_time() {
    let seventh = Beat::parts::<7>(1);
    let mut at = Beat::ZERO;
    let map = TempoMap::anchored(
        48_000,
        origin(),
        &[(Beat::ZERO, Tempo::hold(120_000).unwrap())],
    )
    .unwrap();
    for k in 0..7 {
        let next = at.checked_add(seventh).unwrap();
        assert_eq!(next.checked_sub(at).unwrap(), seventh);
        assert_eq!(at, b(k, 7));
        // 24,000 frames a beat: k/7 of it, rounded once.
        assert_eq!(map.frame(at).unwrap().0, (k as u64 * 24_000 * 2 + 7) / 14);
        at = next;
    }
    assert_eq!(at, Beat::whole(1));
    assert_eq!(map.frame(at).unwrap().0, 24_000);
}

#[test]
fn time_arithmetic_is_refused_never_saturated() {
    let big = Beat::whole(i64::MAX);
    assert_eq!(big.checked_add(Beat::whole(1)), Err(TimeError::Overflow));
    assert_eq!(big.checked_mul(Beat::whole(2)), Err(TimeError::Overflow));
    assert_eq!(
        Beat::whole(i64::MIN).checked_sub(Beat::whole(1)),
        Err(TimeError::Overflow)
    );
    assert_eq!(
        b(1, 65_537).checked_add(b(1, 65_539)),
        Err(TimeError::Overflow)
    );
    assert_eq!(b(1, 7).checked_add(b(1, 48)), Ok(b(55, 336)));
    assert_eq!(Beat::ratio(1, 0), Err(TimeError::ZeroDenominator));
    assert_eq!(b(6, 8), Beat::parts::<4>(3));
    // Parts of a beat are total, and the fraction they say, to the ends.
    for n in [i64::MIN, -4, 0, 3, 513, i64::MAX] {
        assert_eq!(Ok(Beat::parts::<4>(n)), Beat::ratio(n, 4), "{n} sixteenths");
        assert_eq!(Ok(Beat::parts::<512>(n)), Beat::ratio(n, 512), "{n} ticks");
        assert_eq!(Ok(Beat::parts::<3>(n)), Beat::ratio(n, 3), "{n} triplets");
    }
    let map = TempoMap::anchored(
        48_000,
        (b(1, 1), SongFrame(10)),
        &[(b(1, 1), Tempo::hold(1).unwrap())],
    )
    .unwrap();
    assert_eq!(map.frame(Beat::ZERO), Err(TimeError::BeforeOrigin));
    assert_eq!(
        map.frame(Beat::whole(i64::MAX / 4)),
        Err(TimeError::FrameOverflow)
    );
    assert_eq!(
        EngineFrame(u64::MAX).checked_add(1),
        Err(TimeError::FrameOverflow)
    );
    assert_eq!(
        SongFrame(HORIZON - 2).checked_add(1),
        Ok(SongFrame(HORIZON - 1))
    );
    assert_eq!(
        SongFrame(HORIZON - 1).checked_add(1),
        Err(TimeError::FrameOverflow)
    );
    let ramp_last = [(Beat::ZERO, Tempo::ramp(1, 2).unwrap())];
    assert_eq!(
        TempoMap::anchored(48_000, origin(), &ramp_last),
        Err(TimeError::BadMap)
    );
    let unsorted = [
        (Beat::ZERO, Tempo::hold(1).unwrap()),
        (Beat::ZERO, Tempo::hold(2).unwrap()),
    ];
    assert_eq!(
        TempoMap::anchored(48_000, origin(), &unsorted),
        Err(TimeError::BadMap)
    );
}

#[derive(Debug, Clone, PartialEq)]
struct Fx {
    tail: u32,
}
#[derive(Debug, PartialEq)]
struct FxHit(f32);
#[derive(Debug, PartialEq)]
struct Other;
struct Quiet;
impl Node for Quiet {
    fn reset(&mut self) {}
    fn run(&mut self, _: &mut Run<'_>) -> Activity {
        Activity::Dormant
    }
}
kind!(Fx {
    hit: FxHit,
    ports: {
        PITCH: Cents = Held(-1200.0, 1200.0, 0.0),
        LEVEL: Gain = Audio(0.0, 2.0, 1.0),
        STRIKE: Gain = Strike(0.0, 2.0, 1.0),
    },
    shape: |f| Shape { audio_in: 1, audio_out: 1, tail: f.tail, ..Shape::default() },
    make: |_, _| Quiet,
    playable: |h| h.0.is_finite(),
});
kind!(Other {
    hit: (),
    ports: { OTHER_LEVEL: Hz = Audio(0.0, 2.0, 1.0) },
    shape: |_| Shape { audio_out: 1, ..Shape::default() },
    make: |_, _| Quiet,
    playable: |_| true,
});

/// A song with two chained nodes and one note; `edit` breaks it one way.
fn try_build(
    edit: impl FnOnce(&mut SongBuilder, NodeRef<Fx>, NodeRef<Fx>),
) -> Result<Song, BuildError> {
    let map = TempoMap::anchored(
        48_000,
        origin(),
        &[(Beat::ZERO, Tempo::hold(120_000).unwrap())],
    )
    .unwrap();
    let mut s = SongBuilder::new(map);
    let a = s.add_as(NodeId(1), Fx { tail: 4_800 });
    let z = s.add_as(NodeId(2), Fx { tail: 0 });
    s.audio(a, 0, z, 0);
    s.output(z, 0, 0);
    s.note(
        a,
        Note::new(Beat::ZERO, Beat::whole(1), FxHit(1.0)).id(NoteId(1)),
    );
    edit(&mut s, a, z);
    s.build()
}

#[test]
fn build_refuses_what_rustc_cannot_see_and_counts_capacities() {
    let song = try_build(|s, a, _| {
        s.note(
            a,
            Note::new(b(25, 24), Beat::whole(1), FxHit(1.0)).id(NoteId(2)),
        );
        s.bind(
            a,
            Fx::LEVEL,
            Curve::new([(Beat::ZERO, 0.5), (Beat::whole(2), 1.5)]),
        );
    })
    .unwrap();
    // The second note starts 1,000 frames after the first ends, inside its 4,800-frame tail.
    assert_eq!(song.pools().first(), Some(&2));
    let order: Vec<Vec<u32>> = song
        .graph()
        .groups
        .iter()
        .map(|g| g.order.clone())
        .collect();
    assert_eq!(order, [[0], [1]]);
    assert!(song.caps().held == 1 && song.caps().window >= 1);

    let curve = |c: Vec<(Beat, f32)>| {
        move |s: &mut SongBuilder, a: NodeRef<Fx>, _: NodeRef<Fx>| {
            s.bind(a, Fx::LEVEL, Curve::new(c))
        }
    };
    // (A refusal names the port, and the point refused where one is: its
    // beat and its value, so a song made by a program can say which.)
    let bad = |point: Option<(Beat, f32)>| {
        Some(BuildError::BadCurve {
            node: NodeId(1),
            port: 1,
            name: "LEVEL",
            at: point.map(|p| p.0),
            value: point.map(|p| p.1.to_bits()),
        })
    };
    assert_eq!(
        try_build(curve(vec![(Beat::whole(1), 1.0), (Beat::ZERO, 1.0)])).err(),
        bad(Some((Beat::ZERO, 1.0)))
    );
    assert_eq!(
        try_build(curve(vec![(Beat::ZERO, f32::NAN)])).err(),
        bad(Some((Beat::ZERO, f32::NAN)))
    );
    assert_eq!(
        try_build(curve(vec![(Beat::ZERO, 0.5), (Beat::whole(3), 3.0)])).err(),
        bad(Some((Beat::whole(3), 3.0)))
    );
    assert_eq!(try_build(curve(vec![])).err(), bad(None));
    // A note-scope port takes a binding: every note's, where a note's own
    // curve is not.
    let every_note = |s: &mut SongBuilder, a: NodeRef<Fx>, _: NodeRef<Fx>| {
        s.bind(a, Fx::PITCH, Curve::constant(0.0))
    };
    assert!(try_build(every_note).is_ok());
    // A port read only at a note's strike takes a setting (a constant), and
    // refuses, in words, a source that moves: it could move nothing.
    let set = |s: &mut SongBuilder, a: NodeRef<Fx>, _: NodeRef<Fx>| {
        s.bind(a, Fx::STRIKE, Curve::constant(0.5))
    };
    assert!(try_build(set).is_ok());
    let moving = |s: &mut SongBuilder, a: NodeRef<Fx>, _: NodeRef<Fx>| {
        let ride = Curve::new([(Beat::ZERO, 0.5), (Beat::whole(1), 1.5)]);
        s.bind(a, Fx::STRIKE, ride)
    };
    assert_eq!(
        try_build(moving).err(),
        Some(BuildError::ReadAtStrike {
            node: NodeId(1),
            port: 2,
            name: "STRIKE",
        })
    );
    let past_note = |s: &mut SongBuilder, a: NodeRef<Fx>, _: NodeRef<Fx>| {
        let c = Curve::new([(Beat::ZERO, 0.0), (Beat::whole(2), 100.0)]);
        s.note(
            a,
            Note::new(Beat::ZERO, Beat::whole(1), FxHit(1.0))
                .id(NoteId(9))
                .curve(Fx::PITCH, c),
        );
    };
    assert!(matches!(
        try_build(past_note).err(),
        Some(BuildError::BadCurve {
            node: NodeId(1),
            port: 0,
            ..
        })
    ));

    let dup_node = |s: &mut SongBuilder, _: NodeRef<Fx>, _: NodeRef<Fx>| {
        s.add_as(NodeId(2), Other);
    };
    assert_eq!(
        try_build(dup_node).err(),
        Some(BuildError::DuplicateNode(NodeId(2)))
    );
    let dup_note = |s: &mut SongBuilder, a: NodeRef<Fx>, _: NodeRef<Fx>| {
        s.note(a, Note::new(Beat::ZERO, b(1, 4), FxHit(1.0)).id(NoteId(1)))
    };
    assert_eq!(
        try_build(dup_note).err(),
        Some(BuildError::DuplicateNote(NoteId(1)))
    );
    let unplayable = |s: &mut SongBuilder, a: NodeRef<Fx>, _: NodeRef<Fx>| {
        s.note(
            a,
            Note::new(Beat::ZERO, b(1, 4), FxHit(f32::NAN)).id(NoteId(3)),
        )
    };
    assert_eq!(
        try_build(unplayable).err(),
        Some(BuildError::Unplayable(NoteId(3)))
    );
    let empty = |s: &mut SongBuilder, a: NodeRef<Fx>, _: NodeRef<Fx>| {
        s.note(
            a,
            Note::new(Beat::ZERO, Beat::ZERO, FxHit(1.0)).id(NoteId(3)),
        )
    };
    assert_eq!(
        try_build(empty).err(),
        Some(BuildError::EmptyNote(NoteId(3)))
    );
    let loud = |s: &mut SongBuilder, a: NodeRef<Fx>, _: NodeRef<Fx>| {
        s.note(
            a,
            Note::new(Beat::ZERO, b(1, 4), FxHit(1.0))
                .id(NoteId(3))
                .velocity(f32::NAN),
        )
    };
    assert_eq!(
        try_build(loud).err(),
        Some(BuildError::BadVelocity(NoteId(3)))
    );
    let far = |s: &mut SongBuilder, a: NodeRef<Fx>, _: NodeRef<Fx>| {
        s.note(
            a,
            Note::new(Beat::whole(i64::MAX / 2), b(1, 4), FxHit(1.0)).id(NoteId(3)),
        )
    };
    assert_eq!(
        try_build(far).err(),
        Some(BuildError::Time(TimeError::FrameOverflow))
    );

    let dangling = |s: &mut SongBuilder, a: NodeRef<Fx>, _: NodeRef<Fx>| {
        let map =
            TempoMap::anchored(48_000, origin(), &[(Beat::ZERO, Tempo::hold(1).unwrap())]).unwrap();
        let elsewhere = SongBuilder::new(map).add_as(NodeId(7), Fx { tail: 0 });
        s.audio(a, 0, elsewhere, 0);
    };
    assert_eq!(
        try_build(dangling).err(),
        Some(BuildError::UnknownNode(NodeId(7)))
    );
    let no_input = |s: &mut SongBuilder, a: NodeRef<Fx>, z: NodeRef<Fx>| s.audio(a, 0, z, 1);
    assert_eq!(
        try_build(no_input).err(),
        Some(BuildError::BadEdge(NodeId(2)))
    );
    let cycle = |s: &mut SongBuilder, a: NodeRef<Fx>, z: NodeRef<Fx>| s.audio(z, 0, a, 0);
    assert_eq!(try_build(cycle).err(), Some(BuildError::Cycle));

    let empty_loop = |s: &mut SongBuilder, _: NodeRef<Fx>, _: NodeRef<Fx>| {
        s.looped(Beat::whole(1), Beat::whole(1), Turn::Hold)
    };
    assert_eq!(try_build(empty_loop).err(), Some(BuildError::BadLoop));
    // One frame long, under a note of a beat and a tail of 4,800 frames: no bounded unrolling.
    let tiny_loop = |s: &mut SongBuilder, _: NodeRef<Fx>, _: NodeRef<Fx>| {
        s.looped(Beat::ZERO, b(1, 24_000), Turn::Hold)
    };
    assert_eq!(try_build(tiny_loop).err(), Some(BuildError::BadLoop));

    // A curve of steps is its points: each value held up to its step's
    // beat, then a ramp over the edge (starting there, or ending there); a
    // step to the value held is none; an edge shorter than a frame is a
    // frame, never pulled before its beat; a grid is its steps. Steps closer
    // than the edge, two values at one beat, or an edge of nothing are
    // refused; a step past what the map holds is refused for its time.
    let bound = |curve: Curve<Gain>| {
        let song = try_build(|s, a, _| s.bind(a, Fx::LEVEL, curve)).unwrap();
        format!("{:?}", song.binds()[0][1])
    };
    let edge = Edge::After(b(1, 512));
    let steps = [
        (Beat::ZERO, 0.5),
        (b(1, 4), 0.5),
        (Beat::whole(1), 1.5),
        (b(5, 4), 0.5),
    ];
    let points = Curve::new([
        (Beat::ZERO, 0.5),
        (Beat::whole(1), 0.5),
        (b(513, 512), 1.5),
        (b(5, 4), 1.5),
        (b(641, 512), 0.5),
    ]);
    assert_eq!(bound(Curve::steps(edge, steps)), bound(points));
    let grid = Curve::grid(b(1, 4), edge, [0.5, 0.5, 0.5, 0.5, 1.5, 0.5]);
    let written = [(Beat::ZERO, 0.5), (Beat::whole(1), 1.5), (b(5, 4), 0.5)];
    assert_eq!(bound(grid), bound(Curve::steps(edge, written)));
    let tiny = Curve::steps(
        Edge::After(b(1, 100_000)),
        [(Beat::ZERO, 0.5), (Beat::whole(1), 1.5)],
    );
    let one = Curve::new([
        (Beat::ZERO, 0.5),
        (Beat::whole(1), 0.5),
        (b(24_001, 24_000), 1.5),
    ]);
    assert_eq!(bound(tiny), bound(one), "a frame long, from its beat");
    let before = Curve::steps(
        Edge::Before(b(1, 4)),
        [(Beat::ZERO, 0.5), (Beat::whole(1), 1.5)],
    );
    let ends = Curve::new([(Beat::ZERO, 0.5), (b(3, 4), 0.5), (Beat::whole(1), 1.5)]);
    assert_eq!(bound(before), bound(ends), "a ramp ending on its beat");
    let bad = |e: Option<BuildError>| {
        matches!(
            e,
            Some(BuildError::BadCurve {
                node: NodeId(1),
                port: 1,
                ..
            })
        )
    };
    let close = [
        (Beat::ZERO, 0.5),
        (Beat::whole(1), 1.5),
        (b(1_025, 1_024), 0.5),
    ];
    let too_close = |s: &mut SongBuilder, a: NodeRef<Fx>, _: NodeRef<Fx>| {
        s.bind(a, Fx::LEVEL, Curve::steps(edge, close))
    };
    assert!(bad(try_build(too_close).err()));
    let no_edge = |s: &mut SongBuilder, a: NodeRef<Fx>, _: NodeRef<Fx>| {
        s.bind(a, Fx::LEVEL, Curve::steps(Edge::After(Beat::ZERO), steps))
    };
    assert!(bad(try_build(no_edge).err()));
    let twice = |s: &mut SongBuilder, a: NodeRef<Fx>, _: NodeRef<Fx>| {
        s.bind(
            a,
            Fx::LEVEL,
            Curve::steps(edge, [(Beat::ZERO, 0.5), (Beat::ZERO, 1.5)]),
        )
    };
    assert!(bad(try_build(twice).err()));
    let far = |s: &mut SongBuilder, a: NodeRef<Fx>, _: NodeRef<Fx>| {
        let steps = [(Beat::ZERO, 0.5), (Beat::whole(i64::MAX), 1.5)];
        s.bind(a, Fx::LEVEL, Curve::steps(edge, steps))
    };
    assert!(
        matches!(try_build(far).err(), Some(BuildError::Time(_))),
        "a step past the map, for its time"
    );
    // A grid whose beats run past what a beat holds is refused for its time
    // (none of its states dropped), as its steps are: here two states'
    // beats (and their edges) are ones a beat can hold, inside the map (some
    // 10^9 beats in), and the third's is past what a beat can hold.
    let far_grid = |s: &mut SongBuilder, a: NodeRef<Fx>, _: NodeRef<Fx>| {
        let step = Beat::ratio(1 << 62, 4_294_967_291).unwrap();
        let edge = Edge::After(Beat::whole(1));
        s.bind(a, Fx::LEVEL, Curve::grid(step, edge, [0.5, 1.5, 0.5]))
    };
    assert!(
        matches!(try_build(far_grid).err(), Some(BuildError::Time(_))),
        "a grid past the map, for its time"
    );
    // Steps inside a composed source are steps: checked before anything
    // folds them (two values at one beat, all alike, are still refused).
    let composed = |s: &mut SongBuilder, a: NodeRef<Fx>, _: NodeRef<Fx>| {
        let alike = Curve::steps(edge, [(Beat::ZERO, 0.5), (Beat::ZERO, 0.5)]);
        let sum = Source::from(alike) + Source::from(Curve::constant(0.25));
        s.bind(a, Fx::LEVEL, sum)
    };
    assert!(
        try_build(composed).is_err(),
        "steps folded before they were checked"
    );
    let out_of_order = |s: &mut SongBuilder, a: NodeRef<Fx>, _: NodeRef<Fx>| {
        let alike = Curve::new([(Beat::whole(1), 0.5), (Beat::ZERO, 0.5)]);
        let sum = Source::from(alike) + Source::from(Curve::constant(0.25));
        s.bind(a, Fx::LEVEL, sum)
    };
    assert!(
        try_build(out_of_order).is_err(),
        "points folded before they were checked"
    );
}

// Round 1 review leads: each test failed at 5658746e5.

fn hold_map(rate: u32, segs: &[(Beat, u32)]) -> Result<TempoMap, TimeError> {
    let t: Vec<(Beat, Tempo)> = segs
        .iter()
        .map(|&(s, m)| (s, Tempo::hold(m).unwrap()))
        .collect();
    TempoMap::anchored(rate, (segs[0].0, SongFrame(0)), &t)
}

#[test]
fn c5_holds_are_exact_across_segments_on_half_frames() {
    // Three segments at one tempo: beat 1 + 1/48000 is exactly 24,000.5 frames; half up is 24,001.
    let three = hold_map(
        48_000,
        &[
            (Beat::ZERO, 120_000),
            (b(1, 7), 120_000),
            (b(2, 7), 120_000),
        ],
    )
    .unwrap();
    assert_eq!(three.frame(b(48_001, 48_000)).unwrap(), SongFrame(24_001));
}

#[test]
fn c5_a_single_hold_rounds_once() {
    // 120.001 bpm: find a beat whose exact frame lies just under a half and check it rounds down.
    let map = hold_map(48_000, &[(Beat::ZERO, 120_001)]).unwrap();
    let (num, den) = (2_880_000_000i128, 120_001i128 * 100_001); // frames of p/100001 beats = p*num/den
    let half = (den - 1) / 2; // remainder just under den/2
    // p = half / num (mod den), by the extended Euclidean algorithm.
    let (mut r0, mut r1, mut s0, mut s1) = (den, num % den, 0i128, 1i128);
    while r1 != 0 {
        let q = r0 / r1;
        (r0, r1, s0, s1) = (r1, r0 - q * r1, s1, s0 - q * s1);
    }
    let p = (half % den * s0.rem_euclid(den)) % den;
    assert_eq!((p * num) % den, half);
    let exact_floor = (p * num) / den;
    let got = map
        .frame(Beat::ratio(p as i64, 100_001).unwrap())
        .unwrap()
        .0 as i128;
    assert_eq!(got, exact_floor, "beat {p}/100001");
}

#[test]
fn c5_96k_does_not_overflow_early() {
    let map = hold_map(96_000, &[(Beat::ZERO, 120_000)]).unwrap();
    assert!(map.frame(Beat::ratio(i64::MAX, u32::MAX).unwrap()).is_ok());
}

#[test]
fn c4_checked_sub_at_i64_min() {
    assert_eq!(
        Beat::whole(i64::MIN).checked_sub(Beat::whole(i64::MIN)),
        Ok(Beat::ZERO)
    );
    assert_eq!(
        Beat::whole(-1).checked_sub(Beat::whole(i64::MIN)),
        Ok(Beat::whole(i64::MAX))
    );
}

fn fx_builder(origin: (Beat, SongFrame)) -> (SongBuilder, NodeRef<Fx>) {
    let map =
        TempoMap::anchored(48_000, origin, &[(origin.0, Tempo::hold(120_000).unwrap())]).unwrap();
    let mut s = SongBuilder::new(map);
    let a = s.add_as(NodeId(1), Fx { tail: 0 });
    s.output(a, 0, 0);
    (s, a)
}

#[test]
fn c3_a_constant_curve_builds_on_a_late_origin_and_negative_beats_on_a_pickup() {
    let (mut s, a) = fx_builder((Beat::whole(32), SongFrame(768_000)));
    s.bind(a, Fx::LEVEL, Curve::constant(0.5));
    assert!(s.build().is_ok(), "constant curve on a late origin");
    let (mut s, a) = fx_builder((Beat::whole(-4), SongFrame(0)));
    s.bind(a, Fx::LEVEL, Curve::new([(Beat::whole(-4), 0.5)]));
    assert!(s.build().is_ok(), "curve at a pickup beat");
}

#[test]
fn c7_two_curves_for_one_port_are_refused() {
    let (mut s, a) = fx_builder((Beat::ZERO, SongFrame(0)));
    let n = Note::new(Beat::ZERO, Beat::whole(1), FxHit(1.0))
        .id(NoteId(1))
        .curve(Fx::PITCH, Curve::constant(100.0))
        .curve(Fx::PITCH, Curve::constant(-100.0));
    s.note(a, n);
    assert!(s.build().is_err(), "two curves on one note port");
    let (mut s, a) = fx_builder((Beat::ZERO, SongFrame(0)));
    s.bind(a, Fx::LEVEL, Curve::constant(0.5));
    s.bind(a, Fx::LEVEL, Curve::constant(1.5));
    assert!(s.build().is_err(), "two bindings of one port");
}

#[test]
fn c6a_c8_frames_at_the_horizon_are_refused_and_counting_near_it_is_exact() {
    let hold = || [(Beat::ZERO, Tempo::hold(120_000).unwrap())];
    for origin in [u64::MAX - 100, i64::MAX as u64 + 100, HORIZON] {
        let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(origin)), &hold());
        assert_eq!(map.err(), Some(TimeError::FrameOverflow), "origin {origin}");
    }
    let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(HORIZON - 10)), &hold()).unwrap();
    assert_eq!(map.frame(Beat::whole(1)), Err(TimeError::FrameOverflow));
    // 10,000 frames below the horizon, a 50-frame looped note with a 4,800-frame tail
    // overlaps itself 97 times: counting near the top must not saturate.
    let (mut s, _) = fx_builder((Beat::ZERO, SongFrame(HORIZON - 10_000)));
    let a = s.add_as(NodeId(2), Fx { tail: 4_800 });
    s.note(
        a,
        Note::new(Beat::ZERO, b(1, 480), FxHit(1.0)).id(NoteId(1)),
    );
    s.looped(Beat::ZERO, b(1, 480), Turn::Hold);
    let song = s.build().unwrap();
    assert!(song.pools()[1] >= 97, "pool {}", song.pools()[1]);
}

#[test]
fn c6b_a_disjoint_or_restrike_loop_is_not_refused() {
    let (mut s, a) = fx_builder((Beat::ZERO, SongFrame(0)));
    s.note(
        a,
        Note::new(Beat::ZERO, Beat::whole(20), FxHit(1.0)).id(NoteId(1)),
    );
    s.note(
        a,
        Note::new(Beat::whole(21), b(1, 2400), FxHit(1.0)).id(NoteId(2)),
    );
    s.looped(
        Beat::whole(21),
        Beat::whole(21).checked_add(b(1, 240)).unwrap(),
        Turn::Hold,
    );
    assert!(
        s.build().is_ok(),
        "a 100-frame loop after a long intro note"
    );
    let (mut s, a) = fx_builder((Beat::ZERO, SongFrame(0)));
    s.note(
        a,
        Note::new(Beat::ZERO, Beat::whole(2), FxHit(1.0)).id(NoteId(1)),
    );
    s.looped(Beat::ZERO, b(1, 2400), Turn::Restrike);
    assert!(
        s.build().is_ok(),
        "a 10-frame restrike loop under a long note with no tail"
    );
}

#[test]
fn t3_a_table_over_the_limit_is_refused() {
    // 2^19 + 1 one-frame notes on one frame: their starts and ends in one
    // quantum are 2^20 + 2 events, more than any table may hold.
    let (mut s, a) = fx_builder((Beat::ZERO, SongFrame(0)));
    for i in 0..=(1u32 << 19) {
        let n = Note::new(Beat::ZERO, b(1, 24_000), FxHit(1.0)).id(NoteId(i));
        s.note(a, n);
    }
    assert_eq!(s.build().err(), Some(BuildError::Capacity));
}

#[test]
fn b2_a_handle_forged_for_another_kind_is_refused() {
    let map = || {
        TempoMap::anchored(
            48_000,
            origin(),
            &[(Beat::ZERO, Tempo::hold(120_000).unwrap())],
        )
        .unwrap()
    };
    let mut other = SongBuilder::new(map());
    let forged: NodeRef<Other> = other.add_as(NodeId(1), Other);
    let mut s = SongBuilder::new(map());
    let a = s.add_as(NodeId(1), Fx { tail: 0 });
    s.output(a, 0, 0);
    s.note(
        forged,
        Note::new(Beat::ZERO, Beat::whole(1), ()).id(NoteId(1)),
    );
    assert_eq!(s.build().err(), Some(BuildError::WrongKind(NodeId(1))));
    let mut s = SongBuilder::new(map());
    let a = s.add_as(NodeId(1), Fx { tail: 0 });
    s.output(a, 0, 0);
    s.bind(forged, Other::OTHER_LEVEL, Curve::constant(1.0));
    assert_eq!(s.build().err(), Some(BuildError::WrongKind(NodeId(1))));
}

#[test]
fn b2_a_port_key_forged_with_the_wrong_unit_is_refused() {
    let (mut s, a) = fx_builder((Beat::ZERO, SongFrame(0)));
    s.bind(
        a,
        Port::<Fx, Hz>::new(Fx::LEVEL.index()),
        Curve::<Hz>::constant(1.0),
    );
    assert!(matches!(
        s.build().err(),
        Some(BuildError::BadCurve {
            node: NodeId(1),
            port: 1,
            ..
        })
    ));
}

#[derive(Debug, PartialEq)]
struct Odd;
kind!(Odd {
    hit: (),
    ports: { ODD: Gain = Audio(2.0, 1.0, f32::NAN) },
    shape: |_| Shape { audio_out: 1, ..Shape::default() },
    make: |_, _| Quiet,
    playable: |_| true,
});

#[test]
fn b6_a_port_table_with_an_empty_range_or_nan_default_is_refused() {
    let map = TempoMap::anchored(
        48_000,
        origin(),
        &[(Beat::ZERO, Tempo::hold(120_000).unwrap())],
    )
    .unwrap();
    let mut s = SongBuilder::new(map);
    let o = s.add_as(NodeId(1), Odd);
    assert_eq!(Odd::ODD.index(), 0);
    s.output(o, 0, 0);
    assert_eq!(s.build().err(), Some(BuildError::BadShape(NodeId(1))));
}

// Round 2 review: each test failed at 5f04388b6.

#[test]
fn f9_rounding_a_frame_with_a_very_wide_denominator_does_not_overflow() {
    let segs = [
        (Beat::ZERO, Tempo::hold(2_147_483_647).unwrap()),
        (Beat::parts::<7>(1), Tempo::hold(2_147_483_641).unwrap()),
        (Beat::parts::<7>(2), Tempo::hold(2_147_483_629).unwrap()),
        (Beat::parts::<7>(3), Tempo::hold(2_147_483_623).unwrap()),
        (Beat::parts::<7>(4), Tempo::hold(120_000).unwrap()),
    ];
    let map = TempoMap::anchored(48_000, origin(), &segs).unwrap();
    // Four 1/7 beats at about 2.1 million bpm: 0.766 of a frame, rounded once to 1.
    assert_eq!(map.frame(Beat::parts::<7>(4)), Ok(SongFrame(1)));
}

/// A kind written by hand whose shape names a narrower port than its table.
#[derive(Debug, PartialEq)]
struct Hand;
const HAND_PORTS: &[PortSpec] = &[PortSpec {
    name: "V",
    unit: "Gain",
    scope: Scope::Node,
    read: Read::Always,
    rate: Rate::Audio,
    lo: 0.0,
    hi: 1.0,
    default: 0.0,
    dry_default: 0.0,
    roles: &[],
    word: "",
    says: "",
    least: 0.0,
    habit: "",
}];
const NARROW: &[PortSpec] = &[PortSpec {
    name: "V",
    unit: "Gain",
    scope: Scope::Node,
    read: Read::Always,
    rate: Rate::Audio,
    lo: 0.0,
    hi: 0.5,
    default: 0.0,
    dry_default: 0.0,
    roles: &[],
    word: "",
    says: "",
    least: 0.0,
    habit: "",
}];
impl Kind for Hand {
    type Hit = ();
    const PORTS: &'static [PortSpec] = HAND_PORTS;
    const MODS: &'static [ModSpec] = &[];
    fn shape(&self) -> Shape {
        Shape {
            audio_out: 1,
            ports: NARROW,
            ..Shape::default()
        }
    }
    fn make(&self, _: Prepare) -> Box<dyn Node> {
        Box::new(Quiet)
    }
    fn playable(_: &()) -> bool {
        true
    }
}

#[test]
fn f6_a_kind_has_one_port_table() {
    let map = TempoMap::anchored(
        48_000,
        origin(),
        &[(Beat::ZERO, Tempo::hold(120_000).unwrap())],
    )
    .unwrap();
    let mut s = SongBuilder::new(map);
    let h = s.add_as(NodeId(1), Hand);
    s.output(h, 0, 0);
    // 0.75 is in the kind's table (what `Host::inject` checks), so build takes it too.
    s.bind(h, Port::<Hand, Gain>::new(0), Curve::constant(0.75));
    let song = s.build().unwrap();
    assert_eq!(song.graph().nodes[0].shape.ports, HAND_PORTS);
}

// Slice 1b: graph power.

/// A node with latency `lat`, one input and output, a per-sample and a
/// block-rate port, and a modulation output.
#[derive(Debug, Clone, PartialEq)]
struct Box1 {
    lat: u32,
}
kind!(Box1 {
    hit: NoNotes,
    ports: {
        DEPTH: Ratio = Audio(0.0, 1.0, 0.5),
        SLOW: Ratio = Block(0.0, 1.0, 0.5),
        NOTE: Cents = Held(-100.0, 100.0, 0.0),
    },
    mods: { ENV: (0.0, 1.0) },
    shape: |b| Shape { audio_in: 1, audio_out: 1, latency: b.lat, ..Shape::default() },
    make: |_, _| Quiet,
    playable: |_| true,
});

fn plain() -> SongBuilder {
    let map = TempoMap::anchored(
        48_000,
        origin(),
        &[(Beat::ZERO, Tempo::hold(120_000).unwrap())],
    )
    .unwrap();
    SongBuilder::new(map)
}

#[test]
fn build_refuses_bad_modulation_delays_cycles_and_onsets() {
    let refused = |edit: &dyn Fn(&mut SongBuilder)| {
        let mut s = plain();
        edit(&mut s);
        s.build().err()
    };
    let bad = |port| move |e: Option<BuildError>| matches!(e, Some(BuildError::BadCurve { node: NodeId(2), port: p, .. }) if p == port);
    let source = |port| move |e: Option<BuildError>| matches!(e, Some(BuildError::BadSource { node: NodeId(2), port: p, .. }) if p == port);
    let pair = |s: &mut SongBuilder| {
        (
            s.add_as(NodeId(1), Box1 { lat: 0 }),
            s.add_as(NodeId(2), Box1 { lat: 0 }),
        )
    };
    // A modulation edge to a note-scope port, or to a port key forged with the wrong unit.
    assert!(bad(2)(refused(&|s| {
        let (a, z) = pair(s);
        s.modulate(a, Box1::ENV, z, Box1::NOTE, Map::onto(-10.0, 10.0));
    })));
    assert!(bad(0)(refused(&|s| {
        let (a, z) = pair(s);
        s.modulate(
            a,
            Box1::ENV,
            z,
            Port::<Box1, Hz>::new(0),
            Map::onto(0.0, 1.0),
        );
    })));
    // A mapping, an oscillator or a live word reaching outside the port's range.
    assert!(source(0)(refused(&|s| {
        let (a, z) = pair(s);
        s.modulate(a, Tap::Audio(0), z, Box1::DEPTH, Map::onto(0.0, 2.0));
    })));
    assert!(source(1)(refused(&|s| {
        let (_, z) = pair(s);
        s.bind(
            z,
            Box1::SLOW,
            Source::lfo(
                Lfo::new(Wave::Sine, [(Beat::ZERO, Beat::whole(1))]),
                Map::onto(-1.0, 1.0),
            ),
        );
    })));
    assert!(source(0)(refused(&|s| {
        let (_, z) = pair(s);
        s.bind(z, Box1::DEPTH, Source::live(0, Map::onto(0.0, f32::NAN)));
    })));
    // Oscillator periods that are empty, not increasing or not positive.
    for periods in [
        vec![],
        vec![
            (Beat::whole(1), Beat::whole(1)),
            (Beat::ZERO, Beat::whole(1)),
        ],
        vec![(Beat::ZERO, Beat::ZERO)],
    ] {
        assert!(source(0)(refused(&|s| {
            let (_, z) = pair(s);
            s.bind(
                z,
                Box1::DEPTH,
                Source::lfo(Lfo::new(Wave::Saw, periods.clone()), Map::onto(0.0, 1.0)),
            );
        })));
    }
    // A port driven by an edge and a source.
    assert!(bad(0)(refused(&|s| {
        let (a, z) = pair(s);
        s.modulate(a, Box1::ENV, z, Box1::DEPTH, Map::onto(0.0, 1.0));
        s.bind(z, Box1::DEPTH, Curve::constant(0.5));
    })));
    // A delay of zero frames.
    assert_eq!(
        refused(&|s| {
            s.add_as(NodeId(3), Delay { frames: 0 });
        }),
        Some(BuildError::BadDelay(NodeId(3)))
    );
    // A cycle with no delay, including one beside a delay in the same loop.
    assert_eq!(
        refused(&|s| {
            let (a, z) = pair(s);
            s.audio(a, 0, z, 0);
            s.audio(z, 0, a, 0);
        }),
        Some(BuildError::Cycle)
    );
    assert_eq!(
        refused(&|s| {
            let (a, z) = pair(s);
            let d = s.add_as(NodeId(3), Delay { frames: 8 });
            s.audio(a, 0, z, 0);
            s.modulate(z, Box1::ENV, a, Box1::DEPTH, Map::onto(0.0, 1.0));
            s.audio(z, 0, d, 0);
            s.audio(d, 0, a, 0);
        }),
        Some(BuildError::Cycle)
    );
    // An onset edge from a node that takes no notes.
    assert_eq!(
        refused(&|s| {
            let (a, _) = pair(s);
            let t = s.add_as(NodeId(3), Fx { tail: 0 });
            s.onsets(a, t, |_| true);
        }),
        Some(BuildError::NoNotes(NodeId(1)))
    );
    // The same edge twice.
    assert_eq!(
        refused(&|s| {
            let (a, z) = pair(s);
            s.audio(a, 0, z, 0);
            s.audio(a, 0, z, 0);
        }),
        Some(BuildError::BadEdge(NodeId(2)))
    );
}

#[test]
fn a_loop_through_a_delay_builds_as_one_group_sliced_by_its_shortest_delay() {
    let mut s = plain();
    let a = s.add_as(NodeId(1), Box1 { lat: 0 });
    let z = s.add_as(NodeId(2), Box1 { lat: 0 });
    let d1 = s.add_as(NodeId(3), Delay { frames: 40 });
    let d2 = s.add_as(NodeId(4), Delay { frames: 12 });
    let out = s.add_as(NodeId(5), Box1 { lat: 0 });
    s.audio(a, 0, z, 0);
    s.audio(z, 0, d1, 0);
    s.audio(d1, 0, a, 0);
    s.audio(z, 0, d2, 0);
    s.modulate(d2, Tap::Audio(0), a, Box1::DEPTH, Map::onto(0.0, 1.0));
    s.audio(z, 0, out, 0);
    s.output(out, 0, 0);
    let song = s.build().unwrap();
    let groups = &song.graph().groups;
    let cyclic: Vec<_> = groups.iter().filter(|g| !g.delays.is_empty()).collect();
    assert_eq!(cyclic.len(), 1);
    assert_eq!(cyclic[0].order.len(), 4);
    assert_eq!(cyclic[0].stride, 12);
    // Every edge not out of one of the loop's delays runs forward in the schedule.
    let mut pos = vec![0; song.graph().nodes.len()];
    let mut i = 0;
    for g in groups {
        for &v in &g.order {
            pos[v as usize] = i;
            i += 1;
        }
    }
    for (t, edges) in song.graph().ins.iter().enumerate() {
        for e in edges {
            let from_delay = song.graph().nodes[e.from as usize].delay.is_some();
            assert!(
                from_delay || pos[e.from as usize] < pos[t],
                "edge {} -> {t}",
                e.from
            );
        }
    }
}

#[test]
fn every_path_is_aligned_to_the_latest_and_the_song_reports_its_latency() {
    let mut s = plain();
    let src = s.add_as(NodeId(1), Box1 { lat: 0 });
    let slow = s.add_as(NodeId(2), Box1 { lat: 30 });
    let mid = s.add_as(NodeId(3), Box1 { lat: 5 });
    let sum = s.add_as(NodeId(4), Box1 { lat: 2 });
    s.audio(src, 0, slow, 0);
    s.audio(src, 0, mid, 0);
    s.audio(slow, 0, sum, 0);
    s.audio(mid, 0, sum, 0);
    s.modulate(src, Box1::ENV, sum, Box1::DEPTH, Map::onto(0.0, 1.0));
    s.output(sum, 0, 0);
    s.output(mid, 0, 1);
    let song = s.build().unwrap();
    // Paths to `sum`: slow 30, mid 5, the modulation 0: aligned to 30.
    let g = song.graph();
    let delays: Vec<(u32, u32)> = g.ins[3].iter().map(|e| (e.from, e.delay)).collect();
    assert_eq!(delays, [(0, 30), (1, 0), (2, 25)]);
    // To the output: sum at 32, mid at 5: mid waits 27.
    assert_eq!(song.latency(), 32);
    let master: Vec<(u32, u32)> = g.master.iter().map(|e| (e.from, e.delay)).collect();
    assert_eq!(master, [(3, 0), (2, 27)]);
}

#[test]
fn islands_are_chains_up_to_the_first_shared_node_in_schedule_order() {
    let mut s = plain();
    // Two tracks of two nodes each into a shared bus, and a loop.
    let ids: Vec<NodeRef<Box1>> = (1..=5)
        .map(|i| s.add_as(NodeId(i), Box1 { lat: 0 }))
        .collect();
    let (v1, i1, v2, i2, bus) = (ids[0], ids[1], ids[2], ids[3], ids[4]);
    s.audio(v1, 0, i1, 0);
    s.audio(v2, 0, i2, 0);
    s.audio(i1, 0, bus, 0);
    s.audio(i2, 0, bus, 0);
    let a = s.add_as(NodeId(6), Box1 { lat: 0 });
    let d = s.add_as(NodeId(7), Delay { frames: 16 });
    s.audio(bus, 0, a, 0);
    s.audio(a, 0, d, 0);
    s.audio(d, 0, a, 0);
    s.output(a, 0, 0);
    let song = s.build().unwrap();
    let g = song.graph();
    let islands: Vec<Vec<u32>> = g.islands.iter().map(|i| i.nodes.clone()).collect();
    assert_eq!(islands, [vec![0, 1], vec![2, 3], vec![4], vec![5, 6]]);
    // Every node is in exactly one island; consecutive nodes of an island are
    // joined by an edge; an edge between islands runs forward in island order.
    let mut seen = vec![0; g.nodes.len()];
    let mut island_of = vec![0; g.nodes.len()];
    for (i, island) in g.islands.iter().enumerate() {
        assert!(island.cost > 0);
        for &v in &island.nodes {
            seen[v as usize] += 1;
            island_of[v as usize] = i;
        }
    }
    assert!(seen.iter().all(|&c| c == 1));
    for (t, edges) in g.ins.iter().enumerate() {
        for e in edges {
            let (x, y) = (island_of[e.from as usize], island_of[t]);
            let from_delay = g.nodes[e.from as usize].delay.is_some();
            assert!(
                x <= y || from_delay,
                "edge {} -> {t} runs back across islands",
                e.from
            );
        }
    }
}

#[test]
fn an_edit_that_changes_only_notes_or_sources_shares_the_graph() {
    let mut s = plain();
    let a = s.add_as(NodeId(1), Fx { tail: 0 });
    let z = s.add_as(NodeId(2), Fx { tail: 0 });
    s.audio(a, 0, z, 0);
    s.output(z, 0, 0);
    s.note(
        a,
        Note::new(Beat::ZERO, Beat::whole(1), FxHit(1.0)).id(NoteId(1)),
    );
    s.bind(z, Fx::LEVEL, Curve::constant(0.5));
    let song = s.build().unwrap();
    let mut e = song.edit();
    e.remove_note(NoteId(1));
    e.note(
        a,
        Note::new(Beat::whole(1), Beat::whole(1), FxHit(2.0)).id(NoteId(2)),
    );
    e.unbind(z, Fx::LEVEL);
    e.bind(
        z,
        Fx::LEVEL,
        Source::lfo(
            Lfo::new(Wave::Square, [(Beat::ZERO, Beat::whole(1))]),
            Map::onto(0.0, 1.0),
        ),
    );
    let next = e.build().unwrap();
    assert!(Arc::ptr_eq(song.graph(), next.graph()));
    assert_eq!(next.lanes()[0].notes.len(), 1);
    assert_eq!(next.lanes()[0].notes[0].id, NoteId(2));
    // Unchanged, the source stays put; any node or edge change makes a new graph.
    assert!(Arc::ptr_eq(
        song.graph(),
        song.edit().build().unwrap().graph()
    ));
    let mut e = song.edit();
    e.audio(z, 0, a, 0);
    assert_eq!(e.build().err(), Some(BuildError::Cycle));
    let mut e = song.edit();
    e.add_as(NodeId(3), Other);
    assert!(!Arc::ptr_eq(song.graph(), e.build().unwrap().graph()));
    // An id the builder takes is past every one named or taken, in an edit
    // too: a node after nodes 1 and 2 is 3, a note after note 1 is 2, and
    // after a named note 9, 10. A named id a note already took is refused.
    let mut e = song.edit();
    assert_eq!(e.add(Other).id(), NodeId(3));
    let note = || Note::new(Beat::whole(2), Beat::whole(1), FxHit(1.0));
    e.note(a, note());
    e.note(a, note().id(NoteId(9)));
    e.note(a, note());
    let ids: Vec<NoteId> = (e.build().unwrap().lanes()[0].notes.iter())
        .map(|n| n.id)
        .collect();
    assert_eq!(ids, [NoteId(1), NoteId(2), NoteId(9), NoteId(10)]);
    let mut e = song.edit();
    e.note(a, note());
    e.note(a, note().id(NoteId(2)));
    assert_eq!(e.build().err(), Some(BuildError::DuplicateNote(NoteId(2))));
}

// Slice 1b review round 1: each test failed at 19288ed18.

/// A sine oscillator on `Box1::DEPTH` (0..1) of a song with this map; its value at song frame `f`.
fn osc_song(map: TempoMap, periods: Vec<(Beat, Beat)>) -> Result<Song, BuildError> {
    let mut s = SongBuilder::new(map);
    let a = s.add_as(NodeId(1), Box1 { lat: 0 });
    s.output(a, 0, 0);
    s.bind(
        a,
        Box1::DEPTH,
        Source::lfo(Lfo::new(Wave::Sine, periods), Map::onto(0.0, 1.0)),
    );
    s.build()
}

fn osc_at(song: &Song, f: u64) -> f32 {
    match &song.binds()[0][0] {
        resolved::Binding::Expr(e) => e.at(f, &[]) as f32,
        other => panic!("{other:?}"),
    }
}

#[test]
fn r1_b1_an_oscillator_near_the_horizon_keeps_its_frames() {
    let origin = HORIZON - 10_000;
    let map = TempoMap::anchored(
        48_000,
        (Beat::ZERO, SongFrame(origin)),
        &[(Beat::ZERO, Tempo::hold(120_000).unwrap())],
    )
    .unwrap();
    // A quarter-beat period: 6,000 frames.
    let song = osc_song(map, vec![(Beat::ZERO, Beat::parts::<4>(1))]).unwrap();
    let mut worst = 0.0f64;
    for f in origin..origin + 1_000 {
        let want = 0.5 + 0.5 * (std::f64::consts::TAU * (f - origin) as f64 / 6_000.0).sin();
        worst = worst.max((f64::from(osc_at(&song, f)) - want).abs());
    }
    assert!(worst < 1e-5, "worst {worst}");
}

#[test]
fn r1_b1_a_period_change_past_the_horizon_is_refused() {
    let map = TempoMap::anchored(
        48_000,
        origin(),
        &[(Beat::ZERO, Tempo::hold(120_000).unwrap())],
    )
    .unwrap();
    // The first whole beat whose frame is past the horizon (24,000 frames a beat).
    let far = Beat::whole((HORIZON / 24_000 + 1) as i64);
    let r = osc_song(
        map,
        vec![(Beat::ZERO, Beat::whole(1)), (far, Beat::whole(2))],
    );
    assert_eq!(r.err(), Some(BuildError::Time(TimeError::FrameOverflow)));
}

#[test]
fn r1_b2_a_first_period_far_in_the_past_does_not_jump_the_phase() {
    let map = TempoMap::anchored(
        48_000,
        origin(),
        &[(Beat::ZERO, Tempo::hold(120_000).unwrap())],
    )
    .unwrap();
    let periods = vec![
        (
            Beat::whole(-1_000_000_000_000_000_000),
            Beat::parts::<16>(1),
        ),
        (Beat::parts::<3>(1), Beat::whole(1)),
    ];
    let song = osc_song(map, periods).unwrap();
    // 16 cycles a beat: at most 2 pi * 16 / 24000 a frame.
    let step = (osc_at(&song, 8_000) - osc_at(&song, 7_999)).abs();
    assert!(
        f64::from(step) <= std::f64::consts::TAU / 1_500.0 * 1.01,
        "a jump of {step}"
    );
}

/// A node with more counted buffers than a buffer index can name.
#[derive(Debug, Clone, PartialEq)]
struct Huge;
kind!(Huge {
    hit: NoNotes,
    ports: {},
    shape: |_| Shape {
        audio_in: 65_535,
        audio_out: 2,
        ..Shape::default()
    },
    make: |_, _| Quiet,
    playable: |_| true,
});

#[test]
fn r1_b2_a_period_change_far_from_beat_zero_starts_at_its_exact_phase() {
    // 1,000/3 cycles a beat: at beat b = 150,000,000,000,001 the phase is
    // b * 1000 / 3 cycles, a third of a cycle past a whole one; in f64 that
    // fraction is lost.
    let map = TempoMap::anchored(
        48_000,
        origin(),
        &[(Beat::ZERO, Tempo::hold(120_000).unwrap())],
    )
    .unwrap();
    let b = 150_000_000_000_001i64;
    let period = Beat::ratio(3, 1_000).unwrap();
    let song = osc_song(map, vec![(Beat::ZERO, period), (Beat::whole(b), period)]).unwrap();
    let f = 24_000 * b as u64;
    for i in 0..4u64 {
        let phase = 1.0 / 3.0 + i as f64 * 1_000.0 / 3.0 / 24_000.0;
        let want = 0.5 + 0.5 * (std::f64::consts::TAU * phase).sin();
        let got = f64::from(osc_at(&song, f + i));
        assert!(
            (got - want).abs() < 1e-5,
            "frame {i} after: {got} != {want}"
        );
    }
}

#[test]
fn r1_b3_a_shape_whose_buffers_do_not_fit_an_index_is_refused() {
    let mut s = plain();
    let h = s.add_as(NodeId(1), Huge);
    s.output(h, 1, 0);
    assert_eq!(s.build().err(), Some(BuildError::BadShape(NodeId(1))));
}

#[test]
fn r1_a6_an_onset_edge_into_a_delay_is_refused() {
    let mut s = plain();
    let a = s.add_as(NodeId(1), Fx { tail: 0 });
    let d = s.add_as(NodeId(2), Delay { frames: 4 });
    s.output(a, 0, 0);
    s.onsets(a, d, |_| true);
    assert_eq!(s.build().err(), Some(BuildError::BadEdge(NodeId(2))));
}

#[test]
fn r1_c2_an_edit_removes_nodes_edges_sources_onsets_and_the_loop() {
    let mut s = plain();
    let a = s.add_as(NodeId(1), Fx { tail: 0 });
    let z = s.add_as(NodeId(2), Fx { tail: 0 });
    let b = s.add_as(NodeId(3), Box1 { lat: 0 });
    s.audio(a, 0, z, 0);
    s.audio(b, 0, z, 0);
    s.modulate(b, Box1::ENV, z, Fx::LEVEL, Map::onto(0.0, 1.0));
    s.output(z, 0, 0);
    s.output(b, 0, 1);
    s.onsets(a, z, |_| true);
    s.note(
        a,
        Note::new(Beat::ZERO, Beat::whole(1), FxHit(1.0)).id(NoteId(1)),
    );
    s.bind(b, Box1::DEPTH, Curve::constant(0.25));
    s.looped(Beat::ZERO, Beat::whole(4), Turn::Hold);
    let song = s.build().unwrap();
    // A node goes with its edges and sources; edges, onset edges and the loop go by name.
    let mut e = song.edit();
    e.remove_node(b);
    e.remove_onsets(a, z);
    e.remove_audio(a, 0, z, 0);
    e.unloop();
    let next = e.build().unwrap();
    let g = next.graph();
    let ids: Vec<NodeId> = g.nodes.iter().map(|n| n.id).collect();
    assert_eq!(ids, [NodeId(1), NodeId(2)]);
    assert!(g.ins.iter().all(|i| i.is_empty()));
    assert!(g.onsets.iter().all(|o| o.is_empty()));
    assert_eq!(g.master.len(), 1);
    assert!(next.looped().is_none());
    assert_eq!(next.lanes()[0].notes.len(), 1, "the kept node's note stays");
    // An output edge and a modulation edge alone.
    let mut e = song.edit();
    e.remove_output(b, 0, 1);
    e.remove_modulation(z, Fx::LEVEL);
    let next = e.build().unwrap();
    let g = next.graph();
    assert_eq!(g.master.len(), 1);
    assert!(
        g.ins[1]
            .iter()
            .all(|i| matches!(i.into, resolved::Target::Input(_)))
    );
    // A handle naming no node here is refused.
    let mut e = song.edit();
    e.remove_node(b);
    e.remove_node(b);
    assert_eq!(e.build().err(), Some(BuildError::UnknownNode(NodeId(3))));
    // A removal of what the song does not hold is refused: one rule for a
    // note, an edge and a source alike.
    for remove in [
        &(|e: &mut SongBuilder| e.remove_note(NoteId(77))) as &dyn Fn(&mut SongBuilder),
        &|e: &mut SongBuilder| e.remove_output(z, 0, 1),
        &|e: &mut SongBuilder| e.unbind(z, Fx::LEVEL),
    ] {
        let mut e = song.edit();
        remove(&mut e);
        assert_eq!(e.build().err(), Some(BuildError::NothingToRemove));
    }
}

#[test]
fn r1_d3_a_composed_source_folds_its_constants_and_its_range_is_checked() {
    let mut s = plain();
    let a = s.add_as(NodeId(1), Box1 { lat: 0 });
    s.output(a, 0, 0);
    let half = || Source::from(Curve::<Ratio>::constant(0.5));
    s.bind(a, Box1::DEPTH, half() * half());
    s.bind(a, Box1::SLOW, Curve::constant(0.25));
    let song = s.build().unwrap();
    assert_eq!(
        song.binds()[0][0],
        resolved::Binding::Expr(resolved::Expr::Const(0.25))
    );
    assert!(matches!(song.binds()[0][1], resolved::Binding::Curve(_)));
    // 0.75 plus an oscillator over 0..0.5 reaches 1.25, past the port's 1.
    let mut s = plain();
    let a = s.add_as(NodeId(1), Box1 { lat: 0 });
    s.output(a, 0, 0);
    let lfo = Lfo::new(Wave::Sine, [(Beat::ZERO, Beat::whole(1))]);
    s.bind(
        a,
        Box1::DEPTH,
        Source::from(Curve::constant(0.75)) + Source::lfo(lfo, Map::onto(0.0, 0.5)),
    );
    // (Refused naming the port and the value its source reaches.)
    assert_eq!(
        s.build().err(),
        Some(BuildError::BadSource {
            node: NodeId(1),
            port: 0,
            name: "DEPTH",
            value: Some(1.25f32.to_bits()),
        })
    );
}

#[test]
fn r1_f_a_twice_named_output_names_its_node_and_a_forged_unbind_is_refused() {
    let mut s = plain();
    let a = s.add_as(NodeId(4), Fx { tail: 0 });
    s.output(a, 0, 0);
    s.output(a, 0, 0);
    assert_eq!(s.build().err(), Some(BuildError::BadEdge(NodeId(4))));
    let forged: NodeRef<Box1> = plain().add_as(NodeId(9), Box1 { lat: 0 });
    let mut s = plain();
    let a = s.add_as(NodeId(4), Fx { tail: 0 });
    s.output(a, 0, 0);
    s.unbind(forged, Box1::DEPTH);
    assert_eq!(s.build().err(), Some(BuildError::UnknownNode(NodeId(9))));
}

#[test]
fn r1_f_sine_triangle_and_saw_start_at_the_middle_rising_and_a_square_high() {
    let waves = [
        (Wave::Sine, true),
        (Wave::Triangle, true),
        (Wave::Saw, true),
        (Wave::Square, false),
    ];
    for (wave, rises) in waves {
        let mut s = plain();
        let a = s.add_as(NodeId(1), Box1 { lat: 0 });
        s.output(a, 0, 0);
        let lfo = Lfo::new(wave, [(Beat::ZERO, Beat::whole(1))]);
        s.bind(a, Box1::DEPTH, Source::lfo(lfo, Map::onto(0.0, 1.0)));
        let song = s.build().unwrap();
        let f0 = origin().1.0;
        let (v0, v1) = (osc_at(&song, f0), osc_at(&song, f0 + 100));
        if rises {
            assert!(
                (v0 - 0.5).abs() < 1e-6 && v1 > v0,
                "{wave:?}: {v0} then {v1}"
            );
        } else {
            assert_eq!((v0, v1), (1.0, 1.0), "{wave:?}");
        }
    }
    // A phase offset moves where it starts (a sine three quarters on starts
    // at its low).
    let started = |lfo: Lfo| {
        let mut s = plain();
        let a = s.add_as(NodeId(1), Box1 { lat: 0 });
        s.output(a, 0, 0);
        s.bind(a, Box1::DEPTH, Source::lfo(lfo, Map::onto(0.0, 1.0)));
        s.build().unwrap()
    };
    let f0 = origin().1.0;
    let low = started(Lfo::new(Wave::Sine, [(Beat::ZERO, Beat::whole(1))]).phase(0.75));
    let (v0, v1) = (osc_at(&low, f0), osc_at(&low, f0 + 100));
    assert!(
        v0.abs() < 1e-6 && v1 > v0,
        "three quarters on: {v0} then {v1}"
    );
    // A restart starts it again at its offset where its rate changes: a
    // period of a beat changed to one of a third of a beat a quarter of a
    // beat in (an awkward place) is at its offset there, low; kept on, it is
    // a quarter cycle on, at its middle. A period stated again as it was is
    // no change: it goes on as if never restated.
    let quarter = Beat::ratio(1, 4).unwrap();
    let third = Beat::ratio(1, 3).unwrap();
    let changed = [(Beat::ZERO, Beat::whole(1)), (quarter, third)];
    let again = started(Lfo::new(Wave::Sine, changed).phase(0.75).restart());
    let on = started(Lfo::new(Wave::Sine, changed).phase(0.75));
    // (A quarter beat: 6 000 frames at 120 bpm.)
    let at = f0 + 6_000;
    assert!(
        osc_at(&again, at).abs() < 1e-6,
        "restarted: {}",
        osc_at(&again, at)
    );
    assert!(
        (osc_at(&on, at) - 0.5).abs() < 1e-6,
        "kept on: {}",
        osc_at(&on, at)
    );
    let half = Beat::ratio(1, 2).unwrap();
    let stated = [(Beat::ZERO, Beat::whole(1)), (half, Beat::whole(1))];
    let restated = started(Lfo::new(Wave::Sine, stated).phase(0.75).restart());
    let once = started(Lfo::new(Wave::Sine, [(Beat::ZERO, Beat::whole(1))]).phase(0.75));
    for f in [f0 + 11_999, f0 + 12_000, f0 + 12_001, f0 + 18_000] {
        assert_eq!(osc_at(&restated, f), osc_at(&once, f), "restated at {f}");
    }
    // An offset that is no number is refused.
    let mut s = plain();
    let a = s.add_as(NodeId(1), Box1 { lat: 0 });
    s.output(a, 0, 0);
    let lfo = Lfo::new(Wave::Sine, [(Beat::ZERO, Beat::whole(1))]).phase(f64::NAN);
    s.bind(a, Box1::DEPTH, Source::lfo(lfo, Map::onto(0.0, 1.0)));
    assert!(s.build().is_err(), "a phase that is no number");
}

#[test]
fn lfo_triggers_are_independent_of_changes_and_restatements() {
    // Half a cycle per beat up to -1/4, then one. A primitive of that rate:
    let turns = |t: f64| t.min(-0.25) * 0.5 + (t + 0.25).max(0.0);
    let periods = [
        (b(-3, 4), Beat::whole(2)),
        (b(-1, 2), Beat::whole(2)),
        (b(-1, 4), Beat::whole(1)),
        (Beat::ZERO, Beat::whole(1)),
    ];
    let free = Lfo::new(Wave::Sine, periods).phase(0.75);
    // Trigger before the map, on just one restatement, and between entries.
    let marked = free
        .clone()
        .retrigger(b(1, 8))
        .retrigger(b(-5, 4))
        .retrigger(b(-1, 2))
        .retrigger(b(1, 8));
    let cases: [(Lfo, &[f64]); 5] = [
        (free.clone(), &[]),
        (free.restart(), &[-0.25]),
        (marked.clone(), &[-1.25, -0.5, 0.125]),
        (marked.clone().restart(), &[-1.25, -0.5, -0.25, 0.125]),
        (
            marked.restart().retrigger(b(-1, 4)),
            &[-1.25, -0.5, -0.25, 0.125],
        ),
    ];
    for rate in [44_100, 48_000] {
        let start = Beat::whole(-1);
        let hold = Tempo::hold(120_000).unwrap();
        let ramp = Tempo::ramp(60_000, 120_000).unwrap();
        for first in [hold, ramp] {
            let map = TempoMap::anchored(
                rate,
                (start, SongFrame(0)),
                &[(start, first), (Beat::ZERO, hold)],
            )
            .unwrap();
            for (lfo, resets) in &cases {
                let osc = source::compile_osc(&map, lfo).unwrap();
                // Seek backwards through every frame, including fractional beat
                // boundaries on either side of beat zero.
                for f in (0..u64::from(rate)).rev() {
                    let seconds = f as f64 / f64::from(rate);
                    // The ramp starts at one beat/s and gains one beat/s per beat.
                    let t = if first == hold {
                        seconds * 2.0 - 1.0
                    } else if seconds < std::f64::consts::LN_2 {
                        seconds.exp_m1() - 1.0
                    } else {
                        2.0 * (seconds - std::f64::consts::LN_2)
                    };
                    let anchor = resets.iter().copied().rfind(|&at| at <= t).unwrap_or(0.0);
                    let expected = -(std::f64::consts::TAU * (turns(t) - turns(anchor))).cos();
                    assert!(
                        (osc.at(f) - expected).abs() < 1e-8,
                        "{first:?} {rate} {t} {resets:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_phase_rounded_up_to_one_does_not_move_a_square_edge() {
    // At 3/2 the phase is zero, but (.5 - .8) + .3 is -2^-54 and
    // (.5 - .7) + .2 is +2^-54. Either can flip a square one frame early
    // if the span isn't reduced before adding the offset.
    let map = TempoMap::anchored(
        2_000,
        origin(),
        &[
            (Beat::ZERO, Tempo::hold(179_999_999).unwrap()),
            (b(3, 2), Tempo::hold(1).unwrap()),
        ],
    )
    .unwrap();
    let lfo = Lfo::new(Wave::Square, [(Beat::ZERO, Beat::whole(1))]);
    // The tempo change falls 1/179999999 frame after frame 1; half a
    // cycle later is that same fraction of a frame after 60_000_001.
    for (at, offset) in [(b(4, 5), 0.3), (b(7, 10), 0.2)] {
        let marked = lfo.clone().retrigger(at).phase(offset);
        // The same edge after a rate change, with or without a coincident trigger.
        let changed = Lfo::new(
            Wave::Square,
            [(Beat::ZERO, Beat::whole(2)), (at, Beat::whole(1))],
        )
        .restart()
        .phase(offset);
        for clock in [
            marked.clone(),
            marked.restart(),
            changed.clone(),
            changed.retrigger(at),
        ] {
            let osc = source::compile_osc(&map, &clock).unwrap();
            assert!(osc.at(60_000_001) > 0.0 && osc.at(60_000_002) < 0.0);
        }
    }
    let near = source::compile_osc(&map, &lfo.phase(1.0 - f64::EPSILON / 2.0)).unwrap();
    assert!(near.at(0) < 0.0);
}

// Slice 1b review round 2: each test failed at f380e6cf7.

#[test]
fn r2_g3_a_span_whose_beat_difference_does_not_fit_still_counts() {
    // neon: changes at 1/100,000 and 100,000/99,999 (their difference has a
    // denominator past u32): the oscillator must stay continuous across the third.
    let map = TempoMap::anchored(
        48_000,
        origin(),
        &[(Beat::ZERO, Tempo::hold(120_000).unwrap())],
    )
    .unwrap();
    let periods = vec![
        (Beat::ZERO, Beat::whole(1)),
        (Beat::ratio(1, 100_000).unwrap(), Beat::whole(3)),
        (Beat::ratio(100_000, 99_999).unwrap(), Beat::whole(1)),
    ];
    let song = osc_song(map, periods).unwrap();
    let step = (osc_at(&song, 24_001) - osc_at(&song, 24_000)).abs();
    assert!(
        f64::from(step) <= std::f64::consts::TAU / 24_000.0 * 1.05,
        "a jump of {step}"
    );
    // muse: changes at 0, 1/65537 and 65541/131078, period 2/7 on the middle span.
    let map = TempoMap::anchored(
        48_000,
        origin(),
        &[(Beat::ZERO, Tempo::hold(120_000).unwrap())],
    )
    .unwrap();
    let (b1, b2) = (
        Beat::ratio(1, 65_537).unwrap(),
        Beat::ratio(65_541, 131_078).unwrap(),
    );
    let periods = vec![
        (Beat::ZERO, Beat::whole(1)),
        (b1, Beat::ratio(2, 7).unwrap()),
        (b2, Beat::whole(1)),
    ];
    let song = osc_song(map, periods).unwrap();
    // The exact phase at b2: b1 cycles at one a beat, then (b2 - b1) * 7/2.
    let phase = 1.0 / 65_537.0 + (65_541.0 / 131_078.0 - 1.0 / 65_537.0) * 3.5;
    let f = (65_541.0 / 131_078.0 * 24_000.0f64).ceil();
    let want =
        0.5 + 0.5 * (std::f64::consts::TAU * (phase + (f / 24_000.0 - 65_541.0 / 131_078.0))).sin();
    let got = f64::from(osc_at(&song, f as u64));
    assert!((got - want).abs() < 1e-4, "{got} != {want}");
}

#[test]
fn r2_g3_a_long_delta_inside_one_piece_keeps_every_frame() {
    // sol: a four-frame period (1/6000 beat) in one held piece, 2^54 frames in.
    let map = TempoMap::anchored(
        48_000,
        origin(),
        &[(Beat::ZERO, Tempo::hold(120_000).unwrap())],
    )
    .unwrap();
    let song = osc_song(map, vec![(Beat::ZERO, Beat::ratio(1, 6_000).unwrap())]).unwrap();
    let far = 1u64 << 54;
    for i in 0..8 {
        let (near, there) = (osc_at(&song, i), osc_at(&song, far + i));
        assert!(
            (near - there).abs() < 1e-5,
            "frame {i}: {near} at 0 but {there} at 2^54"
        );
    }
}

#[test]
fn r2_g7_a_source_composed_past_the_stated_depth_is_refused() {
    let mut s = plain();
    let a = s.add_as(NodeId(1), Box1 { lat: 0 });
    s.output(a, 0, 0);
    let mut src = Source::live(0, Map::onto(0.0, 0.5));
    for _ in 0..100_000 {
        src = src + Source::from(Curve::constant(0.0));
    }
    s.bind(a, Box1::DEPTH, src);
    assert_eq!(
        s.build().err(),
        Some(BuildError::BadSource {
            node: NodeId(1),
            port: 0,
            name: "DEPTH",
            value: None,
        })
    );
}

#[test]
fn r2_g7_a_flat_curve_in_a_composition_folds_and_a_bound_fails_closed() {
    let mut s = plain();
    let a = s.add_as(NodeId(1), Box1 { lat: 0 });
    s.output(a, 0, 0);
    let flat = Curve::new([(Beat::ZERO, 0.25), (Beat::whole(4), 0.25)]);
    s.bind(
        a,
        Box1::DEPTH,
        Source::from(flat) + Source::live(0, Map::onto(0.0, 0.5)),
    );
    let song = s.build().unwrap();
    let resolved::Binding::Expr(resolved::Expr::Sum(x, _)) = &song.binds()[0][0] else {
        panic!("{:?}", song.binds()[0][0]);
    };
    assert_eq!(**x, resolved::Expr::Const(0.25));
    // A corner that is not a number (infinity times zero) makes the bounds not finite.
    let e = resolved::Expr::Product(
        Box::new(resolved::Expr::Live {
            word: 0,
            lo: 1.0,
            hi: f32::INFINITY,
        }),
        Box::new(resolved::Expr::Const(0.0)),
    );
    let (lo, hi) = e.bounds();
    assert!(!(lo.is_finite() && hi.is_finite()), "({lo}, {hi})");
}

#[test]
fn r2_g9_a_removal_with_a_port_key_of_the_wrong_unit_is_refused() {
    let forged = Port::<Box1, Hz>::new(0);
    let base = || {
        let mut s = plain();
        let a = s.add_as(NodeId(1), Box1 { lat: 0 });
        let z = s.add_as(NodeId(2), Box1 { lat: 0 });
        s.output(z, 0, 0);
        s.bind(a, Box1::DEPTH, Curve::constant(0.25));
        s.modulate(a, Box1::ENV, z, Box1::DEPTH, Map::onto(0.0, 1.0));
        (s.build().unwrap(), a, z)
    };
    let (song, a, _) = base();
    let mut e = song.edit();
    e.unbind(a, forged);
    assert!(matches!(
        e.build().err(),
        Some(BuildError::BadCurve {
            node: NodeId(1),
            port: 0,
            ..
        })
    ));
    let (song, _, z) = base();
    let mut e = song.edit();
    e.remove_modulation(z, forged);
    assert!(matches!(
        e.build().err(),
        Some(BuildError::BadCurve {
            node: NodeId(2),
            port: 0,
            ..
        })
    ));
}
