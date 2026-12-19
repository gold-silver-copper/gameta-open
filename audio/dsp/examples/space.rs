//! The room on the bench: three rooms (a booth, a studio's live room, a
//! hall), each with a player and a spaced pair, and what a room should do
//! measured against what it does.
//!
//! For each room: when and how loud the direct sound and the six first
//! reflections arrive against what the distances say; the decay time by
//! band measured from a click against Eyring's and Sabine's; the direct
//! sound against the reverberant by distance and the distance at which
//! they are equal against the critical distance; how alike the two
//! microphones' tails are by band against a diffuse field's; what is left
//! of a click's energy through the place where the tail takes over from
//! the images against the formula. Then what the one cubic loses between
//! samples, and what the room costs with eight players.
//!
//! `--fault` takes the distance law out (every player as loud and as soon
//! wherever it stands: a send to a reverb), and the laws at the head of
//! each room say so.
//!
//! ```text
//! cargo run --release -p dsp --example space -- [--fault]
//! ```

use dsp::space::{BANDS, Heard, Mic, Room, SOUND, Space};
use dsp::{Biquad, Part, White};
use std::f64::consts::TAU;
use std::time::Instant;

const RATE: f32 = 44_100.0;
/// Where each band is read (Hz).
const READ: [f32; BANDS] = [100.0, 866.0, 8_000.0];
const NAMES: [&str; BANDS] = ["low", "mid", "high"];
/// The probe's length (samples): a raised cosine, smooth enough to keep
/// its height read between samples.
const PROBE: usize = 24;

/// A room, a pair and a place to stand.
struct Stage {
    name: &'static str,
    room: Room,
    mics: [Mic; 2],
    at: [f32; 3],
}

fn stages() -> [Stage; 3] {
    [
        Stage {
            name: "booth",
            room: Room::BOOTH,
            mics: Mic::spaced([1.0, 0.4, 1.5], 0.2),
            at: [0.7, 1.0, 1.4],
        },
        Stage {
            name: "live room",
            room: Room::LIVE,
            mics: Mic::spaced([3.0, 1.0, 1.5], 0.4),
            at: [1.8, 3.4, 1.1],
        },
        Stage {
            name: "hall",
            room: Room::HALL,
            mics: Mic::spaced([15.0, 5.0, 3.0], 0.6),
            at: [11.0, 13.0, 1.5],
        },
    ]
}

fn make(stage: &Stage, at: [f32; 3], order: usize, fault: bool) -> Space {
    let space = Space::new(RATE, stage.room, stage.mics, &[at], order);
    if fault { space.undistanced() } else { space }
}

/// What the microphones hear of `x` played by the first player, then of
/// silence: `n` samples in all.
fn hear(space: &mut Space, x: &[f32], n: usize) -> Vec<Heard> {
    (0..n)
        .map(|i| space.heard(&[x.get(i).copied().unwrap_or(0.0)]))
        .collect()
}

/// One part of what was heard, a side each.
fn sides(heard: &[Heard], part: impl Fn(&Heard) -> [f32; 2]) -> [Vec<f32>; 2] {
    let (l, r): (Vec<f32>, Vec<f32>) = heard
        .iter()
        .map(|h| {
            let [l, r] = part(h);
            (l, r)
        })
        .unzip();
    [l, r]
}

fn reflected(h: &Heard) -> [f32; 2] {
    let [el, er] = h.early;
    let [ll, lr] = h.late;
    [el + ll, er + lr]
}

fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(p, q)| (p - q).powi(2))
        .sum::<f32>()
        .sqrt()
}

/// The point `share` of the way from `a` to `b`.
fn along(a: [f32; 3], b: [f32; 3], share: f32) -> [f32; 3] {
    let [ax, ay, az] = a;
    let [bx, by, bz] = b;
    [
        ax + share * (bx - ax),
        ay + share * (by - ay),
        az + share * (bz - az),
    ]
}

fn inside(room: &Room, [x, y, z]: [f32; 3]) -> bool {
    let [w, d, h] = room.size;
    let within = |p: f32, side: f32| p > 0.1 && p < side - 0.1;
    within(x, w) && within(y, d) && within(z, h)
}

fn db(power: f64) -> f64 {
    10.0 * power.max(1e-30).log10()
}

fn amp_db(amplitude: f32) -> f32 {
    20.0 * amplitude.abs().max(1e-12).log10()
}

fn energy(x: &[f32]) -> f64 {
    x.iter().map(|v| f64::from(*v).powi(2)).sum()
}

/// `x` through a band two thirds of an octave wide about `hz`.
fn band(x: &[f32], hz: f32) -> Vec<f32> {
    let mut filters = [Biquad::bandpass(RATE, hz, 2.0); 2];
    x.iter()
        .map(|v| filters.iter_mut().fold(*v, |v, f| f.run(v)))
        .collect()
}

