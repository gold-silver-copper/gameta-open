//! Prints self-writing songs: the page, and what each rewrite made of it.
//! `living FIRST COUNT`
fn main() {
    let mut args = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse::<u64>().ok());
    let (first, count) = (args.next().unwrap_or(0), args.next().unwrap_or(1));
    for n in first..first + count {
        match compose::vau::living(n) {
            Ok(p) => {
                println!("==== {n} {}\n{}", p.name, p.page);
                for s in p.steps.iter().filter(|s| s.said.starts_with("(rewrite")) {
                    println!("bar {:>3} {}\n    {}", s.from + 1.0, s.said, s.wrote);
                }
            }
            Err(e) => println!("==== {n} REFUSED {e}"),
        }
    }
}
