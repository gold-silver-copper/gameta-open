use compose::vau::{
    WORDS,
    eval::{Eval, Here, Value},
    living,
    read::read,
    shelf,
};
use std::time::Instant;
fn main() {
    let mut times = [vec![], vec![], vec![], vec![], vec![]];
    let rules = [
        "(lifted 1)",
        "crowned",
        "(lifted -2) turned-round",
        "(lifted 2) crowned",
        "(lifted -1)",
        "turned-round",
        "turned-round (lifted 4)",
        "crowned (lifted -2)",
        "(lifted 2)",
        "mirrored",
        "turned-round mirrored",
        "crowned (lifted 1)",
        "(lifted -2)",
        "fuller",
        "(lifted 4) turned-round",
        "fuller crowned",
    ];
    for n in 83000..83040 {
        let start = Instant::now();
        let piece = living(n).unwrap();
        times[0].push(start.elapsed().as_micros());
        let start = Instant::now();
        let here = Here {
            names: Default::default(),
            world: Default::default(),
        };
        let mut ev = Eval::new(Box::new(shelf));
        ev.number = n;
        ev.book = seed::from_text("living");
        ev.song.seed = seed::mix(ev.book, n);
        ev.learn(WORDS, &here).unwrap();
        ev.text("living", &shelf("living").unwrap(), &here).unwrap();
        let Value::Code(_) = ev
            .eval(&read("living", "(write)").unwrap()[0], &here)
            .unwrap()
        else {
            panic!()
        };
        times[1].push(start.elapsed().as_micros());
        let page = read("s", &piece.page).unwrap();
        let tune = &page
            .iter()
            .find(|x| x.head() == Some("phrase") && x.list().unwrap()[1].word() == Some("theme"))
            .unwrap()
            .list()
            .unwrap()[2];
        for j in 0..3 {
            let k = (j + n as usize) % 3;
            let m = 4 << k;
            let options = rules
                .iter()
                .take(m)
                .map(|s| format!("(then {s})"))
                .collect::<String>();
            let here = Here {
                names: Default::default(),
                world: Default::default(),
            };
            let mut ev = Eval::new(Box::new(shelf));
            ev.number = n;
            ev.learn(WORDS, &here).unwrap();
            ev.text("writer", "(use \"rewriting\")", &here).unwrap();
            let asked = read("trial", &format!("(fittest 6 '{tune} '(rules {options}))")).unwrap();
            let start = Instant::now();
            let Value::Code(won) = ev.eval(&asked[0], &here).unwrap() else {
                panic!()
            };
            let micros = start.elapsed().as_micros();
            println!("TRY {n} {m} {micros} {won}");
            times[k + 2].push(micros);
        }
    }
    for (name, mut t) in ["living", "write", "4", "8", "16"].into_iter().zip(times) {
        t.sort_unstable();
        println!(
            "MICROS {name} min {} median {} p95 {} max {} total {}",
            t[0],
            (t[19] + t[20]) / 2,
            t[37],
            t[39],
            t.iter().sum::<u128>()
        );
    }
}