/// A click and then silence.
fn click(n: usize) -> Vec<f32> {
    (0..n).map(|i| if i == 0 { 1.0 } else { 0.0 }).collect()
}

/// The energy of `x` in the band about `hz`, against a click's.
fn band_energy(x: &[f32], hz: f32) -> f64 {
    energy(&band(x, hz)) / energy(&band(&click(8000), hz))
}

/// What is left of the energy of the two sides from each sample on.
fn left_from(l: &[f32], r: &[f32]) -> Vec<f64> {
    let mut sum = 0.0;
    let mut curve: Vec<f64> = l
        .iter()
        .zip(r)
        .rev()
        .map(|(a, b)| {
            sum += 0.5 * (f64::from(*a).powi(2) + f64::from(*b).powi(2));
            sum
        })
        .collect();
    curve.reverse();
    curve
}

/// Seconds a decay curve takes to fall 60 dB, read from 5 to 25 dB under
/// its start.
fn fall_time(curve: &[f64]) -> Option<f32> {
    let start = *curve.first()?;
    let under = |db: f64| {
        let level = start * 10f64.powf(-db / 10.0);
        curve.iter().position(|e| *e <= level)
    };
    Some(3.0 * (under(25.0)? - under(5.0)?) as f32 / RATE)
}

/// The amplitude of the sine at `hz` in `x`.
fn tone(x: &[f32], hz: f32) -> f32 {
    let turn = 2.0 * (TAU * f64::from(hz) / f64::from(RATE)).cos();
    let (mut a, mut b) = (0.0, 0.0);
    for v in x {
        (a, b) = (f64::from(*v) + turn * a - b, a);
    }
    (2.0 * (a * a + b * b - turn * a * b).max(0.0).sqrt() / x.len().max(1) as f64) as f32
}

fn sine(hz: f32, n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| (TAU * f64::from(hz) * i as f64 / f64::from(RATE)).sin() as f32)
        .collect()
}

/// How loud a steady tone played by the first player is in one part of
/// what each microphone hears.
fn level(space: &mut Space, hz: f32, part: impl Fn(&Heard) -> [f32; 2]) -> [f32; 2] {
    let n = (0.6 * RATE) as usize;
    let heard = hear(space, &sine(hz, n), n);
    sides(&heard, part).map(|side| {
        let last = side.len().saturating_sub((0.2 * RATE) as usize);
        tone(side.get(last..).unwrap_or(&[]), hz)
    })
}

fn alike(a: &[f32], b: &[f32]) -> f32 {
    let dot: f64 = a.iter().zip(b).map(|(x, y)| f64::from(x * y)).sum();
    (dot / (energy(a) * energy(b)).sqrt().max(1e-30)) as f32
}

/// The probe: one raised cosine.
fn probe() -> Vec<f32> {
    (0..PROBE)
        .map(|i| {
            let turn = TAU * (i as f64 + 0.5) / PROBE as f64;
            (0.5 - 0.5 * turn.cos()) as f32
        })
        .collect()
}

/// The highest point of `x` within `reach` samples of `around` (read
/// between samples by a parabola): when, in samples after the probe's own
/// peak, and how high.
fn peak_near(x: &[f32], around: f32, reach: f32) -> Option<(f32, f32)> {
    let centre = 0.5 * (PROBE as f32 - 1.0);
    let from = (around + centre - reach).max(1.0) as usize;
    let to = ((around + centre + reach) as usize).min(x.len().saturating_sub(2));
    let at = (from..=to).max_by(|a, b| {
        let (pa, pb) = (x.get(*a).copied(), x.get(*b).copied());
        pa.unwrap_or(0.0).abs().total_cmp(&pb.unwrap_or(0.0).abs())
    })?;
    let [a, b, c] = [at - 1, at, at + 1].map(|i| x.get(i).copied().unwrap_or(0.0));
    let bend = a - 2.0 * b + c;
    let off = if bend.abs() > 1e-12 {
        0.5 * (a - c) / bend
    } else {
        0.0
    };
    Some((at as f32 + off - centre, b - 0.25 * (a - c) * off))
}

fn ms(samples: f32) -> f32 {
    1000.0 * samples / RATE
}

