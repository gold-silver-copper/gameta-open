// Ten Days Out: the first-person road. Input, bodies, minds, sound, HUD, flow.
(function () {
'use strict';
const P = SIM.PEOPLE, W = SIM.WEAPONS, M4 = R.M4;
const cv = document.getElementById('gl'), hud = document.getElementById('hud'), hx = hud.getContext('2d'), ov = document.getElementById('ov');
const gfx = new R.Renderer(cv); const dyn = new R.Mesh(8192), vm = new R.Mesh(2048);
const clamp = function (v, a, b) { return v < a ? a : v > b ? b : v; };
const BODY_KG = 78; // [people.ron ragdoll.body_kg], pace() in crates/sim/src/items/ops.rs
const NOTICE_S = 0.75, ALERT_NOTICE_S = 0.35, ACQUIRE_S = 0.5; // [minds.ron]
let S = null, M = null, me = null, foes = [], fx = [], tracers = [], noises = [], msgs = [], paused = false, phase = 'title', keys = {}, mouse = { l: false, r: false, fresh: false };
let mdx = 0, mdy = 0, clock = 0, shake = 0, hurtFlash = 0;
// ---------------- sound (WebAudio, synthesised) ----------------
let AC = null, master = null, noiseBuf = null, windG = null;
function audio() { if (AC) return; try { AC = new (window.AudioContext || window.webkitAudioContext)(); } catch (e) { return; }
  master = AC.createGain(); master.gain.value = 0.6; master.connect(AC.destination);
  noiseBuf = AC.createBuffer(1, AC.sampleRate * 2, AC.sampleRate); const d = noiseBuf.getChannelData(0); for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
  const s = AC.createBufferSource(); s.buffer = noiseBuf; s.loop = true; const f = AC.createBiquadFilter(); f.type = 'lowpass'; f.frequency.value = 380; windG = AC.createGain(); windG.gain.value = 0.05; s.connect(f); f.connect(windG); windG.connect(master); s.start(); }
function noise(vol, freq, dur, type) { if (!AC || vol < 0.005) return; const t = AC.currentTime; const s = AC.createBufferSource(); s.buffer = noiseBuf; const f = AC.createBiquadFilter(); f.type = type || 'lowpass'; f.frequency.value = freq;
  const g = AC.createGain(); g.gain.setValueAtTime(vol, t); g.gain.exponentialRampToValueAtTime(0.0008, t + dur); s.connect(f); f.connect(g); g.connect(master); s.start(t, Math.random(), dur + 0.05); }
function tone(fq, dur, vol, type, to) { if (!AC) return; const t = AC.currentTime; const o = AC.createOscillator(); o.type = type || 'sine'; o.frequency.setValueAtTime(fq, t); if (to) o.frequency.exponentialRampToValueAtTime(to, t + dur);
  const g = AC.createGain(); g.gain.setValueAtTime(vol, t); g.gain.exponentialRampToValueAtTime(0.0008, t + dur); o.connect(g); g.connect(master); o.start(t); o.stop(t + dur + 0.02); }
function shotSound(w, dist) { const v = clamp(1.1 / (1 + dist / 10), 0.04, 1); const big = w.cal === '7.62x51' || w.cal === '12ga' ? 1.3 : w.handgun ? 1.1 : 1;
  noise(v * big, dist > 25 ? 900 : 3200, 0.22 + dist * 0.004); tone(110 * (w.handgun ? 1.2 : 1), 0.18, v * 0.7, 'sine', 35); }
// ---------------- run state ----------------
function newRun(seed) {
  const body = SIM.newBody(P.health.hp); body.sev = {};
  S = { seed: seed, day: 1, last: null, body: body, inv: { weps: [{ id: 'magpie', mag: 6 }, null], ammo: { '.357': 12 }, dressing: 2, tq: 1, medkit: 0, food: 3 }, kills: 0, searched: 0, dist: 0, log: [] };
}
function say(t) { msgs.push({ t: t, at: clock }); if (msgs.length > 5) msgs.shift(); }
function load() { let kg = 0; for (const w of S.inv.weps) if (w) kg += W[w.id].mass; for (const c in S.inv.ammo) kg += S.inv.ammo[c] * 0.015; kg += S.inv.food * 0.4 + S.inv.medkit * 0.6 + (S.inv.dressing + S.inv.tq) * 0.1; return kg; }
function sevSum(prefix) { let s = 0; for (const k in S.body.sev) if (k.indexOf(prefix) === 0) s += S.body.sev[k]; return s; }
function lame() { return (S.body.sev.LegL || 0) >= 0.7 || (S.body.sev.LegR || 0) >= 0.7 || S.body.crippled.LegL || S.body.crippled.LegR; } // Health::lame
function wound(body, zone, dmg, takes) { const side = Math.random() < 0.5 ? 'L' : 'R'; const d = SIM.hurt(body, zone, dmg, side, takes);
  if (body.sev && (zone === 'Arm' || zone === 'Leg')) body.sev[zone + side] = Math.min(1, (body.sev[zone + side] || 0) + d / 24); // Injury::hit limb severity
  return d; }
// ---------------- map entry ----------------
function enter(route) {
  S.route = route; const seed = (S.seed * 1013 + S.day * 7) >>> 0;
  M = SIM.genMap(route.theme, seed, S.day, route.danger); M.route = route;
  const g = SIM.THEMES[route.theme].ground; const t = (S.day - 1) / 9;
  M.env = { fog: [0.62 - 0.12 * t, 0.66 - 0.1 * t, 0.66 - 0.04 * t], sunc: [1.0 - 0.3 * t, 0.86 - 0.2 * t, 0.66 - 0.05 * t], amb: [0.42, 0.45, 0.5], fr: [12 + 10 * (1 - t), 70 - 25 * t], sun: norm([0.4, 0.75 - 0.3 * t, 0.3]) };
  const st = new R.Mesh(30000);
  for (let x = -30; x < M.L + 30; x += 3) for (let z = -30; z < M.W + 30; z += 3) { const n = Math.sin(x * 0.37 + z * 0.91) * 0.5 + Math.sin(x * 0.11 - z * 0.23) * 0.5; const k = 0.9 + 0.1 * n; const out = x < 0 || z < 0 || x >= M.L || z >= M.W;
    st.aabb(x, -0.1, z, x + 3, 0, z + 3, [g[0] * k * (out ? 0.85 : 1), g[1] * k, g[2] * k * (out ? 0.85 : 1)]); }
  st.aabb(-30, 0, M.roadZ - 1.8, M.L + 30, 0.02, M.roadZ + 1.8, [0.30, 0.29, 0.28]);
  for (let x = 0; x < M.L; x += 4) st.aabb(x, 0.02, M.roadZ - 0.06, x + 2, 0.025, M.roadZ + 0.06, [0.75, 0.72, 0.6]);
  for (const w of M.water) st.aabb(w.x0, -0.05, w.z0, w.x1, 0.04, w.z1, [0.22, 0.30, 0.33]);
  for (const b of M.boxes) { if (b.col === SIM.COL.reed) { for (let i = 0; i < 14; i++) { const x = b.x0 + Math.random() * (b.x1 - b.x0), z = b.z0 + Math.random() * (b.z1 - b.z0); st.aabb(x - 0.05, 0, z - 0.05, x + 0.05, 1.2 + Math.random() * 0.6, z + 0.05, [0.5 + Math.random() * 0.1, 0.48, 0.28]); } st.aabb(b.x0, 0, b.z0, b.x1, 0.9, b.z1, [0.42, 0.44, 0.25]); continue; }
    st.aabb(b.x0, b.y0, b.z0, b.x1, b.y1, b.z1, b.col);
    if (b.col === SIM.COL.hedge) for (let x = b.x0; x < b.x1; x += 1.3) for (let z = b.z0; z < b.z1; z += 1.3) st.aabb(x - 0.1, b.y1 - 0.2, z - 0.1, Math.min(b.x1, x + 1.0) + 0.1, b.y1 + 0.15, Math.min(b.z1, z + 1.0) + 0.1, [0.17, 0.28, 0.12]); }
  for (const d of M.deco) { if (d.kind === 'canopy') { for (let i = 0; i < 3; i++) { const s = d.s * (1 - i * 0.25); st.box(M4.basis(d.yaw + i, d.x, d.h - 1.2 + i * 1.1, d.z), 0, 0, 0, s, 0.8, s, d.col.map(function (c) { return c * (1 + i * 0.12); })); } }
    else st.aabb(d.x0, d.y0, d.z0, d.x1, d.y1, d.z1, [0.15, 0.18, 0.2]); }
  for (let i = 0; i < 26; i++) { const x = -20 + i * (M.L + 40) / 26; st.box(null, x, 0, -22 - (i % 3) * 4, 6, 3 + (i * 7 % 5), 4, [0.32, 0.36, 0.3]); st.box(null, x + 3, 0, M.W + 22 + (i % 2) * 5, 7, 3 + (i * 5 % 6), 4, [0.32, 0.36, 0.3]); }
  st.aabb(M.L + 1, 0, M.roadZ - 3, M.L + 1.3, 2.6, M.roadZ - 2.6, [0.5, 0.5, 0.5]); st.aabb(M.L + 1, 1.8, M.roadZ - 2.2, M.L + 1.1, 2.6, M.roadZ + 0.2, [0.85, 0.85, 0.8]);
  gfx.setStatic(st);
  me = { x: M.start.x, y: 0, z: M.start.z, vx: 0, vz: 0, vy: 0, yaw: 0, pitch: 0, crouch: false, ch: 0, wind: 1, rec: 0, recv: 0, recx: 0, recxv: 0, flinch: 0, act: null, slot: 0, cool: 0, reload: 0, ads: 0, phase: 0, step: 0, kick: 0, spd: 0, flash: 0, exitT: 0, hold: 0 };
  foes = M.spawns.map(function (s) { const w = W[s.wep]; const b = SIM.newBody(100); return { x: s.x, z: s.z, yaw: s.yaw, b: b, wep: s.wep, mag: w.cap, state: 'idle', aw: 0, patrol: s.patrol, pi: 0, wait: Math.random() * 3, tx: s.x, tz: s.z, cool: 0, burst: 0, react: 0, stag: 0, phase: Math.random() * 6, lost: 0, strafe: 1, st: 0, dead: false, down: false, col: [[0.30, 0.33, 0.24], [0.25, 0.27, 0.32], [0.36, 0.30, 0.24]][Math.floor(Math.random() * 3)] }; });
  fx = []; tracers = []; noises = []; phase = 'map'; paused = false; say('Day ' + S.day + ': ' + SIM.THEMES[route.theme].name + '. Reach the road sign to the east.');
  ov.style.display = 'none'; lock();
}
function norm(v) { const l = Math.hypot(v[0], v[1], v[2]); return [v[0] / l, v[1] / l, v[2] / l]; }
// ---------------- world queries ----------------
function rayBox(o, d, b, tmax) { let t0 = 0, t1 = tmax; for (let a = 0; a < 3; a++) { if (Math.abs(d[a]) < 1e-9) { if (o[a] < b.mn[a] || o[a] > b.mx[a]) return Infinity; continue; }
  let ta = (b.mn[a] - o[a]) / d[a], tb = (b.mx[a] - o[a]) / d[a]; if (ta > tb) { const q = ta; ta = tb; tb = q; } if (ta > t0) t0 = ta; if (tb < t1) t1 = tb; if (t0 > t1) return Infinity; } return t0; }
function seen(a, b) { const d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]]; const L = Math.hypot(d[0], d[1], d[2]); d[0] /= L; d[1] /= L; d[2] /= L;
  for (const bx of M.boxes) if (bx.sight && rayBox(a, d, bx, L) < L - 0.05) return false; return true; }
