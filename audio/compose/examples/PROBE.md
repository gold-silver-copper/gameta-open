# Shared Instrument Probe (`probe`, branch `inst/probe`)

One release-mode measuring binary in `audio/compose/examples/probe.rs` for all seven instrument families and Chief of Instruments reviews (`level`, `clicks`, `cost`, `mono`, gap tables, and equal-loudness before/after clips).

## How to use it from any family branch

Bring `probe.rs` into your scratch or review run (never commit scratch artifacts into your instrument SHA; keep `probe.rs` on `inst/probe` or cherry-pick onto a temporary scratch branch):

```sh
git show origin/inst/probe:audio/compose/examples/probe.rs > audio/compose/examples/probe.rs
```

Run it in CI via `remote.yml` (`mode=run`, release build; `remote.yml` runs in an empty `out/` directory and compresses `.wav` to `.flac` in the `run-out` artifact):

```sh
# 1. List all catalogue rows (with levels.rs dB) and vau instrument names
sh /tmp/feral/ci.sh YOUR_BRANCH -f mode=run -f packages=compose -f bin=example:probe -f 'args=list'

# 2. Chief review + gap profile for one instrument (optional equal-loudness -18 LUFS clip)
sh /tmp/feral/ci.sh YOUR_BRANCH -f mode=run -f packages=compose -f bin=example:probe \
  -f 'args=review cello --wav cello_after.wav'

# 3. Whole-song check (real-time block p99, LUFS, true peak, S/M<120, bands, 12s drop clip)
sh /tmp/feral/ci.sh YOUR_BRANCH -f mode=run -f packages=compose -f bin=example:probe \
  -f 'args=song thall void 1 --wav thall_after.wav'

# 4. Measure a custom .vau phrase (e.g., parameter showcase for step 7)
sh /tmp/feral/ci.sh YOUR_BRANCH -f mode=run -f packages=compose -f bin=example:probe \
  -f 'args=page ../audio/compose/songs/hand/iron-tide.vau --wav iron_tide.wav'

# 5. Compare a reference WAV (CC0/CC-BY) against our rendered WAV
sh /tmp/feral/ci.sh YOUR_BRANCH -f mode=run -f packages=compose -f bin=example:probe \
  -f 'args=compare ref.wav ours.wav'
```

Wait at 90s intervals with `sh /tmp/feral/wait.sh <RUN_ID>`. Download clips from `run-out`:

```sh
gh run download <RUN_ID> -n run-out -D /tmp/feral/out_<RUN_ID>
```

## Review targets (Chief gate, `INSTRUMENTS.md` step 6)

| Check | Metric | Pass bound |
|---|---|---|
| Equal loudness (`levels.rs`) | `tour_LUFS` vs `levels::TARGET` (`-20.0`) | within `±1.0 dB` of prior instrument loudness (and `±3.0 dB` of `-20.0` catalogue law); use `suggested_levels_rs` to dial `audio/synth/src/instruments/node/levels.rs` |
| Clicks & finiteness | `non_finite`, `max_step`, `step/rms` | `non_finite == 0`, no step clicks on note on/off or rapid retrigger |
| Real-time CPU cost | 256-frame block `p99` at 48 kHz (release) | `< 1450 us` (`1.45 ms`) on whole songs |
| Mono & sub-bass | `mono_loss`, `|L-R|`, `S/M<120` | `S/M<120 <= -20.0 dB`, no phase cancellation on mono fold-down |
| True peak | `dBTP` | `<= -1.0 dBTP` in mixes |
| Before/after clips | `--wav` | equalized to `-18.0 LUFS` (`<= -1.0 dBTP`) AND always prints unmatched raw LUFS |

## What `review` prints

- **Catalogue `tour` block**: authored `levels.rs` dB, measured `tour_LUFS`, delta from `-20.0`, suggested `levels.rs` value, clicks (`non_finite`, `max_step`, `step/rms`), 256-frame block latency (`mean`, `p95`, `p99`, `max`), mono (`corr_LR`, `mono_loss`, `|L-R|`, `S/M<120`), true peak, 6-band spectrum, centroid, crest, and a single-line `REVIEW <name>: ...` summary.
- **Vau probe block** (for hireable vau names): 4-bar phrase LUFS/peak/cost/mono/spectrum, soft-vs-hard velocity brightness & level delta, attack (overall + `<250 / 250-2k / >2k Hz`), `T20`/`T40` decay, and 6-repeat life (`lvlSD`, `corr_r`).
