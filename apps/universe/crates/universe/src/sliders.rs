//! Does every slider matter? Each lens is run with one slider at its least and again at its
//! most (every other at its start), from the same seed, for [`SETTLE`] seconds; and once more
//! at its least from another seed, for what chance alone changes. Then what the student sees
//! is compared. A slider matters *clearly* when, beyond what chance alone changes, at least
//! one of:
//!
//! - a row of numbers moves by a tenth of its size or more;
//! - a curve of the plot moves by a twentieth of its axis or more, on average over its points
//!   (or an axis's range moves by a tenth);
//! - the picture's shapes move by a fiftieth of its width or more on average, or their number
//!   changes by a tenth, or their colours by a tenth (for a picture in three dimensions, the
//!   numbers its scene is drawn from move by a twentieth of their size).
//!
//! [`UNCLEAR`] lists the sliders that do not yet, each with why; the test keeps it exact, so
//! it can only shrink as the lenses are fixed.

use crate::{Model, Plot, Stage, lenses};

/// Seconds each run settles before it is compared.
pub const SETTLE: f64 = 20.;
/// The step of the runs, s.
const DT: f64 = 1. / 20.;

/// What one slider does from its least to its most, beyond what chance alone does: the
/// largest change of a row (a share of its size), of a curve (a share of its axis) and of the
/// picture (a share of its width).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effect {
    pub row: f64,
    pub plot: f64,
    pub picture: f64,
}

impl Effect {
    /// Whether the change is clear (see the module's words).
    pub fn clear(&self) -> bool {
        self.row >= 0.1 || self.plot >= 0.05 || self.picture >= 0.02
    }
}

/// One run of `lens` from `seed` with slider `i` at `v`, settled.
fn settled(lens: &crate::Lens, seed: u64, i: usize, v: f64) -> Box<dyn Model> {
    let mut m = lens.start(seed);
    let mut values = lens.defaults();
    if let Some(slot) = values.get_mut(i) {
        *slot = v;
    }
    m.set(&values);
    let steps = (SETTLE / DT).round() as usize;
    for _ in 0..steps {
        m.step(crate::dt!(DT));
    }
    m
}

/// Each row's change between two runs, as a share of the larger of its two sizes.
fn rows(a: &dyn Model, b: &dyn Model) -> Vec<(String, f64)> {
    let (oa, ob) = (a.observables(), b.observables());
    oa.iter()
        .filter_map(|x| {
            let y = ob.iter().find(|y| y.same_row(x))?;
            let size = x.value().abs().max(y.value().abs());
            (size > 1e-12 && x.value().is_finite() && y.value().is_finite())
                .then(|| (x.name().to_owned(), (x.value() - y.value()).abs() / size))
        })
        .collect()
}

/// Each curve's change between two plots, on average over its points, as a share of the y
/// axis; and the axes' ranges'.
fn plots(a: &Plot, b: &Plot) -> Vec<(String, f64)> {
    let span = |p: &Plot| (p.y.max - p.y.min).abs().max(1e-12);
    let axes = [
        (a.x.max - a.x.min, b.x.max - b.x.min),
        (a.y.max - a.y.min, b.y.max - b.y.min),
    ]
    .iter()
    .map(|(p, q)| (p - q).abs() / p.abs().max(q.abs()).max(1e-12))
    .fold(0., f64::max);
    let mut out = vec![("axes".to_owned(), axes)];
    out.extend(a.series.iter().filter_map(|s| {
        let t = b.series.iter().find(|t| t.name == s.name)?;
        let n = s.points.len().min(t.points.len());
        if n == 0 {
            let d = if s.points.len() == t.points.len() {
                0.
            } else {
                1.
            };
            return Some((s.name.to_owned(), d));
        }
        let sum: f64 = s
            .points
            .iter()
            .zip(&t.points)
            .map(|(p, q)| (p[1] - q[1]).abs())
            .filter(|d| d.is_finite())
            .sum();
        Some((s.name.to_owned(), sum / n as f64 / span(a).max(span(b))))
    }));
    out
}