function rayCyl(o, d, cx, cz, r, y0, y1) { const fx = o[0] - cx, fz = o[2] - cz, a = d[0] * d[0] + d[2] * d[2]; if (a < 1e-9) return Infinity; const b = 2 * (fx * d[0] + fz * d[2]), c = fx * fx + fz * fz - r * r, q = b * b - 4 * a * c; if (q < 0) return Infinity;
  const s = Math.sqrt(q); for (const t of [(-b - s) / (2 * a), (-b + s) / (2 * a)]) if (t > 0) { const y = o[1] + d[1] * t; if (y >= y0 && y <= y1) return t; } return Infinity; }
function pushOut(o, r, feet, h) { for (const b of M.boxes) { if (!b.solid || b.y1 <= feet + 0.35 || b.y0 >= feet + h) continue;
    const cx = clamp(o.x, b.x0, b.x1), cz = clamp(o.z, b.z0, b.z1); const dx = o.x - cx, dz = o.z - cz, d2 = dx * dx + dz * dz; if (d2 >= r * r) continue;
    if (d2 > 1e-8) { const d = Math.sqrt(d2); o.x += dx / d * (r - d); o.z += dz / d * (r - d); }
    else { const l = o.x - b.x0, rr = b.x1 - o.x, n = o.z - b.z0, f = b.z1 - o.z, m = Math.min(l, rr, n, f); if (m === l) o.x = b.x0 - r; else if (m === rr) o.x = b.x1 + r; else if (m === n) o.z = b.z0 - r; else o.z = b.z1 + r; } }
  o.x = clamp(o.x, 0.4, M.L - 0.4); o.z = clamp(o.z, 0.4, M.W - 0.4); }
function groundAt(x, z, feet) { let g = 0; for (const b of M.boxes) if (b.solid && b.y1 <= feet + 0.36 && b.y1 > g && x > b.x0 && x < b.x1 && z > b.z0 && z < b.z1) g = b.y1; return g; }
function inWater(x, z) { for (const w of M.water) if (x > w.x0 && x < w.x1 && z > w.z0 && z < w.z1) return true; return false; }
function noiseAt(x, z, r, src) { noises.push({ x: x, z: z, r: r }); for (const f of foes) { if (f.dead || f.down) continue; const d = Math.hypot(f.x - x, f.z - z); if (d < r && f.state !== 'engage') { f.state = 'alert'; f.tx = x + (Math.random() - 0.5) * d * 0.3; f.tz = z + (Math.random() - 0.5) * d * 0.3; f.alertT = 12; } } }
function eyeH() { return S.body.hp <= P.health.down_hp ? 0.45 : 1.65 - me.ch * 0.6; }
function crawling() { return S.body.hp <= P.health.down_hp; } // Health::crawling
// ---------------- input ----------------
function lock() { if (cv.requestPointerLock) cv.requestPointerLock(); }
document.addEventListener('pointerlockchange', function () { if (document.pointerLockElement !== cv && phase === 'map') { paused = true; showPause(); } });
cv.addEventListener('click', function () { audio(); if (phase === 'map') { lock(); if (paused) { paused = false; ov.style.display = 'none'; } } });
document.addEventListener('mousemove', function (e) { if (document.pointerLockElement === cv) { mdx += e.movementX; mdy += e.movementY; } });
document.addEventListener('mousedown', function (e) { if (e.button === 0) { mouse.l = true; mouse.fresh = true; } if (e.button === 2) mouse.r = true; });
document.addEventListener('mouseup', function (e) { if (e.button === 0) mouse.l = false; if (e.button === 2) mouse.r = false; });
document.addEventListener('contextmenu', function (e) { e.preventDefault(); });
document.addEventListener('keydown', function (e) { keys[e.code] = true; if (['Space', 'Tab'].indexOf(e.code) >= 0) e.preventDefault(); if (phase !== 'map') return screenKey(e.code); if (paused) return; act(e.code); });
document.addEventListener('keyup', function (e) { keys[e.code] = false; });
function act(c) {
  const inv = S.inv;
  if (c === 'KeyC') me.crouch = !me.crouch;
  if (c === 'Digit1' || c === 'Digit2') { const s = c === 'Digit1' ? 0 : 1; if (inv.weps[s] && s !== me.slot) { me.slot = s; me.reload = 0; me.cool = 0.4; say(W[inv.weps[s].id].name); } }
  if (c === 'KeyR') startReload();
  if (me.act) return;
  if (c === 'KeyB') { if (!inv.dressing) say('No dressings.'); else if (!SIM.worstOpen(S.body)) say('Nothing is bleeding.'); else me.act = { k: 'dressing', t: 0, dur: SIM.MED.dressing.use }; }
  if (c === 'KeyT') { if (!inv.tq) say('No tourniquet.'); else if (!SIM.worstOpen(S.body, true)) say('No bleeding limb.'); else me.act = { k: 'tq', t: 0, dur: SIM.MED.tq.use }; }
  if (c === 'KeyH') { if (!inv.medkit) say('No medkit.'); else if (!S.body.wounds.some(function (w) { return !w.treated; })) say('No wounds to treat.'); else me.act = { k: 'medkit', t: 0, dur: SIM.MED.medkit.use }; }
  if (c === 'KeyG') { const k = Object.keys(S.body.tq).find(function (k) { return S.body.tq[k]; }); if (k) { me.act = { k: 'untq', t: 0, dur: 1.0, limb: k }; } else say('No tourniquet on.'); }
  if (c === 'KeyF' && me.kick <= 0 && !crawling()) { me.kick = P.kick.time_s; me.kicked = false; }
}
function startReload() { const w = S.inv.weps[me.slot]; if (!w || me.reload > 0) return; const d = W[w.id]; if (w.mag >= d.cap) return; if (!(S.inv.ammo[d.cal] > 0)) { say('No ' + d.cal + ' left.'); return; } me.reload = d.reload; }
function finishReload() { const w = S.inv.weps[me.slot], d = W[w.id]; const need = d.tube ? 1 : d.cap - w.mag; const n = Math.min(need, S.inv.ammo[d.cal] || 0); w.mag += n; S.inv.ammo[d.cal] -= n; tone(900, 0.04, 0.12, 'square');
  if (d.tube && w.mag < d.cap && S.inv.ammo[d.cal] > 0 && !mouse.l) me.reload = d.reload; }
