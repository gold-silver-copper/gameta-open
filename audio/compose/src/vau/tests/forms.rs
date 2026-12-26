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

/// The first forty songs of each style of a genre, by their forms.
fn forms(genre: &str) -> BTreeMap<String, Vec<String>> {
    let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for n in 94_000..94_800 {
        if n >= 94_100 && by.values().all(|v| v.len() == 40) {
            break;
        }
        let said = style(genre, n).unwrap_or_else(|| panic!("{genre} {n} says no style"));
        let of = by.entry(said).or_default();
        if of.len() < 40 {
            let all = scenes(&page(genre, n).unwrap());
            let form = all.iter().map(|s| format!("{} {}", s.role, s.bars));
            of.push(form.collect::<Vec<_>>().join(", "));
        }
    }
    by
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

fn asked(genres: impl Iterator<Item = &'static str>) {
    let mut wrong = Vec::new();
    for genre in genres {
        for (style, all) in forms(genre) {
            assert_eq!(all.len(), 40, "{genre} {style}: too few songs to ask");
            let had = different(&all);
            println!("{genre} {style}: {} forms in 40, {} in ten", had.0, had.1);
            wrong.extend(too_narrow(genre, &style, had));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_style_has_forms_of_its_own() {
    asked(GENRES.into_iter().step_by(2));
}

#[test]
fn every_other_style_has_forms_of_its_own() {
    asked(GENRES.into_iter().skip(1).step_by(2));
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

/// Scratch: the law's figures by the old dice or the new, in the law's own
/// forty songs and in four forties further on, and in forty forced ones.
fn counted(genre: &'static str, old: bool) {
    super::super::chance::OLD.store(old, std::sync::atomic::Ordering::Relaxed);
    let which = if old { "OLD" } else { "NEW" };
    let form = |page: &str| -> String {
        let all = scenes(page);
        all.iter().map(|s| format!("{} {}", s.role, s.bars)).collect::<Vec<_>>().join(", ")
    };
    let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut lost = 0;
    for n in 94_000..95_600 {
        if n >= 94_100 && by.values().all(|v| v.len() >= 200) {
            break;
        }
        let Some(said) = style(genre, n) else { lost += 1; continue };
        let of = by.entry(said).or_default();
        if of.len() < 200 {
            of.push(form(&page(genre, n).unwrap()));
        }
    }
    for (style, all) in &by {
        let runs: Vec<String> = all.chunks_exact(40).map(|c| {
            let (a, b) = different(c);
            format!("{a}/{b}")
        }).collect();
        let forced: Vec<String> = (93_040..93_080)
            .filter_map(|n| super::super::styled(genre, style, n).ok())
            .map(|p| form(&p.page))
            .collect();
        let f = different(&forced);
        println!("COUNT {which} {genre}|{style}|{}|forced {}/{} of {}|lost {lost}", runs.join(" "), f.0, f.1, forced.len());
    }
    panic!("shown");
}

macro_rules! counts {
    ($($name:ident $k:literal $old:literal;)*) => { $(#[test] fn $name() { counted(GENRES[$k], $old); })* };
}
counts! {
    count_o0 0 true; count_o1 1 true; count_o2 2 true; count_o3 3 true;
    count_o4 4 true; count_o5 5 true; count_o6 6 true; count_o7 7 true;
    count_n0 0 false; count_n1 1 false; count_n2 2 false; count_n3 3 false;
    count_n4 4 false; count_n5 5 false; count_n6 6 false; count_n7 7 false;
}
