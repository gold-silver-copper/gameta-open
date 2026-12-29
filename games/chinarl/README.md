# ChinaRL

A roguelike in which every tile, creature and drop of rain is the Chinese character for it. Working title; the rules so far are walking, fighting and a tiger.

```sh
cargo run --release -p chinarl            # play: arrows or WASD, Space waits, Tab the next art direction
cargo run --release -p chinarl -- neon    # start in one
cargo run --release -p chinarl -- --film out            # the same walk filmed in every look (needs ffmpeg)
cargo run --release -p chinarl -- --shots out 2,8,14 ink
```

- `lexicon.rs`: every word: Chinese, pinyin, English.
- `say.rs`: sentences in both languages made from one meaning, the parts that carry it marked alike in both.
- `world.rs`, `story.rs`: the land and its turns; the walk the looks are filmed on.
- `glyphs.rs`: parley lays text out, swash draws it, into an atlas of coverage and edge distance.
- `scene.rs`, `render.rs`, `base.wgsl`: one moment as tiles and quads, and the passes that draw it.
- `look/`: the art directions, each a typeface, colours (`NAME.rs`) and a shader (`NAME.wgsl`).

A new character needs `fonts/subset.sh` run again; a test names any that a typeface lacks.
