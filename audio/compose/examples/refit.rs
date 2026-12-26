use compose::vau;
fn main() {
    for n in [30u64, 35, 44, 62, 69] { println!("SONG baroque {n}"); if let Err(e) = vau::piece("baroque", n) { println!("REFUSED {e}"); } }
}
