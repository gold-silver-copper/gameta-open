// Ten Days Out: rules, data and map generation. No DOM; runs in node for test.js.
// Numbers marked [people.ron] / [weapons.ron] / [medical.ron] / [gunfight.ron] are
// copied from games/gunfight/assets/data; the rest are this game's own.
(function (root) {
'use strict';
function rng(seed) { let s = (seed >>> 0) || 0x9e3779b9; return function () { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; }; }
const PEOPLE = { // [people.ron]
  zones: { Head: { damage: 2.5, bleed: 0.02 }, Torso: { damage: 1.0, bleed: 0.015 }, Pelvis: { damage: 0.9, bleed: 0.015 },
    Arm: { damage: 0.5, bleed: 0.01 }, Leg: { damage: 0.6, bleed: 0.012 } },
  health: { hp: 100, down_hp: 20, down_bleed_hp_s: 0.6, wound_most_hp_s: 2.5, player_takes: 0.7 },
  moves: { sprint_s: 12, wind_s: 20, accel_s: 0.1, creep_mps: 1.3, walk_mps: 3.0, run_mps: 6.0 },
  flinch: { s: 0.3, aim_rad: 0.05, pace: 0.5 },
  sway: { rad: 0.004, crouched: 0.6, per_mps: 0.9, handgun: 1.6, rate: 1.3 },
  recoil: { climb_per_mps: 1.9, side_share: 0.5, handgun: 0.55, stiffness: 720, damping: 0.8 },
  kick: { time_s: 0.8, contact: 0.45, reach_m: 0.85, stagger_s: 0.6, stagger_rad: 0.25, shove_mps: 2.0 },
  crouch_m: 0.38,
};
// name/cartridge/mass/fire_interval from [weapons.ron]; cap/dmg/reload/recoil(m/s) are ours.
const WEAPONS = {
  magpie: { name: 'Magpie .357', cal: '.357', mass: 1.1, interval: 0.32, cap: 6, dmg: 46, handgun: true, reload: 2.6, recoil: 4.5, spread: 0.008 },
  swift: { name: 'Swift 9', cal: '9x19', mass: 2.1, interval: 0.055, cap: 30, dmg: 24, auto: true, reload: 2.2, recoil: 1.0, spread: 0.014 },
  skylark: { name: 'Skylark 9', cal: '9x19', mass: 2.9, interval: 0.06, cap: 30, dmg: 26, auto: true, reload: 2.4, recoil: 0.9, spread: 0.010 },
  grouse: { name: 'Grouse 12', cal: '12ga', mass: 3.6, interval: 0.75, cap: 6, dmg: 11, pellets: 8, reload: 0.5, tube: true, recoil: 3.4, spread: 0.045 },
  kestrel: { name: 'Kestrel AK', cal: '7.62x39', mass: 3.8, interval: 0.1, cap: 30, dmg: 40, auto: true, reload: 2.6, recoil: 1.8, spread: 0.007 },
  m4: { name: 'Maple M4', cal: '5.56x45', mass: 3.3, interval: 0.085, cap: 30, dmg: 34, auto: true, reload: 2.4, recoil: 1.4, spread: 0.005 },
  heron: { name: 'Heron 7.62', cal: '7.62x51', mass: 4.3, interval: 0.45, cap: 20, dmg: 64, reload: 2.8, recoil: 2.6, spread: 0.003 },
  osprey: { name: 'Osprey 7.62', cal: '7.62x51', mass: 4.1, interval: 1.1, cap: 5, dmg: 80, reload: 3.2, recoil: 2.6, spread: 0.0015, bolt: true },
};
const MED = { dressing: { name: 'Pressure dressing', use: 1.0 }, tq: { name: 'Tourniquet', use: 4.0 }, medkit: { name: 'Medkit', use: 1.0 } }; // [medical.ron] use_time_s
const LIMB = { Arm: 1, Leg: 1 };

function newBody(hp) { return { hp: hp, wounds: [], tq: {}, crippled: {} }; }
function hurt(body, zone, dmg, side, takes) {
  const z = PEOPLE.zones[zone]; const d = dmg * z.damage * (takes || 1);
  body.hp -= d;
  const bleed = Math.min(d * z.bleed, PEOPLE.health.wound_most_hp_s); // hp/s per hp of damage [people.ron]
  if (bleed > 0.02) body.wounds.push({ zone: zone, side: side || 'L', bleed: bleed, state: 'open' });
  return d;
}
function underTq(body, w) { return LIMB[w.zone] && body.tq[w.zone + w.side]; }
function bleedRate(body) { let r = 0; for (const w of body.wounds) if (w.state === 'open' && !underTq(body, w)) r += w.bleed; return r; }
function tick(body, dt, npc) {
  let r = bleedRate(body);
  if (npc && body.hp <= PEOPLE.health.down_hp) r = Math.max(r, PEOPLE.health.down_bleed_hp_s);
  body.hp -= r * dt; return r;
}
function worstOpen(body, limbOnly) {
  let best = null; for (const w of body.wounds) if (w.state === 'open' && !underTq(body, w) && (!limbOnly || LIMB[w.zone]) && (!best || w.bleed > best.bleed)) best = w; return best;
}
function dress(body) { const w = worstOpen(body); if (w) w.state = 'dressed'; return w; }
function medkit(body) { const w = worstOpen(body) || body.wounds.find(function (x) { return !x.treated; }); if (w) { w.state = 'dressed'; w.treated = true; } return w; }
function tourniquet(body) { const w = worstOpen(body, true); if (w) body.tq[w.zone + w.side] = true; return w; }
function limbFactor(body, zone) { // speed (Leg) or steadiness (Arm) left
  let f = 1; for (const w of body.wounds) if (w.zone === zone && !w.treated) f *= 0.85;
  for (const k in body.tq) if (body.tq[k] && k.indexOf(zone) === 0) f *= 0.75;
  for (const k in body.crippled) if (k.indexOf(zone) === 0) f *= 0.7;
  return Math.max(0.4, f);
}
// The night between days: what carrying wounds costs.
function night(body, inv, foodCost) {
  const log = []; const open = bleedRate(body);
  if (open > 0) { const loss = Math.min(60, open * 40); body.hp -= loss; log.push('You bled through the night: -' + loss.toFixed(0) + ' hp. Dress wounds before you sleep.'); }
  for (const k in body.tq) if (body.tq[k]) { body.crippled[k] = true; body.tq[k] = false; log.push('The tourniquet on your ' + k.replace('L', ' (left)').replace('R', ' (right)') + ' stayed on all night. The limb is ruined.'); }
  body.wounds = body.wounds.filter(function (w) { if (w.state !== 'open' && (w.treated || w.zone + w.side in body.crippled)) return false; return true; });
  let healed = 0; body.wounds = body.wounds.filter(function (w) { if (w.state === 'dressed' && (w.bleed < 0.5 || (healed++ & 1))) return false; return true; });
  if (inv.food >= foodCost) { inv.food -= foodCost; body.hp = Math.min(100, body.hp + 18); log.push('You eat ' + foodCost + ' tin' + (foodCost > 1 ? 's' : '') + ' and sleep: +18 hp.'); }
  else { inv.food = 0; body.hp -= 10; log.push('Nothing to eat. Hunger: -10 hp.'); }
  return log;
}

// ---- Maps -----------------------------------------------------------------
const THEMES = {
  open: { name: 'Open fields', ground: [0.45, 0.48, 0.28], blurb: 'long sightlines, hedgerows, dry-stone walls' },
  roadblock: { name: 'Roadblock', ground: [0.40, 0.40, 0.33], blurb: 'wrecks and concrete across the road' },
  woods: { name: 'Woods', ground: [0.28, 0.33, 0.20], blurb: 'close trees, short sight' },
  farmhouse: { name: 'Farmhouse', ground: [0.44, 0.43, 0.27], blurb: 'a house and barn worth searching' },
  marsh: { name: 'Marsh', ground: [0.33, 0.37, 0.27], blurb: 'reeds hide you, water slows you' },
  quarry: { name: 'Quarry', ground: [0.55, 0.52, 0.46], blurb: 'rock and gravel, high ground' },
  ruin: { name: 'Ruined village', ground: [0.40, 0.38, 0.33], blurb: 'broken walls, lots of corners' },
  line: { name: 'The Line', ground: [0.42, 0.42, 0.40], blurb: 'the last checkpoint before safety' },
};
const COL = { hedge: [0.20, 0.32, 0.14], stone: [0.52, 0.50, 0.44], concrete: [0.62, 0.61, 0.57], brick: [0.55, 0.30, 0.22], wood: [0.45, 0.32, 0.20],
  trunk: [0.30, 0.22, 0.15], hay: [0.80, 0.66, 0.33], wreck: [0.45, 0.20, 0.16], rock: [0.50, 0.48, 0.45], reed: [0.55, 0.52, 0.30], crate: [0.48, 0.40, 0.22], roof: [0.30, 0.20, 0.18] };

function genMap(theme, seed, day, danger) {
  for (let attempt = 0; attempt < 12; attempt++) {
    const m = lay(theme, seed + attempt * 7919, day, danger);
    if (reachable(m)) { m.attempts = attempt + 1; return m; } // laid again when not reached [gunfight.ron]
  }
  return lay('open', seed, day, 0);
}
function lay(theme, seed, day, danger) {
  const r = rng(seed); const ri = function (a, b) { return a + Math.floor(r() * (b - a + 1)); }; const rf = function (a, b) { return a + r() * (b - a); };
  const L = theme === 'line' ? 70 : Math.round(rf(62, 84)), W = Math.round(rf(30, 38));
  const m = { theme: theme, L: L, W: W, roadZ: W / 2 + rf(-4, 4), boxes: [], deco: [], water: [], crates: [], spawns: [], seed: seed };
  const roadW = 2.4;
  function add(x0, z0, x1, z1, y0, y1, col, o) {
    const b = Object.assign({ x0: Math.min(x0, x1), z0: Math.min(z0, z1), x1: Math.max(x0, x1), z1: Math.max(z0, z1), y0: y0, y1: y1, col: col, solid: true, sight: true, pass: false }, o || {});
    b.mn = [b.x0, b.y0, b.z0]; b.mx = [b.x1, b.y1, b.z1]; m.boxes.push(b); return b;
  }
  function free(x0, z0, x1, z1, margin, road) {
    margin = margin == null ? 1.1 : margin;
    if (x0 < 9 || x1 > L - 6 || z0 < 1 || z1 > W - 1) return false;
    if (!road && z1 > m.roadZ - roadW && z0 < m.roadZ + roadW) return false;
    for (const b of m.boxes) if (b.solid && x0 - margin < b.x1 && x1 + margin > b.x0 && z0 - margin < b.z1 && z1 + margin > b.z0) return false;
    return true;
  }
  function place(w, d, tries, road) { for (let i = 0; i < (tries || 40); i++) { const x = rf(9, L - 6 - w), z = rf(1, W - 1 - d); if (free(x, z, x + w, z + d, null, road)) return [x, z]; } return null; }
  // The blind: the full-height concrete wall 1.5 m east of the start [gunfight.ron map.blind]
  add(3.35, m.roadZ - 2.0, 3.65, m.roadZ + 2.0, 0, 4.0, COL.concrete);
  function hedgeLine(x, h, col, thick, gaps) { // across the map, gapped, gap at the road
    const cuts = [[m.roadZ - roadW, m.roadZ + roadW]];
    for (let g = 0; g < gaps; g++) { const z = rf(2, W - 4); cuts.push([z, z + 2.6]); }
    cuts.sort(function (a, b) { return a[0] - b[0]; });
    let z = 0; for (const c of cuts) { if (c[0] - z > 0.6) add(x, z, x + thick, c[0], 0, h, col, { pass: col === COL.hedge }); z = Math.max(z, c[1]); }
    if (W - z > 0.6) add(x, z, x + thick, W, 0, h, col, { pass: col === COL.hedge });
  }
  function wall(len, h, col, thick) { const along = r() < 0.5; const w = along ? len : thick, d = along ? thick : len; const p = place(w, d); if (p) add(p[0], p[1], p[0] + w, p[1] + d, 0, h, col); }
  function tree(big) { const p = place(0.5, 0.5, 30); if (!p) return; const t = add(p[0], p[1], p[0] + 0.45, p[1] + 0.45, 0, big ? 7 : 5, COL.trunk, { sight: true });
    m.deco.push({ kind: 'canopy', x: p[0] + 0.22, z: p[1] + 0.22, h: t.y1, s: rf(1.4, 2.4), yaw: rf(0, 6), col: [0.18 + r() * 0.12, 0.30 + r() * 0.1, 0.12] }); }
  function hay() { const p = place(1.4, 1.4); if (p) add(p[0], p[1], p[0] + 1.4, p[1] + 1.4, 0, 1.3, COL.hay); }
  function wreck(onRoad) { const along = r() < 0.6; const w = along ? 4.2 : 1.8, d = along ? 1.8 : 4.2; let p;
    if (onRoad) { const x = rf(12, L - 12); const z = r() < 0.5 ? m.roadZ - roadW - d - 0.2 + 1.2 : m.roadZ + roadW - 1.2; p = free(x, z, x + w, z + d, 0.5, true) ? [x, z] : null; } else p = place(w, d);
    if (!p) return; add(p[0], p[1], p[0] + w, p[1] + d, 0.25, 1.0, [COL.wreck, [0.25, 0.32, 0.38], [0.5, 0.48, 0.4], [0.2, 0.2, 0.2]][ri(0, 3)]);
    m.deco.push({ kind: 'cabin', x0: p[0] + w * 0.25, z0: p[1] + d * 0.25, x1: p[0] + w * 0.75, z1: p[1] + d * 0.75, y0: 1.0, y1: 1.5 }); }
  function building(w, d, h, col, broken) {
    const p = place(w, d, 60); if (!p) return null; const x = p[0], z = p[1], t = 0.25;
    const sides = [[x, z, x + w, z + t], [x, z + d - t, x + w, z + d], [x, z, x + t, z + d], [x + w - t, z, x + w, z + d]];
    sides.forEach(function (s, i) {
      const horiz = i < 2; const a = horiz ? s[0] : s[1], b = horiz ? s[2] : s[3]; const len = b - a;
      const door = a + rf(0.8, len - 2.0); const segs = [[a, door], [door + 1.2, b]];
      if (i > 1 && r() < 0.5) segs.splice(0, 2, [a, b]);
      for (const sg of segs) { if (sg[1] - sg[0] < 0.2) continue; let hh = h; if (broken) hh = rf(0.8, h);
        if (horiz) add(sg[0], s[1], sg[1], s[3], 0, hh, col); else add(s[0], sg[0], s[2], sg[1], 0, hh, col); }
    });
    if (!broken) add(x - 0.3, z - 0.3, x + w + 0.3, z + d + 0.3, h, h + 0.25, COL.roof, { solid: false, sight: false });
    else for (let i = 0; i < 3; i++) { const rx = rf(x + 0.5, x + w - 1.5), rz = rf(z + 0.5, z + d - 1.5); add(rx, rz, rx + 1, rz + rf(0.6, 1.4), 0, rf(0.3, 0.7), COL.stone); }
    return [x, z, w, d];
  }
  function water(n) { for (let i = 0; i < n; i++) { const w = rf(4, 10), d = rf(3, 8); const x = rf(10, L - 8 - w), z = rf(1, W - 1 - d); if (z + d > m.roadZ - roadW && z < m.roadZ + roadW) continue; m.water.push({ x0: x, z0: z, x1: x + w, z1: z + d }); } }
  function reeds(n) { for (let i = 0; i < n; i++) { const w = rf(1.5, 4), d = rf(1.5, 4); const x = rf(9, L - 6 - w), z = rf(1, W - 1 - d); if (z + d > m.roadZ - roadW && z < m.roadZ + roadW) continue; add(x, z, x + w, z + d, 0, 1.75, COL.reed, { solid: false, pass: true }); } }
  const T = theme;
  if (T === 'open') { // [gunfight.ron themes.open]: hedges 2-4, walls 2-4 dry stone, trees 3-7, hay 2-5, wrecks 1-3, barns 1
    const nh = ri(2, 4); for (let i = 0; i < nh; i++) hedgeLine(14 + (i + rf(0.2, 0.8)) * (L - 22) / nh, 1.8, COL.hedge, 0.9, ri(1, 2));
    building(rf(7, 9), rf(5, 7), 4.2, COL.wood);
    for (let i = ri(2, 4); i--;) wall(rf(4, 9), 0.9, COL.stone, 0.6);
    for (let i = ri(3, 7); i--;) tree(true); for (let i = ri(2, 5); i--;) hay(); for (let i = ri(1, 3); i--;) wreck(false);
  } else if (T === 'roadblock' || T === 'line') { // [gunfight.ron themes.roadblock]: walls 2-4 low concrete, wrecks 4-6, trees 0-2, barns 0-1, hedges 0-1
    for (let i = ri(0, 1); i--;) hedgeLine(rf(16, L - 20), 1.8, COL.hedge, 0.9, 2);
    const bx = L * (T === 'line' ? 0.72 : rf(0.45, 0.65)); // barrier across the road, gapped
    add(bx, m.roadZ - 7, bx + 0.6, m.roadZ - 1.3, 0, 1.0, COL.concrete); add(bx, m.roadZ + 1.3, bx + 0.6, m.roadZ + 7, 0, 1.0, COL.concrete);
    for (let i = ri(2, 4); i--;) wall(rf(2.5, 5), 1.0, COL.concrete, 0.5);
    for (let i = ri(4, 6); i--;) wreck(i < 2);
    for (let i = ri(0, 2); i--;) tree(false); if (r() < 0.5 || T === 'line') building(6, 5, 3.4, COL.concrete);
    if (T === 'line') { building(5, 4, 3.4, COL.concrete); for (let i = 4; i--;) { const p = place(2, 0.6); if (p) add(p[0], p[1], p[0] + 2, p[1] + 0.6, 0, 0.9, [0.6, 0.55, 0.4]); } }
  } else if (T === 'woods') {
    for (let i = ri(34, 52); i--;) tree(r() < 0.6);
    for (let i = ri(4, 8); i--;) wall(rf(3, 6), 0.5, COL.trunk, 0.5);
    for (let i = ri(5, 9); i--;) { const p = place(rf(1.5, 3), rf(1.5, 3)); if (p) add(p[0], p[1], p[0] + 2, p[1] + 2, 0, 1.4, COL.hedge, { solid: false, pass: true }); }
  } else if (T === 'farmhouse') {
    const hse = building(rf(9, 11), rf(7, 9), 3.2, COL.brick); if (hse) add(hse[0] + hse[2] / 2, hse[1] + 0.25, hse[0] + hse[2] / 2 + 0.15, hse[1] + hse[3] * 0.6, 0, 3.2, COL.wood);
    building(rf(8, 10), rf(6, 7), 4.5, COL.wood);
    for (let i = ri(1, 2); i--;) hedgeLine(rf(14, L - 14), 1.8, COL.hedge, 0.9, 2);
    for (let i = ri(2, 4); i--;) hay(); for (let i = ri(1, 3); i--;) wall(rf(4, 8), 0.9, COL.stone, 0.6); for (let i = ri(2, 5); i--;) tree(true); wreck(false);
  } else if (T === 'marsh') {
    water(ri(5, 8)); reeds(ri(10, 16)); for (let i = ri(2, 5); i--;) tree(false); for (let i = ri(0, 1); i--;) wreck(false);
    building(5, 4, 3.0, COL.wood);
  } else if (T === 'quarry') {
    for (let i = ri(10, 16); i--;) { const w = rf(2, 5), d = rf(2, 5); const p = place(w, d); if (p) add(p[0], p[1], p[0] + w, p[1] + d, 0, rf(1.2, 4.5), COL.rock); }
    for (let i = ri(3, 5); i--;) { const p = place(3, 3); if (p) add(p[0], p[1], p[0] + 3, p[1] + 3, 0, 0.9, [0.6, 0.56, 0.48]); }
    building(5, 4, 3.0, [0.4, 0.42, 0.45]); for (let i = ri(1, 2); i--;) wreck(false);
  } else if (T === 'ruin') {
    for (let i = ri(3, 5); i--;) building(rf(5, 8), rf(5, 7), 3.0, r() < 0.5 ? COL.brick : COL.stone, true);
    for (let i = ri(4, 7); i--;) wall(rf(1, 3), rf(0.4, 1.0), COL.stone, rf(0.6, 1.2)); for (let i = ri(1, 3); i--;) tree(false); wreck(true);
  }
  // Hostiles: fewer than gunfight's most_hostiles 16, growing with the days.
  const pool = ['magpie', 'swift', 'grouse'].concat(day >= 4 ? ['kestrel', 'skylark'] : []).concat(day >= 7 ? ['m4', 'heron', 'osprey', 'kestrel'] : []);
  const n = Math.min(10, Math.round(1.5 + day * 0.5 + danger * 1.6 + (T === 'line' ? 3 : 0)));
  for (let i = 0; i < n; i++) {
    for (let k = 0; k < 40; k++) {
      const x = rf(Math.max(20, L * 0.3), L - 3), z = rf(2, W - 2);
      if (!pointFree(m, x, z)) continue;
      const pts = [[x, z]]; for (let j = 0; j < 2; j++) { const px = Math.min(L - 2, Math.max(16, x + rf(-9, 9))), pz = Math.min(W - 2, Math.max(2, z + rf(-9, 9))); if (pointFree(m, px, pz)) pts.push([px, pz]); }
      m.spawns.push({ x: x, z: z, wep: pool[ri(0, pool.length - 1)], patrol: pts, yaw: rf(0, 6.28) }); break;
    }
  }
  // Containers to scavenge.
  const nc = ri(3, 5) + (T === 'farmhouse' || T === 'ruin' ? 2 : 0);
  for (let i = 0; i < nc; i++) for (let k = 0; k < 40; k++) {
    const x = rf(8, L - 4), z = rf(1.5, W - 1.5); if (!pointFree(m, x, z, 0.7)) continue;
    m.crates.push({ x: x, z: z, yaw: rf(0, 6), loot: rollLoot(r, day, danger), searched: false, kind: r() < 0.5 ? 'crate' : 'bag' }); break;
  }
  m.start = { x: 1.8, z: m.roadZ }; m.exit = { x: L - 2.5, z: m.roadZ };
  return m;
}
function pointFree(m, x, z, rad) { rad = rad || 0.6; for (const b of m.boxes) if (b.solid && b.y0 < 1.8 && x + rad > b.x0 && x - rad < b.x1 && z + rad > b.z0 && z - rad < b.z1) return false; return true; }
function rollLoot(r, day, danger) {
  const L = []; const n = 1 + Math.floor(r() * (2 + danger));
  const cals = ['.357', '9x19', '12ga', '7.62x39', '5.56x45', '7.62x51'];
  for (let i = 0; i < n; i++) {
    const x = r();
    if (x < 0.32) { const c = cals[Math.floor(r() * cals.length)]; L.push({ t: 'ammo', cal: c, n: c === '12ga' ? 4 + Math.floor(r() * 6) : c === '.357' ? 6 + Math.floor(r() * 7) : 10 + Math.floor(r() * 21) }); }
    else if (x < 0.52) L.push({ t: 'food', n: 1 + (r() < 0.3 ? 1 : 0) });
    else if (x < 0.70) L.push({ t: 'dressing', n: 1 + (r() < 0.4 ? 1 : 0) });
    else if (x < 0.79) L.push({ t: 'tq', n: 1 });
    else if (x < 0.87) L.push({ t: 'medkit', n: 1 });
    else { const ids = day < 4 ? ['swift', 'grouse', 'skylark'] : ['kestrel', 'm4', 'grouse', 'heron', 'osprey', 'skylark']; const id = ids[Math.floor(r() * ids.length)]; L.push({ t: 'weapon', id: id, mag: Math.floor(WEAPONS[id].cap * (0.3 + 0.7 * r())) }); }
  }
  return L;
}
function reachable(m) { // grid flood from the start to the exit, 0.5 m cells, 0.3 m body
  const c = 0.5, nx = Math.ceil(m.L / c), nz = Math.ceil(m.W / c); const blk = new Uint8Array(nx * nz);
  for (const b of m.boxes) { if (!b.solid || b.y1 <= 0.35 || b.y0 >= 1.8) continue;
    for (let i = Math.max(0, Math.floor((b.x0 - 0.3) / c)); i <= Math.min(nx - 1, Math.floor((b.x1 + 0.3) / c)); i++)
      for (let j = Math.max(0, Math.floor((b.z0 - 0.3) / c)); j <= Math.min(nz - 1, Math.floor((b.z1 + 0.3) / c)); j++) blk[i * nz + j] = 1; }
  const s = Math.floor(m.start.x / c) * nz + Math.floor(m.start.z / c), g = Math.floor(m.exit.x / c) * nz + Math.floor(m.exit.z / c);
  if (blk[s] || blk[g]) return false; const seen = new Uint8Array(nx * nz); const q = [s]; seen[s] = 1;
  while (q.length) { const k = q.pop(); if (k === g) return true; const i = Math.floor(k / nz), j = k % nz;
    const nb = [[i + 1, j], [i - 1, j], [i, j + 1], [i, j - 1]]; for (const p of nb) { if (p[0] < 0 || p[1] < 0 || p[0] >= nx || p[1] >= nz) continue; const kk = p[0] * nz + p[1]; if (!seen[kk] && !blk[kk]) { seen[kk] = 1; q.push(kk); } } }
  return false;
}
const ROADS = ['the old A-road', 'a farm track', 'the canal path', 'the rail cutting', 'the ridge lane', 'the bypass', 'a drovers\u2019 way', 'the river road'];
function routeOptions(day, seed, last) {
  if (day >= 10) return [{ theme: 'line', danger: 1.5, food: 1, road: 'the last mile', note: 'The checkpoint. Beyond it, safety.' }];
  const r = rng(seed * 31 + day * 977); const keys = ['open', 'roadblock', 'woods', 'farmhouse', 'marsh', 'quarry', 'ruin'].filter(function (k) { return k !== last; });
  const a = keys.splice(Math.floor(r() * keys.length), 1)[0], b = keys[Math.floor(r() * keys.length)];
  const hi = 1.2 + r() * 0.8, lo = r() * 0.7;
  return [{ theme: a, danger: hi, food: 1, road: ROADS[Math.floor(r() * ROADS.length)], note: 'Direct. Smoke on the horizon: armed people, and what they guard.' },
          { theme: b, danger: lo, food: 2, road: ROADS[Math.floor(r() * ROADS.length)], note: 'A long detour: quieter, picked over, two tins of food.' }];
}
const API = { rng: rng, PEOPLE: PEOPLE, WEAPONS: WEAPONS, MED: MED, THEMES: THEMES, COL: COL, newBody: newBody, hurt: hurt, bleedRate: bleedRate, tick: tick,
  dress: dress, medkit: medkit, tourniquet: tourniquet, worstOpen: worstOpen, limbFactor: limbFactor, night: night, genMap: genMap, reachable: reachable,
  pointFree: pointFree, routeOptions: routeOptions, rollLoot: rollLoot };
if (typeof module !== 'undefined' && module.exports) module.exports = API; else root.SIM = API;
})(this);
