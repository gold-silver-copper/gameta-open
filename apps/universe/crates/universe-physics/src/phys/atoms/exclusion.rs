//! No two electrons of an atom share all four quantum numbers n, l, m, s. Shell n has the
//! orbitals l = 0 … n − 1 (the l whose lowest level in hydrogen is n or below), each with
//! 2l + 1 values of m, n² in all, and each orbital holds two spins: 2n² electrons. Counted
//! shell by shell (as in hydrogen, each electron alone with the nucleus), the first n shells
//! hold n(n + 1)(2n + 1)/3.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::algebra::summed;
use crate::math::number::{count_up, squared};
use crate::phys::atoms::ls_in_shell;
use crate::phys::quantum::spin_states;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// The shell.
const SHELL: Slider<Pure> = Slider::new(0, Range::new("shell n", 1., 5., 3.).whole());

pub const EXCLUSION_PARAMS: &[Param] = &[SHELL.param];

const N: Letter<Pure> = Letter::new("n");
const LS: Letter<Pure> = Letter::new("l's");
const ORBITALS: Letter<Pure> = Letter::new("Σ(2l + 1)");
const SPINS: Letter<Pure> = Letter::new("spins");
const STATES: Letter<count::States> = Letter::new("states");
const HELD: Letter<count::States> = Letter::new("Σ 2k²");

/// One state (n, l, m, s).
const STATE: Q<count::States> = Q::new(1.);

/// The most l the picture has rows for (s, p, d, f, g).
const MOST_L: u32 = 5;

/// Shell n's orbitals: as many l as hydrogen's levels give it (l from 0 up), 2l + 1 of them
/// each, Σ(2l + 1) over them; two spins each, 2·Σ(2l + 1) states in shell n; up to n, Σ 2k²,
/// shell k's k² orbitals twice.
pub fn exclusion_form() -> Form {
    let b = Build::<Second>::new();
    let n = b.slider(SHELL, N);
    let ls = b.named(ls_in_shell(&b, n, MOST_L), LS);
    let (one, two) = (b.number(1.), b.number(2.));
    let k = b.index();
    let orbitals = b.named(summed(&b, ls, b.mul(two, k - one) + one), ORBITALS);
    let spins = b.constant_as(spin_states(0.5), SPINS);
    b.mark(spins, "two spins to an orbital", 1., None);
    b.named(b.mul(spins, orbitals), STATES);
    b.named(summed(&b, n, b.mul(spins, squared(&b, k))), HELD);
    b.root(n);
    b.finish()
}

static LAW: Law = Law::new("exclusion");

/// Pauli's exclusion, as a law called: how many electrons the 2l + 1 orbitals of one l hold,
/// two spins each (spin's own law).
pub fn subshell_holds(l: u32) -> Q<count::States> {
    LAW.gives(STATE * (f64::from(2 * l + 1) * spin_states(0.5)))
}

/// The states apart, each (n, l, m, s) once: how many in shell `n`, and in shells 1 … n.
pub fn states_counted(n: u32) -> (u32, u32) {
    let shell = |k: u32| -> u32 {
        (0..k)
            .flat_map(|l| (-(l as i32)..=(l as i32)).map(move |m| (l, m)))
            .flat_map(|lm| [lm, lm])
            .count() as u32
    };
    (shell(n), (1..=n).map(shell).sum())
}

/// Shell `n` filled an electron at a time: each orbital (l, m) takes its spins' worth (spin's
/// own law), counted in one more at a time (counting's own law).
fn placed_one_at_a_time(n: u32) -> f64 {
    let spins = spin_states(0.5).round().max(0.) as u32;
    (0..n)
        .flat_map(|l| -(l as i32)..=(l as i32))
        .map(|_| count_up(spins))
        .sum()
}

fn rows(run: &Run) -> Vec<Observable> {
    let n = run.q(N).value().round().max(1.) as u32;
    let (shell, held) = states_counted(n);
    let nf = f64::from(n);
    vec![
        Row::new(
            "electrons placed one at a time, shell n",
            STATE * placed_one_at_a_time(n),
        )
        .against(STATE * (2. * nf * nf))
        .row(),
        Row::new("states in shell n", run.q(STATES))
            .against(STATE * f64::from(shell))
            .row(),
        Row::new("states in shells 1 to n", run.q(HELD))
            .against(STATE * f64::from(held))
            .row(),
    ]
}

