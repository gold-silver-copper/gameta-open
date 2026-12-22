//! The shelf: the genres' books, and the songs they write.

use super::eval::{Eval, Here, Names, Value, World};
use super::read::{Fault, Node, page, read};
use std::rc::Rc;

/// A book by its name.
pub fn shelf(name: &str) -> Option<String> {
    let text = match name {
        "hymn" => include_str!("../../songs/hymn.vau"),
        "craft" => include_str!("../../songs/craft.vau"),
        "breakcore" => include_str!("../../songs/breakcore.vau"),
        "dungeon-synth" => include_str!("../../songs/dungeon-synth.vau"),
        "trap" => include_str!("../../songs/trap.vau"),
        "black-metal" => include_str!("../../songs/black-metal.vau"),
        "thall" => include_str!("../../songs/thall.vau"),
        "dubstep" => include_str!("../../songs/dubstep.vau"),
        _ => return None,
    };
    Some(text.to_owned())
}

/// The page of song `number` of a genre, as its book writes it.
pub fn write(genre: &str, number: u64) -> Result<String, String> {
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
    let call: Vec<Node> = read(&book, "(write)").map_err(told)?;
    let Some(call) = call.first() else {
        return Err("no call to write".into());
    };
    match ev.eval(call, &here).map_err(told)? {
        Value::Code(c) => Ok(page(
            c.list().unwrap_or_default().get(1..).unwrap_or_default(),
        )),
        other => Err(format!("{genre} {number}: its book wrote {}", other.kind())),
    }
}