/// The laws of distance, read as the tests read them: `(name, holds,
/// what was read)`.
fn laws(stage: &Stage, fault: bool) -> Vec<(&'static str, bool, String)> {
    let [left, right] = stage.mics;
    let n = (0.1 * RATE) as usize;
    let heard = hear(&mut make(stage, stage.at, 2, fault), &probe(), n);
    let [l, r] = sides(&heard, |h| h.direct);
    let everywhere = n as f32;
    let came = [&l, &r].map(|side| peak_near(side, 0.0, everywhere).map_or(0.0, |p| p.0));
    let due = [left, right].map(|mic| far(stage.at, mic.at) / SOUND * RATE);
    let [came_l, came_r] = came;
    let [due_l, due_r] = due;
    let arrives = (
        "the direct sound arrives when the distance says (within a sample)",
        (came_l - due_l).abs() <= 1.0 && (came_r - due_r).abs() <= 1.0,
        format!(
            "due {:.3} and {:.3} ms, came {:.3} and {:.3} ms",
            ms(due_l),
            ms(due_r),
            ms(came_l),
            ms(came_r)
        ),
    );
    let nearer = along(left.at, stage.at, 0.5);
    let [there, _] = level(&mut make(stage, stage.at, 2, fault), 1000.0, |h| h.direct);
    let [here, _] = level(&mut make(stage, nearer, 2, fault), 1000.0, |h| h.direct);
    let rose = amp_db(here) - amp_db(there);
    let falls = (
        "half as far is 6.02 dB up (within 0.1 dB)",
        (rose - 6.02).abs() < 0.1,
        format!("{rose:.3} dB"),
    );
    let [loud_l, loud_r] = level(&mut make(stage, stage.at, 2, fault), 1000.0, |h| h.direct);
    let (sooner, louder) = (ms(came_r - came_l), amp_db(loud_l) - amp_db(loud_r));
    let (due_sooner, due_louder) = (ms(due_r - due_l), amp_db(due_r / due_l));
    let leans = (
        "a player on the left is sooner and louder on the left, by what the distances say",
        (sooner - due_sooner).abs() < ms(1.0) && (louder - due_louder).abs() < 0.1 && sooner > 0.0,
        format!(
            "{sooner:.3} ms sooner (due {due_sooner:.3}), {louder:.3} dB louder (due {due_louder:.3})"
        ),
    );
    vec![arrives, falls, leans]
}

/// When and how loud the direct sound and the six first reflections
/// reach the left microphone (read with paths of one reflection only, so
/// no path of two lies on top of them).
fn arrivals(stage: &Stage, fault: bool) {
    let [left, _] = stage.mics;
    let [w, d, h] = stage.room.size;
    let [x, y, z] = stage.at;
    let n = (0.4 * RATE) as usize;
    let heard = hear(&mut make(stage, stage.at, 1, fault), &probe(), n);
    let [direct, _] = sides(&heard, |h| h.direct);
    let [early, _] = sides(&heard, |h| h.early);
    println!("  path          due ms   came ms   due dB (low mid high)      came dB");
    let far_direct = far(stage.at, left.at);
    if let Some((came, high)) = peak_near(&direct, far_direct / SOUND * RATE, 3.0) {
        let due = amp_db(1.0 / far_direct);
        println!(
            "  direct      {:8.3}  {:8.3}   {due:6.2} {due:6.2} {due:6.2}        {:6.2}",
            ms(far_direct / SOUND * RATE),
            ms(came),
            amp_db(high)
        );
    }
    let images = [
        ("left wall", [-x, y, z]),
        ("right wall", [2.0 * w - x, y, z]),
        ("wall behind", [x, -y, z]),
        ("wall ahead", [x, 2.0 * d - y, z]),
        ("floor", [x, y, -z]),
        ("ceiling", [x, y, 2.0 * h - z]),
    ];
    for ((name, image), (wall, air)) in images.iter().zip(stage.room.walls.iter().zip([stage.room.air; 6])) {
        let far_image = far(*image, left.at);
        let due = far_image / SOUND * RATE;
        let mut levels = [0.0; BANDS];
        for ((level, absorbs), air) in levels.iter_mut().zip(wall).zip(air) {
            *level = amp_db((1.0 - absorbs).max(0.0).sqrt() / far_image) - air * far_image;
        }
        let [low, mid, high] = levels;
        match peak_near(&early, due, 2.0) {
            Some((came, height)) => println!(
                "  {name:<11} {:8.3}  {:8.3}   {low:6.2} {mid:6.2} {high:6.2}        {:6.2}",
                ms(due),
                ms(came),
                amp_db(height)
            ),
            None => println!("  {name:<11} {:8.3}  (not read)", ms(due)),
        }
    }
}

/// The decay time by band from a click, against the formulas.
fn decays(stage: &Stage) {
    let room = stage.room;
    let longest = room.decay().iter().fold(0.0f32, |a, b| a.max(*b));
    let n = ((1.6 * longest + 0.3) * RATE) as usize;
    let mut space = make(stage, stage.at, 2, false);
    let set = space.decay();
    let heard = hear(&mut space, &[1.0], n);
    let [l, r] = sides(&heard, Heard::all);
    println!("  band (read at)     measured   Eyring    Sabine    as set   measured/Eyring");
    let rows = NAMES.iter().zip(READ).zip(room.decay()).zip(room.sabine());
    for (k, (((name, hz), eyring), sabine)) in rows.enumerate() {
        let measured = fall_time(&left_from(&band(&l, hz), &band(&r, hz)));
        let set = set.and_then(|s| s.get(k).copied()).unwrap_or(0.0);
        match measured {
            Some(t) => println!(
                "  {name:<5}({hz:5.0} Hz)   {t:7.3} s  {eyring:7.3} s {sabine:7.3} s {set:7.3} s   {:6.3}",
                t / eyring
            ),
            None => println!("  {name:<5}({hz:5.0} Hz)   (too short to read)  {eyring:7.3} s {sabine:7.3} s"),
        }
    }
}

