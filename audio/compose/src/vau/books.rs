//! The shelf: the genres' books, and the songs they write.

use super::eval::{Eval, Here, Names, Value, World};
use super::read::{Fault, Form, Node, page, read};
use super::sounds::{Song, dressed};
use std::rc::Rc;

/// The draw and the books it can name come from one shelf.
pub(super) const WORLDS: &[(&str, &str)] = &[
    ("metal", include_str!("../../songs/worlds/metal.vau")),
    ("gaze", include_str!("../../songs/worlds/gaze.vau")),
    ("war", include_str!("../../songs/worlds/war.vau")),
    ("witch", include_str!("../../songs/worlds/witch.vau")),
    ("dark", include_str!("../../songs/worlds/dark.vau")),
    ("melodic", include_str!("../../songs/worlds/melodic.vau")),
    ("mashcore", include_str!("../../songs/worlds/mashcore.vau")),
    ("lolicore", include_str!("../../songs/worlds/lolicore.vau")),
    (
        "neurofunk",
        include_str!("../../songs/worlds/neurofunk.vau"),
    ),
    (
        "raggacore",
        include_str!("../../songs/worlds/raggacore.vau"),
    ),
];

/// The kinds of a genre a book draws from: (book, kind, text). A book says
/// `(use "BOOK-styles")` to draw one, `style`, and `(use (join 'BOOK style))`
/// to read it.
pub(super) const STYLES: &[(&str, &str, &str)] = &[
    (
        "black-metal",
        "depressive",
        include_str!("../../songs/styles/black-metal-depressive.vau"),
    ),
    (
        "black-metal",
        "atmospheric",
        include_str!("../../songs/styles/black-metal-atmospheric.vau"),
    ),
    (
        "black-metal",
        "raw",
        include_str!("../../songs/styles/black-metal-raw.vau"),
    ),
    (
        "thall",
        "void",
        include_str!("../../songs/styles/thall-void.vau"),
    ),
    (
        "thall",
        "doom",
        include_str!("../../songs/styles/thall-doom.vau"),
    ),
    (
        "thall",
        "deathcore",
        include_str!("../../songs/styles/thall-deathcore.vau"),
    ),
    (
        "thall",
        "melodeath",
        include_str!("../../songs/styles/thall-melodeath.vau"),
    ),
    (
        "dungeon-synth",
        "procession",
        include_str!("../../songs/styles/dungeon-synth-procession.vau"),
    ),
    (
        "dungeon-synth",
        "crypt",
        include_str!("../../songs/styles/dungeon-synth-crypt.vau"),
    ),
    (
        "baroque",
        "fugue",
        include_str!("../../songs/styles/baroque-fugue.vau"),
    ),
    (
        "baroque",
        "concerto",
        include_str!("../../songs/styles/baroque-concerto.vau"),
    ),
    (
        "witch-house",
        "drag",
        include_str!("../../songs/styles/witch-house-drag.vau"),
    ),
    (
        "witch-house",
        "chapel",
        include_str!("../../songs/styles/witch-house-chapel.vau"),
    ),
    (
        "witch-house",
        "static",
        include_str!("../../songs/styles/witch-house-static.vau"),
    ),
    (
        "witch-house",
        "hex",
        include_str!("../../songs/styles/witch-house-hex.vau"),
    ),
];

/// Kinds a book can write by name ([`write_as`]) and never draws, as above; a
/// world of breakcore's is ("breakcore", NAME, text).
pub(super) const HELD: &[(&str, &str, &str)] = &[];

/// What is held under the name a book asks for it by.
fn held(name: &str) -> Option<&'static str> {
    let asked = |(book, kind, _): &&(&str, &str, &str)| kind_book(book, kind) == name;
    HELD.iter().find(asked).map(|h| h.2)
}

/// The name of the book that is a genre's `kind`.
pub(super) fn kind_book(book: &str, kind: &str) -> String {
    match book {
        "breakcore" => format!("world-{kind}"),
        "dubstep" | "trap" => format!("style-{book}-{kind}"),
        _ => format!("{book}-{kind}"),
    }
}

/// The draw of a book's kinds.
fn styles_of(book: &str) -> Option<String> {
    let kinds: Vec<&str> = (STYLES.iter())
        .filter(|(b, ..)| *b == book)
        .map(|(_, kind, _)| *kind)
        .collect();
    (!kinds.is_empty()).then(|| format!("(let style (pick '{}))", kinds.join(" '")))
}

/// Whether `name` is `BOOK-KIND` of this kind.
fn kind_named((book, kind, _): &(&str, &str, &str), name: &str) -> bool {
    let rest = name.strip_prefix(book).and_then(|r| r.strip_prefix('-'));
    rest == Some(kind)
}

