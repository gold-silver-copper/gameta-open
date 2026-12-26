//! Scratch: what a page may say that the engine will not play.
use compose::vau;
fn main() {
    let page = |song: &str, lead: &str, wub: &str, line: &str| format!(
        "(song t {song} (players (lead viola {lead}) (wub wobble {wub}) (drums tight-kit) (deck tight-kit (tape 120 0.2)) (keys grand) (gun gabber-kick) (wind noise))
           (section 4 full {line}))");
    let usual = "(lead (loop (tune (1 1) (3 1) (5 2)))) (wub (loop (low (low (tune (1 4))))))";
    let song = "(bpm 120) (key d minor) (seed 3)";
    let mut asked: Vec<(String, String)> = Vec::new();
    let mut ask = |name: &str, p: String| asked.push((name.to_owned(), p));
    let nums = ["-200", "-100", "-60", "-40", "-24", "-12", "-1", "0", "0.05", "0.1", "0.2", "0.3", "0.5", "1", "1.5", "1.99", "2", "2.01", "2.5", "4", "6", "12", "12.1", "18", "24", "24.1", "30", "30.1", "40", "60", "100", "200", "1000", "3000", "30000"];
    for n in nums {
        for set in ["(hall {} 1)", "(hall 2 {})", "(press {} 0.3)", "(press 2 {})", "(weight {})", "(swing {})", "(world (loud {}))", "(world (room {}))", "(world (echo {}))", "(world (dark {}))", "(world (heat {}))", "(world (loose {}))", "(world (varied {}))", "(world (moving {}))"] {
            ask(set, page(&format!("{song} {}", set.replace("{}", n)), "", "", usual));
        }
        ask("(bpm {})", page(&format!("(bpm {n}) (key d minor)"), "", "", usual));
        for set in ["(level {})", "(pan {})", "(wide {})", "(room {})", "(echo {})", "(cut {})", "(place {} 2 1)", "(place 2 {} 1)", "(place 2 2 {})"] {
            ask(set, page(song, &set.replace("{}", n), &set.replace("{}", n), usual));
        }
        for set in ["(skins {} 0 0 0)", "(mics {} 0.5 9000 0.5)", "(mics -12 {} 9000 0.5)", "(mics -12 0.5 {} 0.5)", "(mics -12 0.5 9000 {})", "(feet {})", "(afterimage {})"] {
            let p = page(song, "", "", "(drums (loop (grid (kick \"X---\") (snare \"--X-\"))))");
            ask(set, p.replace("(drums tight-kit)", &format!("(drums tight-kit {})", set.replace("{}", n))));
        }
        for set in ["(tape {} 0.3)", "(tape 120 {})"] {
            let p = page(song, "", "", "(deck (loop (grid (kick \"X---\") (snare \"--X-\"))))");
            ask(set, p.replace("(tape 120 0.2)", &set.replace("{}", n)));
        }
        for (name, line) in [
            ("tune (1 {})", "(lead (loop (tune (1 {}))))"), ("bend {}", "(lead (loop (tune (1 4 (bend {})))))"), ("wub bend {}", "(wub (loop (low (low (tune (1 4 (bend {})))))))"),
            ("dynamics {}", "(lead (dynamics ((0 {})) (loop (tune (1 4)))))"), ("pace {}", "(lead (pace ((0 {})) (loop (tune (1 4)))))"), ("rates {}", "(wub (wobbled (rates {}) (loop (low (low (tune (1 4)))))))"),
            ("rates (4 {})", "(wub (wobbled (rates (4 {})) (loop (low (low (tune (1 4)))))))"), ("transpose {}", "(lead (transpose {} (loop (tune (1 4)))))"),
            ("stretch {}", "(lead (loop (stretch {} (tune (1 1)))))"), ("breath {}", "(lead (loop (tune (1 4)))) (breath {})"), ("reel {} 0.3", "(deck (loop (reel {} 0.3 (grid (kick \"X---\")))))"),
            ("grains {} 40 4", "(deck (grains {} 40 4 (loop (grid (kick \"X---\")))))"), ("grains 30 {} 4", "(deck (grains 30 {} 4 (loop (grid (kick \"X---\")))))"), ("grains 30 40 {}", "(deck (grains 30 40 {} (loop (grid (kick \"X---\")))))"),
            ("crush {} 4", "(deck (crush {} 4 (loop (grid (kick \"X---\")))))"), ("crush 6 {}", "(deck (crush 6 {} (loop (grid (kick \"X---\")))))"), ("slide 0 {}", "(deck (slide 0 {} (take 4 (loop (grid (kick \"X---\"))))))"),
            ("by-hand {} 0", "(deck (by-hand {} 0 (take 4 (loop (grid (kick \"X---\"))))))"), ("rise {}", "(lead (loop (tune (1 4)))) (wind (rise {}))"),
        ] { ask(name, page(song, "", "", &line.replace("{}", n))); }
    }
    let mut by: std::collections::BTreeMap<String, Vec<(usize, String)>> = Default::default();
    let per = asked.len() / nums.len();
    for (i, (name, p)) in asked.iter().enumerate() {
        let n = nums[i / per];
        let said = match vau::score("page", p, vau::shelf) {
            Err(_) => continue, // (Refused on the page: as it should be.)
            Ok((score, _)) => match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| compose::pattern::lower::lower(&score).map(|_| ()))) {
                Ok(Ok(())) => continue,
                Ok(Err(e)) => e.0,
                Err(_) => "PANICKED".into(),
            },
        };
        by.entry(name.clone()).or_default().push((i, format!("{n}: {said}")));
    }
    println!("ASKED {} pages", asked.len());
    for (name, all) in &by {
        let ns: Vec<&str> = all.iter().map(|a| a.1.split(": ").next().unwrap()).collect();
        println!("HOLE {name}: engine refuses {ns:?}\n     e.g. {}", all[0].1.chars().take(230).collect::<String>());
    }
}
