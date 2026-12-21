// NIGHT SHIFT — the simulation: Gunfight's senses, bodies and guards, at night.
// DOM-free so test.js can run it under node. Units: metres, seconds, radians, dB.
(function (root) {
'use strict';

// ---- Rules ported from games/gunfight (README: provenance) ----
const DATA = {
  // assets/data/senses.ron
  sight: { near_m: 12.0, half_angle_rad: 1.05, edge_rad: 0.12, reach_m: 170.0, power: 0.75 },
  hearing: { footfall_walk_db: 45.0, walk_mps: 1.4, report_db_kj: 164.4, absorption_db_m: 0.0028,
             mass_law_hz: 500.0, noise_db: 30.0, callout_db: 88.0 },
  // assets/data/people.ron rig: eyes = shoulder 1.44 + head 0.19 + eyes 0.02; crouch drops 0.38
  rig: { eyes_m: 1.44 + 0.19 + 0.02, crouch_m: 0.38 },
  zones: { Head: 2.5, Torso: 1.0, Pelvis: 0.9, Arm: 0.5, Leg: 0.6 },
  ammo: { '9x19': 22.0 },
  // assets/data/archetypes.ron enemy.guard; paces Creep 1.4, Walk 3, Run 5.5
  guard: { shaken_s: 2.5, aim: 1.1, refire_s: 0.6, hold_break_s: 9.0 },
  pace: { Creep: 1.4, Walk: 3.0, Run: 5.5 },
  // assets/data/gunfight.ron loadout.fight Pistol
  pistolFight: { engage_m: 12.0, ideal_m: 6.0 },
  // crates/sim/src/bots/mod.rs heard(): a sound >= 80 dB at 1 m puts a mind on alert
  alert_db: 80.0,
  // crates/sim/src/hearing/mod.rs diffracted_wall_path(): an aperture within 1 m of the
  // midpoint carries the sound around for 7.5 dB of edge diffraction
  diffraction_db: 7.5, aperture_m: 1.0,
  // Night additions (ours): wall = 100 mm blockwork, 100 kg/m2, read by the mass law.
  wall_kg_m2: 100,
  propellant_residual_j: 800, suppressor_db: 30,
  sfx_db: { coin: 70, glass: 90, click: 50, fuse: 75, thud: 62, door: 60, slide: 58 },
};

const H = DATA.hearing, S = DATA.sight;
// HearingMeasures::footfall_db
const footfallDb = (v) => H.footfall_walk_db + 20 * Math.log10(Math.max(v, 0.05) / H.walk_mps);
// HearingMeasures::released_db (joules)
const releasedDb = (j) => H.report_db_kj + 10 * Math.log10(Math.max(j, 1e-3) / 1000);
const massLawTL = (kg, hz) => 20 * Math.log10(kg * hz) - 47;
const WALL_TL = massLawTL(DATA.wall_kg_m2, H.mass_law_hz);
// LightNeed::reach
const sightReach = (L) => S.reach_m * Math.pow(Math.max(L, 0), S.power);
const audibleRange = (db) => Math.pow(10, (db - H.noise_db) / 20);
const SHOT_PLAYER_DB = releasedDb(DATA.propellant_residual_j) - DATA.suppressor_db;
const SHOT_GUARD_DB = releasedDb(DATA.propellant_residual_j);

// ---- The building: an office block after gunfight.ron's "office" theme ----
const MAP_SRC = [
  '################################',
  '#.....#..........#.............#',
  '#.....#..........#.............#',
  '#.....#...##..##.#...######....#',
  '#.....#..........#...#....#....#',
  '#................#...#....#....#',
  '#.....#...##..##.....#....#....#',
  '#.....#..........#...##D###....#',
  '###.###..........#.............#',
  '#.....######.#####.............#',
  '#..............................#',
  '#..............................#',
  '#####.#####.###########.####.###',
  '#.........#.....#.........#....#',
  '#.........#.....#.........#....#',
  '#...##....#.....#...##....#....#',
  '#...##..........#...##.........#',
  '#.........#.....#.........#....#',
  '#.........#.....#.........#....#',
  '#.........#######.........######',
  '#..............................#',
  '################################',
];
const MW = 32, MH = MAP_SRC.length, LR = 2, LW = MW * LR, LH = MH * LR;

const LAMPS = [
  ['hall', 4.5, 10.5], ['hall', 12.5, 10.5],
  ['atrium', 22.5, 10.5], ['atrium', 28.5, 9.5], ['atrium', 28.5, 2.5], ['atrium', 19.5, 4.5],
  ['archive', 3.5, 3.5], ['office', 9.5, 3.5], ['office', 14.5, 6.5], ['vault', 23.5, 5.5],
  ['west', 5.5, 15.5], ['records', 13.5, 15.5], ['lab', 21.5, 14.5], ['lab', 28.5, 16.5],
  ['south', 12.5, 20.5], ['south', 24.5, 20.5],
];
const SWITCHES = [
  ['archive', 1.25, 5.5], ['office', 16.75, 4.5], ['hall', 1.25, 10.5], ['atrium', 30.75, 9.5],
  ['vault', 22.25, 5.5], ['west', 1.25, 16.5], ['records', 15.75, 14.5], ['lab', 25.75, 14.5],
  ['south', 3.5, 20.75],
];
const CASH = [[2.5, 2.5], [15.5, 1.5], [29.5, 6.5], [13.5, 18.5], [8.5, 13.5], [24.5, 13.5], [29.5, 17.5]];
const GUARDS = [
  { name: 'Okafor', key: true, route: [[3.5, 10.5, 2], [15.5, 10.5, 1], [26.5, 10.5, 2], [28.5, 3.5, 3], [26.5, 10.5, 0], [15.5, 10.5, 0]] },
  { name: 'Brandt', route: [[8.5, 2.5, 2], [15.5, 2.5, 2], [15.5, 7.5, 2], [8.5, 7.5, 2]] },
  { name: 'Moss', route: [[22.5, 15.5, 3], [13.5, 20.5, 1], [2.5, 15.5, 3], [8.5, 17.5, 2], [13.5, 20.5, 1], [28.5, 15.5, 3]] },
  { name: 'Ilic', route: [[23.5, 8.6, 7], [19.5, 9.5, 3]] },
  { name: 'Petrov', route: [[13.5, 14.5, 4], [13.5, 17.5, 2], [11.5, 11, 0], [3.5, 4.5, 4], [3.5, 8.5, 0], [11.5, 11, 0]] },
];

const wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));
const clamp = (v, a, b) => v < a ? a : v > b ? b : v;

