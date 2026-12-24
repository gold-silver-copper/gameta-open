# Audio

A generator writes a score in musical time. `pattern::lower` turns the score
into a `song::Song` with instruments, automation and routing. The mixer plays
that song live or renders it offline. Games can also play sound effects
directly through the same output.

## Play a song

Select a station with **G**, a digit (**0** for Any), or a click. **N**
plays the next song. **Space** pauses or resumes, **− / =** or **Down / Up**
adjust master volume, and **Esc** quits. The page shows the song's own
expressions, lit as they play.

Use the displayed genre and song number (`--seed`) to reopen a song.
Run from the workspace root and use fresh paths for offline artifacts:

```sh
cargo run --release -p vau -- --genre any --seed 3
cargo run --release -p compose --example vau -- --write trap 3 trap.vau
cargo run --release -p vau -- --genre trap --seed 3 --export trap.wav --seconds 10
cargo run --release -p vau -- --genre breakcore --seed 3 --screenshot radio.png --bar 6
```

For standalone instrument and mix studies, run
`cargo run --release -p substrate-lab -- --list`.

## Crates

| Crate | Responsibility |
|---|---|
| [dsp](dsp/README.md) | Sample processing, filters, synthesis, dynamics and signal measurements. Defines the shared sample rate. |
| [synth](synth/src/lib.rs) | Song graphs, instruments, tape, mixer, effects, device output and WAV I/O. |
| [compose](compose/src/lib.rs) | [Vau](compose/src/vau.rs) writes and reads pages, [pattern](compose/src/pattern/mod.rs) performs and lowers scores, and [door](compose/src/door/mod.rs) lets games steer the music and schedule hits. |

## Real-time boundary

The audio crates are
independent of windows, graphics, games and physics. Only `play` owns the
device dependency.

Build songs and prepare samples off the audio thread. `mixer::Host` compiles
the plan and schedules a seek or continuation at an engine frame.
`mixer::Engine::step` processes a fixed quantum without allocating, freeing,
locking or waiting. The host drains retired work. Game code can update
`play::Knob` values while the callback mixes `play::Source` audio. Tests use
`assert_no_alloc` to check these paths.
