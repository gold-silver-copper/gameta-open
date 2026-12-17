# Night Radio

Three terminal instruments for auditioning short, seeded tracks. They share a player, not a composer, synth bank or genre switch. No samples or downloads needed. The existing `breakcore-a` studio is separate.

```sh
cargo run --release --bin splice
cargo run --release --bin vesper
cargo run --release --bin lowlight
```

- **Splice / breakcore.** Cut a synthesized drum take into ghost notes, reversals and rolls. Listen for the pitched echoes carrying across the breaks.
- **Vesper / witch house.** A detuned choir behind backward bells. The bass and the space around the voices give way to each kick.
- **Lowlight / trap.** A music box against a sliding sub. The upper voices stay close while the bass changes underneath them.

The desk prints the seed before it renders. Press Enter for the next seed, or type a command followed by Enter: `p` previous, `r` replay, `s` save the current take to `NAME-SEED.wav`, `q` quit. The player waits for a command at the end of each take. A seed identifies a take within one version of its generator.

For a repeatable first listen, pass `-- --seed 19`. To render a whole take without an audio device, add `--export PATH` (replaces the named file):

```sh
cargo run --release --bin vesper -- --seed 19 --export vesper.wav
```
