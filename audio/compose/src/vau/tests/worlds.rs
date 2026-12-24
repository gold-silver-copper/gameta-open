//! The radio, the page and the shelf agree on the book that was drawn.

use crate::vau::{books, page, read::read, song, style};
use std::collections::BTreeSet;

#[test]
fn numbered_songs_reach_every_book_and_say_which_one() {
    let registered: BTreeSet<_> = books::WORLDS
        .iter()
        .map(|(name, _)| name.to_string())
        .collect();
    assert_eq!(registered.len(), books::WORLDS.len(), "duplicate world");
    let mut seen = BTreeSet::new();
    for number in 500..560 {
        let text = page("breakcore", number).unwrap();
        let trees = read("page", &text).unwrap();
        let mut styles = trees
            .iter()
            .filter(|n| n.head() == Some("song"))
            .flat_map(|n| n.list().unwrap())
            .filter(|n| n.head() == Some("style"));
        let field = styles.next().expect("a world on the page");
        assert!(styles.next().is_none(), "more than one world");
        let [_, name] = field.list().unwrap() else {
            panic!("expected (style name)")
        };
        let world = name.word().unwrap();
        // style asks the book again from scratch for the same number.
        assert_eq!(style("breakcore", number).as_deref(), Some(world));
        seen.insert(world.to_owned());
    }
    assert_eq!(seen, registered);
}

#[test]
fn a_missing_world_is_named_not_replaced() {
    let text = books::shelf("breakcore").unwrap();
    let error = song("breakcore", &text, |name| match name {
        "worlds" => Some("(let dialect 'nowhere)".into()),
        _ => books::shelf(name),
    })
    .unwrap_err();
    assert!(
        error.to_string().contains("no book named world-nowhere"),
        "{error}"
    );
}
