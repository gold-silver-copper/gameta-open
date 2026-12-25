// The only use of the frozen reference crate. The same measures compile
// against each side's distinct Score type; only scalar observations cross.
use super::{Map, Quality, Result, Sample, Set, recall, shuffle};
use ::reference as compose;
use ::reference::pattern::{Genre, score::Bpm};
include!("measure.rs");
fn copied(_: &dyn std::any::Any) -> Option<Vec<(Q, Drum)>> {
    None
}
// One composition repeated under every label. Change actual kit recipes and
// chart tempo, never the notes. No score leaves the measuring program.
fn impostors(s: &Score) -> Result<()> {
    let mut x = Vec::new();
    let labels: Vec<_> = (0..60).map(|i| format!("mask{}", i % 10)).collect();
    for i in 0..10 {
        let mut chart = s.chart.clone();
        chart.bpm = Bpm::whole(100 + 12 * i)?;
        let mut parts = s.parts().to_vec();
        let mut changed = 0;
        for (_, p) in &mut parts {
            if let Part::Tape { tape, .. } = p {
                for v in &mut tape.take.players {
                    if let Some(kit) = v.any().downcast_ref::<Voiced<node::Kit>>() {
                        let mut k = kit.clone();
                        k.recipe = node::Kit::new(if i % 2 == 0 {
                            node::kit::TR808
                        } else {
                            node::kit::TIGHT
                        });
                        *v = Box::new(k);
                        changed += 1;
                    }
                }
            }
        }
        if changed == 0 {
            return Err("no kit in control".into());
        }
        x.push(features(&chart, s.moves(), &extract(&parts)?.hits));
    }
    if x.windows(2).any(|w| matches!(w,[a,b] if a!=b)) {
        return Err("metadata leaked into classifier".into());
    }
    let all: Vec<_> = x.iter().cycle().take(60).cloned().collect();
    println!(
        "tempo/kit-only: all features identical; macro {:.3} (ties abstain; random tie expectation .10)",
        recall(
            &all,
            &labels.iter().map(String::as_str).collect::<Vec<_>>(),
            false
        )
    );
    Ok(())
}
pub(super) fn run() -> Result<Sample> {
    check_masks()?;
    let mut a = Sample::default();
    for n in crate::first()..crate::first() + 60 {
        let s = pattern::write(Genre::Breakcore, n)?;
        if a.x.is_empty() {
            impostors(&s)?;
        }
        let name = s
            .drawn()
            .iter()
            .find(|(key, _)| *key == "world")
            .ok_or("no world label")?
            .1
            .clone();
        a.add(&s, name)?;
    }
    Ok(a)
}
