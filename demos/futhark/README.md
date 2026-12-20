# FUTHARK

Five studies in fire and ice for the 24 staves of the Elder Futhark.
The imagery spans periods: the Elder row predates the Viking Age; this is
an imagined monument at Jelling, not a transcription of its Younger
Futhark inscription. The music is an original modal score, not a claim
about how historical *galdr* sounded.

```sh
cargo run --release -p futhark
cargo run --release -p futhark -- --shots shots 33,65,100,142,180 --size 1280x800
cargo test -p futhark
cargo test -p futhark smoke -- --ignored --nocapture  # GPU required
```

| Time | Chapter |
|---|---|
| 0:00 | The Runestones — Fehu to Othala |
| 0:40 | Valknut and Bronze — The Forge |
| 1:20 | Ice and Amber — Niflheim |
| 2:00 | Yggdrasil — Nine Realms |
| 2:40 | Aurora over Jelling |
| 3:20 | Explore |

Space pauses, arrows seek, F toggles fullscreen, E enters Explore. Drag to
orbit, scroll to zoom, 1–5 change scene, G advances the highlighted rune,
M cycles basalt / bronze / ice / amber, B switches between one and three
scattering events, and R replays the score. Leave the camera still to
accumulate a cleaner image. Explore holds the lighting and geometry still
while the last full ensemble passage loops.

## Light transport

`src/runes.rs` packs pen strokes into a single storage buffer. The tracer
uses those segments both to subtract grooves from signed distance fields
and to sample direct lighting along the emitter strips. A second sampler
picks points on an overhead area light. Visibility rays test the same
geometry as the camera. The sky and its aurora are evaluated on escaping
paths, including mirror, diffuse and transmitted paths.

Each pixel uses PCG random numbers and a shifted Halton (2, 3) camera
sequence. The path branches stochastically between cosine-weighted diffuse
and GGX reflection. Ice and amber use Schlick Fresnel, Snell transmission,
total internal reflection and Beer–Lambert attenuation over the measured
interior path. This is a short-path real-time approximation, not an
unbiased reference renderer: direct rune samples approximate the recess
by its aperture, the medium model assumes non-nested solids, and the
resolve limits outliers using neighbouring depths and radiance.

`Scene::prepare` ping-pongs two RGBA16F targets (linear HDR plus primary
distance). The first frame after a seek uses 16 samples per pixel, then
four per draw. The stage screenshot loop repeats a timestamp 12 times,
so a shot following a seek gathers 60 samples. Camera, scene, lighting,
material, bounce-count and resolution changes invalidate the history.
The resolve runs before stage bloom, tone mapping and text.

## Score

Fifty bars of 4/4 at 60 BPM. D Dorian darkens to D Phrygian for the forge
and ice, then opens back out under the rings. Horn and chant trade a call
above two independent monophonic string lines. `score` exposes the cello
and double bass registers through its `Strings` instrument rather than
the tower's solo-node recipes. Dark choir, tapan, bodhran, timpani, gong,
bell and pluck fill out the responses. The measured band levels drive
the fire and aurora during playback.