/// How the picture changed between two runs, item by item: in three dimensions, the mean
/// change of the numbers its scene is drawn from against their size, and its camera turned;
/// then the flat picture (which shows the same things, so a count of them changed shows in it
/// too): its shapes' mean move as a share of the stage's width, the most any one moved, a
/// change in their number, in their colours. Each weighed so that a clear change is 0.02.
fn pictures(a: &dyn Model, b: &dyn Model) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    if let (Some(x), Some(y)) = (a.solid(), b.solid()) {
        let n = x.data.len().max(y.data.len()).max(1);
        let size = x
            .data
            .iter()
            .chain(&y.data)
            .map(|v| v.abs())
            .fold(1e-6f32, f32::max);
        let moved: f32 = (0..n)
            .map(|i| {
                let p = x.data.get(i).copied().unwrap_or(0.);
                let q = y.data.get(i).copied().unwrap_or(0.);
                (p - q).abs()
            })
            .sum();
        out.push(("scene".to_owned(), f64::from(moved / n as f32 / size * 0.4)));
        // A radian turned is the whole width moved.
        let turned = (x.view.yaw - y.view.yaw).abs() + (x.view.pitch - y.view.pitch).abs();
        out.push(("camera".to_owned(), f64::from(turned) * 0.2));
    }
    let (mut sa, mut sb) = (Stage::default(), Stage::default());
    a.draw(&mut sa);
    b.draw(&mut sb);
    let (na, nb) = (sa.sprites.len(), sb.sprites.len());
    let count = (na as f64 - nb as f64).abs() / na.max(nb).max(1) as f64;
    out.push(("count".to_owned(), count * 0.2));
    let n = na.min(nb);
    if n > 0 {
        let (mut moved, mut tint, mut most) = (0f64, 0f64, 0f64);
        for (p, q) in sa.sprites.iter().zip(&sb.sprites) {
            let d = |u: [f32; 2], v: [f32; 2]| f64::from((u[0] - v[0]).hypot(u[1] - v[1]));
            let m = d(p.a, q.a) + d(p.b, q.b) + f64::from((p.size - q.size).abs());
            moved += m;
            most = most.max(m);
            tint += p
                .color
                .iter()
                .zip(q.color)
                .map(|(x, y)| f64::from((x - y).abs()))
                .fold(0., f64::max)
                .max(f64::from((p.alpha - q.alpha).abs()));
        }
        let width = f64::from(crate::WIDTH);
        out.push(("moved".to_owned(), moved / n as f64 / width));
        out.push(("one moved".to_owned(), most / width * 0.1));
        out.push(("colour".to_owned(), tint / n as f64 * 0.2));
    }
    out
}

/// The largest of each item's change beyond what chance alone changes the same item.
fn beyond(effect: &[(String, f64)], chance: &[(String, f64)]) -> f64 {
    effect
        .iter()
        .map(|(name, e)| {
            let n = chance
                .iter()
                .find(|(m, _)| m == name)
                .map_or(0., |(_, n)| *n);
            (e - n).max(0.)
        })
        .fold(0., f64::max)
}

/// What slider `i` of `lens` does from its least to its most, beyond chance alone.
pub fn effect(lens: &crate::Lens, i: usize) -> Option<Effect> {
    let p = lens.params.get(i)?;
    let (a, b) = (settled(lens, 7, i, p.min()), settled(lens, 7, i, p.max()));
    let chance = settled(lens, 8, i, p.min());
    let (a, b, chance) = (a.as_ref(), b.as_ref(), chance.as_ref());
    Some(Effect {
        row: beyond(&rows(a, b), &rows(a, chance)),
        plot: beyond(
            &plots(&a.plot(), &b.plot()),
            &plots(&a.plot(), &chance.plot()),
        ),
        picture: beyond(&pictures(a, b), &pictures(a, chance)),
    })
}

/// Every slider of every lens that does not change what is seen clearly, with its effect.
pub fn unclear() -> Vec<(&'static str, &'static str, Effect)> {
    unclear_part(0, 1)
}

