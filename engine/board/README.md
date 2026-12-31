# board

The kit for strategy games played on the Earth. A game writes its rules, its layers and its screens; this has the rest:
a window with a globe or a map to drag, zoom and draw on, an Earth that needs no download, readable text and widgets,
layers for who holds what, and proof that choices matter.

```rust
impl board::Board for MyGame {
    type Act = Act;                                   // what buttons mean
    fn layers(&mut self, map: &mut Map) -> Result<(), String> { map.points("ships", 40); Ok(()) }
    fn event(&mut self, e: Event<Act>, cx: &mut Cx) {} // presses, clicks at (lat, lon), strokes, keys
    fn tick(&mut self, cx: &mut Cx) {}                 // the simulation, at a fixed rate
    fn draw(&mut self, ui: &mut Ui<Act>, now: &Now) {} // names on the map, then panels
}
board::run(Setup::new("mygame", "My Game"), &launch, || Ok(MyGame::new()))
```

- `examples/board.rs` shows all of it; `--shots DIR` plays its tour and saves pictures, `--bench` times it.
- `board::earth` may be used by a simulation with no window: `is_land`, `cover`, `elevation`, `country_at`,
  `distance_km`, `bearing` and `travel` give the same bits on every machine.
- `Style` is the ground's whole look (`NIGHT`, `PAPER`, `CLAY`, `LIVING`), `Theme` the panels'.
- Colours: `Style`, `Theme` and `Paint` take `0xRRGGBB`; layers take `board::shown(0xRRGGBB, alpha)`.
- Lay a screen out in units: a window is 900 units high (more when it is narrow) however many pixels it has.
- `Board::draw` also runs with no GPU, so `Play` tests a game's screens by clicking `#Labels` on them.
- `board::evidence` plays plans against each other on the same seeds and probes single choices.

## The Earth

`data/convert.py` makes `data/earth.bin` (Natural Earth 1:50m: land, lakes, rivers, countries; public domain) and
`data/elevation.png` (Terrarium heights, 4096 x 2048; see THIRD_PARTY_NOTICES.md). The countries are today's, as Natural
Earth draws them, which is its view of disputed borders and not a historical map. Heights are kept to about 2 %, one cell
is about 10 km, and coasts are true to about 2 km.
