//! Scratch: dubstep 0 to 99 as the radio numbers them, with the books of before and of now.
use compose::vau;
use std::hash::{Hash, Hasher};

fn main() {
    if std::env::var_os("DUB_CHILD").is_none() {
        let me = std::env::current_exe().unwrap();
        for before in [true, false] {
            let mut c = std::process::Command::new(&me);
            c.env("DUB_CHILD", if before { "before" } else { "after" });
            if before {
                c.env("DUB_BEFORE", "1");
            }
            assert!(c.status().unwrap().success());
        }
        return;
    }
    let side = std::env::var("DUB_CHILD").unwrap();
    for n in 0..100 {
        let p = vau::piece("dubstep", n).unwrap();
        let mut h = std::hash::DefaultHasher::new();
        format!("{:?}", p.score).hash(&mut h);
        let page = p.page.split_whitespace().collect::<Vec<_>>().join(" ");
        println!("PRINT {side} {n} {:016x} {page}", h.finish());
    }
}
