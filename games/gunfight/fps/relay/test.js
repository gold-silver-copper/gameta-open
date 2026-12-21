// node games/gunfight/fps/relay/test.js — pure-rule checks (no DOM).
require('./core.js'); const R = globalThis.RELAY; let fails = 0;
const ok = (c, m) => { if (!c) { fails++; console.log('FAIL', m); } else console.log('ok  ', m); };
const W = R.WEAPONS;
ok(Math.abs(W.maple_m4.mv - 922) < 3 && Math.abs(W.maple_c7.mv - 948) < 3, 'muzzle velocity matches ballistics.ron calibration (922 / 948 m/s)');
ok(W.grouse_pump.pellets === 9 && W.grouse_pump.dmg * 9 > W.heron_dmr.dmg, 'shotgun: nine pellets, per-pellet propellant split');
let p = R.newPouch(), g = R.makeGun('grouse_pump', 6);
ok(R.fire(g) && !R.canFire(g), 'pump must be racked between shots'); R.updateGun(g, 0.6, p); ok(R.canFire(g), 'racked after cycle time');
g = R.makeGun('condor_lmg', 3); R.addMag(p, 'belt762', 50); ok(R.startReload(g, p) && g.cover && !R.canFire(g), 'belt: will not fire with feed cover open');
for (let i = 0; i < 400 && g.reload; i++) R.updateGun(g, 0.01, p); ok(!g.cover && g.rounds === 50 && p.mags.belt762[0] === 3, 'belt swapped, old belt kept');
p = R.newPouch(); const sk = R.makeGun('skylark9', 0), sw = R.makeGun('swift9', 20); R.strip(sw, p);
ok(R.startReload(sk, p), 'Swift 9 shares Skylark magazines');
p = R.newPouch(); R.strip(R.makeGun('vireo9', 15), p); ok(!R.startReload(R.makeGun('wren9', 0), p), 'Wren takes only its own magazines');
g = R.makeGun('maple_m4', 31); R.fire(g); ok(g.chamber && g.rounds === 29, 'closed bolt feeds next round from magazine');
p = R.newPouch(); R.addMag(p, 'maple', 30); g = R.makeGun('maple_m4', 5); for (let i = 0; i < 5; i++) { R.fire(g); g.cool = 0; }
ok(!g.chamber && R.startReload(g, p) && g.reload.emergency, 'empty: emergency reload (charge needed)');
p = R.newPouch(); R.addLoose(p, '.357', 10); g = R.makeGun('magpie357', 6); R.fire(g); R.startReload(g, p);
ok(g.reload.phase === 'eject', 'revolver: spent cases stay until ejected'); for (let i = 0; i < 400 && g.reload; i++) R.updateGun(g, 0.01, p);
ok(g.rounds === 6 && g.spent === 0 && p.loose['.357'] === 9, 'revolver: live rounds return to pouch, reloaded one at a time');
ok(R.maxSpeed(W.condor_lmg.mass) < R.maxSpeed(W.wren9.mass) * 0.8, 'heavy guns slow you (mass_kg)');
// movement
const floor = [[-100, -1, -100, 100, 0, 100]], wall = [[-100, -1, -100, 100, 0, 100], [1, 0, -100, 2, 20, 100]];
function run(world, P, inp, s) { for (let i = 0; i < s * 120; i++) R.stepPlayer(P, Object.assign({}, inp), world, 1 / 120, 1); return P; }
let A = run(floor, R.newPlayer(0, 0, 0), { f: 1, s: 0 }, 2); const v0 = Math.hypot(A.vel[0], A.vel[2]);
ok(v0 > 8 && v0 < 10, 'ground run reaches ~max speed ' + v0.toFixed(2));
let Bp = R.newPlayer(0, 0, 0); Bp.vel = [0, 0, -12]; Bp.onGround = true; run(floor, Bp, { f: 0, s: 0, crouch: true }, 0.5);
let Cp = R.newPlayer(0, 0, 0); Cp.vel = [0, 0, -12]; Cp.onGround = true; run(floor, Cp, { f: 0, s: 0 }, 0.5);
ok(Math.hypot(Bp.vel[0], Bp.vel[2]) > Math.hypot(Cp.vel[0], Cp.vel[2]) + 4, 'slide keeps momentum');
let Dp = R.newPlayer(0.6, 5, 0); Dp.vel = [0, 0, -9]; run(wall, Dp, { f: 1, s: 0 }, 0.5);
let Ep = R.newPlayer(0.6, 5, 0); Ep.vel = [0, 0, -9]; run(floor, Ep, { f: 1, s: 0 }, 0.5);
ok(Dp.pos[1] > Ep.pos[1] + 1, 'wallrun holds you up (' + Dp.pos[1].toFixed(2) + ' vs ' + Ep.pos[1].toFixed(2) + ')');
const step = [[-100, -1, -100, 100, 0, 100], [-5, 0, -40, 5, 1.2, -2]]; let Fp = run(step, R.newPlayer(0, 0, 0), { f: 1, s: 0 }, 1);
ok(Fp.pos[1] > 1.1, 'mantle onto 1.2 m ledge');
console.log(fails ? fails + ' FAILED' : 'all passed'); process.exit(fails ? 1 : 0);