/// The direct sound against everything else by distance, in the middle
/// band, and the distance at which they are equal.
fn direct_to_reverberant(stage: &Stage) {
    let [left, _] = stage.mics;
    let room = stage.room;
    let (time, power) = (
        room.decay().get(1).copied().unwrap_or(0.0),
        room.reverberant().get(1).copied().unwrap_or(0.0),
    );
    let critical = room.critical().get(1).copied().unwrap_or(0.0);
    let whole = far(stage.at, left.at);
    let n = ((1.5 * time + 0.2) * RATE) as usize;
    println!("  distance   direct/reverberant   the formula's");
    let mut last: Option<(f32, f64)> = None;
    let mut crossed = None;
    for d in [0.125f32, 0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0] {
        // (Along the line from the left microphone through the player.)
        let at = along(left.at, stage.at, d / whole);
        if !inside(&room, at) {
            continue;
        }
        let heard = hear(&mut make(stage, at, 2, false), &[1.0], n);
        let [direct, _] = sides(&heard, |h| h.direct);
        let [rest, _] = sides(&heard, reflected);
        let ratio = db(band_energy(&direct, 866.0) / band_energy(&rest, 866.0));
        let formula = db(f64::from(1.0 / (d * d * power)));
        println!("  {d:6.3} m   {ratio:8.2} dB          {formula:8.2} dB");
        if let Some((before, was)) = last
            && was > 0.0
            && ratio <= 0.0
        {
            let share = was / (was - ratio);
            crossed = Some(before * (d / before).powf(share as f32));
        }
        last = Some((d, ratio));
    }
    match crossed {
        Some(d) => println!("  equal at {d:.2} m; the critical distance is {critical:.2} m"),
        None => println!("  never equal on this line; the critical distance is {critical:.2} m"),
    }
}

/// How alike the two microphones' tails are by band, against a diffuse
/// field's.
fn alikeness(stage: &Stage) {
    let [left, right] = stage.mics;
    let apart = far(left.at, right.at);
    let mut space = make(stage, stage.at, 0, false);
    let mut noise = White::new(7);
    let n = 8 * RATE as usize;
    let heard: Vec<Heard> = (0..n).map(|_| space.heard(&[noise.sample()])).collect();
    let [l, r] = sides(&heard, |h| h.late);
    let turn = 0.3016 * SOUND / apart;
    println!("  {apart:.2} m apart: alike by a half at {turn:.0} Hz");
    println!("  band        measured   the model's   a diffuse field's (sinc)");
    for hz in [63.0f32, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0] {
        let from = RATE as usize;
        let (bl, br) = (band(&l, hz), band(&r, hz));
        let measured = alike(bl.get(from..).unwrap_or(&[]), br.get(from..).unwrap_or(&[]));
        let model = 1.0 / (1.0 + (hz / turn).powi(2));
        let turns = std::f32::consts::TAU * hz * apart / SOUND;
        println!(
            "  {hz:6.0} Hz   {measured:7.3}     {model:7.3}       {:7.3}",
            turns.sin() / turns
        );
    }
}

/// What is left of a click's reflected energy from each moment on, on
/// average over places, against the formula, through where the tail
/// takes over.
fn join(stage: &Stage) {
    let room = stage.room;
    let [w, d, h] = room.size;
    let mid = |x: [f32; BANDS]| x.get(1).copied().unwrap_or(0.0);
    let (time, power) = (mid(room.decay()), mid(room.reverberant()));
    let whole = f64::from(power / (1.0 - mid(room.absorbs())));
    let n = ((1.2 * time + 0.2) * RATE) as usize;
    let alone = energy(&band(&click(8000), 866.0));
    let mut mean = vec![0.0f64; n];
    let mut place = White::new(41);
    let mut from = None;
    const PLACES: u8 = 6;
    for _ in 0..PLACES {
        let mut draw = |side: f32| 0.5 * side + 0.5 * place.sample() * (side - 1.0).max(0.2);
        let at = [draw(w), draw(d), draw(h)];
        let mut space = make(stage, at, 2, false);
        from = space.late_from();
        let heard = hear(&mut space, &[1.0], n);
        let [l, r] = sides(&heard, reflected);
        let curve = left_from(&band(&l, 866.0), &band(&r, 866.0));
        for (m, e) in mean.iter_mut().zip(curve) {
            *m += e / (alone * f64::from(PLACES));
        }
    }
    let first = room.mean_free() / SOUND;
    println!(
        "  mean free time {:.1} ms; the tail takes over at {:.1} ms",
        1000.0 * first,
        1000.0 * from.unwrap_or(0.0)
    );
    println!("  after the click   left, against the formula");
    let (mut worst, mut step, mut before) = (0.0f64, 0.0f64, None);
    for k in 0..40 {
        let t = first + (0.6 * time - first).max(0.0) * k as f32 / 39.0;
        let formula = whole * (-13.8155 * f64::from(t) / f64::from(time)).exp();
        let Some(left) = mean.get((t * RATE) as usize) else {
            continue;
        };
        let off = db(left / formula);
        worst = if off.abs() > worst.abs() { off } else { worst };
        if let Some(before) = before {
            let moved: f64 = off - before;
            step = if moved.abs() > step.abs() { moved } else { step };
        }
        before = Some(off);
        if k % 3 == 0 {
            println!("  {:8.1} ms       {off:6.2} dB", 1000.0 * t);
        }
    }
    println!("  furthest off {worst:.2} dB; largest step between two of 40 moments {step:.2} dB");
}