function makeWorld(seed) {
  let s = (seed >>> 0) || 0x9e3779b9;
  const rnd = () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
  const grid = new Uint8Array(MW * MH);
  let vaultDoor = null;
  for (let y = 0; y < MH; y++) for (let x = 0; x < MW; x++) {
    const c = (MAP_SRC[y] || '')[x] || '#';
    const edge = x === 0 || y === 0 || x === MW - 1 || y === MH - 1;
    grid[y * MW + x] = edge || c === '#' ? 1 : c === 'D' ? 2 : 0;
    if (c === 'D') vaultDoor = { x: x + 0.5, y: y + 0.5, cx: x, cy: y, open: false };
  }
  const circuits = {};
  for (const l of LAMPS) circuits[l[0]] = { on: true };
  return {
    rnd, grid, vaultDoor, circuits, time: 0, state: 'play',
    lamps: LAMPS.map(([c, x, y]) => ({ c, x, y, broken: false })),
    switches: SWITCHES.map(([c, x, y]) => ({ c, x, y })),
    fuse: { x: 30.6, y: 20.5, on: true },
    loot: CASH.map(([x, y]) => ({ x, y, kind: 'cash', taken: false })).concat([{ x: 23.5, y: 5.2, kind: 'ledger', taken: false }]),
    exit: { x: 1.5, y: 20.5 },
    coins: [], flying: [],
    warm: new Float32Array(LW * LH), cool: new Float32Array(LW * LH), torch: new Float32Array(LW * LH),
    lightDirty: true, events: [], msg: '', msgT: 0,
    stats: { spotted: 0, kos: 0, kills: 0, shots: 0, cash: 0, coins: 0 },
    player: {
      x: 1.6, y: 20.5, a: 0, pitch: 0, vx: 0, vy: 0, crouch: false, ch: 0, hp: 100,
      ammo: 8, reserve: 16, coins: 5, key: false, ledger: false, stepAcc: 0, phase: 0, speed: 0,
      fireCD: 0, reloadT: 0, recoil: 0, slideT: 0, hurtT: 0, throwT: 0,
    },
    guards: GUARDS.map((d, i) => ({
      i, name: d.name, x: d.route[0][0], y: d.route[0][1], a: Math.PI / 2 * i, hp: 100,
      route: d.route, ri: 0, wait: d.route[0][2], path: [], state: 'patrol', aware: 0, timer: 0,
      target: null, restore: null, torch: false, hasKey: !!d.key, ko: false, dead: false, shaken: 0,
      refire: 1, lastSeen: null, phase: rnd() * 6, moving: 0, vig: 1, bark: '', barkT: 0, seen: 0,
      stepAcc: 0, look: 0, searchN: 0, skin: ['#d8b49a', '#c69c7c', '#8d5f43', '#5a3a28', '#b88a6a'][i],
    })),
  };
}

const solid = (W, cx, cy) => cx < 0 || cy < 0 || cx >= MW || cy >= MH || W.grid[cy * MW + cx] !== 0;
const solidAt = (W, x, y) => solid(W, Math.floor(x), Math.floor(y));

// Grid traversal (Amanatides–Woo) from a to b: walls crossed (runs of solid cells).
function wallsBetween(W, x0, y0, x1, y1, stopAtFirst) {
  const dx = x1 - x0, dy = y1 - y0;
  let cx = Math.floor(x0), cy = Math.floor(y0);
  const tx = Math.floor(x1), ty = Math.floor(y1);
  const sx = dx > 0 ? 1 : -1, sy = dy > 0 ? 1 : -1;
  const tdx = dx !== 0 ? Math.abs(1 / dx) : Infinity, tdy = dy !== 0 ? Math.abs(1 / dy) : Infinity;
  let tmx = dx !== 0 ? (dx > 0 ? cx + 1 - x0 : x0 - cx) * tdx : Infinity;
  let tmy = dy !== 0 ? (dy > 0 ? cy + 1 - y0 : y0 - cy) * tdy : Infinity;
  let walls = 0, inWall = false, n = 0;
  while (!(cx === tx && cy === ty) && n++ < 256) {
    if (tmx < tmy) { tmx += tdx; cx += sx; } else { tmy += tdy; cy += sy; }
    if (cx === tx && cy === ty) break;
    const sw = solid(W, cx, cy);
    if (sw && !inWall) { walls++; if (stopAtFirst) return 1; }
    inWall = sw;
  }
  return walls;
}
const los = (W, x0, y0, x1, y1) => wallsBetween(W, x0, y0, x1, y1, true) === 0;

