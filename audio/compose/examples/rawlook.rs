//! Scratch: who is hired in raw's first songs; and the pages of three of them.
use compose::vau;
fn main() -> Result<(), String> {
    for n in 0..42 {
        let p = vau::styled("black metal", "raw", n)?;
        let w: Vec<&str> = p
            .page
            .split(|c: char| c.is_whitespace() || "()".contains(c))
            .filter(|w| !w.is_empty())
            .collect();
        let who: Vec<String> = w
            .windows(2)
            .filter(|w| {
                w[0].starts_with("sound-of-")
                    && w[1].chars().next().is_some_and(|c| c.is_alphabetic())
            })
            .map(|w| format!("{}={}", &w[0][9..], w[1]))
            .collect();
        println!("@W {n} {who:?}");
        if [20, 39, 40].contains(&n) {
            for l in p.page.lines().filter(|l| !l.contains("sound-of-")) {
                println!("@P {n} {l}");
            }
            for v in p.versions.iter().filter(|v| v.phrase == "wrist") {
                println!(
                    "@V {n} bar {:.0} {}",
                    v.from + 1.0,
                    v.text.replace('\n', " ")
                );
            }
        }
    }
    Ok(())
}