/// What the one cubic loses half-way between samples.
fn between_samples() {
    println!("the one cubic, a path on a sample and half-way between two:");
    let dead = Room {
        size: [6.0, 5.0, 3.0],
        walls: [dsp::space::OPEN; 6],
        air: [0.0; BANDS],
    };
    let mic = [1.0, 1.0, 1.5];
    println!("  share of the rate   on a sample   half-way");
    for share in [0.0625f32, 0.125, 0.25, 0.36] {
        let read = |samples: f32| {
            let away = samples * SOUND / RATE;
            let mics = [Mic::omni(mic), Mic::omni(mic)];
            let mut space = Space::new(RATE, dead, mics, &[[1.0 + away, 1.0, 1.5]], 0);
            let [got, _] = level(&mut space, share * RATE, Heard::all);
            amp_db(got * away)
        };
        println!(
            "  {share:6.4}              {:6.2} dB     {:6.2} dB",
            read(200.0),
            read(200.5)
        );
    }
}

/// What the room costs: eight players in the live room.
fn cost() {
    println!("cost, eight players in the live room, one core:");
    let places: Vec<[f32; 3]> = (0..8u8)
        .map(|k| [0.6 + 0.6 * f32::from(k), 2.0 + 0.3 * f32::from(k), 1.0])
        .collect();
    let mut noise = White::new(3);
    let second: Vec<[f32; 8]> = (0..RATE as usize)
        .map(|_| std::array::from_fn(|_| noise.sample()))
        .collect();
    let seconds = 20;
    println!("  reflections  paths  playing  walking   sound a second   seconds a second of sound");
    for (order, playing, walking) in [
        (2, 8, false),
        (2, 8, true),
        (2, 4, false),
        (1, 8, false),
        (0, 8, false),
        (0, 0, false),
    ] {
        let mics = Mic::spaced([3.0, 1.0, 1.5], 0.4);
        let mut space = Space::new(RATE, Room::LIVE, mics, &places, order);
        let mut sum = 0.0f32;
        let began = Instant::now();
        for s in 0..seconds {
            if walking {
                let to = if s % 2 == 0 {
                    [5.0, 4.0, 2.0]
                } else {
                    [1.0, 2.0, 1.0]
                };
                (0..8).for_each(|k| space.place(k, to));
            }
            for x in &second {
                // (Only the first `playing` play; with none, one click a
                // second keeps the tail going.)
                let mut x = *x;
                x.iter_mut().skip(playing).for_each(|v| *v = 0.0);
                let [l, r] = space.run(&x);
                sum += l + r;
            }
            if playing == 0 {
                let [l, r] = space.run(&[1.0]);
                sum += l + r;
            }
        }
        let took = began.elapsed().as_secs_f64();
        println!(
            "  {order}            {:4}   {playing}        {:<7}   {:8.1} s        {:.4} s   ({})",
            2 * 8 * space.paths(),
            if walking { "all" } else { "none" },
            f64::from(seconds) / took,
            took / f64::from(seconds),
            if sum.is_finite() { "finite" } else { "not finite" }
        );
    }
}

/// `x` with what is over 180 Hz taken out: the lows, where a wall less
/// than a quarter of a wavelength away is in step with the player.
fn lows(x: &[f32]) -> Vec<f32> {
    let mut filters = [Biquad::lowpass(RATE, 180.0, 0.707); 2];
    x.iter()
        .map(|v| filters.iter_mut().fold(*v, |v, f| f.run(v)))
        .collect()
}