// ---- Light: illuminance as a share of a clear day's sun (senses.ron light.day = 1) ----
const LAMP_I = 0.15, LAMP_H = 1.55, MOON = 0.0006, SKY = 0.004;
const lampOn = (W, l) => !l.broken && W.circuits[l.c].on && W.fuse.on;
function bakeLight(W) {
  W.warm.fill(0); W.cool.fill(0);
  const on = W.lamps.filter((l) => lampOn(W, l));
  for (let j = 0; j < LH; j++) for (let i = 0; i < LW; i++) {
    const x = (i + 0.5) / LR, y = (j + 0.5) / LR, k = j * LW + i;
    if (solidAt(W, x, y)) continue;
    let w = 0;
    for (const l of on) {
      const d2 = (x - l.x) ** 2 + (y - l.y) ** 2;
      if (d2 > 196 || !los(W, x, y, l.x, l.y)) continue;
      w += LAMP_I / (d2 + LAMP_H * LAMP_H);
    }
    W.warm[k] = w;
    W.cool[k] = (x > 18 && y > 7.5 && y < 12) ? SKY : (y > 19.5 ? MOON * 2.5 : MOON);
  }
  W.lightDirty = false;
}
const TORCH_HALF = 0.38;
function torchAt(W, g, x, y) {
  const dx = x - g.x, dy = y - g.y, d2 = dx * dx + dy * dy;
  if (d2 > 225 || d2 < 0.01) return 0;
  const off = Math.abs(wrap(Math.atan2(dy, dx) - g.a - g.look));
  if (off > TORCH_HALF + 0.12) return 0;
  if (!los(W, g.x, g.y, x, y)) return 0;
  const edge = off < TORCH_HALF ? 1 : 1 - (off - TORCH_HALF) / 0.12;
  return edge * 0.5 / Math.max(d2, 0.6);
}
function torchLight(W) {
  W.torch.fill(0);
  for (const g of W.guards) {
    if (!g.torch || g.ko || g.dead) continue;
    const i0 = Math.max(0, Math.floor((g.x - 15) * LR)), i1 = Math.min(LW - 1, Math.ceil((g.x + 15) * LR));
    const j0 = Math.max(0, Math.floor((g.y - 15) * LR)), j1 = Math.min(LH - 1, Math.ceil((g.y + 15) * LR));
    for (let j = j0; j <= j1; j++) for (let i = i0; i <= i1; i++)
      W.torch[j * LW + i] += torchAt(W, g, (i + 0.5) / LR, (j + 0.5) / LR);
  }
}
function sample(arr, x, y) {
  const fx = x * LR - 0.5, fy = y * LR - 0.5;
  const i = clamp(Math.floor(fx), 0, LW - 2), j = clamp(Math.floor(fy), 0, LH - 2);
  const u = clamp(fx - i, 0, 1), v = clamp(fy - j, 0, 1), k = j * LW + i;
  return (arr[k] * (1 - u) + arr[k + 1] * u) * (1 - v) + (arr[k + LW] * (1 - u) + arr[k + LW + 1] * u) * v;
}
// Light on a body at (x, y): baked lamps + sky + exact torch beams.
function lightOn(W, x, y) {
  const k = clamp(Math.floor(y * LR), 0, LH - 1) * LW + clamp(Math.floor(x * LR), 0, LW - 1);
  let L = Math.max(sample(W.warm, x, y), W.warm[k] * 0.5) + W.cool[k];
  for (const g of W.guards) if (g.torch && !g.ko && !g.dead) L += torchAt(W, g, x, y);
  return L;
}

// ---- Sound: one rule for every ear (hearing::level / hears) ----
function wallLoss(W, sx, sy, lx, ly) {
  const direct = wallsBetween(W, sx, sy, lx, ly) * WALL_TL;
  if (direct === 0) return 0;
  // diffracted_wall_path: try apertures near the midpoint
  const mx = (sx + lx) / 2, my = (sy + ly) / 2;
  let best = direct;
  for (let k = 0; k < 9; k++) {
    const r = k ? DATA.aperture_m : 0, t = k * Math.PI / 4;
    const ax = mx + Math.cos(t) * r, ay = my + Math.sin(t) * r;
    if (solidAt(W, ax, ay)) continue;
    const l = (wallsBetween(W, sx, sy, ax, ay) + wallsBetween(W, ax, ay, lx, ly)) * WALL_TL + DATA.diffraction_db;
    if (l < best) best = l;
  }
  return best;
}
function received(W, db, sx, sy, lx, ly) {
  const d = Math.hypot(lx - sx, ly - sy);
  return db - 20 * Math.log10(Math.max(d, 1)) - H.absorption_db_m * d - wallLoss(W, sx, sy, lx, ly);
}
function noise(W, x, y, db, kind, src, data) {
  W.events.push({ t: 'sound', kind, x, y, db, src });
  for (const g of W.guards) {
    if (g === src || g.ko || g.dead) continue;
    const ex = received(W, db, x, y, g.x, g.y) - H.noise_db;
    if (ex > 0) hear(W, g, x, y, ex, kind, data, db);
  }
}
function say(W, g, text, loud) {
  g.bark = text; g.barkT = 2.2;
  W.events.push({ t: 'voice', x: g.x, y: g.y, g: g.i, text });
  if (loud) noise(W, g.x, g.y, H.callout_db, 'callout', g, g.lastSeen);
}

