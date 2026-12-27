//! Bench only (never merged): a demo's score with a fiddle in it.
fn main() {
    let song = culture::galdr::music::song();
    let mut seq = synth::score::Seq::of(&song);
    synth::score::export(&mut seq, 90.0, std::path::Path::new(".")).unwrap();
}