/// Where orbital (l, m) of the shell is drawn: a row for each l, a box for each m.
fn slot(l: u32, m: i32) -> [f32; 2] {
    [0.75 + 0.07 * m as f32, 0.78 - 0.14 * l as f32]
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    algebra::places(
        run,
        &[
            N.at([slot(0, 0)[0], 0.88]),
            LS.at([0.2, 0.2]),
            ORBITALS.at([0.4, 0.2]),
            SPINS.at(slot(0, 0)),
            STATES.at([1.1, 0.2]),
            HELD.at([1.3, 0.2]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // Shell n's orbitals, a row for each l (s, p, d, f, g), a box for each m from −l to l,
    // each box holding its two electrons, spin up and spin down.
    let n = run.q(N).value().round().max(1.) as u32;
    let letters = ["s", "p", "d", "f", "g"];
    for l in 0..n {
        let y = slot(l, 0)[1];
        stage.tag(
            [slot(l, l as i32)[0] + 0.06, y],
            letters.get(l as usize).copied().unwrap_or("?"),
            ink::MUTED,
            Anchor::Start,
        );
        for m in -(l as i32)..=(l as i32) {
            let [x, y] = slot(l, m);
            stage.rect(
                [x - 0.03, y - 0.05],
                [x + 0.03, y + 0.05],
                kit::pen::HAIR,
                ink::DIM,
                0.9,
                0.,
            );
            stage.arrow(
                [x - 0.012, y + 0.035],
                [x - 0.012, y - 0.035],
                kit::pen::LINE,
                ink::GOLD,
                0.9,
                0.2,
            );
            stage.arrow(
                [x + 0.012, y - 0.035],
                [x + 0.012, y + 0.035],
                kit::pen::LINE,
                ink::COOL,
                0.9,
                0.2,
            );
        }
    }
    stage.tag(
        [0.12, 0.92],
        format!("shell {n}: {} states", run.q(STATES).value()),
        ink::MUTED,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    Graph::<Pure, count::States>::new(
        Axis::new("shell n", 1., 5.),
        Axis::new("states in shell n", 0., 55.),
    )
    .law(|n| STATE * (2. * n.value() * n.value()))
    .now((run.q(N), run.q(STATES)), ink::COOL)
    .done()
}

pub static EXCLUSION_SPEC: Spec = Spec::new(exclusion_form, rows, draw, plot, places);

pub const EXCLUSION: crate::Lens = crate::Lens {
    scale: Some(-10),
    params: EXCLUSION_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("exclusion", "4E", |_| {
        Box::new(Algebra::new(&EXCLUSION_SPEC, EXCLUSION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn shell_n_holds_two_n_squared_and_the_first_n_shells_their_sum() {
        for n in 1..=5 {
            let mut m = Algebra::new(&EXCLUSION_SPEC, EXCLUSION_PARAMS);
            m.set(&[f64::from(n)]);
            m.step(crate::dt!(1. / 60.));
            // Closed forms apart: 2n² (2, 8, 18, 32, 50) and n(n + 1)(2n + 1)/3.
            let nf = f64::from(n);
            assert_eq!(m.run.q(STATES).value(), 2. * nf * nf);
            assert_eq!(m.run.q(HELD).value(), nf * (nf + 1.) * (2. * nf + 1.) / 3.);
            assert_eq!(states_counted(n).0, 2 * n * n);
        }
    }

    #[test]
    fn without_hydrogens_ls_the_sums_the_spins_or_the_square_a_row_breaks() {
        for part in 0..5 {
            let mut m = Algebra::new(&EXCLUSION_SPEC, EXCLUSION_PARAMS);
            m.switch(part, false);
            m.step(crate::dt!(1. / 60.));
            let broken = m
                .observables()
                .iter()
                .any(|o| o.off().is_some_and(|off| off > 0.05));
            assert!(broken, "part {part}");
        }
    }
}