// ---- Guards ----
function pathTo(W, x0, y0, x1, y1) {
  const sx = Math.floor(x0), sy = Math.floor(y0), tx = Math.floor(x1), ty = Math.floor(y1);
  if (solid(W, tx, ty) || solid(W, sx, sy)) return [];
  const prev = new Int32Array(MW * MH).fill(-1), start = sy * MW + sx, goal = ty * MW + tx;
  const q = [start]; prev[start] = start;
  for (let h = 0; h < q.length; h++) {
    const c = q[h]; if (c === goal) break;
    const cx = c % MW, cy = (c / MW) | 0;
    for (let d = 0; d < 8; d++) {
      const ox = [1, -1, 0, 0, 1, 1, -1, -1][d], oy = [0, 0, 1, -1, 1, -1, 1, -1][d];
      const nx = cx + ox, ny = cy + oy;
      if (solid(W, nx, ny)) continue;
      if (d >= 4 && (solid(W, cx + ox, cy) || solid(W, cx, cy + oy))) continue;
      const n = ny * MW + nx;
      if (prev[n] !== -1) continue;
      prev[n] = c; q.push(n);
    }
  }
  if (prev[goal] === -1) return [];
  const out = [];
  for (let c = goal; c !== start; c = prev[c]) out.push({ x: (c % MW) + 0.5, y: ((c / MW) | 0) + 0.5 });
  out.reverse();
  if (out.length) out[out.length - 1] = { x: x1, y: y1 };
  return out;
}
function turnTo(g, ang, rate, dt) {
  const d = wrap(ang - g.a);
  g.a = wrap(g.a + clamp(d, -rate * dt, rate * dt));
}
function follow(W, g, speed, dt) {
  if (!g.path.length) { g.moving = 0; return true; }
  const t = g.path[0], dx = t.x - g.x, dy = t.y - g.y, d = Math.hypot(dx, dy);
  if (d < 0.12) { g.path.shift(); return !g.path.length; }
  const st = Math.min(d, speed * dt);
  g.x += dx / d * st; g.y += dy / d * st; g.moving = speed;
  turnTo(g, Math.atan2(dy, dx), 6, dt);
  g.stepAcc += st;
  if (g.stepAcc > 0.75) { g.stepAcc = 0; noise(W, g.x, g.y, footfallDb(speed), 'gstep', g); }
  return false;
}
function goTo(W, g, x, y) { g.path = pathTo(W, g.x, g.y, x, y); }
function setState(W, g, st, target, t) {
  g.state = st; g.timer = t || 0;
  if (target) { g.target = { x: target.x, y: target.y }; if (st !== 'suspicious') goTo(W, g, target.x, target.y); }
}
function hear(W, g, x, y, ex, kind, data, db) {
  const p = { x, y };
  if (db >= DATA.alert_db) { g.vig = Math.max(g.vig, 1.3); g.torch = true; }
  if (g.state === 'hunt') { if (kind === 'step' && ex > 4) g.lastSeen = p; return; }
  if (kind === 'step' || kind === 'slide') {
    g.aware = Math.min(0.95, g.aware + Math.min(0.45, 0.05 + ex * 0.03) * g.vig);
    if (g.aware > 0.25 && (g.state === 'patrol' || g.state === 'return')) { say(W, g, 'Hm? Footsteps\u2026'); setState(W, g, 'suspicious', p, 1.6); }
    else if (g.state === 'investigate' || g.state === 'search') { g.target = p; goTo(W, g, x, y); }
    return;
  }
  if (kind === 'gstep' || kind === 'restore') return;
  if (kind === 'shot' || kind === 'gunfire' || (kind === 'callout' && data)) {
    g.vig = 1.6; g.aware = Math.max(g.aware, 0.8); g.torch = true;
    const tgt = kind === 'callout' && data ? data : p;
    if (g.state !== 'search') say(W, g, kind === 'callout' ? 'On my way!' : 'Gunshot!');
    setState(W, g, 'search', tgt, DATA.guard.hold_break_s); g.running = true;
    return;
  }
  if (kind === 'callout') return;
  if (g.state === 'search') { if (kind === 'coin') { goTo(W, g, x, y); g.target = p; } return; }
  say(W, g, kind === 'glass' ? 'What broke?' : kind === 'thud' ? 'What was that?' : 'Hm?');
  if (kind === 'glass' || kind === 'thud') g.torch = true;
  setState(W, g, 'suspicious', p, 1.0);
}
// sight: the near circle and the cone, capped by light (LightNeed::reach)
function seeStrength(W, g, x, y, factor, hunting) {
  const dx = x - g.x, dy = y - g.y, d = Math.hypot(dx, dy);
  if (d > 40) return 0;
  const off = Math.abs(wrap(Math.atan2(dy, dx) - g.a - g.look * 0.7));
  const cone = off < S.half_angle_rad + S.edge_rad, near = d < S.near_m;
  if (!cone && !near) return 0;
  let reach = sightReach(lightOn(W, x, y) * factor);
  if (hunting) reach = Math.max(reach * 1.3 + 1.0, 2.5);
  if (d > reach || !los(W, g.x, g.y, x, y)) return 0;
  return (1 - d / reach) * (cone ? 1 : 0.35) + 0.05;
}
function guardShoot(W, g, d) {
  const p = W.player;
  g.refire = DATA.guard.refire_s + W.rnd() * 0.3;
  W.events.push({ t: 'gshot', x: g.x, y: g.y, g: g.i });
  noise(W, g.x, g.y, SHOT_GUARD_DB, 'gunfire', g, { x: p.x, y: p.y });
  let hit = clamp(0.92 - d / 16, 0.15, 0.85) / DATA.guard.aim;
  if (p.crouch) hit *= 0.85;
  if (p.speed > 4) hit *= 0.7;
  if (W.rnd() < hit) {
    const r = W.rnd(), zone = r < 0.06 ? 'Head' : r < 0.7 ? 'Torso' : 'Arm';
    p.hp -= DATA.ammo['9x19'] * DATA.zones[zone]; p.hurtT = 0.5;
    W.events.push({ t: 'hurt', zone });
    if (p.hp <= 0) { p.hp = 0; W.state = 'lost'; W.events.push({ t: 'lose' }); }
  }
}
function updateGuard(W, g, dt) {
  if (g.ko || g.dead) return;
  const p = W.player;
  g.barkT -= dt; g.shaken -= dt; g.refire -= dt; g.phase += dt * (g.moving ? g.moving * 2.4 : 0);
  const myL = lightOn(W, g.x, g.y);
  if (!g.torch && (myL < 0.0025 || g.state === 'search' || g.state === 'hunt')) g.torch = true;
  else if (g.torch && myL > 0.012 && (g.state === 'patrol' || g.state === 'return') && g.vig < 1.2) g.torch = false;

  const factor = (p.crouch ? 0.55 : 1) * (p.speed > 0.3 ? 1 : 0.8);
  g.seen = W.state === 'play' ? seeStrength(W, g, p.x, p.y, factor, g.state === 'hunt') : 0;
  if (g.seen > 0 && g.state !== 'hunt') {
    g.aware += dt * g.seen * 2.2 * g.vig;
    if (g.aware >= 1) {
      g.aware = 1; g.lastSeen = { x: p.x, y: p.y }; W.stats.spotted++;
      setState(W, g, 'hunt', null); g.torch = true; g.vig = 1.6;
      say(W, g, 'Intruder! There!', true); W.events.push({ t: 'spotted', g: g.i });
    } else if (g.aware > 0.3 && g.state !== 'suspicious' && g.state !== 'search') {
      say(W, g, 'Who\u2019s there?'); setState(W, g, 'suspicious', p, 1.8);
    } else if (g.state === 'suspicious') { g.target = { x: p.x, y: p.y }; g.timer = Math.max(g.timer, 1.2); }
  } else if (g.state === 'patrol' || g.state === 'return') g.aware = Math.max(0, g.aware - dt * 0.07);

  for (const b of W.guards) if ((b.ko || b.dead) && !b.found && g.state !== 'hunt' && seeStrength(W, g, b.x, b.y, 1.2, false) > 0.05) {
    b.found = true; g.vig = 1.6; g.lastSeen = { x: b.x, y: b.y }; g.torch = true;
    say(W, g, 'Man down! Search the floor!', true);
    setState(W, g, 'search', b, DATA.guard.hold_break_s + 6);
  }

  g.look *= Math.pow(0.1, dt);
  switch (g.state) {
    case 'patrol': {
      const wp = g.route[g.ri];
      if (!g.path.length && Math.hypot(wp[0] - g.x, wp[1] - g.y) > 0.3) goTo(W, g, wp[0], wp[1]);
      if (follow(W, g, 1.25, dt)) {
        g.wait -= dt; g.look = Math.sin(W.time * 1.3 + g.i) * 0.9;
        if (g.wait <= 0) { g.ri = (g.ri + 1) % g.route.length; g.wait = g.route[g.ri][2]; const n = g.route[g.ri]; goTo(W, g, n[0], n[1]); }
      }
      break;
    }
    case 'suspicious':
      g.moving = 0; turnTo(g, Math.atan2(g.target.y - g.y, g.target.x - g.x), 4, dt);
      if ((g.timer -= dt) <= 0) setState(W, g, 'investigate', g.target, 4.5);
      break;
    case 'investigate': case 'search': {
      const fast = g.state === 'search' && g.running;
      if (follow(W, g, fast ? DATA.pace.Walk : 1.9, dt)) {
        g.look = Math.sin(W.time * 2.1) * 1.2; g.running = false;
        if (g.restore) {
          const r = g.restore; g.restore = null;
          if (r === 'fuse' ? !W.fuse.on : !W.circuits[r].on) {
            if (r === 'fuse') W.fuse.on = true; else W.circuits[r].on = true;
            W.lightDirty = true; noise(W, g.x, g.y, DATA.sfx_db.click, 'restore', g); say(W, g, 'Lights back on.');
          }
        }
        if ((g.timer -= dt) <= 0) {
          if (g.state === 'search' && g.searchN++ < 3) {
            const c = g.target, tx = c.x + (W.rnd() - 0.5) * 8, ty = c.y + (W.rnd() - 0.5) * 8;
            if (!solidAt(W, tx, ty)) goTo(W, g, tx, ty); g.timer = 3;
          } else {
            g.state = 'return'; g.searchN = 0; g.aware = 0.1;
            say(W, g, g.vig > 1.2 ? 'Stay sharp.' : 'Must be nothing.');
            const wp = g.route[g.ri]; goTo(W, g, wp[0], wp[1]);
          }
        }
      }
      break;
    }
    case 'return':
      if (follow(W, g, 1.25, dt)) g.state = 'patrol';
      break;
    case 'hunt': {
      if (g.seen > 0) {
        g.lastSeen = { x: p.x, y: p.y }; g.lostT = 0;
        const d = Math.hypot(p.x - g.x, p.y - g.y) || 0.01;
        turnTo(g, Math.atan2(p.y - g.y, p.x - g.x), 7, dt);
        if (g.shaken > 0) { // archetypes.ron shaken_s: back away, hold fire
          const ax = g.x - (p.x - g.x) / d * dt * 1.4, ay = g.y - (p.y - g.y) / d * dt * 1.4;
          if (!solidAt(W, ax, ay)) { g.x = ax; g.y = ay; } g.moving = 1.4;
        } else if (d > DATA.pistolFight.ideal_m) {
          if (!g.path.length || W.time - (g.repath || 0) > 0.5) { goTo(W, g, p.x, p.y); g.repath = W.time; }
          follow(W, g, DATA.pace.Walk, dt);
        } else g.moving = 0;
        if (d < DATA.pistolFight.engage_m && g.shaken <= 0 && g.refire <= 0) guardShoot(W, g, d);
      } else {
        g.lostT = (g.lostT || 0) + dt;
        if (!g.path.length && g.lastSeen) goTo(W, g, g.lastSeen.x, g.lastSeen.y);
        if (follow(W, g, DATA.pace.Walk, dt) && g.lostT > 1) { say(W, g, 'Lost them. Searching.'); setState(W, g, 'search', g.lastSeen, DATA.guard.hold_break_s); g.aware = 0.7; }
      }
      break;
    }
  }
}