pub(super) const DUBSTEP_STYLES: &[(&str, &str)] = &[
    (
        "brostep",
        include_str!("../../songs/styles/dubstep-brostep.vau"),
    ),
    (
        "riddim",
        include_str!("../../songs/styles/dubstep-riddim.vau"),
    ),
    (
        "tearout",
        include_str!("../../songs/styles/dubstep-tearout.vau"),
    ),
    ("deep", include_str!("../../songs/styles/dubstep-deep.vau")),
    (
        "colorbass",
        include_str!("../../songs/styles/dubstep-colorbass.vau"),
    ),
];

pub(super) const TRAP_STYLES: &[(&str, &str)] = &[
    (
        "atlanta",
        include_str!("../../songs/styles/trap-atlanta.vau"),
    ),
    (
        "ukdrill",
        include_str!("../../songs/styles/trap-ukdrill.vau"),
    ),
    ("phonk", include_str!("../../songs/styles/trap-phonk.vau")),
    (
        "pluggnb",
        include_str!("../../songs/styles/trap-pluggnb.vau"),
    ),
    ("rage", include_str!("../../songs/styles/trap-rage.vau")),
];

/// A book by its name.
pub fn shelf(name: &str) -> Option<String> {
    if std::env::var_os("DUB_BEFORE").is_some() {
        let old = match name {
            "bending" => Some(include_str!("../../songs-before/bending.vau")),
            "seams" => Some(include_str!("../../songs-before/seams.vau")),
            "style-dubstep-brostep" => Some(include_str!("../../songs-before/brostep.vau")),
            "style-dubstep-riddim" => Some(include_str!("../../songs-before/riddim.vau")),
            "style-dubstep-tearout" => Some(include_str!("../../songs-before/tearout.vau")),
            "style-dubstep-colorbass" => Some(include_str!("../../songs-before/colorbass.vau")),
            "style-dubstep-deep" => Some(include_str!("../../songs-before/deep.vau")),
            _ => None,
        };
        if let Some(old) = old {
            return Some(old.to_owned());
        }
    }
    if let Some(text) = held(name) {
        return Some(text.to_owned());
    }
    let text = match name {
        "hymn" => include_str!("../../songs/hymn.vau"),
        "craft" => include_str!("../../songs/craft.vau"),
        "living" => include_str!("../../songs/living.vau"),
        "living-engines" => include_str!("../../songs/living-engines.vau"),
        "rewriting" => include_str!("../../songs/rewriting.vau"),
        "forms" => include_str!("../../songs/forms.vau"),
        "seams" => include_str!("../../songs/seams.vau"),
        // The edits that are a genre's own: thall's, breakcore's, dubstep's,
        // trap's, black metal's, witch house's.
        "breaking" => include_str!("../../songs/breaking.vau"),
        "splicing" => include_str!("../../songs/splicing.vau"),
        "bending" => include_str!("../../songs/bending.vau"),
        "trapping" => include_str!("../../songs/trapping.vau"),
        "tremolo" => include_str!("../../songs/tremolo.vau"),
        "witching" => include_str!("../../songs/witching.vau"),
        // How an 808 slides: read by the genres whose low end does.
        "slides" => include_str!("../../songs/slides.vau"),
        "scene" => include_str!("../../songs/scene.vau"),
        "breakcore" => include_str!("../../songs/breakcore.vau"),
        "dungeon-synth" => include_str!("../../songs/dungeon-synth.vau"),
        "trap" => include_str!("../../songs/trap.vau"),
        "black-metal" => include_str!("../../songs/black-metal.vau"),
        "thall" => include_str!("../../songs/thall.vau"),
        "dubstep" => include_str!("../../songs/dubstep.vau"),
        "baroque" => include_str!("../../songs/baroque.vau"),
        "witch-house" => include_str!("../../songs/witch-house.vau"),
        "stage" => include_str!("../../songs/stage.vau"),
        "worlds" => {
            let names: Vec<_> = WORLDS.iter().map(|(name, _)| *name).collect();
            return Some(format!("(let dialect (pick '{}))", names.join(" '")));
        }
        "dubstep-styles" => {
            let names: Vec<_> = DUBSTEP_STYLES.iter().map(|(name, _)| *name).collect();
            return Some(format!("(let dialect (pick '{}))", names.join(" '")));
        }
        "trap-styles" => {
            let names: Vec<_> = TRAP_STYLES.iter().map(|(name, _)| *name).collect();
            return Some(format!("(let dialect (pick '{}))", names.join(" '")));
        }
        _ if name.ends_with("-styles") => return styles_of(name.strip_suffix("-styles")?),
        _ if STYLES.iter().any(|s| kind_named(s, name)) => {
            STYLES.iter().find(|s| kind_named(s, name))?.2
        }
        _ => {
            if let Some(world) = name.strip_prefix("world-") {
                WORLDS.iter().find(|(key, _)| *key == world)?.1
            } else if let Some(style) = name.strip_prefix("style-dubstep-") {
                DUBSTEP_STYLES.iter().find(|(key, _)| *key == style)?.1
            } else {
                let style = name.strip_prefix("style-trap-")?;
                TRAP_STYLES.iter().find(|(key, _)| *key == style)?.1
            }
        }
    };
    Some(text.to_owned())
}

