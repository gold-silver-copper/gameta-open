use compose::vau::{
    WORDS,
    eval::{Eval, Here, Value},
    living,
    read::read,
    shelf,
};
use std::time::Instant;
fn main() {
    let mut times = Vec::new();
    for n in 83000..83040 {
        let piece = living(n).unwrap();
        let page = read("s", &piece.page).unwrap();
        let tune = &page
            .iter()
            .find(|x| x.head() == Some("phrase") && x.list().unwrap()[1].word() == Some("theme"))
            .unwrap()
            .list()
            .unwrap()[2];
        let here = Here {
            names: Default::default(),
            world: Default::default(),
        };
        let mut ev = Eval::new(Box::new(shelf));
        ev.number = n;
        ev.book = seed::from_text("living");
        ev.song.seed = seed::mix(ev.book, n);
        ev.learn(WORDS, &here).unwrap();
        ev.text("writer", "(use \"rewriting\")", &here).unwrap();
        here.names.set("motif".into(), Value::Code(tune.clone()));
        let asked=read("trial","(fittest 6 motif '(rules (then (lifted -1) turned-round) (then (lifted -2) turned-round) (then turned-round (lifted 4)) (then (lifted 1)) (then (lifted -1)) (then crowned) (then crowned (lifted -2)) (then (lifted 1) fuller)))").unwrap();
        let start = Instant::now();
        let Value::Code(won) = ev.eval(&asked[0], &here).unwrap() else {
            panic!()
        };
        let micros = start.elapsed().as_micros();
        println!("WIN {n} {micros} {won}");
        times.push(micros);
    }
    times.sort_unstable();
    println!(
        "MICROS min {} median {} p95 {} max {} total {}",
        times[0],
        (times[19] + times[20]) / 2,
        times[37],
        times[39],
        times.iter().sum::<u128>()
    );
}
