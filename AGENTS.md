# Gameta Agent Instructions

## Build & Test Workflow: GitHub Actions PR CI Only (Never Build Locally)

`gameta-open` is open source: **GitHub Actions CI on Pull Requests is our build and test server.**

- **Never compile, check, clippy, or run `cargo test` locally** (and do not sync to `box2` for routine builds/tests).
- **Work through Pull Requests:**
  1. Create a topic branch off `main` and open a PR early (`gh pr create`).
  2. Make changes locally, commit with the configured author (`gold_silver_copper <157451540+gold-silver-copper@users.noreply.github.com>`, zero AI co-author trailers), and push to the PR branch.
  3. Let `.github/workflows/ci.yml` compile, lint, and test on GitHub runners (powered by `mold` + `cargo-nextest` + zero-ANSI logs):
     - **`Plan CI Scope`** detects changed paths on the PR so only affected shards run (e.g. `gunfight-sim` + `gunfight-app` in parallel, `cathedra-1/2`, `universe-1/2/3`), while **`Workspace Rules`** (~40s) and **`Workspace Clippy (-D warnings)`** (~1m15s warm) verify all 85 workspace crates.
     - **`concurrency: cancel-in-progress: true`** cancels superseded runs on new pushes, and **`cache-on-failure: true`** preserves dependency caches across WIP fix pushes.
     - Pull requests and pushes to `main` are asked the quick laws of what they touch (`profile.quick` in `.config/nextest.toml`). **Before every release, ask all of them on its exact commit:** `gh workflow run ci.yml --ref <branch> -f shards=all`.
  4. **Fast targeted remote iteration (`remote.yml`):** When iterating on a specific crate or test without waiting on full PR shards, dispatch `.github/workflows/remote.yml` on your branch:
     - Single test / integration suite (~45–90s warm):
       `gh workflow run remote.yml --ref <branch> -f mode=test -f packages=gunfight -f filter='binary(acceptance)'`
     - Run a binary in release and keep what it writes (a render, a bench's numbers) as an artifact:
       `gh workflow run remote.yml --ref <branch> -f mode=run -f packages=string-songs -f bin=cellist -f args='prelude.wav --report'`, then `gh run download <run_id>`
       (an example: `-f bin=example:vau -f packages=compose -f args='--render breakcore 1'`)
     - Targeted clippy / check / release-build:
       `gh workflow run remote.yml --ref <branch> -f mode=clippy -f packages=gunfight-sim,gunfight`
  5. **Reading failures immediately (even while other shards are still running):** All CI jobs disable ANSI colors (`CARGO_TERM_COLOR=never`, `RUSTC_COLOR=never`, `NEXTEST_COLOR=never`), so `gh api` works cleanly on the first try:
     - Check status: `gh pr checks <pr>`
     - Read a failed job's exact log immediately (even while other shards run):
       `gh api --allow-escape-sequences repos/gold-silver-copper/gameta-open/actions/jobs/<job_id>/logs | tail -n 80`
     - Read all failed logs after run completion:
       `gh run view <run_id> --log-failed | tail -n 100`
  6. **Keep working locally while CI runs** — do not block waiting on compilation. Push fixes to the PR and merge into `main` once green.
- Only use local/LAN hardware when an explicit task genuinely requires a local GPU display, audio listening, or quiet `desk` hardware micro-benchmarking that GitHub runners cannot provide.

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

CI's `Workspace Rules` job (`cargo test -p rules`) enforces no snapshot crates/files, workspace lint inheritance, and no panic-lint overrides outside tests.

## No Backwards-Compatibility Shims

- Do **not** preserve obsolete code, dead instrument/player shims, or legacy save-file compatibility layers unless explicitly requested. Delete obsolete code outright and keep the design clean.

## Code and Verification

- `unsafe_code = "forbid"`, `[lints] workspace = true`, and zero panics (`unwrap`, `expect`, unchecked indexing) outside tests.
- Zero audio-thread allocations.
- CI enforces `cargo test -p rules`, `cargo clippy --workspace --no-deps --all-targets -- -D warnings`, and headless `cargo nextest run --profile ci` across all 85 workspace crates (`GAMETA_MUTE=1`, `LP_NUM_THREADS=1`). Keep dependency design and duplication in code review, not automated gates.
