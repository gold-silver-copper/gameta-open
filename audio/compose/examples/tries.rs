//! Scratch: which way a page can write itself.
fn main() {
    let band = "(players (lead cello (level 4) (room -8) (echo -12)) (keys grand (level 0)) (held dark-pads (level -3)) (sub long-808 (level 2)) (drums kit (level 2)))";
    let head = "(bpm 84) (key d minor)";
    let form = "(unfold 72 4 8 (0.2 lead (loop hook) (loop (far hook)) (loop (answered hook))) (0.3 keys (loop (arp 1/2 way)) (loop (arp 1 way))) (0.25 held (loop (low way))) (0.5 sub (loop (roots (low (low (low way)))))) (0.6 drums (loop beat)))";
    let beat = "(phrase beat (grid (kick \"X-------X-------\") (snare \"--------X-------\") (ride \"x---x---x---x---\")))";
    let tries: [(&str, String); 7] = [
        (
            "lines spliced into a song",
            format!(
                "{beat} (phrase way ,(progress)) (phrase hook ,(invent way 'broad)) (song t {head} {band} ,@{form})"
            ),
        ),
        (
            "phrases from an op that steps",
            format!(
                "(op a-way () here (step (progress) here)) {beat} (phrase way (a-way)) (phrase hook (tune (1 4))) (song t {head} {band} (section 8 open 0.3 (over (loop way)) (lead (loop hook)) (held (loop way))))"
            ),
        ),
        (
            "a phrase that is code",
            format!(
                "{beat} (phrase way (progress)) (phrase hook (invent (source way))) (song t {head} {band} (section 8 open 0.3 (over (loop way)) (lead (loop hook))))"
            ),
        ),
        (
            "a phrase set to it by a rewrite",
            format!(
                "{beat} (phrase way (chords (1 4))) (phrase hook (tune (1 4))) (op of-its-own (m) here (progress)) (op sung-over (m) here (invent (source way here) 'broad)) (song t {head} {band} (rewrite way of-its-own) (rewrite hook sung-over) (section 8 open 0.3 (over (loop way)) (lead (loop hook)) (held (loop way))))"
            ),
        ),
        (
            "scenes from an op in a song",
            format!(
                "{beat} (phrase way (chords (1 4) (6 4))) (phrase hook (tune (1 4))) (op the-form () here (eval '(seq ,@{form}) here)) (song t {head} {band} (the-form))"
            ),
        ),
        (
            "a whole song from an op",
            format!(
                "(op night () here (let way (progress)) (let hook (invent way 'broad)) (eval '(night-of ,way ,hook) here)) (op night-of ('w 'h) here (step '(several (phrase way ,w) (phrase hook ,h) {beat} (song t {head} {band} ,@{form})) here)) (night)"
            ),
        ),
        (
            "one scene after another",
            format!(
                "{beat} (phrase way (chords (1 4) (6 4))) (phrase hook (tune (1 4))) (op the-form () here '(several ,@{form})) (song t {head} {band} (step (the-form)))"
            ),
        ),
    ];
    for (name, page) in tries {
        match compose::vau::song("t", &page, compose::vau::shelf) {
            Ok(s) => println!(
                "TRY {name}: plays, {} events, {} bars, {} versions",
                s.music.events.len(),
                s.music.len.0.to_f64(),
                s.versions.len()
            ),
            Err(e) => println!("TRY {name}: {e}"),
        }
    }
}
