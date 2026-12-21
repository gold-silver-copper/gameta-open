// node games/gunfight/fps/night/test.js — checks the ported rules and the sim, no browser.
'use strict';
const N = require('./core.js'), fs = require('fs'), path = require('path');
let fails = 0; const ok = (c, m) => { console.log((c ? 'ok   ' : 'FAIL ') + m); if (!c) fails++; };
const near = (a, b, e) => Math.abs(a - b) <= (e || 1e-6);
// 1. Numbers still match the Gunfight data they were ported from.
const ron = (f) => fs.readFileSync(path.join(__dirname, '../../assets/data', f), 'utf8');
const num = (src, key) => { const m = src.match(new RegExp(key + ':\\s*(-?[0-9.]+)')); return m ? +m[1] : NaN; };
const senses = ron('senses.ron');
for (const [k, v] of [['near_m', N.DATA.sight.near_m], ['half_angle_rad', N.DATA.sight.half_angle_rad], ['footfall_walk_db', N.DATA.hearing.footfall_walk_db], ['walk_mps', N.DATA.hearing.walk_mps], ['report_db_kj', N.DATA.hearing.report_db_kj], ['absorption_db_m', N.DATA.hearing.absorption_db_m], ['noise_db', N.DATA.hearing.noise_db], ['callout_db', N.DATA.hearing.callout_db], ['reach_m', N.DATA.sight.reach_m], ['power', N.DATA.sight.power]])
  ok(near(num(senses, k), v), `senses.ron ${k} = ${v}`);
ok(/enemy\.guard".*shaken_s: 2\.5, aim: 1\.1, refire_s: 0\.6/.test(ron('archetypes.ron')), 'archetypes.ron enemy.guard shaken/aim/refire');
ok(/"9x19": \(damage: 22\.0/.test(ron('people.ron')) && /Head: \(damage: 2\.5/.test(ron('people.ron')), 'people.ron 9x19 damage and head zone');
// 2. Formulas as in crates/sim/src/hearing/mod.rs and sight/mod.rs.
ok(near(N.footfallDb(1.4), 45) && near(N.footfallDb(14), 65), 'footfall_db: 45 dB at walk, +20 dB per tenfold');
ok(near(N.releasedDb(1000), 164.4), 'released_db: 1 kJ = 164.4 dB');
ok(near(N.sightReach(1), 170) && N.sightReach(0.0006) < 1, 'LightNeed::reach: day 170 m, moonlight under 1 m');
ok(N.received(N.makeWorld(1), 60, 5, 10.5, 15, 10.5) > N.received(N.makeWorld(1), 60, 5, 8.5, 5, 10.5) - 100, 'level() runs');
// 3. Map: start reaches the vault door, the ledger (once open) and every cash bundle.
const W = N.makeWorld(7); N.bakeLight(W);
ok(N.pathTo(W, 1.6, 20.5, 23.5, 8.5).length > 0, 'start -> vault door reachable');
W.grid[W.vaultDoor.cy * N.MW + W.vaultDoor.cx] = 0;
ok(N.pathTo(W, 1.6, 20.5, 23.5, 5.2).length > 0, 'open vault -> ledger reachable');
ok(N.CASH.every(([x, y]) => N.pathTo(W, 1.6, 20.5, x, y).length > 0), 'all cash reachable');
// 4. Light and sound make stealth: dark start, lamps reveal, walls muffle, doorways carry.
ok(N.sightReach(N.lightOn(W, 1.6, 20.5)) < 2.5, 'start is dark (seen from < 2.5 m)');
ok(N.sightReach(N.lightOn(W, 4.5, 10.5)) > 6, 'under a hall lamp you are seen from > 6 m');
const walk = N.footfallDb(3), sealed = N.received(W, walk, 3.5, 15.5, 3.5, 10.5), door = N.received(W, walk, 5.5, 13.5, 5.5, 10.5);
ok(sealed < 30, `a walk through the blockwall is not heard (${sealed.toFixed(1)} dB)`);
ok(door > 30, `a walk through the doorway is heard (${door.toFixed(1)} dB)`);
ok(N.received(W, N.footfallDb(1.2), 0, 0, 4.5, 0) < 30, 'crouch-walking is not heard from 4.5 m');
// 5. Behaviour: a guard notices a lit walker; a dark crouched one goes unseen; a coin lures.
{ const A = N.makeWorld(3); const g = A.guards[0]; A.guards.slice(1).forEach((o) => { o.ko = true; o.found = true; });
  g.x = 3.5; g.y = 10.5; g.a = 0; g.route = [[3.5, 10.5, 99]]; A.player.x = 9; A.player.y = 10.5;
  for (let i = 0; i < 120; i++) N.step(A, { fwd: true, dmx: i ? 0 : Math.PI }, 1 / 30);
  ok(g.state === 'hunt' || g.aware > 0.5, `lit walker in the hall is noticed (${g.state}, ${g.aware.toFixed(2)})`); }
{ const A = N.makeWorld(3); const g = A.guards[2]; A.guards.forEach((o) => { if (o !== g) { o.ko = true; o.found = true; } });
  A.circuits.south.on = false; A.lightDirty = true; g.x = 10.5; g.y = 20.5; g.a = Math.PI; g.route = [[10.5, 20.5, 99]];
  A.player.crouch = true; A.player.x = 5; A.player.y = 20.5;
  for (let i = 0; i < 90; i++) N.step(A, {}, 1 / 30);
  ok(g.state === 'patrol' && g.aware < 0.3, `crouched still in the dark 5.5 m away is unseen (${g.state}, ${g.aware.toFixed(2)})`);
  A.player.a = 0; A.player.pitch = 0;
  N.step(A, { throw: true }, 1 / 30); for (let i = 0; i < 40; i++) N.step(A, {}, 1 / 30);
  ok(['suspicious', 'investigate'].includes(g.state), `a thrown coin draws him (${g.state})`); }
// 6. Win and lose are reachable; same seed, same run.
{ const A = N.makeWorld(5); A.player.ledger = true; N.step(A, {}, 1 / 60); ok(A.state === 'won', 'ledger at the van wins'); }
{ const A = N.makeWorld(5); A.player.hp = 1; const g = A.guards[0]; g.state = 'hunt'; g.x = 4; g.y = 20.5; g.refire = 0; g.route = [[4, 20.5, 99]];
  A.circuits.south.on = true; for (let i = 0; i < 600 && A.state === 'play'; i++) N.step(A, {}, 1 / 30); ok(A.state === 'lost', 'a hunting guard can kill you'); }
{ const run = () => { const A = N.makeWorld(11); for (let i = 0; i < 1800; i++) N.step(A, { fwd: (i % 300) < 150, dmx: 0.004, use: i % 97 === 0, throw: i % 401 === 0 }, 1 / 60); return JSON.stringify(A.guards.map((g) => [g.x, g.y, g.state])) + A.state; };
  ok(run() === run(), 'same seed gives the same run'); }
console.log(fails ? `${fails} FAILED` : 'all passed'); process.exit(fails ? 1 : 0);
