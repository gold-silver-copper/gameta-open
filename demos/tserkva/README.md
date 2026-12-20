# TSERKVA — *Timber & Gold*

A demoscene demo (3:20, five scenes) of the wooden churches — *derev'iani
tserkvy* — of the Lemko, Boyko and Hutsul Carpathians, on the shared
`engine/stage` (wgpu + winit + gameta audio). Nothing is downloaded: the
churches, the mountains, the light and the score are made here.

| # | Scene | Bars | Seconds | What happens |
|---|-------|------|---------|--------------|
| I | `CARPATHIAN DAWN` / ZRUB | 0–10 | 0–40 | The trembita calls across misty ridges at dawn; a Boyko tserkva rises log course by log course, one course per axe knock heard, then its three stepped shingle pyramids go up. |
| II | `THREE CUPOLAS` / MAKIVKY | 10–20 | 40–80 | A crane orbit round the towers, the skirt roof (*opasannia*) and the sun-crosses in alpenglow and god rays; sopilka, strings and the monks' ison. |
| III | `ICONOSTASIS` / ZOLOTO | 20–31 | 80–124 | Inside the nave: a gilded iconostasis (Royal Doors, haloed saints, grapevine carving), beeswax candles, incense shafts breathing with the chant, the painted heaven above. *Prostopinije* in D Dorian over a held ison. |
| IV | `THE BELL TOWER` / DZVINYTSIA | 31–40 | 124–160 | Up the detached belfry; the great bell swings to the end of its arc on every stroke and sends golden rings over the twilight valley, embers rising. |
| V | `WINTER NIGHT` / KOLIADA | 40–50 | 160–200 | Snow, stars and the candlelit windows; a carol in G major, then the credits. |

## The model

`src/church.rs` is the one source of the architecture: each church is a
list of log frames (centre, half-size, wall height, roof tiers, roof
height, cupola), and the shader raymarches exactly those numbers.

- **Boyko**: narthex, nave, sanctuary in a row, each under a stepped
  pyramid of three to five *zalomy*, the nave highest (after Uzhok, 1745,
  and Matkiv, 1838).
- **Lemko**: the same three frames, the roofs climbing west to a tall bell
  tower over the narthex with baroque bulbs (after Kwiatoń and Powroźnik).
- **Hutsul**: a cross of five frames under a central octagonal dome (after
  Yasinia, 1824).

## The score

`src/music.rs`, 60 BPM, 50 bars. The trembita plays only the natural
harmonics (partials 4–12) of a D1 fundamental, untempered; an echo horn
answers from across the valley. Axe knocks build the walls (the pictures
count the same knocks). The fiddle and tsymbaly use the Hutsul mode (D E F
G♯ A B C), the chant D Dorian, the carol G major. Instruments: subbass,
strings, cello, horn ×2, mokugyo, fiddle, kanun, flute, dark choir, chant,
choir, bell, temple bell, struck gong, tubular bells, timpani, glass,
vibes.

## Running

```
cargo run --release -p tserkva                     # windowed
cargo run --release -p tserkva -- --shots DIR 30,60,104,141,176 --size 1280x800
cargo run --release -p tserkva -- --wav tserkva.wav
TSERKVA_GPU=1 cargo test -p tserkva                # includes the headless GPU smoke test
```

Explore mode (`E`, or after the end): drag to orbit, wheel to dolly,
`1`–`3` Lemko / Boyko / Hutsul, `i` inside the nave, `t` time of day
(dawn / alpenglow / winter night), `s` snowfall, space to stop the clock,
`r` replay.
