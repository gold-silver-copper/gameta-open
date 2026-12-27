//! Whoever is hired has a sound of their own, and no two songs side by side the
//! same.

use super::super::books::{shelf, write_as};
use super::super::play::instrument;
use super::super::read::{Node, page, read};
use super::super::sounds::{Song, dressed};
use super::super::turned::knobs;
use super::super::{piece_of, song};
use crate::pattern::measure::render;
use crate::pattern::time::Q;
use std::collections::BTreeSet;
use synth::instruments::node::sounds::{Draw, all};

/// Every row is an instrument a page can hire, every word one it turns, and no
/// range goes further than the word does; and a word stands in one entry.
#[test]
fn what_is_drawn_is_there_to_be_turned() {
    let mut wrong = Vec::new();
    let mut rows = BTreeSet::new();
    for (row, draws) in all() {
        if !rows.insert(row) {
            wrong.push(format!("{row} stands twice"));
        }
        let Some((i, _)) = instrument(&row.replace(' ', "-")) else {
            wrong.push(format!("{row} is no instrument"));
            continue;
        };
        let mut said = BTreeSet::new();
        for draw in *draws {
            let lines = match draw {
                Draw::Word(w, from, to) => vec![(*w, *from, *to)],
                Draw::Of(all) => all.iter().flat_map(|c| c.1).copied().collect(),
            };
            let words: BTreeSet<&str> = lines.iter().map(|l| l.0).collect();
            for w in words {
                if !said.insert(w) {
                    wrong.push(format!("{row}: `{w}` stands in two entries"));
                }
            }
            for (w, from, to) in lines {
                match knobs(i).iter().find(|k| k.word == w) {
                    Some(k) if [from, to].iter().all(|x| (k.least..=k.hi).contains(x)) => {}
                    Some(k) => wrong.push(format!(
                        "{row}: {w} from {from} to {to}, and it goes from {} to {}",
                        k.least, k.hi
                    )),
                    None => wrong.push(format!("{row} has no `{w}`")),
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What a page says of one player's `word`.
fn of(page: &str, who: &str, word: &str) -> Vec<f64> {
    fn find(n: &Node, who: &str, word: &str, out: &mut Vec<f64>) {
        let l = n.list().unwrap_or_default();
        if n.head() == Some("players") {
            let settings = l.iter().filter(|p| p.head() == Some(who));
            for s in settings.flat_map(|p| p.list().unwrap()) {
                if s.head() == Some(word) {
                    out.push(s.list().unwrap()[1].to_string().parse().unwrap());
                }
            }
        }
        l.iter().for_each(|x| find(x, who, word, out));
    }
    let mut out = Vec::new();
    (read("page", page).unwrap().iter()).for_each(|n| find(n, who, word, &mut out));
    out
}

#[test]
fn songs_side_by_side_have_other_sounds_and_a_song_its_own() {
    let pages: Vec<String> = (0..16)
        .map(|n| write_as("dubstep", "brostep", n).unwrap())
        .collect();
    assert_eq!(pages[3], write_as("dubstep", "brostep", 3).unwrap());
    for (word, long) in [("drive", 11.0), ("fold", 0.45), ("throat", 0.7)] {
        let all: Vec<f64> = pages.iter().map(|p| of(p, "growl", word)[0]).collect();
        for (n, w) in all.windows(2).enumerate() {
            // (Dealt round a ring: one end of a range lies beside the other.)
            let off = (w[1] - w[0]).abs() / long;
            assert!(
                off.min(1.0 - off) > 0.1,
                "{n}: {word} {} then {}",
                w[0],
                w[1]
            );
        }
    }
}

#[test]
fn a_page_keeps_what_it_says_itself() {
    let text = "(song t (players (growl smooth-growl (drive 3) (fold 0.1 0.2) (then full)) (tape kit (tape 90 0.2))))";
    let mut folds = BTreeSet::new();
    for number in 0..40 {
        let song = Song { book: 7, number };
        let made = page(&dressed(&read("t", text).unwrap(), song).unwrap());
        assert_eq!(of(&made, "growl", "drive"), [3.0], "{made}");
        let fold = of(&made, "growl", "fold")[0];
        assert!((0.1..=0.2).contains(&fold), "{made}");
        folds.insert((100.0 * fold) as i64);
        assert_eq!(of(&made, "growl", "throat").len(), 1, "{made}");
        let then = &made[made.find("(then full").unwrap()..];
        assert!(then.contains("(fold") && then.contains("(throat"), "{made}");
        assert!(!then.contains("(drive"), "{made}");
        assert!(made.contains("(tape kit (tape 90 0.2))"), "{made}");
    }
    assert!(folds.len() > 5, "{folds:?}");
}

#[test]
fn in_every_other_scene_of_a_role_a_player_has_the_other_sound() {
    let page = "(song t (bpm 120) (key d minor)
        (players (growl smooth-growl (fold 0.1) (then full (fold 0.4))))
        (section 1 full (growl (tune (d2 4)))) (section 1 open (growl (tune (d2 4))))
        (section 1 full (growl (tune (d2 4)))) (section 1 full (growl (tune (d2 4)))))";
    let p = piece_of("test", 0, page.to_owned()).unwrap();
    let mut turned = p.score.turned(0).into_iter();
    let line = turned.find(|t| t.word == "fold").unwrap();
    let at = |half: i64| line.at(Q::bars(half).over(Q::bars(2)).unwrap()).unwrap();
    assert_eq!([at(1), at(3), at(5), at(7)], [0.1, 0.1, 0.4, 0.1]);
    for (then, why) in [
        ("(then full (nonsense 1))", "has no"),
        ("(then full (fold 3))", "goes from"),
        ("(then)", "then full"),
    ] {
        let page = page.replace("(then full (fold 0.4))", then);
        let said = song("t", &page, shelf).unwrap_err().to_string();
        assert!(said.contains(why), "{then}: {said}");
    }
}

/// Every word of a growl reaches what is heard: what it changes is no further
/// than 20 dB under the growl itself. (Whether songs are far enough apart is
/// measured by ear bands, elsewhere.)
#[test]
fn a_growl_is_as_it_is_set() {
    let sung = |settings: &str| {
        let page = format!(
            "(song t (bpm 120) (key d minor) (players (growl smooth-growl {settings}))
             (section 2 full (growl (tune (d2 8)))))"
        );
        render(&piece_of("test", 0, page).unwrap().score, 0.0).unwrap()
    };
    let own = sung("");
    let changes = |settings: &str| {
        let power = |x: f32| f64::from(x).powi(2);
        let set = sung(settings);
        let off: f64 = own.iter().zip(&set).map(|(a, b)| power(a - b)).sum();
        10.0 * (off / own.iter().map(|x| power(*x)).sum::<f64>()).log10()
    };
    for word in ["(drive 6)", "(drive -5)", "(fold 0.45)", "(throat 0.7)"] {
        let by = changes(word);
        println!("{word}: {by:.1} dB");
        assert!(by > -20.0, "{word}: {by:.1} dB");
    }
    assert!(
        changes("(level 0)") < -60.0,
        "nothing said, and it is another"
    );
}
