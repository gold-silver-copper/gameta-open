//! The books that songs share: no word stands in two of them. One would hide
//! the other from any page that reads both, and nobody is told until a page
//! needs the one that is hidden.

use super::super::read::{Node, read};
use super::super::{GENRES, WORDS, books, eval};
use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;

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

/// Words that a book gave up to another one: which book, what it was called
/// there, what it is called now. Some are still words of the other book, so that
/// a page written before would be played, and otherwise, with nobody told. (For
/// songs that are still on their way here: when the last of them is in, this and
/// its test go.)
const RENAMED: &[(&str, &str, &str)] = &[
    ("bending", "a-last-blow", "closing-blow"),
    ("bending", "answering", "answering-with"),
    ("bending", "opened", "gapped"),
    ("bending", "dragged", "half-pace"),
    ("witching", "dragged", "dragged-down"),
    ("witching", "four-of", "four-times"),
    ("witching", "sunken", "sunk-tape"),
    ("witching", "dread", "gloom"),
    ("splicing", "let-go", "every-other-gone"),
    ("splicing", "chorded", "chorded-twice"),
    ("tremolo", "beside", "next-door"),
    ("tremolo", "paced", "busy-from"),
];

/// Where a song's text says a word by the name it had, and what to say. (What
/// the text calls so itself is its own.)
fn old_words(file: &str, text: &str) -> Vec<String> {
    fn walk(
        n: &Node,
        uses: &mut Vec<String>,
        own: &mut Vec<String>,
        said: &mut Vec<(String, u32)>,
    ) {
        if let Some(w) = n.word() {
            said.push((w.to_owned(), n.at.line));
        }
        let Some(l) = n.list() else {
            return;
        };
        match (n.head(), l.get(1)) {
            (Some("use"), Some(book)) => uses.push(book.to_string().replace('"', "")),
            (Some("op" | "let" | "phrase"), Some(name)) => {
                own.extend(name.word().map(str::to_owned))
            }
            _ => {}
        }
        l.iter().for_each(|x| walk(x, uses, own, said));
    }
    let (mut uses, mut own, mut said) = (Vec::new(), Vec::new(), Vec::new());
    for n in read(file, text).unwrap() {
        walk(&n, &mut uses, &mut own, &mut said);
    }
    let mut out = Vec::new();
    for (book, old, new) in RENAMED {
        if !uses.iter().any(|u| u == book) || own.iter().any(|w| w == old) {
            continue;
        }
        for (_, line) in said.iter().filter(|s| s.0 == *old) {
            out.push(format!("{file}:{line}: {book}'s `{old}` is now `{new}`"));
        }
    }
    out
}

/// Every text that lies under the songs, however deep.
pub(super) fn all_songs(at: &Path, out: &mut Vec<(String, String)>) {
    for f in std::fs::read_dir(at).unwrap() {
        let path = f.unwrap().path();
        if path.is_dir() {
            all_songs(&path, out);
        } else if path.extension().is_some_and(|e| e == "vau") {
            let text = std::fs::read_to_string(&path).unwrap();
            out.push((path.display().to_string(), text));
        }
    }
}

#[test]
fn nobody_says_a_word_by_the_name_it_had() {
    let mut all = Vec::new();
    all_songs(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("songs"),
        &mut all,
    );
    assert!(all.len() > 40, "{}", all.len());
    let wrong: Vec<String> = all.iter().flat_map(|(f, t)| old_words(f, t)).collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // It is seen in a drawn list too, and what is told is what to say.
    let old = "(use \"splicing\")\n(op x () here (pick 'fuller\n  '(e (rewrite theme let-go))))";
    let told = old_words("a", old);
    assert_eq!(told, ["a:3: splicing's `let-go` is now `every-other-gone`"]);
    // One's own word is one's own, and the other book's is the other book's.
    assert!(old_words("a", "(use \"splicing\") (op let-go (m) here m) (let-go 1)").is_empty());
    assert!(old_words("a", "(use \"forms\") (rewrite air let-go)").is_empty());
}

/// The names a text gives (`let`, `op`, `phrase`, wherever they stand, in what a book
/// writes too) that are words of the language already: no song is written there.
fn words_given_again(file: &str, text: &str) -> Vec<String> {
    let mut ev = eval::Eval::new(Box::new(books::shelf));
    let here = eval::Here {
        names: Rc::new(eval::Names::default()),
        world: Rc::new(eval::World::default()),
    };
    ev.learn(WORDS, &here).unwrap();
    fn walk(ev: &eval::Eval, n: &Node, out: &mut Vec<String>) {
        let given = n.list().and_then(|l| l.get(1)).and_then(Node::word);
        if let (Some("let" | "op" | "phrase"), Some(name)) = (n.head(), given)
            && let Err(f) = ev.fresh(n, name)
        {
            out.push(f.to_string());
        }
        for x in n.list().unwrap_or_default() {
            walk(ev, x, out);
        }
    }
    let mut out = Vec::new();
    for n in read(file, text).unwrap() {
        walk(&ev, &n, &mut out);
    }
    out
}

/// Every text there is, those of the books' rare turns too: a clash in one branch of one
/// kind is met by one song in many.
#[test]
fn no_book_gives_a_word_of_the_language_a_second_meaning() {
    let (mut todo, mut wrong, mut asked) = (
        vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("songs")],
        Vec::new(),
        0,
    );
    while let Some(dir) = todo.pop() {
        for f in std::fs::read_dir(dir).unwrap() {
            let f = f.unwrap().path();
            let name = f.display().to_string();
            if f.is_dir() {
                todo.push(f);
            } else if name.ends_with(".vau") && !name.ends_with("words.vau") {
                asked += 1;
                wrong.extend(words_given_again(
                    &name,
                    &std::fs::read_to_string(&f).unwrap(),
                ));
            }
        }
    }
    assert!(asked > 60, "{asked} texts");
    assert!(wrong.is_empty(), "{wrong:#?}");
    let planted = "(op whole-song () here (let who 1) '(page (let hired (hire 'cello))))";
    assert_eq!(words_given_again("planted", planted).len(), 1);
}