/// One place's reflected energy against the formula's: all of it (a
/// ratio), and the step across where the tail takes over (dB): how much
/// more or less arrives within a mean free time either side of it than
/// the formula says.
fn read_place(room: Room, mics: [Mic; 2], at: [f32; 3], k: usize) -> Option<(f64, f64)> {
    let pick = |x: [f32; BANDS]| x.get(k).copied().unwrap_or(0.0);
    let (time, power) = (pick(room.decay()), pick(room.reverberant()));
    let whole = f64::from(power / (1.0 - pick(room.absorbs())));
    let mut space = Space::new(RATE, room, mics, &[at], 2);
    let from = space.late_from()?;
    let n = ((1.2 * time + 0.2) * RATE) as usize;
    let heard = hear(&mut space, &[1.0], n);
    let [l, r] = sides(&heard, reflected);
    let filter = |x: &[f32]| if k == 0 { lows(x) } else { band(x, 866.0) };
    let alone = energy(&filter(&click(8000)));
    let curve = left_from(&filter(&l), &filter(&r));
    let off = |t: f32| {
        let formula = whole * (-13.8155 * f64::from(t) / f64::from(time)).exp();
        curve.get((t * RATE) as usize).map(|e| e / alone / formula)
    };
    let first = room.mean_free() / SOUND;
    let step = db(off(from + first)?) - db(off((from - first).max(first))?);
    Some((off(first)?, step))
}

