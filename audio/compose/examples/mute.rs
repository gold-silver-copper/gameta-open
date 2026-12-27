//! Scratch: a song with one player at a time gone, as WAV at the level it has.
use compose::pattern::{lower::RATE, measure};
use compose::vau;
use std::io::Write as _;
fn main() {
    for n in [93_249u64] {
        let p = vau::styled("breakcore", "melodic", n).unwrap();
        let start = p.page.find("(players").unwrap();
        println!("BAND {n} {}", p.page[start..].chars().take(900).collect::<String>().replace('\n', " "));
        for who in ["nobody", "drums", "lead", "second", "keys", "pad"] {
            let head = format!("({who} ");
            let page = match p.page[start..].find(&head) {
                Some(at) if who != "nobody" => {
                    let at = start + at + head.len();
                    let end = at + p.page[at..].find([' ', ')']).unwrap();
                    let line = format!("{} (level -60)", &p.page[at..end]);
                    let rest = p.page[end..].to_string();
                    let lv = rest.find("(level ").unwrap();
                    let close = lv + rest[lv..].find(')').unwrap() + 1;
                    format!("{}{line}{}{}", &p.page[..at], &rest[..lv], &rest[close..])
                }
                None if who != "nobody" => continue,
                _ => p.page.clone(),
            };
            let (score, _) = vau::score("page", &page, vau::shelf).unwrap_or_else(|e| panic!("{who}: {e}"));
            let audio = measure::render(&score, 1.0).unwrap();
            let mut f = std::io::BufWriter::new(std::fs::File::create(format!("m-{n}-{who}.wav")).unwrap());
            let b = (audio.len() * 2) as u32;
            f.write_all(b"RIFF").unwrap(); f.write_all(&(36 + b).to_le_bytes()).unwrap(); f.write_all(b"WAVEfmt ").unwrap(); f.write_all(&16u32.to_le_bytes()).unwrap();
            f.write_all(&1u16.to_le_bytes()).unwrap(); f.write_all(&2u16.to_le_bytes()).unwrap(); f.write_all(&(RATE as u32).to_le_bytes()).unwrap(); f.write_all(&(RATE as u32 * 4).to_le_bytes()).unwrap();
            f.write_all(&4u16.to_le_bytes()).unwrap(); f.write_all(&16u16.to_le_bytes()).unwrap(); f.write_all(b"data").unwrap(); f.write_all(&b.to_le_bytes()).unwrap();
            for x in &audio { f.write_all(&((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).unwrap(); }
        }
    }
}
