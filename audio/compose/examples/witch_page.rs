//! Scratch: prints pages: `witch_page (STYLE N)..`.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    for x in a.chunks_exact(2) {
        let p = compose::vau::styled("witch house", &x[0], x[1].parse().unwrap()).unwrap();
        println!("PAGE {} {} {} lines", x[0], x[1], p.page.lines().count());
        for (k, l) in p.page.lines().enumerate() {
            println!("P{:03} {l}", k + 1);
        }
    }
}
