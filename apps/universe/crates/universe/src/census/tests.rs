use super::*;
use crate::units::{Metre, Pure, Q};
use crate::{Count, Observable, Param, Range, Row, Slider};

/// The census's entries as they stood when it was taken (kind, lens, what), one a line: a
/// loose end fixed is taken off its line; a new one is not added.
const HELD: &str = include_str!("held.tsv");

fn pack() -> Pack {
    Pack::from_bytes(include_bytes!("../../../../content/atlas.pack"))
        .unwrap_or_else(|e| panic!("{e}"))
}

/// The entries of lines of the held form.
fn entries(text: &str) -> BTreeSet<(String, String, String)> {
    text.lines()
        .filter_map(|l| {
            let mut f = l.splitn(3, '\t');
            let (k, lens) = (f.next()?, f.next()?);
            Some((
                k.to_owned(),
                lens.to_owned(),
                f.next().unwrap_or("").to_owned(),
            ))
        })
        .collect()
}

/// The census as taken now is the held one, entry by entry: an entry that is new fails, and
/// one fixed fails until its line is taken off the held list.
#[test]
fn the_census_only_shrinks() {
    let census = take(&pack()).unwrap_or_else(|e| panic!("{e}"));
    // Every kind found is one the report totals and tables (`Kind::ALL` is kept by hand).
    let unlisted: Vec<_> = census
        .entries
        .iter()
        .filter(|e| !Kind::ALL.contains(&e.kind))
        .collect();
    assert!(
        unlisted.is_empty(),
        "kinds missing from Kind::ALL: {unlisted:?}"
    );
    let (now, held) = (entries(&census.held()), entries(HELD));
    let show = |v: Vec<&(String, String, String)>| {
        let n = v.len();
        let mut s: Vec<String> = v
            .into_iter()
            .take(40)
            .map(|(k, l, w)| format!("{k}\t{l}\t{w}"))
            .collect();
        if n > 40 {
            s.push(format!("… and {} more", n - 40));
        }
        s.join("\n")
    };
    let new: Vec<_> = now.difference(&held).collect();
    let fixed: Vec<_> = held.difference(&now).collect();
    assert!(
        new.is_empty() && fixed.is_empty(),
        "new loose ends (fix them):\n{}\nfixed (take their lines off census/held.tsv):\n{}",
        show(new),
        show(fixed)
    );
}

/// A row is typed when made from a quantity of its unit's type (a `Row`, a `Count`) or handed
/// its unit by a form (`unit`); a bare number is not, even given a unit's name. A slider is
/// typed when made by `Slider`.
#[test]
#[allow(deprecated)]
fn typed_means_made_from_a_type() {
    assert!(Row::new("r", Q::<Pure>::new(1.)).row().typed());
    assert!(Row::mean("m", &[Q::<Metre>::new(1.)]).row().typed());
    assert!(Count::new("c", 3, "heads").row().typed());
    assert!(!Observable::new("o", 1.).unit(Measure::PURE).typed());
    assert!(!Observable::new("o", 1.).typed());
    assert!(!Observable::new("o", 1.).of::<Metre>().typed());
    assert!(!Observable::new("o", 1.).word("heads").typed());
    let p = Param::new("p", 0., 1., 0.5);
    assert!(!p.typed() && !p.of::<Metre>().typed());
    assert!(
        Slider::<Metre>::new(0, Range::new("p", 0., 1., 0.5))
            .param
            .typed()
    );
}

/// The likeness of titles and keys: plurals and small words aside, and hyphens and a final s
/// of keys; a letter changed is another key.
#[test]
fn alike_is_the_same_words_or_the_same_key() {
    assert_eq!(words("The line: slopes"), words("Lines: a slope"));
    assert_ne!(words("Lines"), words("Sines"));
    assert_eq!(bare("linear-system"), bare("linear-systems"));
    assert_ne!(bare("line"), bare("sine"));
    assert_ne!(bare("rc-circuit"), bare("lc-circuit"));
}