/// A song of a `page` without the players that never play in it. Its sections
/// may be phrases of the page, and may be given a player by a rewriting: what
/// its other lines name is followed there.
pub(super) fn hired(song: &Node, page: &[Node]) -> Node {
    let Some(lines) = song.list().filter(|_| song.head() == Some("song")) else {
        return song.clone();
    };
    fn says(n: &Node, who: &str) -> bool {
        n.word() == Some(who) || n.list().is_some_and(|l| l.iter().any(|x| says(x, who)))
    }
    fn words<'a>(n: &'a Node, out: &mut Vec<&'a str>) {
        out.extend(n.word());
        for x in n.list().unwrap_or_default() {
            words(x, out);
        }
    }
    let phrase = |name: &str| {
        page.iter().find(|n| {
            let named = n.list().and_then(|l| l.get(1)).and_then(Node::word);
            n.head() == Some("phrase") && named == Some(name)
        })
    };
    let mut said: Vec<&str> = Vec::new();
    for l in lines.iter().skip(2) {
        if l.word().is_some() || matches!(l.head(), Some("rewrite" | "until")) {
            words(l, &mut said);
        }
    }
    let mut far = std::collections::BTreeSet::new();
    let mut next = 0;
    while let Some(w) = said.get(next).copied() {
        next += 1;
        if far.insert(w)
            && let Some(p) = phrase(w)
        {
            words(p, &mut said);
        }
    }
    let plays = |p: &Node| {
        let sections = lines.iter().filter(|l| l.head() == Some("section"));
        p.head()
            .is_none_or(|who| far.contains(who) || sections.clone().any(|s| says(s, who)))
    };
    let with = |n: &Node, l: Vec<Node>| n.saying(Form::List(l.into()));
    let kept = |l: &Node| match l.list() {
        Some(all) if l.head() == Some("players") => {
            with(l, all.iter().filter(|p| plays(p)).cloned().collect())
        }
        _ => l.clone(),
    };
    with(song, lines.iter().map(kept).collect())
}

/// The page a book wrote, as it is read: who never plays is not on it, whoever
/// does has a sound of their own, and what is written has time in its metre.
pub(super) fn finished(written: &Node, song: Song) -> Result<String, Fault> {
    let all = written.list().and_then(|l| l.get(1..)).unwrap_or_default();
    let all: Vec<Node> = all.iter().map(|n| hired(n, all)).collect();
    Ok(page(&super::metre::fitted(dressed(&all, song)?)))
}

/// The page of song `number` of a genre, as its book writes it.
pub fn write(genre: &str, number: u64) -> Result<String, String> {
    written(genre, number, shelf)
}

/// The page of song `number` of a genre in the style (or world) named, drawn
/// or held.
pub fn write_as(genre: &str, style: &str, number: u64) -> Result<String, String> {
    let book = genre.replace(' ', "-");
    if shelf(&kind_book(&book, style)).is_none() {
        return Err(format!("no {genre} is `{style}`"));
    }
    let (draw, word) = match &*book {
        "breakcore" => ("worlds".to_owned(), "dialect"),
        "dubstep" | "trap" => (format!("{book}-styles"), "dialect"),
        _ => (format!("{book}-styles"), "style"),
    };
    let drawn = format!("(let {word} '{style})");
    written(genre, number, move |name| match name == draw {
        true => Some(drawn.clone()),
        false => shelf(name),
    })
}

/// What a style defines to write its songs itself, all of the page, where its
/// genre's own `write` is not for it: `(op whole-song () here '(page ...))`.
/// It is drawn as any other, and has its genre's words, and its page can
/// `use` its book for the edits that are its own.
const WHOLE: &str = "whole-song";

pub(super) fn written(
    genre: &str,
    number: u64,
    shelf: impl Fn(&str) -> Option<String> + 'static,
) -> Result<String, String> {
    let book = genre.replace(' ', "-");
    let text = shelf(&book).ok_or_else(|| format!("no book of {genre}"))?;
    let told = |f: Fault| format!("{genre} {number}: {f}");
    let mut ev = Eval::new(Box::new(shelf));
    ev.song.seed = seed::mix(seed::from_text(genre), number);
    ev.number = number;
    ev.book = seed::from_text(genre);
    let here = Here {
        names: Rc::new(Names::default()),
        world: Rc::new(World::default()),
    };
    ev.learn(super::WORDS, &here).map_err(told)?;
    ev.text(&book, &text, &here).map_err(told)?;
    let own = here.names.get(WHOLE).is_some();
    let call = format!("({})", if own { WHOLE } else { "write" });
    let call: Vec<Node> = read(&book, &call).map_err(told)?;
    let Some(call) = call.first() else {
        return Err("no call to write".into());
    };
    match ev.eval(call, &here).map_err(told)? {
        Value::Code(c) => {
            let song = Song {
                book: ev.book,
                number,
            };
            finished(&c, song).map_err(told)
        }
        other => Err(format!("{genre} {number}: its book wrote {}", other.kind())),
    }
}