// ---------------- player ----------------
function updateMe(dt) {
  const body = S.body, inv = S.inv; const down = crawling();
  const sens = 0.0022 * (1 - me.ads * 0.45); me.yaw += mdx * sens; me.pitch = clamp(me.pitch - mdy * sens, -1.45, 1.45); mdx = mdy = 0;
  me.ch += ((me.crouch ? 1 : 0) - me.ch) * Math.min(1, dt * 10);
  let fwd = (keys.KeyW ? 1 : 0) - (keys.KeyS ? 1 : 0), str = (keys.KeyD ? 1 : 0) - (keys.KeyA ? 1 : 0);
  const sprint = keys.ShiftLeft && fwd > 0 && me.wind > 0.02 && !me.crouch && !down && !lame() && !me.act;
  let top = down ? 0.7 : me.crouch ? P.moves.creep_mps : sprint ? P.moves.run_mps : P.moves.walk_mps;
  top *= Math.sqrt(BODY_KG / (BODY_KG + load())); // items::ops::pace
  top *= SIM.limbFactor(body, 'Leg'); if (inWater(me.x, me.z)) top *= 0.6; if (me.flinch > 0) top *= P.flinch.pace; if (me.act) top *= 0.4; if (me.kick > 0) top *= 0.2; top *= 1 - me.ads * 0.35;
  const l = Math.hypot(fwd, str) || 1; fwd /= l; str /= l; const c = Math.cos(me.yaw), s = Math.sin(me.yaw);
  const tvx = (c * fwd - s * str) * top, tvz = (s * fwd + c * str) * top; const k = Math.min(1, dt / P.moves.accel_s);
  me.vx += (tvx - me.vx) * k; me.vz += (tvz - me.vz) * k; me.x += me.vx * dt; me.z += me.vz * dt; pushOut(me, 0.3, me.y, down ? 0.6 : 1.8 - me.ch * 0.6);
  me.spd = Math.hypot(me.vx, me.vz);
  if (sprint && me.spd > 3.5) me.wind = Math.max(0, me.wind - dt / P.moves.sprint_s); else me.wind = Math.min(1, me.wind + dt / P.moves.wind_s);
  const g = groundAt(me.x, me.z, me.y); if (keys.Space && me.y <= g + 0.01 && !down && !lame() && me.wind > 0.05) { me.vy = 4.0; me.wind -= 0.04; keys.Space = false; }
  me.vy -= 9.8 * dt; me.y += me.vy * dt; if (me.y <= g) { if (me.vy < -5) noiseAt(me.x, me.z, 8); me.y = g; me.vy = 0; }
  me.phase += me.spd * dt * 2.1; me.step += me.spd * dt; if (me.step > (sprint ? 1.6 : 1.3)) { me.step = 0; const wet = inWater(me.x, me.z); noise(wet ? 0.12 : 0.05 + me.spd * 0.012, wet ? 1500 : 650, 0.07); if (me.spd > 0.2) noiseAt(me.x, me.z, (wet ? 10 : sprint ? 11 : me.crouch ? 1.5 : 5)); }
  // recoil spring [people.ron recoil]: stiffness 720, damping 0.8 of critical
  const kk = P.recoil.stiffness, cdmp = 2 * P.recoil.damping * Math.sqrt(kk);
  me.recv += (-kk * me.rec - cdmp * me.recv) * dt; me.rec += me.recv * dt; me.recxv += (-kk * me.recx - cdmp * me.recxv) * dt; me.recx += me.recxv * dt;
  me.flinch -= dt; me.cool -= dt; me.flash -= dt; me.ads += ((mouse.r && !me.act && me.reload <= 0 ? 1 : 0) - me.ads) * Math.min(1, dt * 9);
  if (me.reload > 0) { me.reload -= dt; if (me.reload <= 0) finishReload(); }
  if (me.act) { me.act.t += dt; if (me.act.t >= me.act.dur) { const a = me.act; me.act = null;
    if (a.k === 'dressing') { const w = SIM.dress(body); if (w) { inv.dressing--; say('Dressed the ' + w.zone.toLowerCase() + ' wound.'); } }
    if (a.k === 'tq') { const w = SIM.tourniquet(body); if (w) { inv.tq--; say('Tourniquet on ' + w.zone.toLowerCase() + ' ' + w.side + '. Dress it and take it off (G) before night.'); } }
    if (a.k === 'medkit') { const w = SIM.medkit(body); if (w) { inv.medkit--; const key = w.zone + w.side; if (body.sev[key]) body.sev[key] = Math.max(0, body.sev[key] - 0.5); say('Treated the ' + w.zone.toLowerCase() + '.'); } }
    if (a.k === 'untq') { body.tq[a.limb] = false; inv.tq++; say('Tourniquet off ' + a.limb + '.'); } } }
  if (me.kick > 0) { me.kick -= dt; if (!me.kicked && me.kick < P.kick.time_s * (1 - P.kick.contact)) { me.kicked = true; kickHit(); } }
  // fire
  const w = inv.weps[me.slot]; if (w && mouse.l && !me.act && me.reload <= 0 && me.cool <= 0 && me.kick <= 0) { const d = W[w.id];
    if (w.mag <= 0) { if (mouse.fresh) { tone(1400, 0.03, 0.15, 'square'); startReload(); } } else if (d.auto || mouse.fresh) fire(w, d); }
  mouse.fresh = false;
  // bleeding
  SIM.tick(body, dt, false); if (body.hp <= 0) return die('You bled out on day ' + S.day + '.');
  // interact (hold E)
  me.prompt = null; let near = null, nd = 1.8;
  for (const c of M.crates) { const dd = Math.hypot(c.x - me.x, c.z - me.z); if (dd < nd && (!c.searched || c.loot.some(function (x) { return x.t === 'weapon'; }))) { near = c; nd = dd; } }
  const ex = Math.hypot(M.exit.x - me.x, M.exit.z - me.z) < 2.6;
  if (near) me.prompt = near.searched ? 'E  swap for ' + W[near.loot.find(function (x) { return x.t === 'weapon'; }).id].name : 'Hold E  search' + (near.body ? ' the body' : ' the ' + near.kind);
  else if (ex) me.prompt = S.day >= 10 ? 'Hold E  cross the Line' : 'Hold E  take the road on (end day ' + S.day + ')';
  if (keys.KeyE && (near || ex) && !me.act) { me.hold += dt; const need = near ? (near.searched ? 0.2 : 1.5) : 2.0; me.holdNeed = need;
    if (me.hold >= need) { me.hold = 0; keys.KeyE = false; if (near) loot(near); else return extract(); } } else me.hold = 0;
}
function loot(c) {
  if (c.searched) { const i = c.loot.findIndex(function (x) { return x.t === 'weapon'; }); const it = c.loot[i]; const inv = S.inv; let s = inv.weps[1] ? me.slot : 1;
    const old = inv.weps[s]; inv.weps[s] = { id: it.id, mag: it.mag }; me.slot = s; c.loot.splice(i, 1); if (old) c.loot.push({ t: 'weapon', id: old.id, mag: old.mag }); say('Took the ' + W[it.id].name + '.'); return; }
  c.searched = true; S.searched++; noiseAt(c.x, c.z, 4); noise(0.15, 900, 0.3);
  const got = []; c.loot = c.loot.filter(function (x) { if (x.t === 'weapon') { if (!S.inv.weps[1]) { S.inv.weps[1] = { id: x.id, mag: x.mag }; got.push(W[x.id].name); return false; } return true; }
    if (x.t === 'ammo') { S.inv.ammo[x.cal] = (S.inv.ammo[x.cal] || 0) + x.n; got.push(x.n + 'x ' + x.cal); } else { S.inv[x.t] += x.n; got.push(x.n + ' ' + ({ food: 'tin', dressing: 'dressing', tq: 'tourniquet', medkit: 'medkit' })[x.t] + (x.n > 1 ? 's' : '')); } return false; });
  const wl = c.loot.find(function (x) { return x.t === 'weapon'; });
  say(got.length ? 'Found: ' + got.join(', ') + '.' : 'Nothing useful.'); if (wl) say('A ' + W[wl.id].name + ' is here. E to swap.');
}
function aimDir(extraYaw, extraPitch) { const y = me.yaw + extraYaw, p = me.pitch + extraPitch; return [Math.cos(y) * Math.cos(p), Math.sin(p), Math.sin(y) * Math.cos(p)]; }
function swayAmp(d) { // body::walk::sway_amp
  const s = P.sway; let a = s.rad * (1 + s.per_mps * me.spd); if (me.crouch) a *= s.crouched; if (d.handgun) a *= s.handgun;
  const open = S.body.wounds.filter(function (w) { return w.state === 'open'; }).length; const hurt = clamp((1 - S.body.hp / 100) * 1.15 + open * 0.16, 0, 1);
  const heft = d.handgun || d.cal === '9x19' ? 0.15 : d.cal === '5.56x45' || d.cal === '7.62x39' ? 0.55 : 1.0;
  return a * (1 + 0.45 * hurt + 0.25 * (1 - me.wind)) + (crawling() ? 0.035 + 0.06 * Math.min(1, me.spd) : 0) + Math.min(1, sevSum('Arm')) * (0.018 + 0.025 * heft) + (1 - SIM.limbFactor(S.body, 'Arm')) * 0.02;
}
function swayVec(d) { const a = swayAmp(d), t = clock * P.sway.rate; return [(Math.sin(t) + 0.5 * Math.sin(2.3 * t + 1.7)) * a / 1.5, (Math.cos(0.8 * t + 2.1) + 0.5 * Math.sin(1.9 * t)) * a / 1.5]; }
function fire(w, d) {
  w.mag--; me.cool = d.interval; me.flash = 0.05; shake = 0.12;
  const sw = swayVec(d); const hip = (1 - me.ads) * 0.03 + d.spread; const eye = [me.x, me.y + eyeH(), me.z];
  for (let p = 0; p < (d.pellets || 1); p++) { const dir = aimDir(sw[0] + me.recx + (Math.random() - 0.5) * hip, sw[1] + me.rec + (Math.random() - 0.5) * hip); shoot(eye, dir, d.dmg, true); }
  const imp = d.recoil * P.recoil.climb_per_mps * (d.handgun ? P.recoil.handgun : 1); me.recv += imp; me.recxv += (Math.random() - 0.5) * imp * P.recoil.side_share;
  shotSound(d, 0); noiseAt(me.x, me.z, d.cal === '9x19' ? 55 : 75); me.revealed = 1.2;
  if (d.bolt) me.cool = d.interval;
}
function shoot(o, d, dmg, mine) {
  let tb = 90, hitBox = null; const passes = [];
  for (const b of M.boxes) { const t = rayBox(o, d, b, 90); if (t === Infinity) continue; if (b.pass) passes.push(t); else if (t < tb) { tb = t; hitBox = b; } }
  let tf = tb, foe = null;
  if (mine) for (const f of foes) { if (f.dead) continue; const h = f.down ? 0.45 : 1.8; const t = rayCyl(o, d, f.x, f.z, f.down ? 0.5 : 0.3, 0, h); if (t < tf) { tf = t; foe = f; } }
  const damp = Math.pow(0.7, passes.filter(function (t) { return t < tf; }).length);
  const hp = [o[0] + d[0] * tf, o[1] + d[1] * tf, o[2] + d[2] * tf];
  if (foe) { const fr = hp[1] / (foe.down ? 0.45 : 1.8); const zone = foe.down ? 'Torso' : fr > 0.87 ? 'Head' : fr > 0.55 ? (Math.random() < 0.25 ? 'Arm' : 'Torso') : fr > 0.47 ? 'Pelvis' : 'Leg';
    wound(foe.b, zone, dmg * damp); puff(hp, [0.55, 0.05, 0.04], 6); foe.stag = 0.3; foe.state = 'engage'; foe.aw = 1; foe.lx = me.x; foe.lz = me.z; noise(0.1, 400, 0.08); if (zone === 'Head') tone(240, 0.06, 0.08); }
  else if (tf < 90) puff(hp, hitBox ? hitBox.col : [0.5, 0.45, 0.35], 4);
  return tf;
}
function kickHit() { noise(0.2, 300, 0.15); const fx2 = me.x + Math.cos(me.yaw) * P.kick.reach_m, fz2 = me.z + Math.sin(me.yaw) * P.kick.reach_m;
  for (const f of foes) if (!f.dead && Math.hypot(f.x - fx2, f.z - fz2) < 0.6) { f.stag = P.kick.stagger_s; f.x += Math.cos(me.yaw) * 0.6; f.z += Math.sin(me.yaw) * 0.6; wound(f.b, 'Torso', 6); f.state = 'engage'; f.aw = 1; noiseAt(f.x, f.z, 8); say('Kicked.'); return; }
  for (const c of M.crates) if (!c.searched && !c.body && Math.hypot(c.x - fx2, c.z - fz2) < 0.9) { loot(c); noiseAt(c.x, c.z, 14); return; } }
