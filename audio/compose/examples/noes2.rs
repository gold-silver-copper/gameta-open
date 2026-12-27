//! Scratch: what a page may say, and what the language answers.
use compose::vau;

const HEAD: &str = r#"(use "forms")
(phrase theme (seq (tune (5 1) (4 1/2) (3 1/2) (- 1) (5 1)) (tune (6 1) (5 1) (- 2))))
(phrase way (chords (1 4)))
(phrase beat (grid (kick "X--X--X---X-----") (snare "--------X-------") (hats "x-")))
(phrase opening (shape 1 0 1 0))
(phrase riff (pulse "X--X--X---X-----" (free (low (low (tune (1 4)))))))
"#;

fn main() {
    // The page and the one it is made after: who plays the same.
    let of = |name: &str| {
        let text =
            std::fs::read_to_string(format!("../audio/compose/songs/hand/{name}.vau")).unwrap();
        vau::piece_of("test", 0, text)
    };
    match (of("torn-open"), of("torn-open-again")) {
        (Ok(a), Ok(b)) => {
            for who in ["drums", "guitars", "sub", "lead", "upper", "held"] {
                let all = |p: &vau::Piece| -> Vec<String> {
                    let own = p.beats.iter().filter(|x| x.who == who);
                    own.map(|x| format!("{:.3} {:?}", x.at, x.what)).collect()
                };
                let (a, b) = (all(&a), all(&b));
                println!(
                    "@@ PAGE {who}: {} and {}, the same: {}",
                    a.len(),
                    b.len(),
                    a == b
                );
            }
        }
        (a, b) => println!("@@ PAGE {:?} {:?}", a.err(), b.err()),
    }
    let text = std::fs::read_to_string("../audio/compose/examples/noes2.txt").unwrap();
    for wish in text.split("\n=== ").filter(|w| !w.trim().is_empty()) {
        let (name, rest) = wish.trim_start_matches("=== ").split_once('\n').unwrap();
        let mut parts = rest.split("\n--\n");
        let players = parts.next().unwrap().trim();
        let song = parts.next().unwrap().trim();
        let above = parts.next().unwrap_or("").trim();
        let page = format!(
            "{HEAD}{above}\n(song t (bpm 140) (key e phrygian) (players (drums kit) (lead viola) (upper violin) {players})\n{song})\n"
        );
        let said = match vau::score("page", &page, vau::shelf) {
            Ok((_, said)) => {
                let ends = vau::piece_of("test", 0, page).map_or(String::new(), |p| {
                    let last = |who: &str| {
                        let own = p.beats.iter().filter(|b| b.who == who);
                        own.map(|b| b.at).fold(-1.0, f64::max)
                    };
                    format!(
                        "last drum {:.2}, guitar {:.2}",
                        last("drums"),
                        last("guitars")
                    )
                });
                let said: Vec<_> = said.iter().filter(|s| !s.contains("never plays")).collect();
                format!("YES {ends} {said:?}")
            }
            Err(e) => format!("NO  {}", e.replace('\n', " ")),
        };
        println!("@@ {name}\n     {said}");
    }
}
