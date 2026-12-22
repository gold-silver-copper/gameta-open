//! Tunes nobody has written yet.

/// A tune over chords (a root's degree for each bar), as an expression: a
/// cell of two bars; the cell again, moved to its new chords; a rising
/// half that breaks off; and the cell brought home.
pub fn invent(roots: &[i64], dice: &mut dyn FnMut() -> f64) -> String {
    // Rhythms (beats) that sing: a long note somewhere in every bar.
    const CALLS: [&[f64]; 7] = [
        &[1.5, 0.5, 2.0],
        &[3.0, 1.0],
        &[1.0, 1.0, 2.0],
        &[0.5, 0.5, 3.0],
        &[1.5, 1.5, 1.0],
        &[2.0, 1.5, 0.5],
        &[0.5, 1.0, 0.5, 2.0],
    ];
    const RUNS: [&[f64]; 4] = [
        &[1.0, 1.0, 1.0, 1.0],
        &[1.5, 0.5, 1.0, 1.0],
        &[0.5, 0.5, 1.0, 0.5, 0.5, 1.0],
        &[1.0, 0.5, 0.5, 2.0],
    ];
    let mut rhythm = |of: &[&'static [f64]]| -> &'static [f64] {
        let k = (dice() * of.len() as f64) as usize;
        of.get(k).copied().unwrap_or(&[4.0])
    };
    let cell = [rhythm(&CALLS), rhythm(&CALLS)];
    let run = [rhythm(&RUNS), rhythm(&CALLS)];
    // The cell's shape: steps mostly, one leap, turned back after it.
    let mut shape = Vec::new();
    let leap = 1 + (dice() * 3.0) as usize;
    let mut up = dice() < 0.7;
    for k in 0..12 {
        let step = if k == leap { 3 + (dice() * 2.0) as i64 } else { 1 };
        shape.push(if up { step } else { -step });
        up = if k == leap { !up } else { up != (dice() < 0.4) };
    }
    let mut out = Vec::new();
    let mut last = 3 + (dice() * 3.0) as i64;
    let bars = roots.len();
    for (bar, root) in roots.iter().enumerate() {
        let part = bar % 8;
        let run_now = matches!(part, 4 | 5);
        let of = if run_now { &run } else { &cell };
        let beats = of.get(bar % 2).copied().unwrap_or(&[4.0]);
        let ending = bar + 1 == bars;
        let beats = if ending { &[4.0][..] } else { beats };
        let mut at = 0.0;
        for (k, len) in beats.iter().enumerate() {
            let i = k + if bar % 2 == 0 { 0 } else { 5 };
            let step = shape.get(i % shape.len().max(1)).copied().unwrap_or(1);
            let lift = i64::from(run_now && k == 0);
            let mut d = last + step + lift;
            // A beat that is leant on belongs to its chord.
            if at % 2.0 == 0.0 || *len >= 2.0 {
                d = nearest(d, *root);
            }
            // It is sung: from a low fifth to a tenth.
            while d > 10 {
                d -= if d > 12 { 7 } else { 2 };
            }
            while d < -2 {
                d += 2;
            }
            if ending {
                d = if last > 5 { 8 } else { 1 };
            }
            // (The top of the run is meant.)
            let hard = if run_now && *len >= 2.0 { " hard" } else { "" };
            out.push(if (*len - 1.0).abs() < 1e-9 && hard.is_empty() {
                d.to_string()
            } else {
                format!("({d} {}{hard})", beats_as(*len))
            });
            last = d;
            at += len;
        }
    }
    format!("(tune {})", out.join(" "))
}

fn beats_as(x: f64) -> String {
    if x.fract() == 0.0 {
        format!("{x:.0}")
    } else {
        format!("{x:.1}")
    }
}

/// The degree nearest `d` that is in the triad on `root`.
fn nearest(d: i64, root: i64) -> i64 {
    let in_chord = |x: i64| matches!((x - root).rem_euclid(7), 0 | 2 | 4);
    (0..4)
        .flat_map(|k| [d - k, d + k])
        .find(|x| in_chord(*x))
        .unwrap_or(d)
}