/// One unit written two ways is the same symbol but for spaces and dots; K and °C are two.
#[test]
fn a_unit_spelled_two_ways_differs_only_in_spaces_and_dots() {
    let m = |symbol| Measure {
        symbol,
        ..Measure::PURE
    };
    assert_eq!(spelled(m("mPa s")), spelled(m("mPa·s")));
    assert_ne!(spelled(m("K")), spelled(m("°C")));
}

/// Every loose end that stays says why (a rule of `census/honest.tsv` gives it a reason), and
/// every rule is the reason of some entry still held: a rule outliving its entries is taken off.
#[test]
fn every_entry_left_is_honest_with_its_reason() {
    let held = entries(HELD);
    let unsaid: Vec<String> = held
        .iter()
        .filter(|(k, l, w)| honest(k, l, w).is_none())
        .map(|(k, l, w)| format!("{k}\t{l}\t{w}"))
        .collect();
    assert!(unsaid.is_empty(), "no reason yet:\n{}", unsaid.join("\n"));
    let used: BTreeSet<&str> = held
        .iter()
        .filter_map(|(k, l, w)| honest(k, l, w))
        .collect();
    let idle: Vec<_> = honest_rules()
        .iter()
        .copied()
        .filter(|r| !used.contains(r.3))
        .map(|r| format!("{}\t{}\t{}", r.0, r.1, r.2))
        .collect();
    assert!(
        idle.is_empty(),
        "rules no entry needs:\n{}",
        idle.join("\n")
    );
}

