fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| args[i].parse().unwrap();
    match &*args[0] {
        "door" => compose::print::door(n(1), n(2)),
        "vau" => compose::print::vau(n(1), n(2)),
        _ => panic!("door | vau SONGS HEARD"),
    }
}
