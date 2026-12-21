// node games/gunfight/fps/road/test.js : rules and map checks (no browser).
const S = require('./sim.js'); const assert = require('assert'); let n = 0;
for (const t of Object.keys(S.THEMES)) for (let seed = 1; seed <= 40; seed++) for (const day of [1, 5, 10]) {
  const m = S.genMap(t, seed * 7919, day, 2); assert(S.reachable(m), t + ' ' + seed + ' unreachable');
  assert(m.spawns.length >= 1 && m.spawns.length <= 16, 'hostiles within most_hostiles'); for (const s of m.spawns) assert(S.pointFree(m, s.x, s.z), 'spawn in a wall');
  assert(m.crates.length >= 3); n++; }
// same seed, same map (determinism), different seed differs
const a = S.genMap('open', 99, 3, 1), b = S.genMap('open', 99, 3, 1), c = S.genMap('open', 100, 3, 1);
assert.deepStrictEqual(JSON.stringify(a), JSON.stringify(b)); assert.notStrictEqual(JSON.stringify(a), JSON.stringify(c));
// wounds: 34 hp torso hit bleeds 0.51 hp/s [people.ron]; cap 2.5; dressing stops worst; tourniquet stops limb
const body = S.newBody(100); S.hurt(body, 'Torso', 34, 'L'); assert(Math.abs(S.bleedRate(body) - 0.51) < 1e-6);
S.hurt(body, 'Head', 200, 'L'); assert(body.wounds[1].bleed === 2.5);
S.hurt(body, 'Leg', 40, 'R'); S.tourniquet(body); assert(body.tq.LegR); const r0 = S.bleedRate(body); assert(Math.abs(r0 - 3.01) < 1e-6);
S.dress(body); assert.strictEqual(body.wounds[1].state, 'dressed'); assert(Math.abs(S.bleedRate(body) - 0.51) < 1e-6);
// NPCs below down_hp bleed at least 0.6 hp/s; the player does not
const npc = S.newBody(15), pl = S.newBody(15); S.tick(npc, 1, true); S.tick(pl, 1, false); assert(npc.hp === 14.4 && pl.hp === 15);
// night: open wounds cost, tourniquet ruins the limb, food heals, hunger hurts
const nb = S.newBody(80); S.hurt(nb, 'Arm', 40, 'L'); S.tourniquet(nb); const inv = { food: 1 }; S.night(nb, inv, 1);
assert(nb.crippled.ArmL && inv.food === 0); const nb2 = S.newBody(50); S.night(nb2, { food: 0 }, 1); assert(nb2.hp === 40);
// routes: two choices until day 10, the Line on day 10
assert(S.routeOptions(3, 5, 'open').length === 2 && S.routeOptions(3, 5, 'open').every(o => o.theme !== 'open')); assert(S.routeOptions(10, 5).length === 1);
console.log('ok', n, 'maps checked');