/// A slider with no letter says why on its own: every such entry's reason comes from a rule
/// that names its lens and its slider, never one reason for all; and a slider the lens's pinned
/// law writes carries the law's letter (thin-lens's object distance is its d_o).
#[test]
fn a_slider_without_a_letter_says_why_on_its_own() {
    let mut wrong = Vec::new();
    for (k, l, w) in entries(HELD).iter().filter(|e| e.0 == "slider-no-letter") {
        let rule = honest_rules()
            .iter()
            .copied()
            .find(|(rk, rl, rw, _)| rk == k && covers(rl, l) && (*rw == "*" || rw == w));
        if !rule.is_some_and(|(_, rl, rw, _)| rl == l && rw == w) {
            wrong.push(format!("{l}\t{w}: {rule:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let symbol = |key: &str, name: &str| {
        crate::lens(key)
            .and_then(|l| l.params.iter().find(|p| p.name() == name))
            .map(|p| p.symbol())
    };
    assert_eq!(symbol("thin-lens", "object distance"), Some("d_o"));
}

/// A reason or letter that can be checked against its model is true. A slider lettered as a
/// letter of its law is that letter at every setting: closed-pipe's note slider picks m, the
/// law's n is 2m − 1, so it carries no n. Draining-tank's hole does not set the speed out
/// (√(2gh) at either hole, about 4.43 m/s at 1 m) but how fast the tank empties.
#[test]
fn a_reason_that_can_be_checked_is_true() {
    use crate::phys::fluids::Draining;
    use crate::phys::waves::ClosedPipe;
    let reason = |l: &str, w: &str| {
        honest_rules()
            .iter()
            .copied()
            .find(|(k, rl, rw, _)| *k == "slider-no-letter" && *rl == l && *rw == w)
            .map(|r| r.3)
    };
    let note = crate::lens("closed-pipe")
        .and_then(|l| l.params.iter().find(|p| p.name() == "which note"))
        .map(|p| p.symbol());
    for m in [1., 2., 3.] {
        let mut pipe = ClosedPipe::new();
        pipe.set(&[0.5, m, 20.]);
        if note == Some("n") {
            assert_eq!(pipe.n().value(), m, "the slider lettered n is not n at {m}");
        }
    }
    let hole = reason("draining-tank", "hole's share of the tank's width").unwrap_or_default();
    let tank = |share: f64| {
        let mut d = Draining::new();
        d.set(&[1., share]);
        let jet = d.jet().value();
        d.advance(crate::dt!(0.5));
        (jet, d.depth().value())
    };
    let (small, large) = (tank(1.), tank(10.));
    assert!((small.0 - large.0).abs() < 1e-12 && (small.0 - 4.43).abs() < 0.01);
    assert!(small.1 > large.1 + 0.01, "{small:?} {large:?}");
    assert!(!hole.contains("sets the speed"), "{hole}");
    assert!(hole.contains("empt"), "{hole}");
}

/// Bare-number state is typed (its unit, a count's word, or a pure number as `Pure`) or kept
/// private where no type carries it: the honest list holds no writable bare-number state of a
/// named lens but a true pure number, its reason saying so.
#[test]
fn bare_number_state_is_honest_only_as_a_pure_number() {
    let wrong: Vec<String> = honest_rules()
        .iter()
        .copied()
        .filter(|(k, l, _, why)| {
            *k == "f64-state" && *l != "*" && !why.starts_with("A pure number")
        })
        .map(|(_, l, w, _)| format!("{l}\t{w}"))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A concept's law as code ([`crate::law::Law`]) is written once, in the file of that concept's
/// own lens: an answer given in its name anywhere else would be its law typed again.
#[test]
fn a_law_is_given_only_by_its_own_lens_file() {
    let paths = source::paths().unwrap_or_else(|e| panic!("{e}"));
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut found: Vec<(String, String)> = Vec::new();
    for dir in ["universe-math/src", "universe-physics/src"] {
        for (path, text) in source::rust_files(&root.join(dir)).unwrap_or_else(|e| panic!("{e}")) {
            let given = text
                .split("Law::new(\"")
                .skip(1)
                .chain(text.split("Law::theorem(\"").skip(1));
            for part in given {
                if let Some(key) = part.split('"').next() {
                    let rel = path
                        .strip_prefix(&root)
                        .map_or(String::new(), |p| p.to_string_lossy().into_owned());
                    found.push((key.to_owned(), rel));
                }
            }
        }
    }
    assert!(!found.is_empty(), "no law found: the scan reads nothing");
    for (key, file) in &found {
        assert_eq!(
            found.iter().filter(|(k, _)| k == key).count(),
            1,
            "{key}: given by more than one law"
        );
        assert_eq!(
            paths.get(key.as_str()),
            Some(file),
            "{key}: given from {file}"
        );
    }
}
#[test]
fn a_row_scored_once_it_has_settled_is_a_row_against_a_law() {
    // Vapour scores its pressure once the vapour has settled (after a few seconds): the run
    // has a row against its law, though its first sample has none.
    let samples = super::samples(crate::lens("vapour").unwrap());
    assert!(samples[0].iter().all(|o| o.predicted().is_none()));
    assert!(super::scored(&samples));
}

/// Every name given a letter is of a letter of a pinned law: a row under a key the pack does
/// not pin, or of a letter its law does not have, is never shown.
#[test]
fn every_named_letter_is_of_a_pinned_law() {
    let pack = pack();
    let dead: Vec<String> = letters::NAMED
        .iter()
        .flat_map(|(k, list)| {
            let law = pack.formula_by_key(k).map(letters::of_law);
            list.iter()
                .filter(move |(l, _, _)| {
                    !law.as_ref().is_some_and(|law| law.iter().any(|x| x == l))
                })
                .map(move |(l, _, _)| format!("{k} {l}"))
        })
        .collect();
    assert!(dead.is_empty(), "{} dead: {dead:?}", dead.len());
}

/// The census reads each row as what it is, its name and what it checks: a theorem's check
/// that shares a row's name is a row of its own, never folded into it.
#[test]
fn a_check_sharing_a_rows_name_is_its_own_row() {
    let level = |x: f64| Row::new("level", Q::<Pure>::new(x)).against(Q::new(2.));
    let samples = vec![
        vec![level(2.).row(), level(9.).checks("a theorem").row()],
        vec![level(2.).row(), level(9.).checks("a theorem").row()],
    ];
    assert_eq!(rows(&samples).len(), 2);
    // The check (9 against 2) reads its own readings, never the row of its name's (2 against
    // 2): it is no tautology.
    assert!(!tautological(
        &samples,
        &level(9.).checks("a theorem").row()
    ));
}
