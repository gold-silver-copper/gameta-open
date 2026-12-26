//! How many forms the songs of a style have: its scenes, what each is and how
//! long. Asked of every style by itself, since in a genre a narrow one hides
//! behind its neighbours.

use super::super::{GENRES, page, style};
use super::scenes;
use std::collections::{BTreeMap, BTreeSet};

/// Different forms in forty songs of a style: no old style had fewer.
const IN_FORTY: usize = 16;
/// And in any ten of them in a row, which is what somebody hears who goes on
/// pressing Next: nor fewer than this.
const IN_TEN: usize = 4;

/// Those that have fewer today, with what they have (in forty, in ten). This
/// list only gets shorter: none may have fewer still, and one that has enough
/// has to be taken out. (Living's were counted again when its eighth kind drew
/// every number anew: the same kinds, in other songs.)
const NARROW: &[(&str, &str, usize, usize)] = &[
    ("living", "iron", 7, 3),
    ("living", "night", 11, 4),
    ("living", "razor", 5, 3),
    ("living", "tide", 13, 4),
    ("living", "weight", 5, 2),
];

/// The first forty songs of each style of a genre.
fn numbers(genre: &str) -> BTreeMap<String, Vec<u64>> {
    let mut by: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for n in 94_000..94_800 {
        if n >= 94_100 && by.values().all(|v| v.len() == 40) {
            break;
        }
        let said = style(genre, n).unwrap_or_else(|| panic!("{genre} {n} says no style"));
        let of = by.entry(said).or_default();
        if of.len() < 40 {
            of.push(n);
        }
    }
    by
}

fn form(genre: &str, n: u64) -> String {
    let all = scenes(&page(genre, n).unwrap());
    let form = all.iter().map(|s| format!("{} {}", s.role, s.bars));
    form.collect::<Vec<_>>().join(", ")
}

/// Different ones of all, and the fewest in any ten in a row.
fn different(forms: &[String]) -> (usize, usize) {
    let of = |v: &[String]| v.iter().collect::<BTreeSet<_>>().len();
    let ten = forms.windows(10).map(of).min();
    (of(forms), ten.unwrap_or(0))
}

/// What is wrong with a style that has so many, if anything is.
fn too_narrow(genre: &str, style: &str, (forty, ten): (usize, usize)) -> Option<String> {
    let enough = forty >= IN_FORTY && ten >= IN_TEN;
    let known = NARROW.iter().find(|x| (x.0, x.1) == (genre, style));
    match known {
        Some(_) if enough => Some(format!(
            "{genre} {style} has {forty} forms, {ten} in ten: take it off the list"
        )),
        Some(x) if forty < x.2 || ten < x.3 => Some(format!(
            "{genre} {style} has {forty} forms, {ten} in ten: it had {} and {}",
            x.2, x.3
        )),
        None if !enough => Some(format!(
            "{genre} {style} has {forty} forms in 40 songs, {ten} in ten in a row"
        )),
        _ => None,
    }
}

/// How many tests the styles are dealt out to, one by one.
const PARTS: usize = 4;

fn part(k: usize) {
    let styles = GENRES.into_iter().flat_map(|genre| {
        let all = numbers(genre).into_iter();
        all.map(move |(style, songs)| (genre, style, songs))
    });
    let mut wrong = Vec::new();
    for (genre, style, songs) in styles.skip(k).step_by(PARTS) {
        assert_eq!(songs.len(), 40, "{genre} {style}: too few songs to ask");
        let all: Vec<String> = songs.iter().map(|n| form(genre, *n)).collect();
        let had = different(&all);
        println!("{genre} {style}: {} forms in 40, {} in ten", had.0, had.1);
        wrong.extend(too_narrow(genre, &style, had));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

macro_rules! every_style_has_forms_of_its_own {
    ($($name:ident $k:literal;)*) => {
        $(#[test] fn $name() { part($k); })*

        #[test]
        fn no_part_of_them_is_left_out() {
            let asked = [$($k),*];
            assert!(asked.into_iter().eq(0..PARTS), "{asked:?} of {PARTS}");
        }
    };
}

every_style_has_forms_of_its_own! {
    every_style_has_forms_1 0; every_style_has_forms_2 1;
    every_style_has_forms_3 2; every_style_has_forms_4 3;
}

#[test]
fn a_style_of_three_forms_is_caught_and_the_list_only_gets_shorter() {
    let few: Vec<String> = (0..40).map(|n| format!("open 4, full {}", n % 3)).collect();
    assert_eq!(different(&few), (3, 3));
    assert!(too_narrow("trap", "any", different(&few)).is_some());
    // Many in all, and the same ten times running.
    let runs: Vec<String> = (0..40)
        .map(|n| format!("full {}", if n < 10 { 0 } else { n }))
        .collect();
    assert_eq!(different(&runs), (31, 1));
    assert!(too_narrow("trap", "any", different(&runs)).is_some());
    assert!(too_narrow("trap", "any", (IN_FORTY, IN_TEN)).is_none());
    for (genre, style, forty, ten) in NARROW {
        assert!(too_narrow(genre, style, (*forty, *ten)).is_none());
        assert!(too_narrow(genre, style, (forty - 1, *ten)).is_some());
        assert!(too_narrow(genre, style, (IN_FORTY, IN_TEN)).is_some());
        // (Nor is one on it that has enough, or that nobody writes.)
        assert!(*forty < IN_FORTY || *ten < IN_TEN, "{genre} {style}");
        let written =
            (94_000..94_100).any(|n| super::super::style(genre, n).as_deref() == Some(*style));
        assert!(written, "{genre} has no {style}");
    }
}
