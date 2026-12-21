# Hearth · The ridge

A short, native first-person exploration game on Gameta. Get a light into the loft before nightfall. There is no timer that ends the run.

```sh
cargo run --release -p hearth
```

Start facing north. Mira is in the house. The open-front workshop is east (right), beyond the vegetable beds. Take the signal lamp from its workbench, return to the house and climb the right flight. Cross the loft back to the front of the house and set the light above the door. The other flight leads down to the cellar.

- WASD and mouse to walk and look, Shift to run, Esc to exit, H for help.
- E opens/closes the door, talks, takes the lamp or sets the signal. J changes the coat. F toggles a torch, L the house lamps, T advances six hours.
- 1 draws or stows the rifle, left click fires, R reloads. Try cutting both front porch posts, shooting separate holes in the plaster, or breaking a pane. Mira takes cover when she hears shots.
- F5 saves property edits, coat, lamps and signal progress to `hearth.save` in the working directory. F9 reapplies them to a fresh property and returns you to the road. This is not a full character or clock save.

## Construction

`src/house.rs` constructs the property in metres. Walking, shooting, scene generation and the sun shadow map consume the surviving solids. A subtraction peels at most six rectangular slabs off a damaged block. No global voxel resolution is involved. Two porch posts demonstrate loss of support, not general structural dynamics. The landscape, roof tiles, foliage and fence are visual geometry, not destructible assemblies.

`src/scene.rs` poses Mira and the player using Gunfight's rig, converting Z-up to Y-up at the boundary. Local cuboids define garments and the weapon. No simulated injury or Gunfight inventory is wired in. `src/sound.rs` synthesizes the rain, footfalls, shots and answering bell. Gunfight supplies the sheltered rain curve. The shader handles sun shadows, lanterns, rain and fog; local lights do not have shadow maps.

Run `hearth --script 800x450 --preview` in a scratch directory to play the included input sequence and write PNGs. Omit `--preview` to send Gameta window commands over stdin.
