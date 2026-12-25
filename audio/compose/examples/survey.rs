use compose::vau::{
    WORDS,
    eval::{Eval, Here, Value},
    living,
    read::{Form, Node, read},
    shelf,
};
use std::collections::HashMap;
const EDIT: [&str; 10] = [
    "lifted 1",
    "lifted -1",
    "lifted 2",
    "lifted -2",
    "lifted 4",
    "crowned",
    "mirrored",
    "fuller",
    "emptier",
    "turned-round",
];
fn ev() -> (Eval, Here) {
    let mut e = Eval::new(Box::new(shelf));
    let here = Here {
        names: Default::default(),
        world: Default::default(),
    };
    e.learn(WORDS, &here).unwrap();
    e.text("s", "(use \"rewriting\")", &here).unwrap();
    (e, here)
}
fn runaway(n: &Node) -> bool {
    let l = &n.list().unwrap()[1..];
    let crowded = |n: &Node| {
        let Form::Text(t) = &n.form else { panic!() };
        let hits = t.matches(['X', 'x', 'o']).count();
        hits < 2 || hits > 12
    };
    match n.head().unwrap() {
        "tune" => !(4..=24).contains(&l.iter().filter(|x| x.head() != Some("-")).count()),
        "pulse" => crowded(&l[0]),
        "grid" => l
            .iter()
            .filter(|x| x.head() != Some("snare"))
            .any(|x| crowded(&x.list().unwrap()[1])),
        _ => panic!(),
    }
}
fn main() {
    let mut rules = Vec::new();
    for n in 1..=3 {
        for i in 0..10usize.pow(n) {
            rules.push(
                (0..n)
                    .rev()
                    .map(|j| i / 10usize.pow(j) % 10)
                    .collect::<Vec<_>>(),
            );
        }
    }
    let mut results = vec![[[0u32; 6]; 3]; rules.len()];
    let calls = EDIT.map(|s| read("s", &format!("({s} given-source)")).unwrap().remove(0));
    let mut cache = HashMap::new();
    let (mut e, mut h) = ev();
    for seed in 83000..83050 {
        let page = read("s", &living(seed).unwrap().page).unwrap();
        for (ix, name) in ["theme", "beat", "low-line"].iter().enumerate() {
            if ix == 0 {
                cache.clear();
            }
            let start = &page
                .iter()
                .find(|x| x.head() == Some("phrase") && x.list().unwrap()[1].word() == Some(name))
                .unwrap()
                .list()
                .unwrap()[2];
            for (rule, counts) in rules.iter().zip(results.iter_mut()) {
                let mut path = vec![start.to_string()];
                let mut now = start.clone();
                let mut class = 5;
                for _ in 0..12 {
                    for &i in rule {
                        let key = (now.to_string(), i);
                        if cache.len() % 500 == 499 {
                            (e, h) = ev();
                        }
                        now = cache
                            .entry(key)
                            .or_insert_with(|| {
                                h.names.set("given-source".into(), Value::Code(now.clone()));
                                let Value::Code(n) = e.eval(&calls[i], &h).unwrap() else {
                                    panic!()
                                };
                                n
                            })
                            .clone();
                    }
                    if runaway(&now) {
                        class = 4;
                        break;
                    }
                    let text = now.to_string();
                    if let Some(k) = path.iter().position(|v| v == &text) {
                        class = match (k, path.len() - k) {
                            (0, 1) => 0,
                            (0, 2) => 1,
                            (_, 1 | 2) => 2,
                            _ => 3,
                        };
                        break;
                    }
                    path.push(text);
                }
                counts[ix][class] += 1;
            }
        }
        eprintln!("finished {seed}");
    }
    for (r, c) in rules.iter().zip(results) {
        println!(
            "DATA {} {:?}",
            r.iter().map(usize::to_string).collect::<String>(),
            c
        );
    }
}
