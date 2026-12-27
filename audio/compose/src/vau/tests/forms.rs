//! How many forms the songs of a style have: its scenes, what each is and how
//! long. Asked of every style by itself, since in a genre a narrow one hides
//! behind its neighbours; and of five times forty songs, since one forty can be
//! lucky or not by two or three.

use super::super::{GENRES, page, style};
use super::scenes;
use std::collections::{BTreeMap, BTreeSet};

/// So many forties of songs are asked of each style, and the mean of them is
/// what it has. (All are kept as sums over the forties.)
const FORTIES: usize = 5;
/// Different forms in forty songs of a style: no old style had fewer.
const IN_FORTY: usize = 16;
/// And in the ten in a row of them that have fewest, which is what somebody
/// hears who goes on pressing Next.
const IN_TEN: usize = 4;

/// Those that have fewer today, with what they have (in forty and in ten, each
/// summed over the forties). This list only gets shorter: none may have fewer
/// still, and one that has enough has to be taken out. (Counted on the dice
/// that keep neighbours three places apart; other dice, other songs.)
const NARROW: &[(&str, &str, usize, usize)] =
    &[("living", "razor", 35, 15), ("living", "weight", 28, 15)];

/// The first songs of each style of a genre, by their forms: of the styles that
/// fall to this part of `parts`.
fn forms(genre: &str, part: usize, parts: usize) -> BTreeMap<String, Vec<String>> {
    let mut by: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for n in 94_000..99_000 {
        if n >= 94_100 && by.values().all(|v| v.len() == 40 * FORTIES) {
            break;
        }
        let said = style(genre, n).unwrap_or_else(|| panic!("{genre} {n} says no style"));
        let of = by.entry(said).or_default();
        if of.len() < 40 * FORTIES {
            of.push(n);
        }
    }
    let form = |n: &u64| {
        let all = scenes(&page(genre, *n).unwrap());
        let form = all.iter().map(|s| format!("{} {}", s.role, s.bars));
        form.collect::<Vec<_>>().join(", ")
    };
    (by.into_iter().skip(part).step_by(parts))
        .map(|(style, all)| (style, all.iter().map(form).collect()))
        .collect()
}

/// Different ones of forty, and the fewest in any ten in a row.
fn different(forms: &[String]) -> (usize, usize) {
    let of = |v: &[String]| v.iter().collect::<BTreeSet<_>>().len();
    let ten = forms.windows(10).map(of).min();
    (of(forms), ten.unwrap_or(0))
}

/// Both, summed over the forties.
fn summed(forms: &[String]) -> (usize, usize) {
    (forms.chunks(40).map(different)).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
}

/// What is wrong with a style that has so many, if anything is.
fn too_narrow(genre: &str, style: &str, (forty, ten): (usize, usize)) -> Option<String> {
    let enough = forty >= IN_FORTY * FORTIES && ten >= IN_TEN * FORTIES;
    let mean = |sum: usize| sum as f64 / FORTIES as f64;
    let has = format!(
        "{:.1} forms in 40 songs, {:.1} in ten in a row",
        mean(forty),
        mean(ten)
    );
    let known = NARROW.iter().find(|x| (x.0, x.1) == (genre, style));
    match known {
        Some(_) if enough => Some(format!("{genre} {style} has {has}: take it off the list")),
        Some(x) if forty < x.2 || ten < x.3 => Some(format!(
            "{genre} {style} has {has}: it had {:.1} and {:.1}",
            mean(x.2),
            mean(x.3)
        )),
        None if !enough => Some(format!("{genre} {style} has {has}")),
        _ => None,
    }
}

