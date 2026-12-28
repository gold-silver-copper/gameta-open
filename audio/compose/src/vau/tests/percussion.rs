//! Somebody beside the kit with bare hands: four strokes that every skin of the chair
//! has, two hands, and a line that leaves the kit its places.

use super::super::books::shelf;
use super::super::chairs::{CHAIRS, rows, who_can};
use super::super::music::{Palm, What};
use super::super::{page_as, play, song};
use std::collections::BTreeSet;

fn refused(who: &str, grid: &str) -> Option<String> {
    let page = format!(
        "(song t (bpm 120) (key d minor) (players (v {who})) (section 1 full (v (grid {grid}))))"
    );
    let song = song("page", &page, shelf).unwrap_or_else(|f| panic!("{f}"));
    play::score(&song).err().map(|why| why.0)
}

#[test]
fn every_hand_has_the_four_strokes_and_sits_in_no_other_chair() {
    let chair = |name: &str| CHAIRS.iter().find(|c| c.0 == name).unwrap();
    let hands: BTreeSet<&str> = (who_can(chair("percussion"), None, (0, 0)).iter())
        .map(|r| &*r.name)
        .collect();
    assert_eq!(hands, ["bongo", "conga", "darbuka", "kendang"].into());
    for who in &hands {
        for word in ["tone", "slap", "mute", "tap"] {
            let line = format!("({word} \"X---x---o---2---\")");
            assert_eq!(refused(who, &line), None, "{who}, {word}");
        }
    }
    let elsewhere: Vec<(&str, &str)> = (CHAIRS.iter())
        .filter(|c| c.0 != "percussion")
        .flat_map(|c| {
            who_can(c, None, (-3, 3))
                .into_iter()
                .map(|r| (c.0, &*r.name))
        })
        .filter(|(_, name)| hands.contains(name))
        .collect();
    assert_eq!(elsewhere, []);
    assert!(rows().iter().any(|r| r.kin == "percussion"));
}

#[test]
fn there_are_two_hands_and_each_strikes_its_own() {
    let two = "(tone \"x---\") (slap \"x---\")";
    assert_eq!(refused("conga", two), None);
    // (Three at once; a stick's stroke for a hand, and a hand's for sticks.)
    let three = refused("conga", &format!("{two} (tap \"x---\")")).unwrap();
    assert!(three.contains("two hands"), "{three}");
    let kick = refused("conga", "(kick \"x---\")").unwrap();
    assert!(kick.contains("no kit"), "{kick}");
    let slap = refused("tight-kit", "(slap \"x---\")").unwrap();
    assert!(slap.contains("no hand drum"), "{slap}");
}

/// Who stands so far under the others is lifted as they are, but not by a sub: that lies
/// below a hand and covers none of it.
#[test]
fn a_hand_stands_as_far_under_a_full_drop_as_under_a_thin_one() {
    let moved = |kit: i32, wub: i32, sub: i32| {
        let page = format!(
            "(song t (bpm 140) (key d minor) (players (drums tight-kit (level {kit})) \
             (wub plain-bass (level {wub})) (sub 808-bass (level {sub})) (skin conga (under 15))) \
             (section 2 full (drums (grid (kick \"X-------\") (snare \"----X---\"))) \
             (wub (loop (tune (1 2) (3 2)))) (sub (loop (tune (1 4)))) \
             (skin (grid (tone \"--x---x-\")))))"
        );
        let song = song("page", &page, shelf).unwrap_or_else(|f| panic!("{f}"));
        play::stands(&song, &play::plan(&song).unwrap())["skin"]
    };
    let thin = moved(0, 0, 0);
    let near = |is: f32, asked: f32| (is - asked).abs() < 0.05;
    let (full, deep) = (moved(4, 4, 0), moved(0, 0, 9));
    assert!(near(full, thin + 4.0), "{thin}, {full} in a fuller one");
    assert!(near(deep, thin), "{thin}, {deep} over a loud sub");
}

/// Deep's hand leaves the kick and the snare their places, is not in every song, and in
/// none from the first bar to the last.
#[test]
fn a_hand_rests_where_the_kit_strikes() {
    let (mut with, mut wrong) = (0, Vec::new());
    for n in 93_040..93_080 {
        let page = page_as("dubstep", "deep", n).unwrap();
        let song = song("page", &page, shelf).unwrap_or_else(|f| panic!("{n}: {f}"));
        let step = |at: crate::pattern::time::Q| (at.to_f64() * 16.0 + 1e-6).floor() as i64;
        let events = || song.music.events.iter();
        let hand: BTreeSet<i64> = events()
            .filter(|e| matches!(e.what, What::Palm { .. }))
            .map(|e| step(e.at))
            .collect();
        if hand.is_empty() {
            continue;
        }
        with += 1;
        let words = events().filter_map(|e| match e.what {
            What::Palm { stroke, .. } => Some(stroke),
            _ => None,
        });
        if words.collect::<BTreeSet<Palm>>().len() < 3 {
            wrong.push(format!("{n}: fewer than three strokes"));
        }
        use synth::instruments::node::Drum;
        let kit: BTreeSet<i64> = events()
            .filter(|e| match e.what {
                What::Hit { drum, vel, .. } => {
                    matches!(drum, Drum::Kick | Drum::Snare) && vel > 0.6
                }
                _ => false,
            })
            .map(|e| step(e.at))
            .collect();
        let both = hand.intersection(&kit).count();
        if 20 * both > hand.len() {
            wrong.push(format!(
                "{n}: {both} of {} strokes on the kit's",
                hand.len()
            ));
        }
        let bars = |all: &BTreeSet<i64>| all.iter().map(|s| s / 16).collect::<BTreeSet<_>>().len();
        if 4 * bars(&hand) > 3 * bars(&kit) {
            wrong.push(format!(
                "{n}: a hand in {} bars, the kit in {}",
                bars(&hand),
                bars(&kit)
            ));
        }
    }
    assert!(
        wrong.is_empty() && (16..=36).contains(&with),
        "{with} of 40: {wrong:#?}"
    );
}
