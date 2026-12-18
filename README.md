# gameta-open

Games, procedural music, interactive scientific tools, demoscene productions, and scripted real-time films — built in pure Rust (`unsafe_code = "forbid"`, zero panics outside tests) on one unified workspace and shared engine.

## Quick launch

```sh
# SKYWATCH (live aircraft, weather, airspace & sky on a morphing globe)
cargo run --release -p demos -- skywatch

# Demoscene launcher menu (13 real-data demos + SKYWATCH)
cargo run --release -p demos

# Atlas Universe (interactive scientific world of connected models & lenses)
cargo run --release -p universe-app

# Scripted procedural film engine (see film/movies/*.film)
cargo run --release -p film -- film/movies/ww2.film

# Games
cargo run --release -p gunfight
cargo run --release -p wingwild
cargo run --release -p antarctica
cargo run --release -p fractal-surf
cargo run --release -p cathedra
cargo run --release -p eyrie
cargo run --release -p fjell
cargo run --release -p hard-reset

# Creative & audio apps
cargo run --release -p breakcore-a
cargo run --release -p night-radio
cargo run --release -p wardrobe
cargo run --release -p desk
```

## Workspace layout

- **`engine/`** — Shared core engine:
  - `window`, `gpu`, `view`, `ui`, `tui`, `work`, `seed`, `surf`
  - `stage` — HDR compositor, WESL shader pipeline, globe-to-projection `geo` renderer, HUD, asset tile pyramids, and score playback layered on `engine/window` and `engine/gpu` (used by `demos` and `skywatch`)
  - `text` (`atlas-text`) — Rich text and mathematical typesetting on `engine/gpu` (used by `universe-app`)
- **`audio/`** — Modular procedural & composed audio stack (see [audio guide](audio/README.md)):
  - `dsp`, `play`, `song`, `mixer`, `fx`, `tape`, `instruments`, `pattern`, `door` (incl. `door::sfx`)
  - `score` — Composed multi-track score notation & sequencer running directly on `instruments::node`, `dsp`, and `play` (used by `demos` and `film`)
- **`physics/`** — Opt-in physics engines: `voxphys` (voxel matter & contact solver), `xpbd`, `vehicles`, `walk`
- **`shapes/`** — Procedural geometry & grammar libraries: `mesh`, `gothic`, `architecture`, `folk`
- **`world/`** — Unified procedural world crate (`plane`, `terrain`, `scatter`, `roads`, `alpine`)
- **`games/`** — `antarctica`, `cathedra`, `eyrie` (+ `crates/aviary`), `fjell`, `fractal-surf` (+ `crates/world_*`), `gunfight` (+ `crates/{sim,draw,sound,arena}`), `hard-reset`, `wingwild`
- **`apps/`** — `skywatch` (+ `skyfeeds`), `universe` (`universe-app` + scientific domain crates + `xtask`), `breakcore-a`, `night-radio`, `wardrobe`, `substrate-lab`, `desk`
- **`demos/`** — Unified `demos` launcher and 11 real-data demoscene crates (`abyss`, `deeptime`, `ephemeris`, `inside`, `live`, `mapdemo`, `metropolis`, `signal`, `voyagers`, `watershed`, `weather`) plus `journey`
- **`film/`** — Scripted real-time procedural film engine (`film` + `borrego-world` + `film/movies/*.film`)
- **`tools/rules/`** — Workspace convention & safety checks (`cargo test -p rules`)

## Verification

```sh
cargo test -p rules
GAMETA_MUTE=1 cargo test --workspace --lib
```

## Licence & third-party notices

Source code is dual-licensed under **MIT OR Apache-2.0** (`LICENSE-MIT`, `LICENSE-APACHE`).
Bundled assets, third-party DSP attributions, and external scientific / live data feeds remain under their own licences (several public APIs and textbook corpora are **non-commercial only**). See [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) and each application's `README.md`.
