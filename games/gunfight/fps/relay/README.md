# RELAY — Gunfight, first person

Ridiculously fast parkour gunplay. You start with a Wren 9 Compact and one
spare magazine. Your ammo is in their hands: every hostile you drop throws
up the gun they held, with whatever was left in it, and carries their spare
feeds. Steal it, strip it, throw it, keep moving. Five waves; clear them all.

Open `index.html` directly (file:// in Firefox). No dependencies; own WebGL
renderer, synthesized audio. `../index.html` is the lobby.

## Controls
WASD move · mouse look · Space jump / wall-jump / one air jump · Shift or C
slide (from >6.5 m/s) · LMB fire (unarmed: punch) · RMB scope (DMR / bolt) ·
E take a gun (in reach 4 m while airborne; mid-air = RELAY) · G strip a gun's
feed and the fallen's spares into your pouch · Q throw your gun · F melee ·
R reload · B fire mode · Esc pause · Enter/click restart after a run.

## Rules that matter
- Feeds differ. Box (closed bolt): round + magazine, empty gun needs an
  emergency swap (slower, old mag drops on the floor — walk over to
  re-pocket). Belt (Condor): feed cover open during reload, cannot fire.
  Tube (Grouse) and bolt (Osprey): racked by hand after each shot; loaded
  one loose round at a time, interruptible by firing. Revolver (Magpie):
  spent cases stay until ejected; ejection returns live rounds to the pouch.
- Magazine families are Gunfight's: Swift 9 takes Skylark mags, the two Maples
  share, the Wren takes only its own. Stripping a Vireo won't feed a Wren.
- Momentum: speed over 8 m/s raises damage (tempo up to x1.5); hostiles aim
  at where you were 0.25 s ago; slide or drop-kick into someone at speed hits
  for 20 + 3·speed; a thrown gun hits for ½·mass·v²/14 (an LMG thrown at a
  sprint kills). Gun mass slows your top speed.
- Chain: kills within 3 s chain. Catching a gun while airborne (or one still
  in the air) is a RELAY: instantly ready, and at chain x2+ its feed is
  topped up.
- Heavies wear a plate (body hits x0.55). Headshots x2.

## Provenance (read from games/gunfight)
- `crates/sim/src/content/ballistics.rs` `Ballistics::muzzle_velocity`
  (v = sqrt(2·E·eff/m), eff = max·(1−e^(−L/scale))) with ballistics.ron's
  0.35 / 0.15, called as `weapon/mod.rs` `muzzle_velocity` (propellant split per
  pellet). The test checks 922 / 948 m/s, the calibration ballistics.ron states.
- `weapon/mod.rs` `fire` + `feed`: chambered round leaves, next fed from the
  magazine unless `Action::by_hand` (`content/items.rs`: PumpTube,
  BoltInternal), which need a rack (`queue_rack`). Recoil = projectile
  momentum / gun mass (gas term omitted) drives view kick.
- `tasks/mod.rs` `reload`: mag out (into palm, or dropped free when
  emergency), fresh from pouch, old put away, seat, bolt if chamber was empty.
  RELAY uses "emergency" = chamber empty.
- `brawl.rs` (toss / swing tests: a thrown gun keeps its magazine, swap is
  immediate after) → throw & pick up.
- weapons.ron: names, class, action, fire modes, cartridge, capacity, mass,
  colours/descriptions (belt cover, pump, cylinder, Swift/Skylark sharing).
  magazines.ron: families and capacities. ammunition.ron: propellant_j,
  pellets. archetypes.ron: pace (1.4/3/5.5 m/s), refire_s, aim, shaken_s,
  flank_bias, holds_position (marksman). kits.ron: gun class weights.
- Differences / estimates: 9x19 and 7.62x51 propellant, bullet masses, rates
  of fire, reload/rack times, barrel lengths where weapons.ron's value is a
  base for an attachment, damage = 18·sqrt(E/pellet/100) (Gunfight models
  wounds, not HP), hitscan rounds (Gunfight flies rounds with drag and
  penetration), no cover/hearing AI (Gunfight `bots/think.rs`), rifleman /
  marksman / heavy kit weights. Movement is original (Gunfight is top-down).

## Test
`node test.js` — ballistics calibration, feed rules (pump, belt cover,
families, emergency reload, revolver), mass speed, slide, wallrun, mantle.
GUI not tested by the author.
