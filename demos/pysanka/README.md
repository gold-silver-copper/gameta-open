# PYSANKA · Wax and dye

An original 3:12 study of Carpatho-Rusyn egg writing. A spring song, a
brass *kistka* and a white shell. No images, samples or downloads.

```sh
cargo run --release -p pysanka
cargo run --release -p pysanka -- --shots shots 29,69,89,134,169,178 --size 1280x800
cargo run --release -p pysanka -- --wav spring.wav
```

Space pauses the film. Left and right skip scenes. **E** enters the
workbench: drag to orbit, wheel to zoom, Space to hold or resume rotation,
**1–4** to choose Lemko drops, Boyko diamonds, Hutsul wedges or a
Berehynya-inspired solar cross. **B** cycles raw shell, four baths and
unwaxed enamel; **M** switches the wax overlay independently. **R** replays.
These are stylised studies, not reproductions of particular historical eggs.

| Time | Scene | Process |
| --- | --- | --- |
| 0:00 | The white shell · Podil | Divide each hemisphere into five sectors; join each triangle's edge midpoints by great-circle arcs, giving 40 triangles. |
| 0:36 | Rozha | Fold each flower into a dihedral sector, pull drops with the pin, add fir sprigs and an endless wave. |
| 1:12 | Dye baths | Saffron, madder, pine and walnut, four bars apiece. |
| 2:00 | Sorokoklyn | Seven pysanky orbit in candlelight. |
| 2:36 | Melting the wax | A flame uncovers the colours underneath. |

The shader marches orthographic rays through a stretched, tapered sphere.
It evaluates the ornament on the underlying sphere before shading the shell.
Each stroke records **when** it was sealed, not what colour to paint. At
bath `b` a region sealed after bath `k` holds dye `min(b, k)`; where strokes
overlap, earlier wax wins. That makes every frame seekable, even mid-dip.

The music is an original call and response inspired by *vesnianky*, not a
transcription. At 80 BPM, 64 bars carry a D Dorian raised-fourth melody into
natural minor, over open fifths. Fiddle, low strings, choir and bell trade
phrases above pluck and tapan grouped 3+3+2.

```sh
GAMETA_MUTE=1 cargo test -p pysanka -p rules
cargo clippy -p pysanka --all-targets -- -D warnings
cargo test -p pysanka smoke -- --ignored --nocapture  # headless GPU
```
