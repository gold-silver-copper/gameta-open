# ww2demo

WORLD WAR II, a demoscene production. Its scenes are gameta's games ripped open and driven by a scripted
camera: eyrie's skies, fjell's mountains, nightline's city, cathedra's stone, borrego's desert and
fractal-surf's worlds, with interludes from one shader. The score is written by hand on gameta's
instruments (strings, horn, brass, choir, organ pedal, timpani, a storm kit, bells), 72 bpm in D minor, every
scene a whole number of bars.

    stage/   the Scene every ripped renderer implements, the precalc, newsreel grade, letterbox, captions
    demo/    the running order, the score, the shader interludes
    games/*  the games, each now a library of scenes with an examples/preview.rs

    cargo run --release -p ww2demo                 # the show
    cargo run --release -p ww2demo -- --from 3     # from the fourth scene
    cargo run --release -p eyrie --example preview # one game's scenes

Left/right skip scenes (the score keeps its own time), F hides captions, Escape quits.
