//! Throwaway: what the pages of five worlds write, and how alike they are.
use compose::vau;
use std::collections::BTreeMap;
fn main() {
    let worlds = ["lolicore", "dark", "witch", "metal", "gaze"];
    let mut had = BTreeMap::<String, u32>::new();
    let mut tally = BTreeMap::<(String, &str), BTreeMap<String, u32>>::new();
    for n in 50_100u64..50_800 {
        let w = vau::style("breakcore", n).unwrap_or_default();
        if !worlds.contains(&&*w) || *had.get(&w).unwrap_or(&0) >= 20 {
            continue;
        }
        *had.entry(w.clone()).or_default() += 1;
        let p = match vau::piece("breakcore", n) {
            Ok(p) => p,
            Err(e) => {
                println!("ERR {w} {n} {e}");
                continue;
            }
        };
        let trees = vau::read::read("p", &p.page).unwrap_or_default();
        for t in &trees {
            let l = t.list().unwrap_or_default();
            let name = l.get(1).and_then(|x| x.word()).unwrap_or("");
            let said = l.get(2).map(ToString::to_string).unwrap_or_default();
            for what in ["theme", "way", "dark-figure", "figure", "witch-said"] {
                if t.head() == Some("phrase") && name == what {
                    if what != "way" {
                        println!("{w} {n} {what} {said}");
                    }
                    *tally.entry((w.clone(), what)).or_default().entry(said.clone()).or_default() += 1;
                }
            }
        }
        let form: Vec<&str> = (p.score.chart.sections.iter()).map(|s| s.name.as_ref()).collect();
        *tally.entry((w, "form")).or_default().entry(form.join(" ")).or_default() += 1;
    }
    for ((w, what), all) in tally {
        println!("SAME {w} {what}: {} kinds, commonest {:?} of 20", all.len(), all.values().max());
    }
}
