//! Every style of every genre is written, scored and lowered to its last bar, takes
//! and all, whatever sounds its players are dealt: ten songs each, side by side.

use super::super::books::{DUBSTEP_STYLES, STYLES, TRAP_STYLES, WORLDS};
use super::super::{GENRES, piece, styled};
use crate::pattern::lower::lower_unrecorded;

const EACH: u64 = 10;

/// The styles of a genre by name; none where it has no names for them.
pub(super) fn styles(genre: &str) -> Vec<&'static str> {
    let book = genre.replace(' ', "-");
    match genre {
        "breakcore" => WORLDS.iter().map(|s| s.0).collect(),
        "dubstep" => DUBSTEP_STYLES.iter().map(|s| s.0).collect(),
        "trap" => TRAP_STYLES.iter().map(|s| s.0).collect(),
        _ => (STYLES.iter().filter(|s| s.0 == book))
            .map(|s| s.1)
            .collect(),
    }
}

fn plays(genre: &str) {
    assert!(GENRES.contains(&genre), "{genre}");
    let named: Vec<Option<&str>> = match styles(genre) {
        all if all.is_empty() => vec![None],
        all => all.into_iter().map(Some).collect(),
    };
    let (mut wrong, mut dealt) = (Vec::new(), false);
    for style in named {
        // (Where a genre does not name its kinds, more of it are asked for.)
        for n in 0..if style.is_some() { EACH } else { 4 * EACH } {
            let made = match style {
                Some(style) => styled(genre, style, n),
                None => piece(genre, n),
            };
            dealt |= (made.as_ref()).is_ok_and(|p| p.page.contains("(phrase sound-of-"));
            let lowered = made.and_then(|p| match lower_unrecorded(&p.score) {
                Ok(_) => Ok(()),
                Err(e) => Err(format!("{genre} {n}: it cannot be lowered: {e}")),
            });
            if let Err(why) = lowered {
                wrong.push(format!("{}: {why}", style.unwrap_or(genre)));
            }
        }
    }
    // (An instrument whose name begins with a number, as a phrase.)
    if genre == "trap" {
        let made = styled(genre, "atlanta", 500);
        let page = made.as_ref().map(|p| p.page.clone()).unwrap_or_default();
        assert!(page.contains("(808-spinz"), "{page}");
        let lowered = made.map(|p| lower_unrecorded(&p.score).map(|_| ()));
        if !matches!(lowered, Ok(Ok(()))) {
            wrong.push(format!("atlanta 500: {lowered:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} do not play: {wrong:#?}", wrong.len());
    assert!(dealt, "nobody has a sound of their own in {genre}");
}

macro_rules! genres {
    ($($law:ident $genre:literal,)*) => {
        $(#[test]
        fn $law() {
            plays($genre);
        })*

        #[test]
        fn no_genre_is_forgotten() {
            assert_eq!([$($genre),*], GENRES);
        }
    };
}

genres! {
    every_breakcore_plays "breakcore",
    every_trap_plays "trap",
    every_dubstep_plays "dubstep",
    every_thall_plays "thall",
    every_black_metal_plays "black metal",
    every_dungeon_synth_plays "dungeon synth",
    every_baroque_plays "baroque",
    every_living_plays "living",
    every_witch_house_plays "witch house",
}
