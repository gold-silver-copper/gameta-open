//! Scratch: gaze's songs, page (but for remarks) and score.
use compose::vau;
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}
fn main() {
    for n in 93_040..93_140 {
        let p = vau::styled("breakcore", "gaze", n).unwrap();
        let bare: Vec<&str> = (p.page.lines())
            .map(|l| l.split(';').next().unwrap())
            .collect();
        let bare: Vec<&str> = bare.iter().flat_map(|l| l.split_whitespace()).collect();
        let s = vau::song("page", &p.page, vau::shelf).unwrap();
        println!(
            "GAZE|{n}|{:016x}|{:016x}|remarks {}",
            hash(&bare.join(" ")),
            hash(&vau::print_of(&s)),
            p.page.contains("Two songs in three have")
        );
    }
}