function puff(p, col, n) { for (let i = 0; i < n; i++) fx.push({ x: p[0], y: p[1], z: p[2], vx: (Math.random() - 0.5) * 2, vy: Math.random() * 2, vz: (Math.random() - 0.5) * 2, t: 0.6, col: col }); }
// ---------------- foes ----------------
function updateFoe(f, dt) {
  if (f.dead) return; SIM.tick(f.b, dt, true);
  if (f.b.hp <= 0) { f.dead = true; S.kills++; const w = W[f.wep]; const lootL = [{ t: 'weapon', id: f.wep, mag: Math.max(0, f.mag) }, { t: 'ammo', cal: w.cal, n: Math.floor(w.cap * (0.3 + Math.random() * 0.7)) }];
    if (Math.random() < 0.4) lootL.push({ t: 'dressing', n: 1 }); if (Math.random() < 0.3) lootL.push({ t: 'food', n: 1 }); M.crates.push({ x: f.x, z: f.z, loot: lootL, searched: false, body: true, kind: 'body' }); return; }
  if (f.b.hp <= P.health.down_hp) { if (!f.down) { f.down = true; tone(150, 0.4, 0.1, 'sawtooth', 80); } return; }
  const d = Math.hypot(me.x - f.x, me.z - f.z); const eye = [f.x, 1.6, f.z], chest = [me.x, me.y + Math.max(0.35, eyeH() - 0.35), me.z];
  const ang = Math.atan2(me.z - f.z, me.x - f.x); let da = ang - f.yaw; while (da > Math.PI) da -= 2 * Math.PI; while (da < -Math.PI) da += 2 * Math.PI;
  const fov = f.state === 'engage' ? 3.2 : 1.05; const los = d < 80 && Math.abs(da) < fov && seen(eye, chest);
  f.stag -= dt; f.cool -= dt; f.react -= dt;
  if (los) { // notice: a whole foe in view registers in notice_s (alert_notice_s when expecting), slower far off and small [minds.ron]
    const base = f.state === 'idle' ? NOTICE_S : ALERT_NOTICE_S; const vis = (crawling() ? 0.35 : me.crouch ? 0.55 : 1) * (me.spd > 3.5 ? 1.4 : me.spd < 0.3 ? 0.7 : 1) * (me.revealed > 0 ? 3 : 1);
    const was = f.aw; f.aw = Math.min(1, f.aw + dt * vis / (base * (1 + d / 9)));
    if (f.aw >= 1 && was < 1) { f.react = ACQUIRE_S + (f.state === 'idle' ? 1 : 0); f.state = 'engage'; tone(520, 0.08, 0.05); }
    if (f.aw >= 1) { f.lx = me.x; f.lz = me.z; f.lost = 0; }
  } else { f.aw = Math.max(f.state === 'engage' ? 0.99 : 0, f.aw - dt * 0.12); f.lost += dt; }
  let tx = f.x, tz = f.z, sp = 0;
  if (f.state === 'engage') {
    if (los) { turn(f, ang, dt, 5); if (f.stag <= 0 && f.react <= 0 && f.cool <= 0 && Math.abs(da) < 0.2) foeFire(f, d);
      f.st -= dt; if (f.st <= 0) { f.st = 1 + Math.random() * 2; f.strafe = Math.random() < 0.5 ? -1 : 1; }
      const want = d > 28 ? 1 : d < 7 ? -1 : 0; tx = f.x + Math.cos(ang) * want + Math.cos(ang + Math.PI / 2) * f.strafe; tz = f.z + Math.sin(ang) * want + Math.sin(ang + Math.PI / 2) * f.strafe; sp = 1.6; }
    else { tx = f.lx; tz = f.lz; sp = 2.6; if (Math.hypot(tx - f.x, tz - f.z) < 1 || f.lost > 10) { f.state = 'alert'; f.tx = f.x + (Math.random() - 0.5) * 12; f.tz = f.z + (Math.random() - 0.5) * 12; f.alertT = 10; f.aw = 0.5; } }
  } else if (f.state === 'alert') { tx = f.tx; tz = f.tz; sp = 2.4; f.alertT -= dt; if (Math.hypot(tx - f.x, tz - f.z) < 1) { sp = 0; f.yaw += dt * 0.8; } if (f.alertT <= 0) f.state = 'idle'; }
  else { const p = f.patrol[f.pi]; tx = p[0]; tz = p[1]; sp = 1.1; if (Math.hypot(tx - f.x, tz - f.z) < 0.6) { sp = 0; f.wait -= dt; if (f.wait <= 0) { f.pi = (f.pi + 1) % f.patrol.length; f.wait = 2 + Math.random() * 4; } } }
  if (f.stag > 0) sp *= 0.2; sp *= SIM.limbFactor(f.b, 'Leg');
  const mx = tx - f.x, mz = tz - f.z, ml = Math.hypot(mx, mz);
  if (ml > 0.05 && sp > 0) { const ox = f.x, oz = f.z; f.x += mx / ml * Math.min(ml, sp * dt); f.z += mz / ml * Math.min(ml, sp * dt); pushOut(f, 0.32, 0, 1.8); f.phase += sp * dt * 2.1; if (!(f.state === 'engage' && los)) turn(f, Math.atan2(mz, mx), dt, 3);
    if (Math.hypot(f.x - ox, f.z - oz) < sp * dt * 0.2) { f.tx = f.x + (Math.random() - 0.5) * 6; f.tz = f.z + (Math.random() - 0.5) * 6; if (f.state === 'idle') f.pi = (f.pi + 1) % f.patrol.length; } f.moving = true; } else f.moving = false;
}
function turn(f, a, dt, rate) { let d = a - f.yaw; while (d > Math.PI) d -= 2 * Math.PI; while (d < -Math.PI) d += 2 * Math.PI; f.yaw += clamp(d, -rate * dt, rate * dt); }
function foeFire(f, d) {
  const w = W[f.wep]; if (f.mag <= 0) { f.mag = w.cap; f.cool = w.reload; return; } f.mag--;
  if (f.burst > 0) { f.burst--; f.cool = Math.max(w.interval * 1.6, 0.12); } else { f.burst = w.auto ? 2 + Math.floor(Math.random() * 3) : 0; f.cool = w.auto ? 0.12 : 0.6 + Math.random() * 0.9; if (w.bolt) f.cool = 1.8; }
  shotSound(w, d); noiseAt(f.x, f.z, 50); const muzzle = [f.x + Math.cos(f.yaw) * 0.6, 1.45, f.z + Math.sin(f.yaw) * 0.6]; f.flash = 0.05;
  let chance = clamp(0.62 - d * 0.011 + S.day * 0.012 - (me.spd > 3.5 ? 0.18 : 0) - (crawling() ? 0.15 : 0) - (me.crouch ? 0.06 : 0) - (f.b.wounds.length * 0.05), 0.05, 0.75);
  const pel = w.pellets || 1; let hits = 0; for (let i = 0; i < pel; i++) if (Math.random() < (pel > 1 ? chance * 0.6 * clamp(1.5 - d / 15, 0.1, 1) : chance)) hits++;
  const tgt = [me.x + (hits ? 0 : (Math.random() - 0.5) * 2.5), me.y + eyeH() - 0.4 + (hits ? 0 : Math.random() - 0.3), me.z + (hits ? 0 : (Math.random() - 0.5) * 2.5)];
  tracers.push({ a: muzzle, b: tgt, t: 0.06 });
  if (!hits) { if (d > 4) noise(0.18, 5000, 0.04, 'highpass'); return; }
  let tot = 0; for (let i = 0; i < hits; i++) { const r = Math.random(); const zone = r < 0.07 ? 'Head' : r < 0.45 ? 'Torso' : r < 0.55 ? 'Pelvis' : r < 0.75 ? 'Arm' : 'Leg'; tot += wound(S.body, zone, w.dmg, P.health.player_takes); }
  me.flinch = P.flinch.s; me.recv += P.flinch.aim_rad / 0.1 * (Math.random() - 0.3); me.recxv += (Math.random() - 0.5) * P.flinch.aim_rad * 10; hurtFlash = 1; shake = 0.3;
  noise(0.35, 300, 0.2); tone(160, 0.25, 0.15, 'sawtooth', 70);
  if (S.body.hp <= 0) die('Shot dead by a ' + W[f.wep].name + ' on day ' + S.day + '.');
}
// ---------------- flow ----------------
function extract() { phase = 'camp'; document.exitPointerLock && document.exitPointerLock(); tone(330, 0.6, 0.1, 'triangle', 440);
  if (S.day >= 10) return win();
  const cost = S.route.food; const log = SIM.night(S.body, S.inv, cost);
  for (const k in S.body.sev) { const w = S.body.wounds.find(function (x) { return x.zone + x.side === k; }); const care = !w ? 'Treated' : w.treated ? 'Treated' : w.state === 'dressed' ? 'Stable' : 'Untreated'; S.body.sev[k] = Math.max(0, S.body.sev[k] - ({ Untreated: 0.05, Stable: 0.1, Treated: 0.3 })[care]); } // Injury::night
  if (S.body.hp <= 0) return die('You did not wake on night ' + S.day + '.');
  S.last = S.route.theme; S.day++; S.log = log; camp(); }
