# DARK tape experiment — loss

Keep the existing deck and cassette. This branch is an experiment, not a
release candidate. Source baseline `00f62c7247140a34c1a454bfa1dfbc1c2169a86a`.
To audition the four arms on a build host, use `TAPE=current`, `TAPE=deck`,
`TAPE=record` or `TAPE=both` before e.g.
`cargo run --release -p compose --example song -- breakcore:dark 3 out.wav`.
Use DARK seeds 1–6 **only**. Unset selects current. The ordinary example writes
16-bit WAV; measurements and clips below used the float mix before WAV encoding.

* Deck: the cassette transport starts rolling, restarts from rest on the
  next direct tape play after a brake, seeks at each strike and follows the
  written pitch with motor inertia. The brake torque brings the transport to
  rest at 95% of the gesture. Two quiet heads, primed 24 frames ahead, replace
  the cosine brake fade. Granular and late-entry plays retain the old reader.
  Stroke scheduling and span gates still use the written path, which may now
  differ from the physical position. This is not a solution for random access.
* Recording: substitute correctly biased cassette Oxide for the wear node
  after the same room, compression, drive and low-pass. The old drive law
  `d = 1 + 2.5 wear` sets the level, with `sqrt(d)` small-signal gain. Process
  each side offline and remove the resampler's 48-frame latency before cuts.
  Both changes apply to all tape parts, including theme tapes, not only drums.

## What changed

The baseline **already slows**. Its additional gain is a raised cosine over
its last 35%. At 82.5% of a stop it discards 6.02 dB whatever the remaining
pitch. For a 5 kHz sine following the seed 3 stop at 96.355 s (591 ms, power
1.8084), a probe using the deck equations in the 89.5–90.5% window gave
+0.24 dB relative to original sine RMS without the fade, −14.09 dB with it,
−0.01 dB with the transport and head. But the last 1% was −66.66 vs −30.42
dB: removing the envelope leaves more signal to cut at the end.

At 44.1 kHz the current cassette folds the third harmonic of a 9 kHz tone
(0.5 peak) onto 17.1 kHz at −46.0/−45.6/−46.5 dBc for wear 0.1/0.3/0.5.
Oxide gave −105.3/−103.9/−103.2. Measured by quadrature over the second
100 ms. This cures the probe fault, not proof of a mix improvement: a full
mix null includes all phase, gain and tone changes, not just folded energy.

Full stereo mix, six whole songs, ratios of summed residual energy to summed
current energy in score-labelled break windows. Parentheses count windows
meeting −20 dB individually. Pitched rolls include granular plays.

| Arm | 43 brakes | 111 pitched rolls | 113 unedited phrases | Worst dBTP | Render seconds | Growth in time (worst seed) |
|---|---:|---:|---:|---:|---:|---:|
| Current | — | — | — | −2.14 | 127.070 | — |
| Deck | −2.65 (42) | −7.25 (93) | −11.92 (92) | −2.15 | 144.432 | 13.66% (18.78%) |
| Recording | −9.95 (36) | −15.52 (88) | −15.33 (109) | −2.43 | 133.075 | 4.73% (5.80%) |
| Both | −2.90 (43) | −7.06 (106) | −9.44 (113) | −2.49 | 149.964 | 18.02% (23.77%) |

All pass pooled residual, peak and observed time. On box2: release, LTO off,
16 codegen units, six simultaneous seeds per arm, one pass each in order
baseline before wiring, deck, recording, both, current. Times include capture,
lowering and rendering, not file I/O. Shared host, not a precise benchmark.
No allocation violations in `Render::pull` for captures or mixes. Same take,
phrase and edit listings, lengths and seed inputs across arms. Unswitched
control vs pre-wiring baseline: zero measured residual; render time −0.31%.
The temporary float writer, score logger and allocator guards were removed;
the uninstrumented example was rebuilt, not remeasured.

## Why reject it

* Transient screen: peak absolute stereo second difference >0.15 and >12×
  local RMS of that statistic, flanks 5–128 frames away, group within 88
  frames. Current 65 flags. Deck 58 (27 not near an old one), recording 71
  (50 new), both 60 (53 new). Example: DARK 2 at 39.79279 s, recording 0.270
  vs 0.006 baseline maximum curvature within ±88 frames. These are **flags**,
  not confirmed clicks; real attacks can trigger them too.
* All candidates added one 100 ms frame under −80 dBFS at DARK 6, 105.2 s:
  −79.85 current, −86.92 deck, −80.65 recording, −88.55 both. Already very
  quiet; not strong evidence of a new audible gap.
* Timing: first-difference mono cross-correlation over 10 ms from 3,519
  written break roll strokes, correlation >0.85. Nonzero lag / confident:
  current 0/3,519, deck 382/2,791 (−2…+3 samples), recording 2,492/3,158
  (−3…0, median −1), both 1,732/2,544 (−3…+2, median −1). Phase response
  can move these peaks without moving note events. No clean no-shift or
  no-click verdict for either arm. Doubt is a loss.
* Calibration: injected −40 dBc fold measured −40.00 (clean −168.6), 10%
  residual −20.00 dB, +57-frame displacement recovered +57, 0.4 pulse and
  100 ms mute found vs clean sine, one planted allocation counted. DSP true
  peak on a quarter-rate sine at 45° was +0.09 dBTP despite 0.707 sample
  peak; half gain −5.93 dBTP.
* `target/loc.py` from the parent checkout counted 105,584 non-test audio
  lines without the module and export; baseline with it 106,824. Temporary
  source trims, syntax checked, not separate shipped builds: remove selectors,
  unused format presets, stylus, splice, hiss, dropout and hand controls;
  omit hysteresis at unity bias, remove old cassette calls for recording,
  retain old reader where still used and the shared `dsp::Tape` for other
  callers. Deck 106,128 (+544, fails); recording 105,816 (+232, passes);
  both 106,341 (+757, fails). This experiment keeps the full module and
  switches to reproduce all arms (106,924). No winner CI dispatched.

Listening pairs: DARK 3 from 87 s (stop at +9.355), DARK 2 from 56 s
(eight-stroke octave climb at +6.908), DARK 4 from 21 s (unedited break
at +2.881). Current vs both, 20 s, 20 ms edges, scalar gain to −16.0 LUFS
integrated, re-read after 24-bit FLAC encoding. No listening judgment.
