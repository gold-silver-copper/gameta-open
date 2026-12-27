//! Scratch: witch with `(hands under 90)` and without: which songs differ, and by what.
use compose::vau::{self, music::What};
fn main() {
    let (mut same, mut other) = (0, 0);
    for n in (94_000..94_040).chain(93_040..93_440) {
        let page = vau::styled("breakcore", "witch", n).unwrap().page;
        let bare = page.replace(" (hands under 90)", "");
        assert_ne!(page, bare, "{n}: the word is not on the page");
        let of = |text: &str| -> Vec<String> {
            let song = vau::song("page", text, vau::shelf).unwrap();
            let mut all: Vec<String> = (song.music.events.iter())
                .map(|e| match e.what {
                    What::Note { pitch, .. } => {
                        format!(
                            "{} {:?} {:?} {pitch}",
                            e.part.as_deref().unwrap_or("-"),
                            e.at,
                            e.len
                        )
                    }
                    _ => format!(
                        "{} {:?} {:?} -",
                        e.part.as_deref().unwrap_or("-"),
                        e.at,
                        e.len
                    ),
                })
                .collect();
            all.sort();
            all
        };
        let (with, without) = (of(&page), of(&bare));
        let top = |all: &[String]| -> f32 {
            let bells = all.iter().filter(|l| l.starts_with("bells "));
            bells
                .filter_map(|l| l.rsplit(' ').next()?.parse().ok())
                .fold(0.0, f32::max)
        };
        if with == without {
            same += 1;
            assert!(top(&with) <= 90.0, "{n}: still {}", top(&with));
            continue;
        }
        other += 1;
        let gone = without.iter().filter(|l| !with.contains(l));
        let who: std::collections::BTreeSet<&str> =
            gone.clone().filter_map(|l| l.split(' ').next()).collect();
        println!(
            "DIFFERS {n}: top {} -> {}, {} of {} events, only {who:?}",
            top(&without),
            top(&with),
            gone.count(),
            with.len()
        );
    }
    println!("TOP same {same} other {other}");
}
