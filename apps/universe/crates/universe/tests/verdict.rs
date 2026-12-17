//! The gate's verdict's work, counted alone: its own test binary, so the gate's step count
//! (process-wide) is this test's alone.

/// The screen's "made of" waits on the gate's verdict, worked in the background: dating's took
/// minutes when its sample of carbon-14 ran in twentieths of a year, real-gas's 100 s when its
/// proofs ran one after another, radioactive-decay's 19 s when its polonium, asked a wrong
/// binding, had decayed in a blink and its frames still ticked through the empty sample. A
/// clock reads differently on every machine, so the bound is on the WORK: the model steps every
/// proof of the verdict runs, counted by the gate (no clock is read).
#[test]
fn the_gates_verdict_runs_a_bounded_number_of_steps() {
    // The slowest verdicts: the gases' and the decay lenses'. Real-gas's steps cost most (400
    // molecules pulling on each other: about 0.55 ms a step on desk), so it is held to the
    // 12,600 its proofs of 15 s run (6.9 s on desk alone, 2026-12-09); at 30 s they ran 25,200,
    // 14.7 s there. The others' steps are cheap (henry's 25,200 in 3.4 s, the rest under 1 s)
    // and keep about a quarter more than they run now.
    universe::lenses();
    for (key, bound) in [
        ("real-gas", 12_600),
        ("henry", 32_000),
        ("meetings", 15_000),
        ("second-order", 15_000),
        ("dating", 18_000),
        ("radioactive-decay", 27_000),
        ("decay-chain", 18_500),
        ("decay-kinds", 21_000),
        ("beta-decay", 24_000),
    ] {
        let Some(lens) = universe::lens(key) else {
            panic!("{key}")
        };
        let before = universe::gate::steps_run();
        let v = universe::gate::judge(lens);
        let steps = universe::gate::steps_run() - before;
        eprintln!("{key}: {steps} steps, proven {:?}", v.proven);
        assert!(steps <= bound, "{key}: {steps} steps, over {bound}");
    }
}