// Lights out: guards whose light drops notice; the nearest goes to put it right.
function lightsChanged(W, what, x, y) {
  const before = W.guards.map((g) => lightOn(W, g.x, g.y));
  bakeLight(W);
  let fixer = null, best = 1e9;
  W.guards.forEach((g, i) => {
    if (g.ko || g.dead || g.state === 'hunt') return;
    const after = lightOn(W, g.x, g.y);
    if (before[i] > 0.004 && after < before[i] * 0.5) {
      g.torch = true; g.aware = Math.max(g.aware, 0.2);
      const dist = pathTo(W, g.x, g.y, x, y).length || 999;
      if (dist < best) { best = dist; fixer = g; }
      if (g.state !== 'search') { say(W, g, 'Lights went out\u2026'); g.state = 'suspicious'; g.target = { x, y }; g.timer = 1.2; }
    }
  });
  if (fixer && what) { fixer.restore = what; setState(W, fixer, 'investigate', { x, y }, 2.5); }
}

// ---- The player ----
const eyeZ = (p) => DATA.rig.eyes_m - DATA.rig.crouch_m * p.ch;
function castDist(W, x, y, a, max) {
  const dx = Math.cos(a), dy = Math.sin(a);
  for (let t = 0.05; t < max; t += 0.05) if (solidAt(W, x + dx * t, y + dy * t)) return t;
  return max;
}
function shoot(W) {
  const p = W.player;
  p.ammo--; p.fireCD = 0.28; p.recoil = 1; W.stats.shots++;
  W.events.push({ t: 'pshot' });
  noise(W, p.x, p.y, SHOT_PLAYER_DB, 'shot', null);
  const spread = (p.speed > 3 ? 0.03 : p.speed > 1 ? 0.012 : 0.003) * (W.rnd() - 0.5);
  const a = p.a + spread, cx = Math.cos(a), cy = Math.sin(a), wall = castDist(W, p.x, p.y, a, 40);
  const ez = eyeZ(p);
  let best = null, bd = wall;
  const test = (x, y, fn) => {
    const rx = x - p.x, ry = y - p.y, d = rx * cx + ry * cy;
    if (d < 0.2 || d > bd) return;
    const r = fn(Math.abs(-rx * cy + ry * cx), ez + p.pitch * d);
    if (r) { best = r; bd = d; }
  };
  for (const g of W.guards) if (!g.dead && !g.ko) test(g.x, g.y, (lat, z) => {
    if (lat < 0.12 && z > 1.6 && z < 1.9) return { g, zone: 'Head' };
    if (lat < 0.24 && z > 0.95 && z <= 1.6) return { g, zone: 'Torso' };
    if (lat < 0.2 && z > 0 && z <= 0.95) return { g, zone: z > 0.75 ? 'Pelvis' : 'Leg' };
    return null;
  });
  for (const l of W.lamps) if (!l.broken) test(l.x, l.y, (lat, z) => lat < 0.3 && z > 2.2 && z < 2.7 ? { lamp: l } : null);
  if (best && best.lamp) {
    const l = best.lamp; l.broken = true;
    W.events.push({ t: 'glass', x: l.x, y: l.y });
    lightsChanged(W, null, l.x, l.y);
    noise(W, l.x, l.y, DATA.sfx_db.glass, 'glass', null);
  } else if (best && best.g) {
    const g = best.g; g.hp -= DATA.ammo['9x19'] * DATA.zones[best.zone];
    W.events.push({ t: 'hit', g: g.i, zone: best.zone });
    if (g.hp <= 0) { g.dead = true; W.stats.kills++; noise(W, g.x, g.y, DATA.sfx_db.thud, 'thud', g); }
    else {
      g.shaken = DATA.guard.shaken_s; g.lastSeen = { x: p.x, y: p.y }; g.aware = 1; g.torch = true;
      if (g.state !== 'hunt') { setState(W, g, 'hunt', null); W.stats.spotted++; }
      say(W, g, 'I\u2019m hit! Shooter!', true);
    }
  } else W.events.push({ t: 'impact', x: p.x + cx * wall, y: p.y + cy * wall });
}
const behind = (g, p) => Math.cos(g.a) * (p.x - g.x) + Math.sin(g.a) * (p.y - g.y) < 0.15 * Math.hypot(p.x - g.x, p.y - g.y);
function interactables(W) {
  const p = W.player, out = [], fx = Math.cos(p.a), fy = Math.sin(p.a);
  const add = (x, y, kind, ref, reach) => {
    const dx = x - p.x, dy = y - p.y, d = Math.hypot(dx, dy);
    if (d > (reach || 1.7)) return;
    const dot = (dx * fx + dy * fy) / (d || 1);
    if (dot < 0.55 && d > 0.7) return;
    out.push({ kind, ref, d: d - dot * 0.6 });
  };
  for (const g of W.guards) if (!g.ko && !g.dead) add(g.x, g.y, 'guard', g, 1.6);
  for (const s of W.switches) add(s.x, s.y, 'switch', s);
  add(W.fuse.x, W.fuse.y, 'fuse', W.fuse);
  if (W.vaultDoor && !W.vaultDoor.open) add(W.vaultDoor.x, W.vaultDoor.y, 'vault', W.vaultDoor, 1.9);
  for (const l of W.loot) if (!l.taken) add(l.x, l.y, 'loot', l);
  for (const c of W.coins) add(c.x, c.y, 'coin', c, 1.4);
  add(W.exit.x, W.exit.y, 'exit', W.exit, 1.8);
  out.sort((a, b) => a.d - b.d);
  return out[0] || null;
}
function describe(W, it) {
  if (!it) return '';
  const p = W.player, r = it.ref;
  switch (it.kind) {
    case 'guard': if (r.state === 'hunt' || r.aware >= 1) return 'They see you coming';
      return behind(r, p) ? (r.hasKey ? 'E  lift the keycard from ' + r.name : 'E  choke out ' + r.name) : 'Get behind ' + r.name;
    case 'switch': return 'E  switch ' + (W.circuits[r.c].on ? 'off ' : 'on ') + r.c + ' lights';
    case 'fuse': return 'E  ' + (W.fuse.on ? 'pull the main fuse' : 'restore the main fuse');
    case 'vault': return p.key ? 'E  swipe keycard' : 'Vault \u2014 the night supervisor carries the keycard';
    case 'loot': return r.kind === 'ledger' ? 'E  take the ledger' : 'E  take cash';
    case 'coin': return 'E  pick up coin';
    case 'exit': return p.ledger ? 'E  slip out to the van' : 'The van \u2014 the ledger is in the vault';
  }
  return '';
}
function note(W, m) { W.msg = m; W.msgT = 3; }
function use(W) {
  const p = W.player, it = interactables(W);
  if (!it) return;
  const r = it.ref;
  switch (it.kind) {
    case 'guard':
      if (r.state === 'hunt' || r.aware >= 1 || !behind(r, p)) return note(W, describe(W, it));
      if (r.hasKey) { r.hasKey = false; p.key = true; W.events.push({ t: 'pickup' }); note(W, 'Keycard lifted from ' + r.name + '. The vault is north-east.'); }
      else { r.ko = true; r.torch = false; W.stats.kos++; note(W, r.name + ' is out. Someone may find him.'); noise(W, r.x, r.y, DATA.sfx_db.thud, 'thud', r); W.events.push({ t: 'ko' }); }
      break;
    case 'switch': {
      const c = W.circuits[r.c]; c.on = !c.on; W.events.push({ t: 'click' });
      if (!c.on) lightsChanged(W, r.c, r.x, r.y); else bakeLight(W);
      noise(W, r.x, r.y, DATA.sfx_db.click, 'click', null); break;
    }
    case 'fuse':
      W.fuse.on = !W.fuse.on; W.events.push({ t: 'fuse' });
      if (!W.fuse.on) lightsChanged(W, 'fuse', r.x, r.y); else bakeLight(W);
      noise(W, r.x, r.y, DATA.sfx_db.fuse, 'fuse', null); break;
    case 'vault':
      if (!p.key) return note(W, describe(W, it));
      r.open = true; W.grid[r.cy * MW + r.cx] = 0; W.lightDirty = true;
      noise(W, r.x, r.y, DATA.sfx_db.door, 'door', null); W.events.push({ t: 'door' }); note(W, 'Vault open.'); break;
    case 'loot':
      r.taken = true; W.events.push({ t: 'pickup' });
      if (r.kind === 'ledger') { p.ledger = true; note(W, 'Ledger taken. Back to the van \u2014 south-west.'); }
      else { W.stats.cash++; note(W, 'Cash ' + W.stats.cash + '/' + CASH.length); }
      break;
    case 'coin': W.coins.splice(W.coins.indexOf(r), 1); p.coins++; W.events.push({ t: 'pickup' }); break;
    case 'exit':
      if (!p.ledger) return note(W, describe(W, it));
      W.state = 'won'; W.events.push({ t: 'win' }); break;
  }
}
function throwCoin(W) {
  const p = W.player;
  if (p.coins <= 0) return note(W, 'No coins left.');
  p.coins--; W.stats.coins++; p.throwT = 0.35;
  const want = clamp(7 + p.pitch * 12, 2, 16), wall = castDist(W, p.x, p.y, p.a, want + 0.3);
  const d = Math.max(0.5, Math.min(want, wall - 0.3));
  W.flying.push({ x0: p.x, y0: p.y, x: p.x + Math.cos(p.a) * d, y: p.y + Math.sin(p.a) * d, t: 0, T: 0.25 + d * 0.05 });
  W.events.push({ t: 'throw' });
}

