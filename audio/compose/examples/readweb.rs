//! Scratch: the book of rows read in a browser: each call once an instance, so each time cold.
#[unsafe(no_mangle)]
pub extern "C" fn read_book() -> u32 {
    synth::instruments::node::sounds::all().count() as u32
}
#[unsafe(no_mangle)]
pub extern "C" fn list_words() -> u32 {
    compose::vau::play::instruments().len() as u32
}
