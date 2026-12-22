//! The shelf: the genres' books, and the songs they write.

/// A book by its name.
pub fn shelf(name: &str) -> Option<String> {
    let text = match name {
        "hymn" => include_str!("../../songs/hymn.vau"),
        _ => return None,
    };
    Some(text.to_owned())
}

/// The page of song `number` of a genre.
pub fn write(genre: &str, _: u64) -> Result<String, String> {
    match genre {
        "breakcore" => Ok(include_str!("../../songs/drowned-signal.vau").to_owned()),
        "dungeon synth" => Ok(include_str!("../../songs/sunken-keep.vau").to_owned()),
        _ => Err(format!("no book of {genre}")),
    }
}
