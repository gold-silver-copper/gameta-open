# Pattern

Run the song example from the workspace root to render a stereo WAV and read its section levels, loudness, true peak, and crest factor. Use a fresh output path for each render.

```sh
cargo run -p pattern --example song -- breakcore:neurofunk 8 neurofunk.wav
cargo run -p pattern --example song -- dubstep:riddim 8 riddim.wav
cargo run -p pattern --example song -- metal:black 8 black.wav
cargo run -p pattern --example song -- trap:ukdrill 8 drill.wav
```

The arguments are `GENRE[:STYLE] SEED OUT.wav`. Keep the seed fixed to compare styles.

| Genre | Default | Styles |
| --- | --- | --- |
| `breakcore` | drawn by seed | `dark`, `witchhouse`, `metal`, `melodic`, `blackgaze`, `warmetal`, `mashcore`, `lolicore`, `neurofunk`, `raggacore` |
| `dubstep` | `brostep` | `brostep`, `riddim`, `tearout`, `deep`, `colorbass` |
| `metal` or `thall` | `thall` | `thall`, `black`, `deathcore`, `melodeath`, `doom` |
| `trap` | `atlanta` | `atlanta`, `rage`, `ukdrill`, `phonk`, `pluggnb` |

## Editing a song

Each writer accepts `Takes` and typed settings. Use `Settings::FIELDS` to discover available choices and ranges. Call `Takes::redraw` to change one group. The score lists which groups each part reads. For example, changing trap's drum pocket also moves its 808 attacks while the harmony stays put.

```rust
use pattern::draw::Takes;
use pattern::trap::{Style, TrapGroup, TrapSettings, trap};

let takes = Takes::of(8);
let settings = TrapSettings { style: Style::UkDrill, ..TrapSettings::default() };
let drums = takes.redraw(TrapGroup::Drums)?;
let score = trap(&drums, &settings)?;
let song = pattern::lower::lower(&score)?;
```

Write and lower scores off the audio thread. `Saved::song` performs both steps from a saved set of takes and settings. The mixer plays the resulting song.

The trap hook occupies at most three sixteenths in a full drum bar. Chord tones struck together count once. Instrument releases, hats, and sustained bass can continue through the remaining space.
