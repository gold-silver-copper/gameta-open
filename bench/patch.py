import sys
r = sys.argv[1] + '/audio/synth/src/'
def edit(f, subs):
    t = open(r + f).read()
    for a, b in subs:
        assert t.count(a) == 1, (f, t.count(a), a); t = t.replace(a, b)
    open(r + f, 'w').write(t)
edit('song/node.rs', [('    fn run(&mut self, cx: &mut Run<\'_>) -> Activity;\n}\n', '    fn run(&mut self, cx: &mut Run<\'_>) -> Activity;\n    fn named(&self) -> &\'static str {\n        std::any::type_name::<Self>()\n    }\n}\n')])
edit('mixer/engine.rs', [('''    *dormant = node.run(&mut run) == Activity::Dormant;
    r.steals += u64::from(run.steals());
    if run.misused() {''', '''    let began = std::time::Instant::now();
    *dormant = node.run(&mut run) == Activity::Dormant;
    let took = began.elapsed().as_nanos() as u64;
    if let Ok(mut all) = SPENT.lock() {
        let e = all.entry((id.0, node.named())).or_default();
        e.0 += took;
        e.1 += 1;
    }
    r.steals += u64::from(run.steals());
    if run.misused() {''')])
open(r + 'mixer/engine.rs', 'a').write('\n/// Scratch: ns and runs of each node.\npub static SPENT: std::sync::Mutex<std::collections::BTreeMap<(u32, &\'static str), (u64, u64)>> = std::sync::Mutex::new(std::collections::BTreeMap::new());\n')
t = open(r + 'mixer/mod.rs').read(); assert 'pub use engine::{' in t
open(r + 'mixer/mod.rs', 'w').write(t.replace('pub use engine::{', 'pub use engine::{SPENT, ', 1))