/// [`unclear`] over one of `parts` shares of the lenses (the lens's place in the registry
/// modulo `parts`), so the whole can be checked in pieces.
pub fn unclear_part(part: usize, parts: usize) -> Vec<(&'static str, &'static str, Effect)> {
    let all = lenses();
    let jobs: Vec<(&'static crate::Lens, usize)> = all
        .iter()
        .enumerate()
        .filter(|(n, _)| n % parts.max(1) == part)
        .flat_map(|(_, l)| (0..l.params.len()).map(move |i| (*l, i)))
        .collect();
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    // Dealt round-robin, so the slow lenses (neighbours in the registry) share the threads.
    let jobs = &jobs;
    let mut out: Vec<(&'static str, &'static str, Effect)> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                s.spawn(move || {
                    jobs.iter()
                        .skip(t)
                        .step_by(threads)
                        .filter_map(|(l, i)| {
                            let e = effect(l, *i)?;
                            let name = l.params.get(*i)?.name();
                            (!e.clear()).then_some((l.key, name, e))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap_or_default())
            .collect()
    });
    out.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    out
}

/// The sliders that do not yet change what is seen clearly: lens key and slider name.
/// - inequality's stake sets how fast the town comes to its spread, not the spread: settled,
///   the least and the most stake look alike (Gini 0.504 and 0.500 from one seed); its plot
///   shows only the settled Lorenz curve.
pub const UNCLEAR: &[(&str, &str)] = &[("inequality", "stake, of what each began with")];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::PARTS;

    /// Every slider of every lens changes a row, the plot or the picture clearly from its least
    /// to its most, except those listed in [`UNCLEAR`]; a listed one that now does is taken off.
    /// Checked in [`PARTS`] parts of the lenses, each its own test.
    fn sliders_of_part_change_what_is_seen_or_are_listed(part: usize) {
        let mine: Vec<&str> = lenses()
            .iter()
            .enumerate()
            .filter(|(n, _)| n % PARTS == part)
            .map(|(_, l)| l.key)
            .collect();
        let found = unclear_part(part, PARTS);
        for (k, n, e) in &found {
            println!(
                "unclear {k} | {n} | row {:.3} plot {:.3} picture {:.4}",
                e.row, e.plot, e.picture
            );
        }
        let now: Vec<(&str, &str)> = found.iter().map(|(k, n, _)| (*k, *n)).collect();
        let fresh: Vec<_> = now.iter().filter(|x| !UNCLEAR.contains(x)).collect();
        let fixed: Vec<_> = UNCLEAR
            .iter()
            .filter(|x| mine.contains(&x.0) && !now.contains(x))
            .collect();
        assert!(
            fresh.is_empty() && fixed.is_empty(),
            "newly unclear {fresh:?}, now clear {fixed:?}"
        );
    }

    macro_rules! slider_parts {
        ($($name:ident => $i:expr),+ $(,)?) => {
            $(#[test] fn $name() { sliders_of_part_change_what_is_seen_or_are_listed($i); })+
        };
    }

    slider_parts!(
        every_slider_changes_what_is_seen_or_is_listed_part_1_of_16 => 0,
        every_slider_changes_what_is_seen_or_is_listed_part_2_of_16 => 1,
        every_slider_changes_what_is_seen_or_is_listed_part_3_of_16 => 2,
        every_slider_changes_what_is_seen_or_is_listed_part_4_of_16 => 3,
        every_slider_changes_what_is_seen_or_is_listed_part_5_of_16 => 4,
        every_slider_changes_what_is_seen_or_is_listed_part_6_of_16 => 5,
        every_slider_changes_what_is_seen_or_is_listed_part_7_of_16 => 6,
        every_slider_changes_what_is_seen_or_is_listed_part_8_of_16 => 7,
        every_slider_changes_what_is_seen_or_is_listed_part_9_of_16 => 8,
        every_slider_changes_what_is_seen_or_is_listed_part_10_of_16 => 9,
        every_slider_changes_what_is_seen_or_is_listed_part_11_of_16 => 10,
        every_slider_changes_what_is_seen_or_is_listed_part_12_of_16 => 11,
        every_slider_changes_what_is_seen_or_is_listed_part_13_of_16 => 12,
        every_slider_changes_what_is_seen_or_is_listed_part_14_of_16 => 13,
        every_slider_changes_what_is_seen_or_is_listed_part_15_of_16 => 14,
        every_slider_changes_what_is_seen_or_is_listed_part_16_of_16 => 15,
    );

    /// Every listed slider names a lens that has it, so no entry of [`UNCLEAR`] falls
    /// between the parts unchecked.
    #[test]
    fn every_listed_slider_is_a_slider_of_a_lens() {
        for (k, n) in UNCLEAR {
            assert!(
                lenses()
                    .iter()
                    .any(|l| l.key == *k && l.params.iter().any(|p| p.name() == *n)),
                "{k} | {n}"
            );
        }
    }

    /// The measure itself: a slider that changes nothing is not clear; one that moves a row
    /// by half is.
    #[test]
    fn the_measure_tells_nothing_from_something() {
        let none = Effect {
            row: 0.,
            plot: 0.,
            picture: 0.,
        };
        assert!(!none.clear());
        assert!(Effect { row: 0.5, ..none }.clear());
        assert!(
            Effect {
                picture: 0.05,
                ..none
            }
            .clear()
        );
    }

    /// Two runs' rows are paired by what each is, its name and what it checks: a theorem's
    /// check that took a row's name at the other setting is not that row.
    #[test]
    fn rows_of_two_runs_are_paired_by_what_they_are() {
        struct Rows(crate::Observable);
        impl Model for Rows {
            fn set(&mut self, _: &[f64]) {}
            fn step(&mut self, _: crate::Dt) {}
            fn observables(&self) -> Vec<crate::Observable> {
                vec![self.0]
            }
            fn draw(&self, _: &mut crate::Stage) {}
            fn plot(&self) -> Plot {
                crate::kit::LawPlot::new(crate::Axis::new("", 0., 1.), crate::Axis::new("", 0., 1.))
                    .done()
            }
        }
        let level =
            |x: f64| crate::Row::new("level", crate::units::Q::<crate::units::Pure>::new(x));
        let (row, check) = (level(2.).row(), level(9.).checks("a theorem").row());
        assert!(rows(&Rows(row), &Rows(check)).is_empty(), "paired by name");
    }
}
