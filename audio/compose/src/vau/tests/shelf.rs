//! The books that songs share: no word stands in two of them. One would hide
//! the other from any page that reads both, and nobody is told until a page
//! needs the one that is hidden.

use super::super::GENRES;
use super::super::read::{Node, read};
use std::collections::BTreeMap;
use std::path::Path;

/// The words a book defines, each at its line.
fn defined(book: &str, text: &str) -> Vec<(String, u32)> {
    let of = |n: &Node| {
        let l = n.list()?;
        let word = l.get(1)?.word()?.to_owned();
        matches!(n.head()?, "op" | "let" | "phrase").then_some((word, n.at.line))
    };
    read(book, text).unwrap().iter().filter_map(of).collect()
}

/// Every word that a second book defines, with both places.
fn twice(books: &[(String, String)]) -> Vec<String> {
    let mut first: BTreeMap<String, String> = BTreeMap::new();
    let mut out = Vec::new();
    for (book, text) in books {
        for (word, line) in defined(book, text) {
            let here = format!("{book}.vau:{line}");
            match first.get(&word) {
                Some(there) => out.push(format!("`{word}` is in {there} and in {here}")),
                None => {
                    first.insert(word, here);
                }
            }
        }
    }
    out
}

/// All books that lie on the shelf itself and write no songs: a new one is
/// asked as soon as it is there. (A genre's own book, a style's or a
/// world's has words of its own, and may have another's name for them.)
fn shared() -> Vec<(String, String)> {
    let shelf = Path::new(env!("CARGO_MANIFEST_DIR")).join("songs");
    let mut all = Vec::new();
    for f in std::fs::read_dir(shelf).unwrap() {
        let path = f.unwrap().path();
        if path.extension().is_none_or(|e| e != "vau") {
            continue;
        }
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&path).unwrap();
        let writes = GENRES.iter().any(|g| g.replace(' ', "-") == name)
            || defined(&name, &text).iter().any(|w| w.0 == "write");
        let song = (read(&name, &text).unwrap().iter()).any(|n| n.head() == Some("song"));
        if !writes && !song {
            all.push((name, text));
        }
    }
    all.sort();
    all
}

#[test]
fn no_word_stands_in_two_shared_books() {
    let books = shared();
    let names: Vec<&str> = books.iter().map(|b| b.0.as_str()).collect();
    println!("{names:?}");
    for known in [
        "words",
        "craft",
        "rewriting",
        "forms",
        "breaking",
        "splicing",
    ] {
        assert!(names.contains(&known), "{known} is not asked: {names:?}");
    }
    for own in ["trap", "living", "witch-house"] {
        assert!(!names.contains(&own), "{own} writes songs");
    }
    let wrong = twice(&books);
    assert!(wrong.is_empty(), "rename one of each: {wrong:#?}");
}

#[test]
fn a_word_put_into_a_second_book_is_named_with_both_places() {
    let mut books = shared();
    let word = defined("forms", &books.iter().find(|b| b.0 == "forms").unwrap().1)[0]
        .0
        .clone();
    books.push(("zz-new".into(), format!("; new\n(op {word} (m) here m)")));
    let wrong = twice(&books);
    assert_eq!(wrong.len(), 1, "{wrong:?}");
    assert!(
        wrong[0].contains("forms.vau:") && wrong[0].contains("zz-new.vau:2"),
        "{wrong:?}"
    );
}
