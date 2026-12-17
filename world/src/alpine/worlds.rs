/// `check` on each of `worlds`, on the process's share of the cores: each world with
/// what `check` gave, in the order given. For tests that make a promise
/// across many worlds, not one. A world whose `check` panics fails the test
/// (it is never dropped from the promise).
pub fn on_worlds<T: Send>(worlds: &[u32], check: impl Fn(u32) -> T + Sync) -> Vec<(u32, T)> {
    work::par_map(worlds, &work::Budget::process(), |&w| (w, check(w)))
        .into_iter()
        .zip(worlds)
        .map(|(made, w)| made.unwrap_or_else(|_| panic!("world {w}: the check panicked")))
        .collect()
}

/// A promise's failures, each by its key with what happened, against its
/// exact list of known defects: an error naming every failure the list
/// does not hold, and every listed entry that no longer fails (it is mended:
/// take it off the list, which only shrinks).
pub fn against_list<K: PartialEq + std::fmt::Debug>(
    failed: &[(K, String)],
    listed: &[K],
) -> Result<(), String> {
    let mut wrong: Vec<String> = failed
        .iter()
        .filter(|(k, _)| !listed.contains(k))
        .map(|(_, what)| format!("not listed: {what}"))
        .collect();
    wrong.extend(
        listed
            .iter()
            .filter(|k| !failed.iter().any(|(f, _)| f == *k))
            .map(|k| format!("listed {k:?} holds now: take it off the list")),
    );
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(wrong.join("\n"))
    }
}

/// A promise `check` makes of each of `worlds` (`on_worlds`), against
/// its exact list of the worlds where it is known to fail (`against_list`).
pub fn holds_on(
    worlds: &[u32],
    listed: &[u32],
    check: impl Fn(u32) -> Result<(), String> + Sync,
) -> Result<(), String> {
    let failed: Vec<(u32, String)> = on_worlds(worlds, check)
        .into_iter()
        .filter_map(|(w, r)| r.err().map(|e| (w, format!("world {w}: {e}"))))
        .collect();
    against_list(&failed, listed)
}
