# atlas

A web of science to study from: textbook and encyclopedia text word for word, each equation live under sliders,
every link between two ideas shown with the source that states it, and practice questions the program computes.
Built for MCAT study; strictly non-commercial.

Nothing a student reads is written by a model. `cargo xtask` reads the pinned sources (`sources.lock`, `corpus/`) and
writes one pack (`content/atlas.pack`, the format in `crates/atlas-format`); the app reads only the pack, offline.

    crates/atlas-format   the pack: passages, equations, concepts, formulas, edges with their evidence
    crates/atlas-model    formulas to compute with: units, checks, seeded questions (used by xtask's checks)
    crates/atlas-text     pages and equations set in type, drawn on gameta's gpu
    crates/universe       one world of running models; each lens is built from the ones it holds (WORLD.md)
    crates/universe-app   the app: the universe as a map, lenses to zoom through and ingredients to switch off
    xtask                 fetch the sources, build the pack, check it

The code is MIT OR Apache-2.0. The text in the pack is not: each passage keeps its source's licence (CC BY-NC-SA 4.0
for OpenStax, CC BY-SA 4.0 for Wikipedia, CC0 for Wikidata) and is shown with it.

Built on [gameta](../gameta), which this repository uses as it is.

## Run it

With `atlas` and `gameta` checked out next to each other:

```sh
cargo run --release -p universe-app
```

What to try first, and every lens with what it is built from: `WORLD.md`.

### Walkthroughs

The script runner takes the app binary, an output directory for the PNGs, and one of `pointer`, `keys`,
or `pointer-2x`. The last mode exercises the same logical layout at twice the physical resolution.

```sh
sh crates/universe-app/tests/run-walkthrough.sh target/release/universe-app shots/1x pointer
sh crates/universe-app/tests/run-walkthrough.sh target/release/universe-app shots/keys keys
sh crates/universe-app/tests/run-walkthrough.sh target/release/universe-app shots/2x pointer-2x
```
