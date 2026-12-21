/* BREACH core — world, kill-house generator, ballistics, doors, hostiles.
 * Headless: node tests.js and test.html run it without a canvas.
 * Ported from Gunfight (games/gunfight): see README "Provenance". */
(function (root) {
'use strict';
const C = 0.25, SLAB = 0.6, NS = 4, WALL_H = SLAB * NS, FOV = 80 * Math.PI / 180;
const AIR = 1.225; // ballistics.ron air_density_kg_m3

// materials.ron rows (density, strength_j_m3, hardness, brittle). "block" borrows brick's row.
const MATS = [null,
  { id: 'plywood',  rho: 500,  S: 19e6,  hard: 0.15, brittle: false, col: [182, 146, 100], snd: 'wood' },
  { id: 'block',    rho: 1900, S: 55e6,  hard: 0.45, brittle: true,  col: [150, 148, 140], snd: 'stone' },
  { id: 'concrete', rho: 2400, S: 300e6, hard: 0.55, brittle: true,  col: [116, 119, 123], snd: 'stone' },
  { id: 'door',     rho: 500,  S: 19e6,  hard: 0.15, brittle: false, col: [124, 80, 50],   snd: 'wood' },
  { id: 'steel',    rho: 7800, S: 1.4e9, hard: 0.6,  brittle: false, col: [84, 98, 110],   snd: 'metal' },
];
const M = { plywood: 1, block: 2, concrete: 3, door: 4, steel: 5 };
// Cd: matter_drag_coefficients; air: drag_coefficients (ballistics.ron).
const ROUNDS = {
  r556:  { name: '5.56',          m: 0.004,  d: 0.0057, E: 1700, Cd: 1.3,  air: 0.25 },
  r762:  { name: '7.62',          m: 0.0097, d: 0.0078, E: 3300, Cd: 1.3,  air: 0.25 },
  r9:    { name: '9mm',           m: 0.008,  d: 0.009,  E: 480,  Cd: 0.75, air: 0.40 },
  r9smg: { name: '9mm SMG',       m: 0.008,  d: 0.009,  E: 620,  Cd: 0.75, air: 0.40 },
  r357:  { name: '.357',          m: 0.0103, d: 0.009,  E: 1000, Cd: 0.75, air: 0.40 },
  buck:  { name: '12ga Buckshot', m: 0.0035, d: 0.0084, E: 280,  Cd: 0.5,  air: 0.47, pellets: 9 },
  slug:  { name: '12ga Slug',     m: 0.0283, d: 0.018,  E: 3260, Cd: 0.75, air: 0.55 },
};
// archetypes.ron (pace Creep 1.4 / Walk 3 / Run 5.5) + gunfight.ron cqb weights.
const ARCH = {
  'enemy.pistol_rusher': { label: 'pistol rusher', pace: 5.5, refire: 0.55, aim: 1.0, shaken: 2.0, suppress: 0.15, holdBreak: 6,   round: 'r9',    burst: 1, hp: 100, vest: [150, 46, 40],  pants: [52, 52, 62] },
  'enemy.smg_rusher':    { label: 'smg rusher',    pace: 5.5, refire: 0.5,  aim: 1.0, shaken: 1.5, suppress: 0.4,  holdBreak: 6.5, round: 'r9smg', burst: 3, hp: 100, vest: [72, 76, 84],   pants: [40, 42, 46] },
  'enemy.breacher':      { label: 'breacher',      pace: 5.5, refire: 0.65, aim: 1.0, shaken: 1.5, suppress: 0.35, holdBreak: 6,   round: 'buck',  burst: 1, hp: 110, vest: [200, 112, 38], pants: [60, 58, 50] },
  'enemy.rifleman':      { label: 'rifleman',      pace: 3.0, refire: 0.55, aim: 1.0, shaken: 2.0, suppress: 0.45, holdBreak: 10,  round: 'r556',  burst: 1, hp: 100, vest: [88, 98, 62],   pants: [70, 74, 54] },
  'enemy.heavy':         { label: 'heavy',         pace: 3.0, refire: 0.6,  aim: 0.9, shaken: 1.0, suppress: 0.75, holdBreak: 12,  round: 'r762',  burst: 4, hp: 170, armour: 0.5, vest: [38, 42, 46], pants: [34, 36, 40] },
};
const CQB_ARCH = [['enemy.pistol_rusher', 2.0], ['enemy.smg_rusher', 1.5], ['enemy.breacher', 1.0], ['enemy.rifleman', 1.0], ['enemy.heavy', 0.3]];
const POSTURES = [['Ambush', 3.0], ['Guard', 0.5], ['Free', 1.0]];
const DOORS = [['Hinged', 4.0], ['Heavy', 1.0], ['Broken', 2.0]];
// appearance.ron likelihoods (RGB ours).
const SKIN = [[[236, 208, 190], .08], [[228, 190, 165], .14], [[214, 172, 142], .15], [[196, 160, 120], .13], [[178, 140, 100], .12], [[160, 116, 80], .11], [[128, 88, 60], .10], [[96, 64, 44], .09], [[66, 44, 32], .08]];
const HAIR = [[[20, 18, 18], .24], [[52, 36, 26], .22], [[86, 58, 36], .15], [[120, 90, 60], .10], [[160, 130, 80], .08], [[200, 170, 110], .06], [[150, 70, 34], .05], [[130, 130, 130], .06], [[220, 220, 220], .04]];
const WEAPONS = [
  { id: 'weapon.maple_m4', name: 'Maple M4', kind: 'rifle', round: 'r556', cap: 30, reserve: 150, cycle: 0.075, modes: ['AUTO', 'SEMI'], reload: 2.1, spread: 0.004, recoil: 0.022 },
  { id: 'weapon.grouse_pump', name: 'Grouse 12', kind: 'shotgun', round: 'buck', cap: 6, reserve: 30, alt: 'slug', altReserve: 10, cycle: 0.8, modes: ['BUCK', 'SLUG'], reload: 0.5, perShell: true, spread: 0.05, recoil: 0.08 },
  { id: 'weapon.magpie357', name: 'Magpie .357', kind: 'revolver', round: 'r357', cap: 6, reserve: 36, cycle: 0.24, modes: ['SEMI'], reload: 2.4, spread: 0.006, recoil: 0.06 },
];

function rng(seed) { let s = (seed >>> 0) || 0x9e3779b9; return function () { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; }; }
function pick(R, list) { let t = 0; for (const e of list) t += e[1]; let r = R() * t; for (const e of list) { r -= e[1]; if (r <= 0) return e[0]; } return list[list.length - 1][0]; }
function hash3(a, b, c) { let h = (Math.imul(a | 0, 374761393) + Math.imul(b | 0, 668265263) + Math.imul(c | 0, 1442695041)) | 0; h = Math.imul(h ^ (h >>> 13), 1274126177); h ^= h >>> 16; return (h >>> 0) / 4294967296; }
function clamp(x, a, b) { return x < a ? a : x > b ? b : x; }
function angDiff(a, b) { let d = a - b; while (d > Math.PI) d -= 2 * Math.PI; while (d < -Math.PI) d += 2 * Math.PI; return d; }
function rgb(r, g, b) { return (255 << 24 | (clamp(b | 0, 0, 255) << 16) | (clamp(g | 0, 0, 255) << 8) | clamp(r | 0, 0, 255)) >>> 0; }
function gauss(R) { return (R() + R() + R() - 1.5) * 1.15; }

// The matter law in materials.ron: dE/dx = -(S*A + rho*Cd*A*E/m), solved exactly:
// E(x) = (E0 + a/b) e^{-bx} - a/b. Gunfight's decide() only lets a round on
// with residual_j > 30 J (rounds/mod.rs can_penetrate), so neither do we.
function through(E, rho, S, x, r) {
  const A = Math.PI * r.d * r.d / 4, a = S * A, b = rho * r.Cd * A / r.m, k = a / b;
  const e = (E + k) * Math.exp(-b * x) - k;
  return e > 30 ? e : 0;
}
// Air drag over distance (quadratic drag: v(x) = v0 e^{-kx}, E ~ v^2).
function airLoss(E, r, x) { const A = Math.PI * r.d * r.d / 4, k = 0.5 * AIR * r.air * A / r.m; return E * Math.exp(-2 * k * x); }

function World(w, h) {
  this.w = w; this.h = h; const n = w * h;
  this.mat = new Uint8Array(n); this.sl = new Uint8Array(n); this.th = new Float32Array(n);
  this.dmg = new Float32Array(n * NS); this.door = new Int16Array(n).fill(-1); this.floor = new Uint8Array(n); this.doors = [];
}
World.prototype.idx = function (cx, cy) { return (cx < 0 || cy < 0 || cx >= this.w || cy >= this.h) ? -1 : cy * this.w + cx; };
World.prototype.at = function (x, y) { return this.idx(Math.floor(x / C), Math.floor(y / C)); };
World.prototype.put = function (cx, cy, m, t, mask) {
  const i = this.idx(cx, cy); if (i < 0) return -1;
  this.mat[i] = m; this.th[i] = t; this.sl[i] = mask === undefined ? 15 : mask; this.door[i] = -1;
  for (let k = 0; k < NS; k++) this.dmg[i * NS + k] = 0; return i;
};
World.prototype.thr = function (i) { const Mt = MATS[this.mat[i]]; return Mt ? Math.max(150, Mt.S * this.th[i] * 1e-3) : 1; };
World.prototype.band = function (i, z0, z1) {
  const s = this.sl[i]; if (!s) return 0; let m = 0;
  for (let k = 0; k < NS; k++) if ((s >> k & 1) && k * SLAB + SLAB > z0 && k * SLAB < z1) m |= 1 << k;
  return m;
};
function wallLine(W, x0, y0, x1, y1, m, t) {
  if (Math.abs(x1 - x0) < Math.abs(y1 - y0)) { const cx = Math.floor(x0 / C); for (let cy = Math.floor(Math.min(y0, y1) / C); cy <= Math.floor(Math.max(y0, y1) / C); cy++) W.put(cx, cy, m, t); }
  else { const cy = Math.floor(y0 / C); for (let cx = Math.floor(Math.min(x0, x1) / C); cx <= Math.floor(Math.max(x0, x1) / C); cx++) W.put(cx, cy, m, t); }
}
function makeDoor(W, cells, type, x, y) {
  const d = { id: W.doors.length, cells, type, open: false, broken: type === 'Broken', kicks: 0, save: [], x, y };
  for (const i of cells) {
    if (type === 'Broken') { W.mat[i] = 0; W.sl[i] = 0; }
    else { W.mat[i] = type === 'Heavy' ? M.steel : M.door; W.th[i] = type === 'Heavy' ? 0.003 : 0.04; W.sl[i] = 15; }
    for (let k = 0; k < NS; k++) W.dmg[i * NS + k] = 0; W.door[i] = d.id;
  }
  W.doors.push(d); return d;
}

// gunfight.ron cqb: KillHouse(room_m: (3.4, 7.0), extra_doors: 0.25), sites (2, 3),
// gap_m 8, most_length_m 134, blind Wall("concrete") 0.3 x 4 m 1.5 m east of the start.
function genMap(seed, level) {
  const R = rng((seed * 2654435761 + 17) >>> 0); level = level || 0;
  const sites = 2 + (R() < 0.5 ? 1 : 0), houses = []; let x = 8;
  for (let s = 0; s < sites; s++) { const w = 22 + Math.floor(R() * 8), h = 15 + Math.floor(R() * 5); if (x + w > 134) break; houses.push({ x0: x, w, h }); x += w + 8; }
  const HH = 32, W = new World(Math.ceil(x / C), Math.ceil(HH / C));
  for (let cx = 0; cx < W.w; cx++) { W.put(cx, 0, M.concrete, 0.3); W.put(cx, W.h - 1, M.concrete, 0.3); }
  for (let cy = 0; cy < W.h; cy++) { W.put(0, cy, M.concrete, 0.3); W.put(W.w - 1, cy, M.concrete, 0.3); }
  // Start just inside the blind so the player can see the approach on the left.
  const start = { x: 2, y: HH / 2 + 1.8, yaw: 0 };
  wallLine(W, 3.5, HH / 2 - 2, 3.5, HH / 2 + 2, M.concrete, 0.3);
  const rooms = [], doorPts = [];
  function placeDoor(vert, line, lo, hi) {
    const span = hi - lo - 1.6; if (span < 0) return;
    for (let t = 0; t < 8; t++) {
      const a = Math.floor(lo + 0.6 + R() * span); if (a < lo + 0.3 || a + 1 > hi - 0.3) continue;
      const cells = [];
      for (let k = 0; k < 4; k++) { const al = Math.floor(a / C) + k; const i = vert ? W.idx(Math.floor(line / C), al) : W.idx(al, Math.floor(line / C)); if (i >= 0) cells.push(i); }
      const p = vert ? { x: line, y: a + 0.5 } : { x: a + 0.5, y: line };
      makeDoor(W, cells, pick(R, DOORS), p.x, p.y); doorPts.push(p); return;
    }
  }
  function blocked(vert, line, lo, hi) {
    for (const p of doorPts) {
      if (vert && Math.abs(p.x - line) < 1.0 && (Math.abs(p.y - lo) < 0.4 || Math.abs(p.y - hi) < 0.4)) return true;
      if (!vert && Math.abs(p.y - line) < 1.0 && (Math.abs(p.x - lo) < 0.4 || Math.abs(p.x - hi) < 0.4)) return true;
    }
    return false;
  }
  function split(r, depth, house) {
    const canX = r.w > 6.8, canY = r.h > 6.8;
    if ((!canX && !canY) || (depth > 1 && r.w < 9 && r.h < 9 && R() < 0.35)) { rooms.push(Object.assign({ house }, r)); return; }
    const vert = canX && (!canY || r.w >= r.h), len = vert ? r.w : r.h;
    let at = 0, ok = false;
    for (let t = 0; t < 8 && !ok; t++) { at = 3.4 + R() * (len - 6.8); ok = !blocked(vert, vert ? r.x + at : r.y + at, vert ? r.y : r.x, vert ? r.y + r.h : r.x + r.w); }
    if (!ok) { rooms.push(Object.assign({ house }, r)); return; }
    const inner = R() < 2 / 3 ? { m: M.plywood, t: 0.018 } : { m: M.block, t: 0.1 };
    if (vert) {
      const wx = r.x + at; wallLine(W, wx, r.y, wx, r.y + r.h, inner.m, inner.t);
      placeDoor(true, wx, r.y, r.y + r.h); if (R() < 0.25) placeDoor(true, wx, r.y, r.y + r.h);
      split({ x: r.x, y: r.y, w: at, h: r.h }, depth + 1, house); split({ x: wx, y: r.y, w: r.w - at, h: r.h }, depth + 1, house);
    } else {
      const wy = r.y + at; wallLine(W, r.x, wy, r.x + r.w, wy, inner.m, inner.t);
      placeDoor(false, wy, r.x, r.x + r.w); if (R() < 0.25) placeDoor(false, wy, r.x, r.x + r.w);
      split({ x: r.x, y: r.y, w: r.w, h: at }, depth + 1, house); split({ x: r.x, y: wy, w: r.w, h: r.h - at }, depth + 1, house);
    }
  }
  houses.forEach(function (H, hi) {
    H.y0 = Math.floor((HH - H.h) / 2);
    const x0 = H.x0, y0 = H.y0, x1 = x0 + H.w, y1 = y0 + H.h;
    for (let cy = Math.floor((y0 - 2) / C); cy <= Math.floor((y1 + 2) / C); cy++) for (let cx = Math.floor((x0 - 2) / C); cx <= Math.floor((x1 + 2) / C); cx++) {
      const i = W.idx(cx, cy); if (i < 0) continue; const inside = cx * C >= x0 && cx * C <= x1 && cy * C >= y0 && cy * C <= y1; W.floor[i] = inside ? 1 : Math.max(W.floor[i], 2);
    }
    const outer = R() < 2 / 3 ? M.block : M.concrete;
    wallLine(W, x0, y0, x1, y0, outer, 0.2); wallLine(W, x0, y1, x1, y1, outer, 0.2); wallLine(W, x0, y0, x0, y1, outer, 0.2); wallLine(W, x1, y0, x1, y1, outer, 0.2);
    placeDoor(true, x0, y0, y1); placeDoor(true, x1, y0, y1); if (R() < 0.6) placeDoor(false, R() < 0.5 ? y0 : y1, x0, x1);
    split({ x: x0, y: y0, w: H.w, h: H.h }, 0, hi);
  });
  const spawns = [];
  houses.forEach(function (H, hi) {
    const mine = rooms.filter(r => r.house === hi);
    const n = Math.min(16 - spawns.length, 3 + (R() < 0.5 ? 1 : 0) + Math.floor(level / 2)); // hostiles (3, 4), most_hostiles 16
    for (let k = 0; k < n; k++) for (let t = 0; t < 30; t++) {
      const r = mine[Math.floor(R() * mine.length)], sx = r.x + 0.8 + R() * (r.w - 1.6), sy = r.y + 0.8 + R() * (r.h - 1.6);
      let free = true;
      for (let oy = -2; oy <= 2 && free; oy++) for (let ox = -2; ox <= 2; ox++) { const i = W.at(sx + ox * C, sy + oy * C); if (i < 0 || W.sl[i]) { free = false; break; } }
      if (!free || spawns.some(s => Math.hypot(s.x - sx, s.y - sy) < 1.2)) continue;
      spawns.push({ x: sx, y: sy, arch: pick(R, CQB_ARCH), posture: pick(R, POSTURES), face: Math.PI + (R() - 0.5) * 2, skin: pick(R, SKIN), hair: pick(R, HAIR) });
      break;
    }
  });
  return { W, houses, rooms, start, spawns, seed, HH };
}

function newGame(seed, level) {
  const map = genMap(seed, level);
  const P = { isPlayer: true, x: map.start.x, y: map.start.y, z: 0, vx: 0, vy: 0, vz: 0, yaw: 0, pitchA: 0, eye: 1.62, h: 1.77, r: 0.25, hp: 100, armour: 0.45,
    onGround: true, slide: 0, wasCrouch: false, lean: 0, wi: 0, weapons: WEAPONS.map(w => ({ def: w, mag: w.cap, reserve: w.reserve, altReserve: w.altReserve || 0, mode: 0 })),
    cool: 0, reload: 0, swap: 0, kick: 0, kickCd: 0, charges: 2, bandages: 2, heal: 0, bob: 0, stepT: 0, recoil: 0, bloom: 0, flash: 0, hurtT: 0, ads: 0, trigger: false, pump: 0, hurtDir: 0 };
  const G = { seed, level: level || 0, map, W: map.W, t: 0, p: P, enemies: [], actors: [P], parts: [], tracers: [], events: [], charges: [], state: 'play',
    keys: {}, pressed: new Set(), mouse: false, mouseR: false, stats: { shots: 0, hits: 0, kills: 0, broken: 0, doors: 0, time: 0 }, msg: '', msgT: 0, flowT: 0, shake: 0, R: rng(seed ^ 0x51ed) };
  for (const s of map.spawns) {
    const A = ARCH[s.arch];
    const e = { x: s.x, y: s.y, z: 0, h: 1.8, r: 0.26, hp: A.hp, armour: A.armour || 0, A, arch: s.arch, posture: s.posture, face: s.face, alert: false, seen: false,
      cool: 0, react: 0, shaken: 0, losT: G.R() * 0.2, phase: 0, moving: 0, skin: s.skin, hair: s.hair, burst: 0, flash: 0, hitT: 0, dead: false, lkx: 0, lky: 0, lkz: 0, hold: 0, wp: null, fall: 0 };
    G.enemies.push(e); G.actors.push(e);
  }
  flow(G); return G;
}
function say(G, m, t) { G.msg = m; G.msgT = t || 2.5; }
function ev(G, o) { G.events.push(o); }

function debris(G, x, y, z, m, n, vx, vy, big) {
  const Mt = MATS[m] || MATS[3], R = G.R;
  for (let k = 0; k < n && G.parts.length < 1600; k++) { const s = 0.4 + R() * 0.6;
    G.parts.push({ x, y, z, vx: (vx || 0) * (0.3 + R()) + gauss(R) * 1.5, vy: (vy || 0) * (0.3 + R()) + gauss(R) * 1.5, vz: R() * 3, life: 2 + R() * 4,
      c: rgb(Mt.col[0] * s, Mt.col[1] * s, Mt.col[2] * s), s: big ? 0.08 + R() * 0.12 : 0.025 + R() * 0.05, rest: true }); }
}
function dust(G, x, y, z, col, n) { const R = G.R; for (let k = 0; k < n && G.parts.length < 1600; k++) G.parts.push({ x, y, z, vx: gauss(R) * 0.6, vy: gauss(R) * 0.6, vz: R() * 0.8, life: 0.4 + R() * 0.6, c: col, s: 0.05 + R() * 0.06, dust: true }); }
function cellXY(W, i) { return [(i % W.w + 0.5) * C, (Math.floor(i / W.w) + 0.5) * C]; }
function breakSlab(G, i, k, dx, dy) {
  const W = G.W, m = W.mat[i]; W.sl[i] &= ~(1 << k); W.dmg[i * NS + k] = 0;
  const [cx, cy] = cellXY(W, i), cz = k * SLAB + 0.3;
  debris(G, cx, cy, cz, m, 7, dx * 3, dy * 3, true); G.stats.broken++; ev(G, { type: 'break', m, x: cx, y: cy, z: cz });
  // doors::check_damaged: a leaf that has lost >= 12% of itself snaps off its hinge.
  const di = W.door[i];
  if (di >= 0) { const d = W.doors[di]; if (!d.broken && !d.open) { let left = 0; for (const j of d.cells) for (let q = 0; q < NS; q++) left += W.sl[j] >> q & 1;
    if (left < d.cells.length * NS * 0.88) blowDoor(G, d, dx, dy, true); } }
}
function damageSlab(G, i, k, dep, dx, dy, noSpread) {
  const W = G.W; if (!(W.sl[i] >> k & 1)) return false;
  W.dmg[i * NS + k] += dep;
  if (W.dmg[i * NS + k] >= W.thr(i)) { breakSlab(G, i, k, dx || 0, dy || 0); return true; }
  const Mt = MATS[W.mat[i]];
  if (!noSpread && Mt && Mt.brittle && dep > 200) { // brittle: a crater wider than the channel (materials.ron crater_m)
    for (const j of [i - 1, i + 1, i - W.w, i + W.w]) if (j >= 0 && j < W.mat.length && W.mat[j] === W.mat[i]) damageSlab(G, j, k, dep * 0.2, dx, dy, true);
    if (k > 0) damageSlab(G, i, k - 1, dep * 0.2, dx, dy, true); if (k < NS - 1) damageSlab(G, i, k + 1, dep * 0.2, dx, dy, true);
  }
  return false;
}

// One hitscan round: (dx, dy) horizontal unit way, dz climb per horizontal metre.
// Like rounds::leg: the first person before the first run of matter is struck;
// a run is decided by energy and incidence (penetrate / ricochet / stop).
function trace(G, ox, oy, oz, dx, dy, dz, round, shooter, maxD, dry) {
  const W = G.W; maxD = maxD || 90;
  const res = { hits: [], impacts: [], layers: 0, E: round.E, ex: ox, ey: oy, ez: oz }, cand = [];
  if (!dry) for (const a of G.actors) {
    if (a === shooter || a.dead) continue;
    const fx = a.x - ox, fy = a.y - oy, tc = fx * dx + fy * dy; if (tc < 0) continue;
    const px = fx - tc * dx, py = fy - tc * dy, d2 = px * px + py * py, r = a.r; if (d2 > r * r) continue;
    const t = Math.max(0, tc - Math.sqrt(r * r - d2)), z = oz + dz * t; if (z < a.z || z > a.z + a.h) continue;
    cand.push({ t, a, z });
  }
  cand.sort((p, q) => p.t - q.t);
  let ci = 0, E = round.E, Et = 0, cx = Math.floor(ox / C), cy = Math.floor(oy / C);
  const sx = dx > 0 ? 1 : -1, sy = dy > 0 ? 1 : -1, tdx = dx !== 0 ? Math.abs(C / dx) : 1e30, tdy = dy !== 0 ? Math.abs(C / dy) : 1e30;
  let tmx = dx > 0 ? ((cx + 1) * C - ox) / dx : dx < 0 ? (cx * C - ox) / dx : 1e30, tmy = dy > 0 ? ((cy + 1) * C - oy) / dy : dy < 0 ? (cy * C - oy) / dy : 1e30;
  let t0 = 0, side = -1, lastM = 0, lastEnd = -1, first = true, tEnd = 0;
  const at = t => { const e = airLoss(E, round, t - Et); E = e; Et = t; };
  while (t0 < maxD && E > 0) {
    const t1 = Math.min(tmx, tmy);
    while (ci < cand.length && cand[ci].t < t1 && E > 0) {
      const c = cand[ci++], a = c.a, zr = (c.z - a.z) / a.h; at(c.t);
      const zone = zr > 0.84 ? 'head' : zr < 0.48 ? 'legs' : 'torso', th = zone === 'head' ? 0.17 : zone === 'legs' ? 0.14 : 0.26;
      const Eo = through(E, 1000, 0.1e6, th, round); // materials.ron tissue
      let dep = E - Eo; if (zone === 'torso' && a.armour) dep *= 1 - a.armour;
      const dmg = dep * 0.075 * (zone === 'head' ? 2.4 : zone === 'legs' ? 0.7 : 1);
      res.hits.push({ a, zone, dmg }); hurt(G, a, dmg, shooter, zone, dx, dy); E = Eo; tEnd = c.t;
    }
    if (E <= 0) break;
    const i = W.idx(cx, cy); if (i < 0) break;
    const zm = oz + dz * (t0 + t1) * 0.5;
    if (zm <= 0) { const tf = dz < 0 ? -oz / dz : t1; res.impacts.push({ x: ox + dx * tf, y: oy + dy * tf, z: 0.01, m: 0, floor: true }); E = 0; tEnd = tf; break; }
    if (zm > WALL_H + 0.6 && dz > 0) { tEnd = t1; break; }
    const k = Math.floor(zm / SLAB);
    if (!first && k >= 0 && k < NS && (W.sl[i] >> k & 1)) {
      const m = W.mat[i];
      if (m === lastM && Math.abs(t0 - lastEnd) < 1e-6) lastEnd = t1;
      else {
        at(t0); res.layers++;
        const Mt = MATS[m], cosi = side === 0 ? Math.abs(dx) : side === 1 ? Math.abs(dy) : 1;
        const theta = Math.acos(Math.min(1, cosi)), crit = Math.PI / 2 * (1 - Mt.hard * 0.45); // ricochet_hardness_reach
        const hx = ox + dx * t0, hy = oy + dy * t0, hz = oz + dz * t0;
        if (theta > crit) { if (!dry) damageSlab(G, i, k, E * 0.1, dx, dy); res.impacts.push({ x: hx, y: hy, z: hz, m, ric: true }); E = 0; tEnd = t0; break; }
        const Eo = through(E, Mt.rho, Mt.S, W.th[i] / Math.max(cosi, 0.3), round);
        res.impacts.push({ x: hx, y: hy, z: hz, m, exit: Eo > 0 });
        if (!dry) damageSlab(G, i, k, E - Eo, dx, dy);
        E = Eo; lastM = m; lastEnd = t1; tEnd = t0; if (E <= 0) break;
      }
    } else lastM = 0;
    first = false; t0 = t1; tEnd = t1;
    if (tmx < tmy) { tmx += tdx; cx += sx; side = 0; } else { tmy += tdy; cy += sy; side = 1; }
  }
  res.E = E; res.ex = ox + dx * tEnd; res.ey = oy + dy * tEnd; res.ez = oz + dz * tEnd; return res;
}
// rounds::can_penetrate: up to 2 layers between shooter and target, each must leave > 30 J.
function canPenetrate(G, round, ox, oy, oz, tx, ty, tz) {
  const hd = Math.hypot(tx - ox, ty - oy) || 0.1, r = trace(G, ox, oy, oz, (tx - ox) / hd, (ty - oy) / hd, (tz - oz) / hd, round, null, hd, true);
  return r.layers <= 2 && r.E > 0;
}

function hurt(G, a, dmg, src, zone, dx, dy) {
  if (a.dead) return;
  a.hp -= dmg; a.hitT = 0.15;
  if (a.isPlayer) { a.hurtT = 0.4; if (src) a.hurtDir = Math.atan2(src.y - a.y, src.x - a.x); ev(G, { type: 'phurt', dmg });
    if (a.hp <= 0 && G.state === 'play') { a.hp = 0; G.state = 'dead'; ev(G, { type: 'pdead' }); } return; }
  G.stats.hits++; a.alert = true;
  if (src) { a.lkx = src.x; a.lky = src.y; a.lkz = (src.z || 0) + 1.3; }
  a.shaken = dmg > 12 ? a.A.shaken : 0.3; // archetypes.ron shaken_s
  if (src && src.isPlayer) ev(G, { type: 'hit', head: zone === 'head', kill: a.hp <= 0 });
  dust(G, a.x, a.y, a.z + a.h * (zone === 'head' ? 0.9 : zone === 'legs' ? 0.3 : 0.65), rgb(140, 20, 24), 6);
  if (a.hp <= 0) { a.dead = true; a.fall = Math.atan2(dy || 0, dx || 1); G.stats.kills++; ev(G, { type: 'kill', x: a.x, y: a.y });
    if (G.state === 'play' && G.enemies.every(e => e.dead)) { G.state = 'won'; ev(G, { type: 'won' }); } }
}
function los(W, ax, ay, az, bx, by, bz) {
  const dx = bx - ax, dy = by - ay, dz = bz - az, n = Math.ceil(Math.hypot(dx, dy) / 0.1);
  for (let s = 1; s < n; s++) { const t = s / n, i = W.at(ax + dx * t, ay + dy * t); if (i < 0) return false; const k = Math.floor((az + dz * t) / SLAB); if (k >= 0 && k < NS && (W.sl[i] >> k & 1)) return false; }
  return true;
}

function doorAhead(G, reach) {
  const P = G.p, dx = Math.cos(P.yaw), dy = Math.sin(P.yaw), W = G.W;
  for (let t = 0.2; t < reach; t += 0.08) { const i = W.at(P.x + dx * t, P.y + dy * t); if (i < 0) return null;
    if (W.door[i] >= 0 && !W.doors[W.door[i]].broken) return W.doors[W.door[i]]; if (W.sl[i] & 3) return null; }
  return null;
}
function useDoor(G, d) {
  const W = G.W;
  if (d.open) {
    for (const a of G.actors) if (!a.dead) for (const i of d.cells) { const [cx, cy] = cellXY(W, i); if (Math.hypot(a.x - cx, a.y - cy) < a.r + 0.2) return false; }
    d.cells.forEach((i, k) => { W.sl[i] = d.save[k]; }); d.open = false; ev(G, { type: 'door', kind: 'close', x: d.x, y: d.y });
  } else { d.save = d.cells.map(i => W.sl[i]); d.cells.forEach(i => { W.sl[i] = 0; }); d.open = true; ev(G, { type: 'door', kind: 'open', x: d.x, y: d.y }); }
  return true;
}
function blowDoor(G, d, dx, dy, shot) {
  const W = G.W;
  for (const i of d.cells) { if (W.sl[i]) { const [cx, cy] = cellXY(W, i); debris(G, cx, cy, 1.0, W.mat[i], 6, dx * 7, dy * 7, true); } W.sl[i] = 0; }
  d.broken = true; d.open = false; G.stats.doors++;
  if (!shot) for (const e of G.enemies) if (!e.dead && Math.hypot(e.x - d.x, e.y - d.y) < 2.0) { e.shaken = 1.8; e.alert = true; e.lkx = G.p.x; e.lky = G.p.y; hurt(G, e, 18, G.p, 'torso', dx, dy); }
  ev(G, { type: 'door', kind: shot ? 'snap' : 'kick', x: d.x, y: d.y });
}
function kick(G) {
  const P = G.p; if (P.kickCd > 0) return; P.kickCd = 0.75; P.kick = 0.4;
  const dx = Math.cos(P.yaw), dy = Math.sin(P.yaw), W = G.W; alertAll(G, 16);
  for (let t = 0.2; t < 1.3; t += 0.06) {
    const x = P.x + dx * t, y = P.y + dy * t, i = W.at(x, y); if (i < 0) return;
    if (!(W.sl[i] & 3)) continue;
    const di = W.door[i];
    if (di >= 0 && !W.doors[di].broken) { const d = W.doors[di];
      if (d.type === 'Heavy' && ++d.kicks < 3) { ev(G, { type: 'door', kind: 'thud', x, y, m: M.steel }); say(G, 'Steel door holds (' + d.kicks + '/3) — kick again, or charge it'); G.shake = 0.15; return; }
      blowDoor(G, d, dx, dy, false); G.shake = 0.35; return; }
    const along = Math.abs(dx) > Math.abs(dy) ? W.w : 1; // a boot through a stud wall: the lower slabs of three cells
    for (const j of [i - along, i, i + along]) if (j >= 0 && j < W.mat.length && W.sl[j] && W.door[j] < 0) { damageSlab(G, j, 0, 420, dx, dy, true); damageSlab(G, j, 1, 420, dx, dy, true); }
    ev(G, { type: 'door', kind: 'thud', x, y, m: W.mat[i] }); G.shake = 0.15; return;
  }
  ev(G, { type: 'whiff' });
}
function plantCharge(G) {
  const P = G.p; if (P.charges <= 0) { say(G, 'No charges left'); return; }
  const dx = Math.cos(P.yaw), dy = Math.sin(P.yaw), W = G.W;
  for (let t = 0.2; t < 1.8; t += 0.05) { const x = P.x + dx * t, y = P.y + dy * t, i = W.at(x, y); if (i < 0) return;
    if (W.sl[i] & 3) { P.charges--; G.charges.push({ x: x - dx * 0.08, y: y - dy * 0.08, z: 1.0, t: 3.0, beep: 0 }); say(G, 'Charge set — 3 s. Stack off the wall!'); ev(G, { type: 'plant' }); return; } }
  say(G, 'Face a wall or door within reach to set a charge');
}
function blast(G, c) {
  const W = G.W, r0 = 2.2;
  for (let cy = Math.floor((c.y - r0) / C); cy <= Math.floor((c.y + r0) / C); cy++) for (let cx = Math.floor((c.x - r0) / C); cx <= Math.floor((c.x + r0) / C); cx++) {
    const i = W.idx(cx, cy); if (i < 0 || !W.sl[i] || cx === 0 || cy === 0 || cx === W.w - 1 || cy === W.h - 1) continue;
    const px = (cx + 0.5) * C, py = (cy + 0.5) * C;
    for (let k = 0; k < NS; k++) { if (!(W.sl[i] >> k & 1)) continue; const r = Math.hypot(px - c.x, py - c.y, k * SLAB + 0.3 - c.z); if (r > r0) continue;
      damageSlab(G, i, k, 9e4 / (r * r + 0.15), (px - c.x) / (r + .01), (py - c.y) / (r + .01), true); }
  }
  for (const a of G.actors) { if (a.dead) continue; const r = Math.hypot(a.x - c.x, a.y - c.y);
    if (r < 5.5) hurt(G, a, 140 * Math.pow(1 - r / 5.5, 1.4) * (a.isPlayer ? 0.8 : 1), null, 'torso', a.x - c.x, a.y - c.y);
    if (!a.isPlayer && r < 9) { a.shaken = Math.max(a.shaken, 2.5); a.alert = true; } }
  dust(G, c.x, c.y, c.z, rgb(255, 210, 120), 30); dust(G, c.x, c.y, c.z, rgb(90, 88, 84), 40); alertAll(G, 60); G.shake = 0.9; ev(G, { type: 'boom', x: c.x, y: c.y });
}
function alertAll(G, r) { const P = G.p; for (const e of G.enemies) if (!e.dead && Math.hypot(e.x - P.x, e.y - P.y) < r) { if (!e.alert) e.hold = 0; e.alert = true; e.lkx = P.x; e.lky = P.y; e.lkz = P.z + 1.3; } }

function blockedAt(G, x, y, z, h, r) {
  const W = G.W;
  for (let cy = Math.floor((y - r) / C); cy <= Math.floor((y + r) / C); cy++) for (let cx = Math.floor((x - r) / C); cx <= Math.floor((x + r) / C); cx++) {
    const i = W.idx(cx, cy); if (i < 0) return true; if (W.band(i, z + 0.05, z + h)) return true; }
  return false;
}
function groundAt(G, x, y, z, r) {
  const W = G.W; let g = 0;
  for (let cy = Math.floor((y - r) / C); cy <= Math.floor((y + r) / C); cy++) for (let cx = Math.floor((x - r) / C); cx <= Math.floor((x + r) / C); cx++) {
    const i = W.idx(cx, cy); if (i < 0) continue; const s = W.sl[i];
    for (let k = 0; k < NS; k++) { const top = k * SLAB + SLAB; if ((s >> k & 1) && top <= z + 0.12 && top > g) g = top; } }
  return g;
}
function moveBody(G, a, mx, my, h) {
  let moved = false;
  if (!blockedAt(G, a.x + mx, a.y, a.z, h, a.r)) { a.x += mx; moved = true; } else if (a.vx !== undefined) a.vx = 0;
  if (!blockedAt(G, a.x, a.y + my, a.z, h, a.r)) { a.y += my; moved = true; } else if (a.vy !== undefined) a.vy = 0;
  return moved;
}

function step(G, dt) {
  G.t += dt; if (G.msgT > 0) G.msgT -= dt; G.shake = Math.max(0, G.shake - dt * 2);
  updateParts(G, dt); for (const tr of G.tracers) tr.life -= dt; G.tracers = G.tracers.filter(t => t.life > 0);
  if (G.state !== 'play') { G.pressed.clear(); return; }
  G.stats.time += dt; updatePlayer(G, dt);
  G.flowT -= dt; if (G.flowT <= 0) { G.flowT = 0.35; flow(G); }
  for (const e of G.enemies) updateEnemy(G, e, dt);
  for (const c of G.charges) { c.t -= dt; c.beep -= dt; if (c.beep <= 0) { c.beep = c.t < 1 ? 0.15 : 0.5; ev(G, { type: 'beep', x: c.x, y: c.y }); } if (c.t <= 0) blast(G, c); }
  G.charges = G.charges.filter(c => c.t > 0); G.pressed.clear();
}
function updatePlayer(G, dt) {
  const P = G.p, K = G.keys, pr = G.pressed;
  const fwd = (K.KeyW ? 1 : 0) - (K.KeyS ? 1 : 0), str = (K.KeyD ? 1 : 0) - (K.KeyA ? 1 : 0), cy = Math.cos(P.yaw), sy = Math.sin(P.yaw);
  let wx = cy * fwd + sy * str, wy = sy * fwd - cy * str; const l = Math.hypot(wx, wy); if (l > 0) { wx /= l; wy /= l; }
  const crouch = !!K.KeyC, sprint = !!(K.ShiftLeft || K.ShiftRight) && fwd > 0 && !crouch && !G.mouseR, speed = Math.hypot(P.vx, P.vy);
  if (crouch && !P.wasCrouch && P.onGround && speed > 5.2) { P.slide = 0.8; const b = Math.min(10.5, speed * 1.35) / speed; P.vx *= b; P.vy *= b; ev(G, { type: 'slide' }); }
  if (!crouch) P.slide = 0; P.wasCrouch = crouch;
  P.ads += ((G.mouseR && P.reload <= 0 ? 1 : 0) - P.ads) * Math.min(1, dt * 12);
  const maxS = crouch ? 2.3 : sprint ? 7.6 : G.mouseR ? 3.2 : 4.8;
  if (P.onGround) {
    if (P.slide > 0) { P.slide -= dt; const f = Math.max(0, 1 - dt * 1.6); P.vx *= f; P.vy *= f; }
    else { const k = Math.min(1, dt * 12); P.vx += (wx * maxS - P.vx) * k; P.vy += (wy * maxS - P.vy) * k; }
    if (K.Space && P.vz <= 0) { P.vz = 5.0; P.onGround = false; ev(G, { type: 'jump' }); }
  } else if (l > 0) { const k = Math.min(1, dt * 2.5); P.vx += (wx * maxS - P.vx) * k; P.vy += (wy * maxS - P.vy) * k; }
  moveBody(G, P, P.vx * dt, P.vy * dt, P.eye + 0.15);
  P.vz -= 17 * dt; P.z += P.vz * dt;
  const g = groundAt(G, P.x, P.y, P.z, P.r);
  if (P.z <= g) { if (!P.onGround && P.vz < -6) ev(G, { type: 'land' }); P.z = g; P.vz = 0; P.onGround = true; } else if (P.z > g + 0.02) P.onGround = false;
  let want = crouch || P.slide > 0 ? 1.0 : 1.62;
  if (want > P.eye && blockedAt(G, P.x, P.y, P.z, want + 0.15, P.r * 0.9)) want = P.eye;
  P.eye += (want - P.eye) * Math.min(1, dt * 10); P.h = P.eye + 0.15;
  const lt = (K.KeyQ ? -1 : 0) + (K.KeyE && !doorAhead(G, 1.6) ? 1 : 0); P.lean += (lt - P.lean) * Math.min(1, dt * 9);
  const sp = Math.hypot(P.vx, P.vy);
  if (P.onGround && P.slide <= 0) { P.bob += sp * dt * 1.9; P.stepT -= sp * dt; if (P.stepT <= 0) { P.stepT = 1.25; ev(G, { type: 'step', loud: sprint }); if (sprint) alertAll(G, 5); } }
  P.recoil *= Math.max(0, 1 - dt * 10); P.bloom *= Math.max(0, 1 - dt * 5);
  P.flash = Math.max(0, P.flash - dt); P.hurtT = Math.max(0, P.hurtT - dt); P.kick = Math.max(0, P.kick - dt); P.kickCd = Math.max(0, P.kickCd - dt); P.pump = Math.max(0, P.pump - dt);
  if (P.heal > 0) { P.heal -= dt; P.hp = Math.min(100, P.hp + dt * 18); }
  const w = P.weapons[P.wi], D = w.def;
  for (let n = 1; n <= 3; n++) if (pr.has('Digit' + n) && P.wi !== n - 1) { P.wi = n - 1; P.swap = 0.45; P.reload = 0; ev(G, { type: 'swap' }); }
  if (pr.has('WheelUp') || pr.has('WheelDown')) { P.wi = (P.wi + (pr.has('WheelUp') ? 2 : 1)) % 3; P.swap = 0.45; P.reload = 0; ev(G, { type: 'swap' }); }
  P.swap = Math.max(0, P.swap - dt); P.cool = Math.max(0, P.cool - dt);
  if (pr.has('KeyF')) kick(G);
  if (pr.has('KeyE')) { const d = doorAhead(G, 1.6); if (d) useDoor(G, d); }
  if (pr.has('KeyG')) plantCharge(G);
  if (pr.has('KeyH') && P.bandages > 0 && P.hp < 100 && P.heal <= 0) { P.bandages--; P.heal = 2.0; say(G, 'Patching up'); }
  const ww = P.weapons[P.wi], DD = ww.def;
  if (pr.has('KeyV') && DD.modes.length > 1) {
    ww.mode = 1 - ww.mode;
    if (DD.kind === 'shotgun') { if (ww.mode === 1) ww.reserve += ww.mag; else ww.altReserve += ww.mag; ww.mag = 0; P.reload = DD.reload; }
    ev(G, { type: 'mode' }); say(G, DD.name + ': ' + DD.modes[ww.mode], 1.2);
  }
  const pile = DD.kind === 'shotgun' && ww.mode === 1 ? 'altReserve' : 'reserve';
  if (pr.has('KeyR') && P.reload <= 0 && ww.mag < DD.cap && ww[pile] > 0) { P.reload = DD.reload; ev(G, { type: 'reload', kind: DD.kind }); }
  if (P.reload > 0) { P.reload -= dt; if (P.reload <= 0) {
    if (DD.perShell) { if (ww[pile] > 0 && ww.mag < DD.cap) { ww.mag++; ww[pile]--; ev(G, { type: 'shell' }); } if (ww.mag < DD.cap && ww[pile] > 0 && !G.mouse) P.reload = DD.reload; }
    else { const n = Math.min(DD.cap - ww.mag, ww[pile]); ww.mag += n; ww[pile] -= n; ev(G, { type: 'reloaded' }); } } }
  const auto = DD.kind === 'rifle' && ww.mode === 0;
  if (G.mouse && (auto || !P.trigger) && P.cool <= 0 && P.swap <= 0 && P.kick <= 0.1) {
    if (DD.perShell && P.reload > 0 && ww.mag > 0) P.reload = 0;
    if (P.reload <= 0) { if (ww.mag > 0) fire(G, ww); else { ev(G, { type: 'dry' }); P.cool = 0.25; if (ww[pile] > 0) { P.reload = DD.reload; ev(G, { type: 'reload', kind: DD.kind }); } } }
  }
  P.trigger = G.mouse;
}
function eyePos(G) {
  const P = G.p, rx = Math.sin(P.yaw), ry = -Math.cos(P.yaw); let lx = P.lean * 0.38 * rx, ly = P.lean * 0.38 * ry;
  if (blockedAt(G, P.x + lx, P.y + ly, P.z + P.eye - 0.2, 0.3, 0.12)) { lx = 0; ly = 0; }
  return { x: P.x + lx, y: P.y + ly, z: P.z + P.eye + Math.sin(P.bob * 2) * 0.03 * (P.onGround ? 1 : 0) };
}
function fire(G, w) {
  const P = G.p, D = w.def, R = G.R, round = ROUNDS[D.kind === 'shotgun' && w.mode === 1 ? D.alt : D.round];
  w.mag--; P.cool = D.cycle; G.stats.shots++; if (D.kind === 'shotgun') P.pump = D.cycle;
  const e = eyePos(G), sp = Math.hypot(P.vx, P.vy);
  const spread = (D.spread + sp * 0.003 + (P.onGround ? 0 : 0.03) + P.bloom) * (1 - P.ads * 0.65) * (G.keys.KeyC ? 0.7 : 1);
  const pellets = round.pellets || 1, slope = Math.tan(P.pitchA);
  for (let p = 0; p < pellets; p++) {
    const yaw = P.yaw + gauss(R) * (pellets > 1 ? 0.045 : spread), dz = slope + gauss(R) * (pellets > 1 ? 0.045 : spread), dx = Math.cos(yaw), dy = Math.sin(yaw);
    const res = trace(G, e.x, e.y, e.z - 0.04, dx, dy, dz, round, P);
    for (const im of res.impacts) impactFx(G, im, dx, dy);
    if (p < 3) G.tracers.push({ x0: e.x + dx * 0.6, y0: e.y + dy * 0.6, z0: e.z - 0.12, x1: res.ex, y1: res.ey, z1: res.ez, life: 0.06, mine: true });
  }
  P.recoil += D.recoil; P.bloom += D.recoil * 0.35; P.pitchA = clamp(P.pitchA + D.recoil * 0.5 * (1 - P.ads * 0.4), -1.2, 1.2); P.yaw += gauss(R) * D.recoil * 0.15;
  P.flash = 0.05; alertAll(G, 38); ev(G, { type: 'shot', kind: D.kind, slug: round === ROUNDS.slug });
}
function impactFx(G, im, dx, dy) {
  const Mt = MATS[im.m], col = im.floor ? rgb(110, 104, 96) : Mt ? rgb(Mt.col[0] * 1.1, Mt.col[1] * 1.1, Mt.col[2] * 1.1) : rgb(200, 200, 200);
  dust(G, im.x - dx * 0.05, im.y - dy * 0.05, im.z, col, im.ric ? 3 : 5);
  if (im.m) debris(G, im.x - dx * 0.05, im.y - dy * 0.05, im.z, im.m, 2, -dx * 1.5, -dy * 1.5, false);
  if (im.ric || (Mt && Mt.snd === 'metal')) dust(G, im.x, im.y, im.z, rgb(255, 220, 140), 3);
  if (im.exit) dust(G, im.x + dx * 0.3, im.y + dy * 0.3, im.z, col, 4); // exit spall
  ev(G, { type: 'impact', m: im.m, ric: im.ric, x: im.x, y: im.y });
}
function updateParts(G, dt) {
  const W = G.W, keep = [];
  for (const p of G.parts) {
    p.life -= dt; if (p.life <= 0) continue;
    if (p.dust) { p.x += p.vx * dt; p.y += p.vy * dt; p.z += p.vz * dt; p.vz -= dt * 0.5; p.s += dt * 0.15; keep.push(p); continue; }
    p.vz -= 14 * dt; const nx = p.x + p.vx * dt, ny = p.y + p.vy * dt, i = W.at(nx, ny);
    if (i >= 0 && W.band(i, p.z, p.z + 0.01)) { p.vx *= -0.3; p.vy *= -0.3; } else { p.x = nx; p.y = ny; }
    p.z += p.vz * dt; if (p.z < 0.01) { p.z = 0.01; p.vz *= -0.25; p.vx *= 0.5; p.vy *= 0.5; if (p.rest) p.life = Math.max(p.life, 8); }
    keep.push(p);
  }
  G.parts = keep;
}

function walkable(W, i) { return i >= 0 && i < W.sl.length && ((W.sl[i] & 7) === 0 || W.door[i] >= 0); }
function flow(G) {
  const W = G.W, n = W.w * W.h;
  if (!G.fd) { G.fd = new Int32Array(n); G.fq = new Int32Array(n); G.pass = new Uint8Array(n); }
  const d = G.fd, q = G.fq, pass = G.pass; d.fill(-1);
  for (let i = 0; i < n; i++) pass[i] = walkable(W, i) && walkable(W, i - 1) && walkable(W, i + 1) && walkable(W, i - W.w) && walkable(W, i + W.w) ? 1 : 0;
  const s = W.at(G.p.x, G.p.y); if (s < 0) return;
  let h = 0, t = 0; d[s] = 0; q[t++] = s;
  while (h < t) { const i = q[h++], v = d[i] + 1; for (const j of [i - 1, i + 1, i - W.w, i + W.w]) if (j >= 0 && j < n && d[j] < 0 && pass[j]) { d[j] = v; q[t++] = j; } }
}
function updateEnemy(G, e, dt) {
  const P = G.p, W = G.W;
  e.flash = Math.max(0, e.flash - dt); e.hitT = Math.max(0, e.hitT - dt);
  if (e.dead) return;
  e.cool -= dt; e.shaken -= dt; e.react -= dt; e.losT -= dt;
  const eyeZ = e.z + 1.55, pz = P.z + P.eye - 0.1, dx = P.x - e.x, dy = P.y - e.y, dist = Math.hypot(dx, dy) || 0.01;
  if (e.losT <= 0) {
    e.losT = 0.12 + G.R() * 0.1;
    let can = dist < 45 && los(W, e.x, e.y, eyeZ, P.x, P.y, pz);
    if (can && !e.alert && Math.abs(angDiff(Math.atan2(dy, dx), e.face)) > 1.15 && dist > 3) can = false;
    if (can) { if (!e.seen) e.react = 0.4 * e.A.aim + (e.alert ? 0 : 0.3); e.seen = true; e.alert = true; e.lkx = P.x; e.lky = P.y; e.lkz = pz; e.hold = 0; } else e.seen = false;
  }
  let mx = 0, my = 0, speed = 0;
  const toward = (tx, ty) => { e.face += angDiff(Math.atan2(ty - e.y, tx - e.x), e.face) * Math.min(1, dt * 8); };
  const follow = pace => {
    const ci = W.at(e.x, e.y); if (ci < 0 || !G.fd) return;
    let best = G.fd[ci] >= 0 ? G.fd[ci] : 1e9, bi = -1;
    for (let oy = -1; oy <= 1; oy++) for (let ox = -1; ox <= 1; ox++) { const j = ci + ox + oy * W.w; if (j < 0 || j >= G.fd.length) continue; const v = G.fd[j]; if (v >= 0 && v < best) { best = v; bi = j; } }
    if (bi < 0) return;
    const [tx, ty] = cellXY(W, bi);
    // bots/think.rs kicking(): in a fight or a search, Interact becomes Kick.
    for (let r = 0; r <= 4; r++) { const j = W.at(e.x + (tx - e.x) * r * 2, e.y + (ty - e.y) * r * 2), di = j >= 0 ? W.door[j] : -1;
      if (di >= 0 && !W.doors[di].open && !W.doors[di].broken && W.sl[j]) { const d = W.doors[di];
        if (d.type === 'Heavy') useDoor(G, d); else { blowDoor(G, d, Math.cos(e.face), Math.sin(e.face), true); ev(G, { type: 'door', kind: 'kick', x: d.x, y: d.y }); } break; } }
    const l = Math.hypot(tx - e.x, ty - e.y) || 1; mx = (tx - e.x) / l; my = (ty - e.y) / l; speed = pace; if (!e.seen) toward(tx, ty);
  };
  if (e.burst > 0 && e.cool <= 0) shootAt(G, e, e.seen ? P.x : e.lkx, e.seen ? P.y : e.lky, e.seen ? pz : e.lkz, !e.seen);
  if (e.shaken > 0) { mx = -dx / dist; my = -dy / dist; speed = e.A.pace * 0.45; }
  else if (e.seen) {
    toward(P.x, P.y);
    if (e.react <= 0 && e.cool <= 0 && e.burst <= 0 && Math.abs(angDiff(Math.atan2(dy, dx), e.face)) < 0.3) { e.burst = e.A.burst; shootAt(G, e, P.x, P.y, pz, false); }
    if (e.A.pace > 5 && dist > 3) follow(e.A.pace * 0.55);
  } else if (e.alert) {
    toward(e.lkx, e.lky); e.hold += dt;
    const holding = e.posture !== 'Free' && e.hold < e.A.holdBreak; // Ambush/Guard hold for hold_break_s
    if (!holding && dist > 1.5) follow(e.A.pace);
    if (e.cool <= 0 && e.burst <= 0 && dist < 22 && G.R() < e.A.suppress * dt * 0.9 &&
        canPenetrate(G, ROUNDS[e.A.round], e.x, e.y, e.z + 1.35, e.lkx, e.lky, e.lkz)) { e.burst = e.A.burst; shootAt(G, e, e.lkx, e.lky, e.lkz, true); }
  } else if (e.posture === 'Free') {
    if (!e.wp || Math.hypot(e.wp.x - e.x, e.wp.y - e.y) < 0.4) e.wp = { x: e.x + (G.R() - 0.5) * 4, y: e.y + (G.R() - 0.5) * 4 };
    const l = Math.hypot(e.wp.x - e.x, e.wp.y - e.y) || 1; mx = (e.wp.x - e.x) / l; my = (e.wp.y - e.y) / l; speed = 1.4; toward(e.wp.x, e.wp.y);
  } else if (e.posture === 'Guard') e.face += Math.sin(G.t * 0.5 + e.x) * dt * 0.6;
  if (speed > 0) { if (!moveBody(G, e, mx * speed * dt, my * speed * dt, e.h)) e.wp = null; e.phase += speed * dt * 2.2; e.moving = speed; } else e.moving = 0;
}
function shootAt(G, e, tx, ty, tz, suppress) {
  const R = G.R, round = ROUNDS[e.A.round];
  e.burst = Math.max(0, e.burst - 1); e.cool = e.burst > 0 ? 0.09 : e.A.refire + R() * 0.25;
  const ox = e.x + Math.cos(e.face) * 0.35, oy = e.y + Math.sin(e.face) * 0.35, oz = e.z + 1.35, hd = Math.hypot(tx - ox, ty - oy) || 0.1;
  const spread = 0.03 * e.A.aim + (e.moving ? 0.025 : 0) + (suppress ? 0.05 : 0) + (G.p.slide > 0 ? 0.03 : 0), pellets = round.pellets || 1;
  for (let p = 0; p < pellets; p++) {
    const yaw = Math.atan2(ty - oy, tx - ox) + gauss(R) * (pellets > 1 ? 0.05 : spread), dz = (tz - oz) / hd + gauss(R) * (pellets > 1 ? 0.05 : spread);
    const res = trace(G, ox, oy, oz, Math.cos(yaw), Math.sin(yaw), dz, round, e);
    for (const im of res.impacts) impactFx(G, im, Math.cos(yaw), Math.sin(yaw));
    if (p < 2) G.tracers.push({ x0: ox, y0: oy, z0: oz, x1: res.ex, y1: res.ey, z1: res.ez, life: 0.07 });
  }
  e.flash = 0.06; ev(G, { type: 'eshot', x: e.x, y: e.y, round: e.A.round });
}

root.BREACH = { C, SLAB, NS, WALL_H, FOV, MATS, M, ROUNDS, ARCH, WEAPONS, rng, through, airLoss, World, genMap, newGame, trace, canPenetrate, damageSlab,
  kick, useDoor, doorAhead, plantCharge, blast, step, los, flow, hash3, rgb, clamp, angDiff, eyePos, cellXY };
if (typeof module !== 'undefined' && module.exports) module.exports = root.BREACH;
})(typeof window !== 'undefined' ? window : globalThis);
