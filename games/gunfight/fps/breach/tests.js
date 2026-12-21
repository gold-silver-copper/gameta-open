/* BREACH core checks: `node tests.js` or open test.html. */
(function () {
const B = typeof window === 'undefined' ? require('./core.js') : window.BREACH;
const out = []; let fails = 0;
const ok = (c, m) => { out.push((c ? 'PASS ' : 'FAIL ') + m); if (!c) fails++; };
const R = B.ROUNDS, Mt = B.MATS;
const thru = (r, m, t) => B.through(r.E, Mt[m].rho, Mt[m].S, t, r);
ok(thru(R.r556, 1, 0.018) > 1400, '5.56 keeps most energy through 18 mm plywood');
ok(thru(R.r556, 3, 0.2) === 0, '5.56 stops in 0.2 m concrete');
const blk = thru(R.r556, 2, 0.1); ok(blk > 30 && blk < 700, '5.56 exits 0.1 m block weakened (' + blk.toFixed(0) + ' J)');
ok(thru(R.r9, 2, 0.1) === 0, '9mm pistol stops in block');
ok(thru(R.slug, 2, 0.1) > thru(R.buck, 2, 0.1), 'slug outpunches a buck pellet through block');
ok(B.airLoss(1700, R.r556, 50) < 1700 && B.airLoss(1700, R.r556, 50) > 1400, 'air drag bleeds a little over 50 m');
const a = B.genMap(1234), b = B.genMap(1234), c = B.genMap(999);
ok(a.W.sl.length === b.W.sl.length && a.W.sl.every((v, i) => v === b.W.sl[i]) && a.spawns.length === b.spawns.length, 'same seed, same kill house');
ok(c.W.sl.length !== a.W.sl.length || c.W.sl.some((v, i) => v !== a.W.sl[i]), 'different seed, different house');
for (const s of [1, 2, 3, 42, 777, 31337]) {
  const G = B.newGame(s, 0), n = G.enemies.length;
  ok(n >= 6 && n <= 16, `seed ${s}: ${n} hostiles in (6, 16)`);
  ok(G.enemies.every(e => G.fd[G.W.at(e.x, e.y)] >= 0 || [[.3,0],[-.3,0],[0,.3],[0,-.3]].some(([u, v]) => G.fd[G.W.at(e.x + u, e.y + v)] >= 0)), `seed ${s}: every hostile reachable from the start through doors`);
}
// wallbang: dummy behind plywood vs behind concrete
function lab(m, t) {
  const G = B.newGame(5, 0); const W = G.W;
  W.sl.fill(0); W.door.fill(-1); G.enemies.forEach(e => e.dead = true);
  const P = G.p; P.x = 10; P.y = 10; P.yaw = 0;
  for (let cy = 30; cy < 50; cy++) W.put(48, cy, m, t);
  const e = G.enemies[0]; e.dead = false; e.x = 14; e.y = 10.1; e.hp = 100; G.state = 'play';
  B.trace(G, 10, 10, 1.3, 1, 0, 0, R.r556, P); return { G, e };
}
let L = lab(B.M.plywood, 0.018); ok(L.e.hp < 100, 'rifle round through plywood wounds the hostile behind it');
L = lab(B.M.concrete, 0.2); ok(L.e.hp === 100, 'concrete shields the hostile');
L = lab(B.M.plywood, 0.018); const W = L.G.W, i = W.idx(48, 40);
for (let k = 0; k < 10; k++) B.damageSlab(L.G, i, 1, 100, 1, 0);
ok(!(W.sl[i] >> 1 & 1), 'enough energy breaks a plywood slab out');
ok(L.G.parts.length > 0, 'breaking spawns debris');
// kick: find a hinged door, stand before it, kick
let kicked = false;
for (const s of [1, 2, 3, 4, 5, 6, 7, 8]) {
  const G = B.newGame(s, 0), d = G.W.doors.find(d => d.type === 'Hinged'); if (!d) continue;
  const i0 = d.cells[0], vert = G.W.door[i0 + G.W.w] === d.id;
  G.p.x = d.x - (vert ? 0.6 : 0); G.p.y = d.y - (vert ? 0 : 0.6); G.p.yaw = vert ? 0 : Math.PI / 2;
  B.kick(G); kicked = d.broken && d.cells.every(j => G.W.sl[j] === 0); break;
}
ok(kicked, 'a kick takes a hinged door off');
L = lab(B.M.concrete, 0.2); ok(!B.canPenetrate(L.G, R.r9, 10, 10, 1.3, 14, 10, 1.3), 'can_penetrate: pistol cannot suppress through concrete');
L = lab(B.M.plywood, 0.018); ok(B.canPenetrate(L.G, R.r9, 10, 10, 1.3, 14, 10, 1.3), 'can_penetrate: pistol can suppress through plywood');
// a headless minute of play does not throw and stays finite
const G = B.newGame(77, 1); G.keys.KeyW = true; G.mouse = true; let threw = null;
try { for (let k = 0; k < 3600; k++) { G.p.yaw += 0.003; B.step(G, 1 / 60); G.events.length = 0; } } catch (e) { threw = e; }
ok(!threw, 'a simulated minute runs' + (threw ? ': ' + threw.stack : '')); ok(Number.isFinite(G.p.x) && Number.isFinite(G.p.hp), 'player state finite');
out.push(fails ? fails + ' FAILED' : 'ALL PASS');
if (typeof window === 'undefined') { console.log(out.join('\n')); process.exit(fails ? 1 : 0); }
else document.getElementById('out').textContent = out.join('\n');
})();
