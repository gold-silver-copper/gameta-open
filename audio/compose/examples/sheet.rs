//! Scratch: pages as they were.
fn main() {
    for (world, n) in [("mashcore", 93_048), ("mashcore", 93_053), ("mashcore", 93_065), ("dark", 93_049)] {
        for l in compose::vau::page_as("breakcore", world, n).unwrap().lines() {
            println!("PAGE {world}-{n}|{l}");
        }
    }
}