fn asked(genre: &str, part: usize, parts: usize) {
    let mut wrong = Vec::new();
    for (style, all) in forms(genre, part, parts) {
        assert_eq!(
            all.len(),
            40 * FORTIES,
            "{genre} {style}: too few songs to ask"
        );
        let had = summed(&all);
        println!(
            "{genre} {style}: {} and {} over {FORTIES} forties",
            had.0, had.1
        );
        wrong.extend(too_narrow(genre, &style, had));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A test for each genre, or for a part of its styles where it has many.
macro_rules! every_style_has_forms_of_its_own {
    ($($name:ident $genre:literal $part:literal of $parts:literal;)*) => {
        $(#[test] fn $name() { asked($genre, $part, $parts); })*

        #[test]
        fn no_genre_is_left_out() {
            let mut left: Vec<(&str, usize)> = Vec::new();
            for genre in GENRES {
                let parts = [$(($genre, $part, $parts)),*];
                let own = parts.iter().filter(|p| p.0 == genre);
                let of = own.clone().map(|p| p.2).max().unwrap_or(1);
                left.extend((0..of).map(|k| (genre, k)).filter(|x| {
                    !own.clone().any(|p| (p.1, p.2) == (x.1, of))
                }));
            }
            assert!(left.is_empty(), "nobody asks {left:?}");
        }
    };
}

every_style_has_forms_of_its_own! {
    breakcore_1 "breakcore" 0 of 4;
    breakcore_2 "breakcore" 1 of 4;
    breakcore_3 "breakcore" 2 of 4;
    breakcore_4 "breakcore" 3 of 4;
    trap "trap" 0 of 1;
    dubstep "dubstep" 0 of 1;
    thall "thall" 0 of 1;
    black_metal "black metal" 0 of 1;
    dungeon_synth "dungeon synth" 0 of 1;
    baroque "baroque" 0 of 1;
    witch_house "witch house" 0 of 1;
    living_1 "living" 0 of 2;
    living_2 "living" 1 of 2;
}

#[test]
fn a_style_of_three_forms_is_caught_and_the_list_only_gets_shorter() {
    let all = 40 * FORTIES;
    let few: Vec<String> = (0..all)
        .map(|n| format!("open 4, full {}", n % 3))
        .collect();
    assert_eq!(summed(&few), (3 * FORTIES, 3 * FORTIES));
    assert!(too_narrow("trap", "any", summed(&few)).is_some());
    // One that has fifteen in every forty, and all the time others: narrow, for
    // all that there are seventy-five in two hundred.
    let slowly: Vec<String> = (0..all)
        .map(|n| format!("full {}", 15 * (n / 40) + n % 15))
        .collect();
    assert_eq!(slowly.iter().collect::<BTreeSet<_>>().len(), 15 * FORTIES);
    assert!(too_narrow("trap", "any", summed(&slowly)).is_some());
    // Many in all, and the same ten times running in every forty.
    let runs: Vec<String> = (0..all)
        .map(|n| format!("full {}", if n % 40 < 10 { 0 } else { n }))
        .collect();
    assert_eq!(summed(&runs), (31 * FORTIES, FORTIES));
    assert!(too_narrow("trap", "any", summed(&runs)).is_some());
    // (One unlucky forty is no narrow style.)
    let enough = (IN_FORTY * FORTIES, IN_TEN * FORTIES);
    assert!(too_narrow("trap", "any", enough).is_none());
    assert!(too_narrow("trap", "any", (enough.0 - 1, enough.1)).is_some());
    for (genre, style, forty, ten) in NARROW {
        assert!(too_narrow(genre, style, (*forty, *ten)).is_none());
        assert!(too_narrow(genre, style, (forty - 1, *ten)).is_some());
        assert!(too_narrow(genre, style, enough).is_some());
        // (Nor is one on it that has enough, or that nobody writes.)
        assert!(*forty < enough.0 || *ten < enough.1, "{genre} {style}");
        let written =
            (94_000..94_100).any(|n| super::super::style(genre, n).as_deref() == Some(*style));
        assert!(written, "{genre} has no {style}");
    }
}

/// Scratch: a page's plan, read without its notes.
mod plan {
    use crate::vau::books::shelf;
    use crate::vau::eval::{Eval, Here, Names, R, Value};
    use crate::vau::music::What;
    use crate::vau::read::{Node, read};
    use crate::vau::{WORDS, prims};
    use std::rc::Rc;

    fn no_notes(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
        let stays = |l: &&Node| l.list().is_none() || l.to_string().contains("(rewrite ");
        let kept: Vec<Node> = x.iter().filter(stays).cloned().collect();
        prims::named("section").unwrap()(ev, call, &kept, here)
    }

    pub fn of(page: &str) -> Result<String, String> {
        let mut ev = Eval::new(Box::new(shelf));
        ev.as_written = true;
        ev.page = "page".into();
        let words = Here {
            names: Rc::default(),
            world: Rc::default(),
        };
        ev.learn(WORDS, &words).map_err(|e| e.to_string())?;
        words.names.set("section".into(), Value::Prim(no_notes));
        let here = Here {
            names: Names::under(&words.names),
            ..words
        };
        for n in &read("page", page).unwrap() {
            ev.eval(n, &here).map_err(|e| e.to_string())?;
        }
        let song = std::mem::take(&mut ev.song);
        let mut on: Vec<_> = (song.music.events.iter())
            .filter(|e| matches!(e.what, What::Section { .. }))
            .collect();
        on.sort_by_key(|e| e.at);
        let one = |e: &&crate::vau::music::Event| {
            let What::Section { role, .. } = &e.what else {
                unreachable!()
            };
            format!("{role} {}", (e.len.to_f64() / song.meter.to_f64()).round())
        };
        Ok(on.iter().map(one).collect::<Vec<_>>().join(", "))
    }
}

#[test]
fn scratch_plans() {
    for genre in GENRES {
        let (mut same, mut other, mut refused) = (0, Vec::new(), Vec::new());
        let (mut slow, mut quick) = (0.0, 0.0);
        for n in 94_000..94_200 {
            let page = page(genre, n).unwrap();
            let t = std::time::Instant::now();
            let all = scenes(&page);
            let whole = all.iter().map(|s| format!("{} {}", s.role, s.bars));
            let whole = whole.collect::<Vec<_>>().join(", ");
            slow += t.elapsed().as_secs_f64();
            let t = std::time::Instant::now();
            let plan = plan::of(&page);
            quick += t.elapsed().as_secs_f64();
            match plan {
                Ok(p) if p == whole => same += 1,
                Ok(p) => other.push(format!("{n}: {p} for {whole}")),
                Err(e) => refused.push(format!("{n}: {e}")),
            }
        }
        println!(
            "PLAN {genre}: {same} same, {} other, {} refused; {:.1} ms for {:.1}",
            other.len(),
            refused.len(),
            5.0 * quick,
            5.0 * slow
        );
        for x in other.iter().take(2).chain(refused.iter().take(3)) {
            println!(
                "PLAN {genre}  {}",
                x.chars().take(260).collect::<String>().replace('\n', " ")
            );
        }
    }
    panic!("counted");
}
