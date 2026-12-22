# Audio

A generator writes a score in musical time. `pattern::lower` turns the score
into a `song::Song` with instruments, automation and routing. The mixer plays
that song live or renders it offline. Games can also play sound effects
directly through the same output.

## Play a song

Choose a genre (or **Any**) with **C**, then move with **Up/Down** and
confirm with **Enter**. **G** cycles genres. **N** plays the next song,
normally skipping repeated styles (or genres under **Any**). **Space**
pauses or resumes, and **− / =** adjust master volume.
**Tab / Shift+Tab** and **V** change the visual layout, **F11** toggles
fullscreen, and **Esc** closes the picker or quits. The score, tracker,
decks and scopes are read-only.

Use the displayed genre and song number (`--seed`) to reopen a song.
Run from the workspace root and use fresh paths for offline artifacts:

```sh
cargo run --release -p breakcore-a -- --genre any --seed 3
cargo run --release -p breakcore-a -- --genre trap --seed 3 --score trap.txt
cargo run --release -p breakcore-a -- --genre trap --seed 3 --export trap.wav --seconds 10
cargo run --release -p breakcore-a -- --genre breakcore --seed 3 --screenshot radio.png --at 6
```

For standalone instrument and mix studies, run
`cargo run --release -p substrate-lab -- --list`.

## Crates

| Crate | Responsibility |
|---|---|
| [dsp](dsp/README.md) | Sample processing, filters, synthesis, dynamics and signal measurements. Defines the shared sample rate. |
| [song](song/src/lib.rs) | Exact musical time, typed nodes and connections, and the immutable song graph. |
| [mixer](mixer/src/lib.rs) | Compiles songs into frame plans. The live engine and offline renderer use the same processing loop. |
| [fx](fx/README.md) | Adapts DSP parts to song nodes and builds mixer strips, sends, returns and mastering chains. |
| [instruments](instruments/src/lib.rs) | Playable voices and typed instrument nodes for a song. |
| [tape](tape/src/lib.rs) | Records or captures reels, slices them and schedules plays on deck nodes. |
| [pattern](pattern/src/lib.rs) | Seeded draws, genre writers, score construction and lowering. |
| [play](play/src/lib.rs) | Owns device output and WAV I/O. Mixes rendered music, clips and live sources. |
| [door](door/src/lib.rs) | Lets a game select a band, steer the music, schedule hits and read back the beat. |
| [sfx](sfx/src/lib.rs) | Supplies wind and engine sources and footstep clips to games through `play`. |

## Real-time boundary

Both `dsp` and `song` use only the standard library. The audio crates are
independent of windows, graphics, games and physics. Only `play` owns the
device dependency.

Build songs and prepare samples off the audio thread. `mixer::Host` compiles
the plan and schedules a seek or continuation at an engine frame.
`mixer::Engine::step` processes a fixed quantum without allocating, freeing,
locking or waiting. The host drains retired work. Game code can update
`play::Knob` values while the callback mixes `play::Source` audio. Tests use
`assert_no_alloc` to check these paths.
