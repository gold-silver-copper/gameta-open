# Ten Days Out — a Gunfight FPS (road / extraction)

Open `index.html` directly (file:// works; no dependencies, no network). Firefox or Chromium desktop.
One life, ten maps east to the Line. Wounds, ammo, food and kit carry from day to day; dying ends the run.

## Controls
WASD move · mouse look (click the view for pointer lock) · LMB fire · RMB aim down sights · Shift sprint (12 s of wind) ·
C crouch toggle (creep, harder to see/hear) · Space hop/climb onto low walls, hay, wrecks · R reload · 1/2 weapon ·
hold E search crate/bag/body, swap weapon, or end the day at the flare by the road sign · F push kick (staggers, bursts crates loudly) ·
B pressure dressing (1 s) · T tourniquet (4 s) · G tourniquet off · H medkit · Esc pause (resume / abandon / lobby link to `../index.html`).

## The loop
Each night you pay food (direct road 1 tin, detour 2) or lose 10 hp; any wound still open bleeds you through the night;
a tourniquet left on overnight ruins that limb permanently (slower or shakier). Choose each morning between a direct,
dangerous route with better loot and a quiet detour that costs food. Gunshots carry 55–75 m and bring everyone who hears;
searching makes noise too. Sneaking past is often the right call.

## Ported from Gunfight (games/gunfight)
- `assets/data/people.ron`: zone damage/bleed multipliers, hp 100, down_hp 20 (player crawls, NPCs fall and bleed ≥0.6 hp/s),
  wound cap 2.5 hp/s, player_takes 0.7, creep/walk/run 1.3/3/6 m/s, accel 0.1 s, sprint 12 s / wind 20 s, flinch, sway,
  recoil spring (stiffness 720, damping 0.8), push kick timings, crouch 0.38 m.
- `crates/sim/src/body/health.rs` `Health::bleed_hp_s`, `worst`, `crawling`, `lame` (leg severity ≥0.7: no sprint/hop).
- `crates/sim/src/body/injury.rs` `Injury::hit` (limb severity = damage/24) and `Injury::night` recovery 0.05/0.1/0.3 by care
  (untreated/stable/treated) — in `game.js` `wound()` / `extract()`.
- `crates/sim/src/body/walk.rs` `sway`/`sway_amp`/`hurt_share`/`weapon_heft`: two-sine wander, hurt and wind terms, crawl tremor,
  arm impairment — `game.js` `swayAmp`/`swayVec`.
- `crates/sim/src/items/ops.rs` `pace`: pace × sqrt(78 / (78 + load kg)).
- `assets/data/minds.ron` notice_s 0.75, alert_notice_s 0.35, acquire_s 0.5 (scaled here by distance/stance).
- `assets/data/items/weapons.ron` names, cartridges, masses, fire intervals; `items/medical.ron` use times.
- `assets/data/gunfight.ron` themes (open/roadblock counts), the 4 m concrete blind 1.5 m east of the start, "laid again if
  not reachable"; `crates/sim/src/campaign` (DAYS = 10, "Ten days out") inspired the journey.
Differences: no ballistic penetration model (flat per-weapon damage, hedges/reeds pass rounds at ×0.7), 5 zones not 7,
simple wound list instead of per-part trauma, hand-written AI states instead of `bots/think.rs`, own box renderer (`render.js`).

## Test
`node test.js` — 960 generated maps reachable with valid spawns, seed determinism, bleed numbers from people.ron, dressing/
tourniquet/night rules, route offers. GUI must be checked by hand (title → route → map → extract/death → restart).
