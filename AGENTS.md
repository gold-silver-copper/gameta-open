# Gameta Agent Instructions

## Testing Philosophy: Essence Over Accident
Write tests that verify **invariants and laws**, never **incidental artifacts** (change-detector tests).

- **Forbidden:**
  - Snapshot testing crates (`insta`, `expect-test`, `snapbox`, `goldenfile`, etc.) or `.snap` files.
  - Golden output files/TSVs, frozen output-hash / digest locks, or hardcoded seed-specific accidental values (e.g., pinning `song(1).bpm == 142.37` or hashing generated audio/scores/meshes across commits).
  - Byte-exact, sample-exact, pixel-exact, or screenshot-parity assertions on procedural, DSP, simulation, or UI outputs.
- **Required instead:**
  - **Laws & bounds:** perceptual/musical ranges (LUFS, true peak, crest, voice-leading rules, frequency/energy bounds), physical conservation laws, monotonicity, finite non-NaN output, RT-safety (`assert_no_alloc`).
  - **Same-run purity:** `generate(seed) == generate(seed)` within a single test run (proves determinism without freezing accidental output across commits).
  - **Contract tests:** parser/serializer round-trips on freshly generated or minimal hand-crafted data.

`cargo test -p rules` checks for snapshot crates and files, lint inheritance and panic-lint overrides.

## No Backwards-Compatibility Shims
- Do **not** preserve obsolete code, dead instrument/player shims, or legacy save-file compatibility layers unless explicitly requested. Delete obsolete code outright and keep the design clean.

## Code and verification
- `unsafe_code = "forbid"`, `[lints] workspace = true`, and zero panics (`unwrap`, `expect`, unchecked indexing) outside tests.
- Zero audio-thread allocations.
- Check and test the packages you change, including affected consumers of shared code. Run `cargo clippy -p NAME --all-targets` for the workspace's denied lints; ordinary warnings and formatting are advisory.
- Use `GAMETA_MUTE=1 cargo test --workspace` for a full release check. Keep dependency design and duplication in code review, not automated gates.