function camp() { phase = 'camp'; const opts = SIM.routeOptions(S.day, S.seed, S.last); S.opts = opts;
  ov.innerHTML = '<h1>Night ' + (S.day - 1) + '</h1><div class="log">' + S.log.map(function (l) { return '<p>' + l + '</p>'; }).join('') + '</div>' + status() +
    '<h2>Day ' + S.day + ' of 10 \u2014 choose the road</h2><div class="opts">' + opts.map(function (o, i) { const t = SIM.THEMES[o.theme]; return '<button data-i="' + i + '"><b>' + (i + 1) + '. ' + t.name + '</b><br>via ' + o.road + '<br><i>' + t.blurb + '</i><br>' + o.note + '<br>Danger ' + '\u25A0'.repeat(1 + Math.round(o.danger * 1.5)) + ' \u00B7 food ' + o.food + '</button>'; }).join('') + '</div>';
  ov.style.display = 'flex'; ov.querySelectorAll('button[data-i]').forEach(function (b) { b.onclick = function () { audio(); enter(opts[+b.dataset.i]); }; }); }
function status() { const b = S.body, i = S.inv; const w = b.wounds.map(function (x) { return x.zone + ' ' + x.side + ' (' + (x.state === 'open' && !(b.tq[x.zone + x.side]) ? 'bleeding ' + x.bleed.toFixed(2) + '/s' : x.treated ? 'treated' : 'dressed') + ')'; });
  const cr = Object.keys(b.crippled); return '<div class="st">HP ' + Math.max(0, b.hp).toFixed(0) + ' \u00B7 food ' + i.food + ' \u00B7 dressings ' + i.dressing + ' \u00B7 tourniquets ' + i.tq + ' \u00B7 medkits ' + i.medkit + '<br>' + i.weps.filter(Boolean).map(function (x) { return W[x.id].name + ' [' + x.mag + ']'; }).join(', ') + ' \u00B7 ammo ' + Object.keys(i.ammo).filter(function (c) { return i.ammo[c] > 0; }).map(function (c) { return c + ':' + i.ammo[c]; }).join(' ') +
    '<br>' + (w.length ? 'Wounds: ' + w.join(', ') : 'No wounds.') + (cr.length ? '<br>Ruined: ' + cr.join(', ') : '') + '</div>'; }
