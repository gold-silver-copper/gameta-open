//! Scratch: phrases of a page named as an operator of a book it uses.
use compose::vau::read::{Node, read};
use std::collections::{BTreeMap, BTreeSet};
fn ops(book: &str, seen: &mut BTreeSet<String>, out: &mut BTreeMap<String, String>) {
    if !seen.insert(book.to_owned()) { return; }
    let Some(text) = compose::vau::shelf(book) else { return };
    walk(&read(book, &text).unwrap(), book, seen, out);
}
fn walk(trees: &[Node], book: &str, seen: &mut BTreeSet<String>, out: &mut BTreeMap<String, String>) {
    for t in trees {
        let Some(l) = t.list() else { continue };
        match t.head() {
            Some("op" | "let" | "phrase") => { if let Some(n) = l.get(1).and_then(|n| n.word()) { out.insert(n.to_owned(), book.to_owned()); } }
            Some("use") => { let name = l[1].to_string(); ops(name.trim_matches('"'), seen, out); }
            _ => {}
        }
    }
}
fn main() {
    let count: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(10);
    for g in compose::vau::GENRES {
        let (mut found, mut pages, mut using) = (BTreeMap::<String, u32>::new(), 0, 0);
        for n in 0..count {
            let Ok(page) = compose::vau::page(g, n) else { continue };
            pages += 1;
            let trees = read("page", &page).unwrap();
            let (mut seen, mut known) = (BTreeSet::new(), BTreeMap::new());
            let uses: Vec<Node> = trees.iter().filter(|t| t.head() == Some("use")).cloned().collect();
            using += u32::from(!uses.is_empty());
            walk(&uses, "page", &mut seen, &mut known);
            // (And what the page itself defines as an operator.)
            for t in trees.iter().filter(|t| t.head() == Some("op")) {
                known.insert(t.list().unwrap()[1].to_string(), "the page".into());
            }
            for t in trees.iter().filter(|t| t.head() == Some("phrase")) {
                let name = t.list().unwrap()[1].to_string();
                if let Some(b) = known.get(&name) { *found.entry(format!("{name} (of {b})")).or_default() += 1; }
            }
        }
        println!("NAMES {g}: {pages} pages, {using} use a book; {found:?}");
    }
}