/// Every kind of place: in the open, by a wall, in a corner, and with the
/// pair in a corner too. What the reflections come to against the formula
/// (on average and at the worst place) and the step where the tail takes
/// over, in the lows and in the middle.
fn places(stage: &Stage) {
    let room = stage.room;
    let [w, d, h] = room.size;
    let mut draw = White::new(53);
    let mut open = |side: f32| {
        let edge = 0.7f32.min(0.3 * side);
        edge + (0.5 + 0.5 * draw.sample()) * (side - 2.0 * edge)
    };
    let near = 0.15;
    type Kind = (&'static str, [Mic; 2], Vec<[f32; 3]>);
    let mut kinds: Vec<Kind> = Vec::new();
    let opens = (0..6).map(|_| [open(w), open(d), open(h)]).collect();
    kinds.push(("in the open", stage.mics, opens));
    let walls = vec![
        [near, open(d), open(h)],
        [open(w), d - near, open(h)],
        [open(w), open(d), near],
    ];
    kinds.push(("0.15 m from a wall", stage.mics, walls));
    let corners = vec![[near, d - near, near], [w - near, d - near, h - near]];
    kinds.push(("0.15 m from a corner", stage.mics, corners));
    let cornered = Mic::spaced([0.45, 0.3, 0.3], 0.2);
    kinds.push(("both in one corner", cornered, vec![[0.2, 0.25, 0.2]]));
    println!("  places             band   all, mean   all, worst   step, mean   step, worst");
    for (name, mics, at) in &kinds {
        for (k, band) in ["low", "mid"].iter().enumerate() {
            let reads: Vec<(f64, f64)> = at
                .iter()
                .filter_map(|at| read_place(room, *mics, *at, k))
                .collect();
            let count = reads.len().max(1) as f64;
            let mean = db(reads.iter().map(|r| r.0).sum::<f64>() / count);
            let worst = reads.iter().map(|r| db(r.0)).fold(0.0f64, |a, b| {
                if b.abs() > a.abs() { b } else { a }
            });
            let step = reads.iter().map(|r| r.1).sum::<f64>() / count;
            let worst_step = reads.iter().map(|r| r.1).fold(0.0f64, |a, b| {
                if b.abs() > a.abs() { b } else { a }
            });
            println!(
                "  {name:<20} {band:<4}  {mean:7.2} dB  {worst:7.2} dB   {step:7.2} dB   {worst_step:7.2} dB"
            );
        }
    }
    // What comes back against what went in, both in one corner.
    let mut space = Space::new(RATE, room, cornered, &[[0.2, 0.25, 0.2]], 2);
    let time = room.decay().iter().fold(0.0f32, |a, b| a.max(*b));
    let heard = hear(&mut space, &[1.0], ((1.5 * time + 0.2) * RATE) as usize);
    let [direct, _] = sides(&heard, |h| h.direct);
    let [early, _] = sides(&heard, |h| h.early);
    let [late, _] = sides(&heard, |h| h.late);
    let [all, _] = sides(&heard, Heard::all);
    let alone = energy(&lows(&click(8000)));
    let read = |x: &[f32]| db(energy(&lows(x)) / alone);
    println!(
        "  both in one corner, the lows, against a click at one metre in the open: direct {:.1} dB, reflections {:.1} dB, tail {:.1} dB, all {:.1} dB",
        read(&direct),
        read(&early),
        read(&late),
        read(&all)
    );
}

/// How strong `x` is at `hz`.
fn response(x: &[f32], hz: f32) -> f64 {
    let turn = TAU * f64::from(hz) / f64::from(RATE);
    let (mut re, mut im) = (0.0f64, 0.0f64);
    for (n, v) in x.iter().enumerate() {
        let (sin, cos) = (turn * n as f64).sin_cos();
        re += f64::from(*v) * cos;
        im -= f64::from(*v) * sin;
    }
    (re * re + im * im).sqrt()
}

/// How far the middle nine tenths of `levels` (dB) spread, and how deep
/// the lowest is under the middle one.
fn spread(mut levels: Vec<f64>) -> (f64, f64) {
    levels.sort_by(f64::total_cmp);
    let at = |share: f64| {
        let i = (share * levels.len().saturating_sub(1) as f64) as usize;
        levels.get(i).copied().unwrap_or(0.0)
    };
    (at(0.95) - at(0.05), at(0.5) - at(0.0))
}

/// The comb in `x` from 100 Hz to 5 kHz, read every 10 Hz: its spread and
/// its deepest notch (dB) as it is, and with its power evened over a third
/// of an octave about each frequency, as an ear evens it.
fn ripple(x: &[f32]) -> [(f64, f64); 2] {
    // (From 80 Hz to 5.7 kHz, so the third of an octave about each end is
    // all there.)
    let powers: Vec<f64> = (8..=570)
        .map(|k| response(x, 10.0 * k as f32).powi(2))
        .collect();
    let plain = (10..=500usize).filter_map(|k| powers.get(k - 8).map(|p| db(*p)));
    let evened = (10..=500usize).filter_map(|k| {
        let (low, high) = (k as f64 / 2f64.powf(1.0 / 6.0), k as f64 * 2f64.powf(1.0 / 6.0));
        let band = powers.get(low.round() as usize - 8..=high.round() as usize - 8)?;
        Some(db(band.iter().sum::<f64>() / band.len().max(1) as f64))
    });
    [spread(plain.collect()), spread(evened.collect())]
}

/// The tail alone against the formula, by octave: a click's tail in each
/// band against what the room has left from where the tail begins.
fn tail_by_band(stage: &Stage) {
    let room = stage.room;
    let mut space = make(stage, stage.at, 2, false);
    let Some(from) = space.late_from() else {
        return;
    };
    let longest = room.decay().iter().fold(0.0f32, |a, b| a.max(*b));
    let n = ((1.6 * longest + 0.3) * RATE) as usize;
    let heard = hear(&mut space, &[1.0], n);
    let [late, _] = sides(&heard, |h| h.late);
    println!("  the tail alone against the formula (the band its octave lies in):");
    for (hz, k) in [(63.0f32, 0usize), (125.0, 0), (500.0, 1), (1000.0, 1), (2000.0, 1), (8000.0, 2)] {
        let pick = |x: [f32; BANDS]| x.get(k).copied().unwrap_or(0.0);
        let whole = f64::from(pick(room.reverberant()) / (1.0 - pick(room.absorbs())));
        let left = whole * (-13.8155 * f64::from(from) / f64::from(pick(room.decay()))).exp();
        let got = band_energy(&late, hz);
        let time = fall_time(&left_from(&band(&late, hz), &band(&late, hz)));
        println!(
            "  {hz:6.0} Hz   {:6.2} dB   falls 60 dB in {:.3} s (the band's {:.3} s)",
            db(got / left),
            time.unwrap_or(0.0),
            pick(room.decay())
        );
    }
}

/// The comb question: a part's first 40 ms as the pair alone hears it, as
/// the pair folded to mono, under a dry strip with the pair's direct sound
/// in it, and under a dry strip without.
fn comb() {
    println!("the comb, live room, a click's first 40 ms from 100 Hz to 5 kHz:");
    println!("  (the room under a dry strip is set so the pair's direct sound would be 6 or 12 dB under the strip)");
    let n = (0.04 * RATE) as usize;
    let fade = (0.005 * RATE) as usize;
    let window = |x: Vec<f32>| -> Vec<f32> {
        x.iter()
            .enumerate()
            .map(|(i, v)| {
                let left = n.saturating_sub(i).min(fade) as f32 / fade as f32;
                v * (0.5 - 0.5 * (std::f32::consts::PI * left).cos())
            })
            .collect()
    };
    let pairs = [
        ("spaced 0.4 m", Mic::spaced([3.0, 1.0, 1.6], 0.4)),
        ("crossed 0.17 m, 110", Mic::crossed([3.0, 1.0, 1.6], 0.17, 110.0)),
    ];
    let stand = [
        ("drummer", [2.2, 3.2, 1.0]),
        ("lead", [3.0, 2.2, 1.4]),
        ("pad", [4.8, 4.2, 1.2]),
    ];
    println!("  pair                 player    what is heard                          spread    deepest notch   evened over a third of an octave: spread, deepest");
    for (pair, mics) in pairs {
        for (who, at) in stand {
            let [left, _] = mics;
            let d = far(at, left.at);
            let heard = hear(&mut Space::new(RATE, Room::LIVE, mics, &[at], 2), &[1.0], n);
            let [all, all_right] = sides(&heard, Heard::all);
            let [rest, _] = sides(&heard, reflected);
            let mono: Vec<f32> = all.iter().zip(&all_right).map(|(l, r)| 0.5 * (l + r)).collect();
            let under = |room: &[f32], level: f32| -> Vec<f32> {
                room.iter()
                    .enumerate()
                    .map(|(i, v)| level * d * v + if i == 0 { 1.0 } else { 0.0 })
                    .collect()
            };
            let rows = [
                ("the pair alone, one side", all.clone()),
                ("the pair alone, both to mono", mono),
                ("dry + the pair, 6 dB under", under(&all, 0.5)),
                ("dry + the pair, 12 dB under", under(&all, 0.25)),
                ("dry + room without direct, 6 under", under(&rest, 0.5)),
                ("dry + room without direct, 12 under", under(&rest, 0.25)),
            ];
            for (what, x) in rows {
                let [(wide, deep), (even_wide, even_deep)] = ripple(&window(x));
                println!(
                    "  {pair:<20} {who:<8}  {what:<36}  {wide:6.2} dB   {deep:6.2} dB    {even_wide:6.2} dB   {even_deep:6.2} dB"
                );
            }
        }
    }
}

/// The stage's return against the reverb's it would replace, for the
/// same send: bursts of noise sent to the desk's room as the breakcore
/// worlds set it (1.8 s, nothing under 300 Hz), and to an even stage
/// without its direct sound (the live room, a crossed pair, nothing under
/// 300 Hz of its return) from each place. How much louder the stage
/// returns, and how much higher its peak: what its return is trimmed by.
fn against_reverb() {
    println!("the stage's return against the reverb's, for one send (live room, crossed pair, even, no direct):");
    let mut noise = White::new(19);
    let n = 8 * RATE as usize;
    let burst = (0.5 * RATE) as usize;
    let x: Vec<f32> = (0..n)
        .map(|i| {
            let v = noise.sample();
            if i % burst < burst / 5 { 0.5 * v } else { 0.0 }
        })
        .collect();
    let read = |stereo: &[f32]| {
        let peak = stereo.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        (dsp::measure::loudness(stereo, RATE), amp_db(peak))
    };
    let mut reverb = dsp::Reverb::new(RATE);
    reverb.set(&[1.8, 0.5, 0.8, 0.012, 0.5, 300.0, 0.0, 1.0]);
    let old: Vec<f32> = x.iter().flat_map(|v| reverb.run([*v, *v])).collect();
    let (old_loud, old_peak) = read(&old);
    println!("  the reverb: {old_loud:.1} LUFS, peak {old_peak:.1} dB");
    println!("  player    stage LUFS   peak      louder by   peak higher by");
    let middle = [3.0, 1.0, 1.6];
    let mics = Mic::crossed(middle, 0.17, 110.0);
    let stand = [
        ("drummer", [2.2, 3.2, 1.0]),
        ("lead", [3.0, 2.2, 1.4]),
        ("band", [1.4, 3.6, 1.2]),
        ("pad", [4.8, 4.2, 1.2]),
        ("riser", [3.0, 4.6, 2.0]),
    ];
    for (who, at) in stand {
        let mut space = Space::new(RATE, Room::LIVE, mics, &[at], 2);
        let mut cut = [Biquad::highpass(RATE, 300.0, 0.707); 2];
        // (Both sides of the send into one input, raised by the distance.)
        let trim = 2.0 * far(at, middle);
        let new: Vec<f32> = x
            .iter()
            .flat_map(|v| {
                let [l, r] = reflected(&space.heard(&[trim * v]));
                let [cl, cr] = &mut cut;
                [cl.run(l), cr.run(r)]
            })
            .collect();
        let (loud, peak) = read(&new);
        println!(
            "  {who:<8}  {loud:6.1}      {peak:6.1} dB   {:6.1} LU    {:6.1} dB",
            loud - old_loud,
            peak - old_peak
        );
    }
}

fn main() {
    let fault = std::env::args().any(|a| a == "--fault");
    if fault {
        println!("THE PLANTED FAULT: the distance law is taken out.");
    }
    let (mut held, mut all) = (0, 0);
    for stage in stages() {
        let room = stage.room;
        let [w, d, h] = room.size;
        println!(
            "\n== {}: {w} x {d} x {h} m, {:.0} m3, {:.0} m2, mean free path {:.2} m",
            stage.name,
            room.volume(),
            room.surface(),
            room.mean_free()
        );
        let [al, am, ah] = room.absorbs();
        let [cl, cm, ch] = room.critical();
        println!(
            "  absorbs {al:.2} {am:.2} {ah:.2} (low mid high); critical distance {cl:.2} {cm:.2} {ch:.2} m"
        );
        for (law, holds, read) in laws(&stage, fault) {
            all += 1;
            held += u32::from(holds);
            println!("  LAW {}: {law}: {read}", if holds { "holds" } else { "BROKEN" });
        }
        arrivals(&stage, fault);
        if fault {
            continue;
        }
        decays(&stage);
        direct_to_reverberant(&stage);
        alikeness(&stage);
        join(&stage);
        places(&stage);
        tail_by_band(&stage);
    }
    println!("\nLAWS: {held} of {all} hold");
    if !fault {
        println!();
        between_samples();
        println!();
        cost();
        println!();
        comb();
        println!();
        against_reverb();
    }
}