function die(why) { phase = 'dead'; document.exitPointerLock && document.exitPointerLock(); tone(90, 1.5, 0.3, 'sine', 40);
  ov.innerHTML = '<h1>Dead</h1><p>' + why + '</p><p>Permadeath: the road does not wait. ' + S.kills + ' killed, ' + S.searched + ' searched, day ' + S.day + ' of 10.</p><button id="again">New journey (Enter)</button> <a href="../index.html">Lobby</a>';
  ov.style.display = 'flex'; document.getElementById('again').onclick = restart; }
function win() { phase = 'won'; ov.innerHTML = '<h1>Across the Line</h1><p>Ten days out, and you made it, carrying ' + S.body.wounds.length + ' wound' + (S.body.wounds.length === 1 ? '' : 's') + ' and ' + Math.max(0, S.body.hp).toFixed(0) + ' hp. ' + S.kills + ' killed, ' + S.searched + ' searched.</p><button id="again">Walk it again (Enter)</button> <a href="../index.html">Lobby</a>';
  ov.style.display = 'flex'; document.getElementById('again').onclick = restart; }
function restart() { audio(); newRun((Math.random() * 1e9) >>> 0); S.log = ['You set out with a revolver, two dressings, a tourniquet and three tins. Ten days east is the Line.']; S.day = 1; camp(); ov.querySelector('h1').textContent = 'Ten Days Out'; }
function showPause() { ov.innerHTML = '<h1>Paused</h1>' + status() + '<p>Click the view to resume.</p><button id="res">Resume</button> <button id="quit">Abandon run</button> <a href="../index.html">Lobby</a>' + HELP; ov.style.display = 'flex';
  document.getElementById('res').onclick = function () { paused = false; ov.style.display = 'none'; lock(); }; document.getElementById('quit').onclick = function () { die('You sat down by the road and did not get up.'); }; }