function step(W, inp, dt) {
  dt = Math.min(dt, 0.05);
  if (W.lightDirty) bakeLight(W);
  if (W.state !== 'play') return;
  W.time += dt; W.msgT -= dt;
  const p = W.player;
  p.a = wrap(p.a + (inp.dmx || 0)); p.pitch = clamp(p.pitch - (inp.dmy || 0), -0.9, 0.9);
  if (inp.crouch) {
    p.crouch = !p.crouch;
    if (p.crouch && p.speed > 4.3) { p.slideT = 0.6; noise(W, p.x, p.y, DATA.sfx_db.slide, 'slide', null); W.events.push({ t: 'slide' }); }
  }
  p.ch += ((p.crouch ? 1 : 0) - p.ch) * Math.min(1, dt * 12);
  const fx = Math.cos(p.a), fy = Math.sin(p.a);
  let mx = (inp.fwd ? 1 : 0) - (inp.back ? 1 : 0), my = (inp.right ? 1 : 0) - (inp.left ? 1 : 0);
  const ml = Math.hypot(mx, my) || 1; mx /= ml; my /= ml;
  const sprint = inp.sprint && !p.crouch && mx > 0;
  const top = p.crouch ? 1.2 : sprint ? DATA.pace.Run : DATA.pace.Walk;
  const wx = (fx * mx - fy * my) * top, wy = (fy * mx + fx * my) * top;
  p.slideT -= dt;
  if (p.slideT <= 0) { const k = Math.min(1, dt * ((mx || my) ? 14 : 11)); p.vx += (wx - p.vx) * k; p.vy += (wy - p.vy) * k; }
  else { p.vx *= Math.pow(0.4, dt); p.vy *= Math.pow(0.4, dt); }
  const R = 0.26, nx = p.x + p.vx * dt, ny = p.y + p.vy * dt;
  const free = (x, y) => !solidAt(W, x - R, y - R) && !solidAt(W, x + R, y - R) && !solidAt(W, x - R, y + R) && !solidAt(W, x + R, y + R);
  if (free(nx, p.y)) p.x = nx; else p.vx = 0;
  if (free(p.x, ny)) p.y = ny; else p.vy = 0;
  p.speed = Math.hypot(p.vx, p.vy);
  p.phase += p.speed * dt * (p.crouch ? 3.2 : 2.6);
  p.stepAcc += p.speed * dt;
  const stride = p.crouch ? 0.55 : p.speed > 4 ? 1.05 : 0.8;
  if (p.stepAcc > stride && p.slideT <= 0) { p.stepAcc = 0; const db = footfallDb(p.speed); noise(W, p.x, p.y, db, 'step', null); W.events.push({ t: 'pstep', db }); }

  p.fireCD -= dt; p.recoil *= Math.pow(0.002, dt); p.hurtT -= dt; p.throwT -= dt;
  if (p.reloadT > 0) { p.reloadT -= dt; if (p.reloadT <= 0) { const n = Math.min(8 - p.ammo, p.reserve); p.ammo += n; p.reserve -= n; } }
  if (inp.reload && p.reloadT <= 0 && p.ammo < 8 && p.reserve > 0) { p.reloadT = 1.4; W.events.push({ t: 'reload' }); }
  if (inp.fire && p.reloadT <= 0 && p.fireCD <= 0) { if (p.ammo > 0) shoot(W); else { W.events.push({ t: 'dry' }); p.fireCD = 0.3; } }
  if (inp.throw) throwCoin(W);
  if (inp.use) use(W);

  for (let i = W.flying.length - 1; i >= 0; i--) {
    const c = W.flying[i]; c.t += dt;
    if (c.t >= c.T) { W.flying.splice(i, 1); W.coins.push({ x: c.x, y: c.y }); noise(W, c.x, c.y, DATA.sfx_db.coin, 'coin', null); }
  }
  torchLight(W);
  for (const g of W.guards) updateGuard(W, g, dt);
  if (W.lightDirty) bakeLight(W);
  if (p.ledger && W.state === 'play' && Math.hypot(p.x - W.exit.x, p.y - W.exit.y) < 0.9) { W.state = 'won'; W.events.push({ t: 'win' }); }
}

function playerReadout(W) {
  const p = W.player, L = lightOn(W, p.x, p.y) * (p.crouch ? 0.55 : 1) * (p.speed > 0.3 ? 1 : 0.8);
  const moving = p.speed > 0.3, db = moving ? footfallDb(p.speed) : 0;
  return { L, seenAt: sightReach(L), db, heardAt: moving ? audibleRange(db) : 0 };
}

const API = { DATA, MW, MH, LR, LW, LH, makeWorld, step, bakeLight, lightOn, sample, solid, solidAt, los, wallsBetween,
  received, footfallDb, releasedDb, massLawTL, WALL_TL, sightReach, audibleRange, SHOT_PLAYER_DB, SHOT_GUARD_DB,
  interactables, describe, eyeZ, pathTo, lampOn, noise, playerReadout, CASH, wrap, clamp };
if (typeof module !== 'undefined' && module.exports) module.exports = API; else root.NIGHT = API;
})(this);