function screenKey(c) { if ((phase === 'dead' || phase === 'won' || phase === 'title') && c === 'Enter') restart(); if (phase === 'camp' && (c === 'Digit1' || c === 'Digit2') && S.opts[+c.slice(5) - 1]) enter(S.opts[+c.slice(5) - 1]); }
const HELP = '<p class="help">WASD move \u00B7 mouse look \u00B7 LMB fire \u00B7 RMB aim \u00B7 Shift sprint \u00B7 C crouch \u00B7 Space hop/climb \u00B7 R reload \u00B7 1/2 weapon \u00B7 E search/extract (hold) \u00B7 F kick \u00B7 B dressing \u00B7 T tourniquet \u00B7 G tourniquet off \u00B7 H medkit \u00B7 Esc pause</p>';
// ---------------- drawing ----------------
function figure(m, f) {
  const lie = f.dead ? Math.PI / 2 : f.down ? 1.25 : 0; let B = M4.basis(f.yaw, f.x, f.dead ? 0.17 : f.down ? 0.25 : 0, f.z); if (lie) B = M4.mul(B, M4.rz(lie));
  const sw = f.moving && !lie ? Math.sin(f.phase) * 0.55 : 0, hip = 0.92, cl = f.col, skin = [0.62, 0.48, 0.38], dark = [0.12, 0.12, 0.12];
  for (const side of [-1, 1]) { const L = M4.mul(M4.mul(B, M4.T(0, hip, side * 0.11)), M4.rz(sw * side)); m.box(L, 0, -0.44, 0, 0.08, 0.45, 0.08, [cl[0] * 0.8, cl[1] * 0.8, cl[2] * 0.8]); m.box(L, 0.05, -0.88, 0, 0.13, 0.04, 0.07, dark); }
  m.box(B, 0, hip, 0, 0.12, 0.08, 0.18, cl); m.box(B, 0, hip + 0.34, 0, 0.13, 0.27, 0.2, cl); m.box(B, 0.0, hip + 0.4, 0, 0.15, 0.17, 0.21, [cl[0] * 0.7, cl[1] * 0.75, cl[2] * 0.7]);
  m.box(B, 0.02, hip + 0.76, 0, 0.11, 0.12, 0.1, skin); m.box(B, 0.0, hip + 0.88, 0, 0.13, 0.04, 0.12, [0.2, 0.22, 0.18]);
  m.box(B, 0.22, hip + 0.45, 0.18, 0.22, 0.05, 0.05, cl); m.box(B, 0.3, hip + 0.45, -0.05, 0.2, 0.05, 0.05, cl);
  const w = W[f.wep]; m.box(B, w.handgun ? 0.48 : 0.45, hip + 0.5, 0.08, w.handgun ? 0.1 : 0.38, 0.04, 0.025, dark);
  if (f.flash > 0) { m.box(B, 0.95, hip + 0.5, 0.08, 0.08, 0.06, 0.06, [1, 0.8, 0.4], 1); f.flash -= 0.016; }
  for (const wd of f.b.wounds) m.box(B, 0.135, hip + (wd.zone === 'Head' ? 0.76 : wd.zone === 'Leg' ? -0.3 : 0.3), (wd.side === 'L' ? -0.07 : 0.07), 0.01, 0.06, 0.05, [0.4, 0.02, 0.02]);
}
function myBody(m) { // your own legs and chest, seen when you look down
  if (crawling()) return; const B = M4.basis(me.yaw, me.x, me.y, me.z), hip = 0.92 - me.ch * 0.38, sw = me.spd > 0.2 ? Math.sin(me.phase) * 0.5 * Math.min(1, me.spd / 3) : 0, cl = [0.34, 0.30, 0.22];
  for (const side of [-1, 1]) { const kick = side > 0 && me.kick > 0 ? Math.sin((1 - me.kick / P.kick.time_s) * Math.PI) * 1.3 : 0; const L = M4.mul(M4.mul(B, M4.T(-0.08, hip, side * 0.12)), M4.rz(sw * side + kick + me.ch * 0.6));
    m.box(L, 0, -0.44 + me.ch * 0.1, 0, 0.085, 0.45 - me.ch * 0.1, 0.085, [0.22, 0.24, 0.2]); m.box(L, 0.06, -0.86 + me.ch * 0.2, 0, 0.14, 0.05, 0.075, [0.15, 0.12, 0.1]); }
  m.box(B, -0.12, hip + 0.32, 0, 0.12, 0.27, 0.19, cl); m.box(B, -0.06, hip + 0.3, 0, 0.08, 0.2, 0.2, [0.25, 0.27, 0.2]);
  for (const wd of S.body.wounds) if (wd.zone !== 'Head') m.box(B, -0.03, hip + (wd.zone === 'Leg' ? -0.25 : 0.25), wd.side === 'L' ? -0.1 : 0.1, 0.03, 0.06, 0.05, wd.state === 'open' ? [0.5, 0.03, 0.03] : [0.85, 0.82, 0.75]);
}
function viewModel(m) {
  const w = S.inv.weps[me.slot]; const d = w && W[w.id]; const a = me.ads, bob = Math.sin(me.phase) * 0.012 * (1 - a * 0.8), bob2 = Math.abs(Math.cos(me.phase)) * 0.01 * (1 - a * 0.8);
  let pos = [0.17 * (1 - a) + bob, -0.19 * (1 - a) - 0.05 * a - bob2, -0.42 + 0.08 * a + me.rec * 0.6];
  let lower = me.act || me.reload > 0 ? 0.25 : 0; if (me.cool > 0.6 && d && d.bolt) lower = 0.06; pos[1] -= lower;
  let V = M4.mul(M4.mul(M4.T(pos[0], pos[1], pos[2]), M4.rx(me.rec * 0.8 - lower * 1.2)), M4.ry(-me.recx * 0.8));
  const sleeve = [0.30, 0.28, 0.2], skin = [0.64, 0.5, 0.4], steel = [0.12, 0.13, 0.14], wood = [0.42, 0.27, 0.15];
  if (d) { const long = d.handgun ? 0.11 : d.cal === '9x19' ? 0.22 : d.cal === '12ga' ? 0.36 : 0.32;
    m.box(V, 0, 0, -0.02, 0.022, 0.03, long * 0.6, steel); m.box(V, 0, 0.012, -long - 0.1, 0.008, 0.008, 0.14 + (d.handgun ? -0.1 : 0.06), steel);
    m.box(V, 0, 0.045, -long * 0.9 - 0.05, 0.003, 0.012, 0.003, [0.9, 0.85, 0.3], 0.5); m.box(V, -0.008, 0.042, long * 0.2, 0.004, 0.01, 0.004, steel); m.box(V, 0.008, 0.042, long * 0.2, 0.004, 0.01, 0.004, steel);
    if (!d.handgun) { m.box(V, 0, -0.02, 0.2, 0.02, 0.035, 0.12, d.cal === '7.62x39' || d.bolt || d.cal === '12ga' ? wood : steel); m.box(V, 0, -0.01, -long * 0.75, 0.024, 0.024, long * 0.3, d.cal === '12ga' || d.cal === '7.62x39' ? wood : steel); if (!d.tube && !d.bolt) m.box(M4.mul(V, M4.rx(-0.25)), 0, -0.08, -0.06, 0.012, 0.06, 0.025, steel); }
    m.box(V, 0, -0.06, 0.04, 0.014, 0.04, 0.018, d.handgun ? wood : steel);
    if (me.flash > 0) m.box(V, 0, 0.012, -long - 0.27, 0.05, 0.05, 0.05, [1, 0.85, 0.45], 1);
    m.box(V, 0.02, -0.06, 0.06, 0.025, 0.028, 0.03, skin); m.box(M4.mul(V, M4.ry(-0.4)), 0.09, -0.1, 0.22, 0.04, 0.04, 0.16, sleeve);
    if (!d.handgun) { m.box(V, -0.005, -0.04, -long * 0.75, 0.028, 0.022, 0.035, skin); m.box(M4.mul(V, M4.ry(0.5)), -0.13, -0.08, -0.12, 0.04, 0.04, 0.18, sleeve); }
    else m.box(M4.mul(V, M4.ry(0.3)), -0.06, -0.09, 0.18, 0.04, 0.04, 0.15, sleeve); }
  if (me.act) { const t = me.act.t / me.act.dur; const H = M4.T(-0.05, -0.2 + Math.sin(t * 20) * 0.01, -0.35); m.box(H, 0, 0, 0, 0.05, 0.03, 0.06, me.act.k === 'tq' || me.act.k === 'untq' ? [0.1, 0.1, 0.1] : me.act.k === 'medkit' ? [0.7, 0.15, 0.12] : [0.9, 0.88, 0.82]); m.box(H, 0.05, -0.03, 0.05, 0.03, 0.03, 0.03, skin); }
}
function draw() {
  const w = cv.width = innerWidth * (devicePixelRatio > 1 ? 1.5 : 1) | 0, h = cv.height = innerHeight * (devicePixelRatio > 1 ? 1.5 : 1) | 0; hud.width = innerWidth; hud.height = innerHeight;
  if (!M) { gfx.begin(w, h, { fog: [0.1, 0.1, 0.1], sunc: [1, 1, 1], amb: [1, 1, 1] }); return; }
  const E = M.env; gfx.begin(w, h, E); const fov = (crawling() ? 70 : 74 - me.ads * 22) * Math.PI / 180, proj = M4.persp(fov, w / h, 0.05, 260);
  const sk = shake > 0 ? shake * 0.02 : 0; shake = Math.max(0, shake - 0.016);
  const eye = [me.x, me.y + eyeH() + (me.spd > 0.2 ? Math.abs(Math.sin(me.phase)) * 0.035 * (1 - me.ads) : 0), me.z];
  const f = aimDir((Math.random() - 0.5) * sk + me.recx * 0.5, me.rec * 0.5 + (Math.random() - 0.5) * sk), vp = M4.mul(proj, M4.look(eye, [eye[0] + f[0], eye[1] + f[1], eye[2] + f[2]]));
  gfx.pass(vp, eye, E.sun, E.fr); gfx.drawStatic(); dyn.clear();
  for (const fo of foes) figure(dyn, fo); myBody(dyn);
  for (const c of M.crates) if (!c.body) { const B = M4.basis(c.yaw || 0, c.x, 0, c.z); if (c.kind === 'crate') { dyn.box(B, 0, 0.25, 0, 0.4, 0.25, 0.3, SIM.COL.crate); dyn.box(B, 0, c.searched ? 0.62 : 0.52, c.searched ? -0.25 : 0, 0.42, 0.03, 0.32, [0.38, 0.32, 0.18]); } else { dyn.box(B, 0, 0.18, 0, 0.3, 0.18, 0.22, c.searched ? [0.25, 0.25, 0.22] : [0.32, 0.38, 0.26]); dyn.box(B, 0, 0.38, 0, 0.12, 0.03, 0.03, [0.15, 0.15, 0.15]); }
    if (!c.searched) dyn.box(B, 0, 0.9 + Math.sin(clock * 3) * 0.05, 0, 0.03, 0.03, 0.03, [0.95, 0.8, 0.4], 1); }
  const fl = 0.7 + Math.sin(clock * 23) * 0.15 + Math.sin(clock * 7) * 0.1; dyn.box(null, M.exit.x, 0.15, M.exit.z + 1.4, 0.06, 0.15, 0.06, [1, 0.35 * fl, 0.1], 1); dyn.box(null, M.exit.x, 2.2 + Math.sin(clock * 2) * 0.2, M.exit.z, 0.12, 0.12, 0.12, [1, 0.5, 0.15], 1);
  dyn.box(null, M.exit.x, 0.03, M.exit.z, 2.4, 0.02, 2.4, [0.9, 0.5, 0.2], 0.35);
  for (const p of fx) dyn.box(null, p.x, p.y, p.z, 0.03, 0.03, 0.03, p.col);
  for (const t of tracers) { const d = [t.b[0] - t.a[0], t.b[1] - t.a[1], t.b[2] - t.a[2]], L = Math.hypot(d[0], d[1], d[2]); dyn.box(M4.align(t.a, d), L / 2, 0, 0, L / 2, 0.012, 0.012, [1, 0.9, 0.5], 1); }
  gfx.drawMesh(dyn);
  gfx.clearDepth(); const vproj = M4.persp(62 * Math.PI / 180 - me.ads * 0.2, w / h, 0.01, 10); const v3 = M4.look([0, 0, 0], f); const sunV = [v3[0] * E.sun[0] + v3[4] * E.sun[1] + v3[8] * E.sun[2], v3[1] * E.sun[0] + v3[5] * E.sun[1] + v3[9] * E.sun[2], v3[2] * E.sun[0] + v3[6] * E.sun[1] + v3[10] * E.sun[2]];
  gfx.pass(vproj, [0, 0, 0], sunV, [100, 200]); vm.clear(); viewModel(vm); gfx.drawMesh(vm);
  drawHud();
}
function drawHud() {
  const c = hx, w = hud.width, h = hud.height, b = S.body, inv = S.inv; c.clearRect(0, 0, w, h);
  const hpF = clamp(b.hp / 100, 0, 1); const vg = c.createRadialGradient(w / 2, h / 2, h * 0.3, w / 2, h / 2, h * 0.8); const red = clamp((1 - hpF) * 0.6 + hurtFlash * 0.5, 0, 0.85);
  vg.addColorStop(0, 'rgba(90,0,0,0)'); vg.addColorStop(1, 'rgba(90,0,0,' + red + ')'); c.fillStyle = vg; c.fillRect(0, 0, w, h); hurtFlash = Math.max(0, hurtFlash - 0.03);
  if (crawling()) { c.fillStyle = 'rgba(0,0,0,0.25)'; c.fillRect(0, 0, w, h); }
  if (me.ads < 0.5) { c.strokeStyle = 'rgba(240,230,200,0.8)'; c.lineWidth = 1.5; const g = 6 + me.spd * 3 + (inv.weps[me.slot] ? swayAmp(W[inv.weps[me.slot].id]) * 400 : 0); c.beginPath(); for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) { c.moveTo(w / 2 + dx * g, h / 2 + dy * g); c.lineTo(w / 2 + dx * (g + 6), h / 2 + dy * (g + 6)); } c.stroke(); }
  c.font = '15px Georgia, serif'; c.fillStyle = '#efe6cf'; c.textAlign = 'left';
  c.fillText('DAY ' + S.day + ' / 10  \u00B7  ' + SIM.THEMES[M.theme].name, 18, 28);
  const lead = Math.round(M.exit.x - me.x); c.fillText('Road sign ' + Math.max(0, lead) + ' m east', 18, 48);
  const heading = ((me.yaw * 180 / Math.PI) % 360 + 360) % 360; const dirs = ['E', 'SE', 'S', 'SW', 'W', 'NW', 'N', 'NE']; c.textAlign = 'center'; c.fillText(dirs[Math.round(heading / 45) % 8], w / 2, 26);
  c.textAlign = 'left'; const y0 = h - 110;
  c.fillStyle = 'rgba(0,0,0,0.45)'; c.fillRect(14, y0 - 4, 260, 98); c.fillStyle = '#5a0b08'; c.fillRect(22, y0 + 4, 200, 10); c.fillStyle = hpF > 0.2 ? '#c9a24a' : '#d33'; c.fillRect(22, y0 + 4, 200 * hpF, 10);
  c.fillStyle = '#334'; c.fillRect(22, y0 + 18, 200, 4); c.fillStyle = '#9bc'; c.fillRect(22, y0 + 18, 200 * me.wind, 4);
  c.fillStyle = '#efe6cf'; c.fillText(Math.max(0, b.hp).toFixed(0) + ' hp' + (SIM.bleedRate(b) > 0 ? '   bleeding ' + SIM.bleedRate(b).toFixed(2) + '/s' : ''), 228, y0 + 14);
  let yy = y0 + 40; for (const wd of b.wounds.slice(-4)) { const tq = b.tq[wd.zone + wd.side]; c.fillStyle = wd.state === 'open' && !tq ? '#ff6a55' : tq ? '#e0b040' : '#b9b3a0'; c.fillText((wd.state === 'open' && !tq ? '\u25CF ' : '\u25CB ') + wd.zone + ' ' + wd.side + (tq ? ' tourniquet' : wd.state === 'open' ? ' ' + wd.bleed.toFixed(2) + '/s' : wd.treated ? ' treated' : ' dressed'), 22, yy); yy += 16; }
  if (!b.wounds.length) { c.fillStyle = '#b9b3a0'; c.fillText('unhurt', 22, yy); }
  c.textAlign = 'right'; c.fillStyle = 'rgba(0,0,0,0.45)'; c.fillRect(w - 274, y0 - 4, 260, 98); c.fillStyle = '#efe6cf';
  const wp = inv.weps[me.slot]; if (wp) { const d = W[wp.id]; c.font = '22px Georgia, serif'; c.fillText(wp.mag + ' / ' + (inv.ammo[d.cal] || 0), w - 22, y0 + 22); c.font = '15px Georgia, serif'; c.fillText(d.name + (me.reload > 0 ? '  reloading' : ''), w - 22, y0 + 42); }
  c.fillText((inv.weps[1 - me.slot] ? (2 - me.slot) + ': ' + W[inv.weps[1 - me.slot].id].name + '   ' : '') + 'load ' + load().toFixed(1) + ' kg', w - 22, y0 + 60);
  c.fillText('B dressing ' + inv.dressing + '  T tq ' + inv.tq + '  H kit ' + inv.medkit + '  food ' + inv.food, w - 22, y0 + 80);
  c.textAlign = 'center'; if (me.prompt) { c.fillStyle = '#ffe9b0'; c.fillText(me.prompt, w / 2, h / 2 + 60); if (me.hold > 0) { c.fillStyle = '#ffe9b0'; c.fillRect(w / 2 - 50, h / 2 + 68, 100 * me.hold / me.holdNeed, 4); } }
  if (me.act) { c.fillStyle = '#fff'; c.fillText(SIM.MED[me.act.k] ? SIM.MED[me.act.k].name + '\u2026' : 'Loosening\u2026', w / 2, h / 2 + 90); c.fillRect(w / 2 - 50, h / 2 + 98, 100 * me.act.t / me.act.dur, 4); }
  if (crawling()) { c.fillStyle = '#ff6a55'; c.fillText('You are down. Crawl, dress the wounds, or die here.', w / 2, h / 2 - 80); }
  c.textAlign = 'left'; let my = 80; for (const m of msgs) { const age = clock - m.at; if (age > 7) continue; c.fillStyle = 'rgba(239,230,207,' + clamp(1.5 - age / 5, 0, 1) + ')'; c.fillText(m.t, 18, my); my += 18; }
  let alert = 0; for (const f of foes) if (!f.dead && !f.down) alert = Math.max(alert, f.state === 'engage' ? 2 : f.state === 'alert' ? 1 : f.aw > 0.2 ? 0.5 : 0);
  if (alert) { c.textAlign = 'center'; c.fillStyle = alert >= 2 ? '#ff6a55' : '#e0b040'; c.fillText(alert >= 2 ? '\u25B2 SEEN' : alert >= 1 ? '\u25B3 they heard something' : '\u00B7 watched', w / 2, 48); }
}
let last = performance.now(), beat = 0;
function frame(now) { const dt = Math.min(0.05, (now - last) / 1000); last = now;
  if (phase === 'map' && !paused) { clock += dt; me.revealed = (me.revealed || 0) - dt; updateMe(dt); if (phase === 'map') for (const f of foes) updateFoe(f, dt);
    for (const p of fx) { p.t -= dt; p.vy -= 6 * dt; p.x += p.vx * dt; p.y = Math.max(0.01, p.y + p.vy * dt); p.z += p.vz * dt; } fx = fx.filter(function (p) { return p.t > 0; }); tracers.forEach(function (t) { t.t -= dt; }); tracers = tracers.filter(function (t) { return t.t > 0; });
    beat -= dt; if (S.body.hp < 40 && beat <= 0) { beat = 0.45 + S.body.hp / 80; tone(55, 0.12, 0.25); } if (SIM.bleedRate(S.body) > 0 && Math.random() < dt * SIM.bleedRate(S.body)) fx.push({ x: me.x, y: me.y + 0.8, z: me.z, vx: 0, vy: 0, vz: 0, t: 0.8, col: [0.5, 0.03, 0.03] }); }
  if (phase === 'map' || phase === 'camp' || phase === 'dead') draw(); requestAnimationFrame(frame); }
ov.innerHTML = '<h1>Ten Days Out</h1><p>One life. Ten days of road east to the Line. Every wound you take comes with you to the next day; every round you fire tells the road where you are.</p><p>Scavenge what you need, dress what bleeds, and decide each time whether a fight is worth it.</p><button id="go">Set out (Enter)</button> <a href="../index.html">Lobby</a>' + HELP;
document.getElementById('go').onclick = restart; requestAnimationFrame(frame);
window.__road = { get S() { return S; }, get M() { return M; }, get foes() { return foes; } };
})();
