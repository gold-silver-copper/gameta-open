// RELAY core: pure rules (arsenal, feeds, ballistics, movement, collision).
// No DOM. Loaded by index.html and by test.js (node). See README for the
// Gunfight functions each rule is ported from. "est" = not in Gunfight data.
(function (root) {
  'use strict';
  // ammunition.ron propellant_j (9x19, 7.62x51: est); bullet mass kg est.
  const PROPELLANT_J = { '9x19': 2400, '.357': 4220, '5.56x45': 5310, '7.62x39': 6160, '7.62x51': 9000, '12ga': 7160 };
  const BULLET_KG = { '9x19': 0.008, '.357': 0.0102, '5.56x45': 0.004, '7.62x39': 0.008, '7.62x51': 0.0095, '12ga': 0.0035 };
  const PELLETS = { '12ga': 9 };
  // ballistics.ron model: barrel_efficiency_max 0.35, barrel_efficiency_scale_m 0.15
  const EFF_MAX = 0.35, EFF_SCALE = 0.15;
  // Port of content/ballistics.rs Ballistics::muzzle_velocity, called as in
  // weapon/mod.rs muzzle_velocity: propellant split per pellet.
  function muzzleVelocity(cart, barrel) {
    const e = EFF_MAX * (1 - Math.exp(-Math.max(0, barrel) / EFF_SCALE));
    return Math.sqrt(2 * (PROPELLANT_J[cart] / (PELLETS[cart] || 1)) * e / BULLET_KG[cart]);
  }
  function muzzleEnergy(cart, barrel) { const v = muzzleVelocity(cart, barrel); return 0.5 * BULLET_KG[cart] * v * v * (PELLETS[cart] || 1); }
  const FEED = { ClosedBoltDetachable: 'box', OpenBoltBelt: 'belt', PumpTube: 'tube', Revolver: 'cylinder', BoltInternal: 'internal' };
  const SPREAD = { Pistol: 0.012, Revolver: 0.01, Smg: 0.018, Carbine: 0.008, Rifle: 0.009, Dmr: 0.003, Bolt: 0.0015, Shotgun: 0.055, Lmg: 0.02 };
  // weapons.ron: id, name, class, action, fire_modes, cartridge, magazine
  // family (magazines.ron), capacity, mass_kg, barrel m (attachment est),
  // rpm est, hand-cycle s est, reload s est, look colour.
  const ROWS = [
    ['wren9', 'Wren 9 Compact', 'Pistol', 'ClosedBoltDetachable', ['Semi'], '9x19', 'wren12', 12, 0.7, 0.09, 420, 0, 1.2, [0.16, 0.16, 0.18]],
    ['vireo9', 'Vireo 9', 'Pistol', 'ClosedBoltDetachable', ['Semi'], '9x19', 'vireo15', 15, 0.9, 0.114, 400, 0, 1.3, [0.12, 0.12, 0.13]],
    ['magpie357', 'Magpie .357', 'Revolver', 'Revolver', ['Semi'], '.357', '', 6, 1.1, 0.102, 240, 0, 0.32, [0.55, 0.56, 0.6]],
    ['swift9', 'Swift 9', 'Smg', 'ClosedBoltDetachable', ['Semi', 'Burst', 'Auto'], '9x19', 'skylark', 30, 2.1, 0.13, 1100, 0, 1.5, [0.2, 0.22, 0.25]],
    ['skylark9', 'Skylark 9', 'Smg', 'ClosedBoltDetachable', ['Semi', 'Auto'], '9x19', 'skylark', 30, 2.9, 0.225, 800, 0, 1.6, [0.14, 0.15, 0.17]],
    ['maple_m4', 'Maple M4', 'Carbine', 'ClosedBoltDetachable', ['Semi', 'Auto'], '5.56x45', 'maple', 30, 3.3, 0.368, 800, 0, 1.8, [0.25, 0.22, 0.17]],
    ['maple_c7', 'Maple C7', 'Rifle', 'ClosedBoltDetachable', ['Semi', 'Burst'], '5.56x45', 'maple', 30, 3.1, 0.508, 750, 0, 1.8, [0.2, 0.26, 0.2]],
    ['kestrel_ak', 'Kestrel AK', 'Rifle', 'ClosedBoltDetachable', ['Semi', 'Auto'], '7.62x39', 'kestrel30', 30, 3.8, 0.415, 600, 0, 2.0, [0.35, 0.2, 0.1]],
    ['heron_dmr', 'Heron 7.62', 'Dmr', 'ClosedBoltDetachable', ['Semi'], '7.62x51', 'heron20', 20, 4.3, 0.51, 300, 0, 2.1, [0.3, 0.29, 0.22]],
    ['osprey_bolt', 'Osprey 7.62', 'Bolt', 'BoltInternal', ['Semi'], '7.62x51', '', 5, 4.1, 0.61, 600, 0.85, 0.5, [0.32, 0.2, 0.12]],
    ['grouse_pump', 'Grouse 12', 'Shotgun', 'PumpTube', ['Semi'], '12ga', '', 6, 3.6, 0.47, 600, 0.5, 0.42, [0.18, 0.16, 0.15]],
    ['condor_lmg', 'Condor 7.62', 'Lmg', 'OpenBoltBelt', ['Auto'], '7.62x51', 'belt762', 100, 7.8, 0.55, 650, 0, 3.4, [0.11, 0.12, 0.13]],
  ];
  const WEAPONS = {};
  for (const r of ROWS) {
    const [id, name, cls, action, modes, cart, family, cap, mass, barrel, rpm, cycleS, reloadS, color] = r;
    const pellets = PELLETS[cart] || 1, energy = muzzleEnergy(cart, barrel), mv = muzzleVelocity(cart, barrel);
    // weapon/mod.rs fire: recoil_mps = projectile momentum / gun mass (gas term omitted)
    const recoil = BULLET_KG[cart] * pellets * mv / mass;
    WEAPONS[id] = { id, name, cls, action, feed: FEED[action], byHand: action === 'PumpTube' || action === 'BoltInternal',
      modes, cart, family, cap, mass, barrel, rpm, cycleS, reloadS, color, pellets, energy, mv, recoil,
      dmg: 18 * Math.sqrt(energy / pellets / 100), spread: SPREAD[cls], kick: 0.012 * recoil };
  }
  // ---- pouch: spare feeds by magazine family, loose rounds by cartridge
  function newPouch() { return { mags: {}, loose: {} }; }
  function addMag(p, fam, n) { (p.mags[fam] = p.mags[fam] || []).push(n); }
  function takeMag(p, fam) { const a = p.mags[fam]; if (!a || !a.length) return null; let bi = 0; for (let i = 1; i < a.length; i++) if (a[i] > a[bi]) bi = i; return a.splice(bi, 1)[0]; }
  function addLoose(p, cart, n) { if (n > 0) p.loose[cart] = (p.loose[cart] || 0) + n; }
  function mergePouch(p, q) { for (const f in q.mags) for (const n of q.mags[f]) if (n > 0) addMag(p, f, n); for (const c in q.loose) addLoose(p, c, q.loose[c]); }
  // ---- gun state. `chamber` mirrors Item.rounds on the gun (the chambered
  // round); `rounds` is the fed magazine/belt/tube/cylinder.
  function makeGun(id, rounds) {
    const d = WEAPONS[id]; if (!d) throw new Error('unknown weapon ' + id);
    const g = { id, d, rounds: 0, chamber: false, spent: 0, cool: 0, cycle: 0, reload: null, cover: false, mode: 0, spare: null, dropped: 0 };
    if (rounds == null) rounds = d.cap + (d.feed === 'box' ? 1 : 0);
    if (d.feed === 'box') { if (rounds > 0) { g.chamber = true; g.rounds = Math.min(d.cap, rounds - 1); } }
    else g.rounds = Math.min(d.cap, rounds);
    g.mode = d.modes.length - 1;
    return g;
  }
  function loaded(g) { return g.rounds + (g.chamber ? 1 : 0); }
  function canFire(g) {
    if (g.cool > 0 || g.cycle > 0 || g.cover) return false;
    if (g.reload && g.reload.phase !== 'single') return false;
    return g.d.feed === 'box' ? g.chamber : g.rounds > 0;
  }
  // Port of weapon/mod.rs fire + feed: chambered round leaves, the next is
  // fed by the shot unless the action is by_hand (pump/bolt: rack first).
  function fire(g) {
    if (!canFire(g)) return false;
    const d = g.d; g.reload = null;
    if (d.feed === 'box') { g.chamber = false; if (g.rounds > 0) { g.rounds--; g.chamber = true; } }
    else { g.rounds--; if (d.feed === 'cylinder') g.spent++; }
    g.cool = 60 / d.rpm;
    if (d.byHand) g.cycle = d.cycleS; // queue_rack: the pump/bolt is worked before the next
    return true;
  }
  // Port of tasks/mod.rs reload: mag out (into palm, or let drop free when
  // emergency), fresh from pouch, old put away, seat, bolt if chamber empty.
  function startReload(g, p) {
    const d = g.d; if (g.reload) return false;
    if (d.feed === 'box') {
      if (!(p.mags[d.family] || []).length || (g.chamber && g.rounds >= d.cap)) return false;
      const emergency = !g.chamber;
      g.reload = { phase: 'swap', emergency, t: d.reloadS * (emergency ? 0.75 : 1) + (emergency ? 0.45 : 0) };
      return true;
    }
    if (d.feed === 'belt') {
      if (!(p.mags[d.family] || []).length) return false;
      g.cover = true; g.reload = { phase: 'swap', t: d.reloadS - 0.7 }; return true; // "will not fire with the cover open"
    }
    if ((p.loose[d.cart] || 0) <= 0 || g.rounds >= d.cap) return false;
    g.reload = d.feed === 'cylinder' && g.spent > 0 ? { phase: 'eject', t: 0.55 } : { phase: 'single', t: d.reloadS };
    return true;
  }
  function updateGun(g, dt, p) {
    g.cool = Math.max(0, g.cool - dt); g.cycle = Math.max(0, g.cycle - dt);
    const r = g.reload; if (!r) return null;
    r.t -= dt; if (r.t > 0) return null;
    const d = g.d;
    if (r.phase === 'swap') {
      const m = takeMag(p, d.family);
      if (d.feed === 'box') {
        if (m == null) { g.reload = null; return 'dry'; }
        if (g.rounds > 0) { if (r.emergency) g.dropped = g.rounds; else addMag(p, d.family, g.rounds); }
        g.rounds = m; if (!g.chamber && g.rounds > 0) { g.rounds--; g.chamber = true; }
        g.reload = null; return 'done';
      }
      if (m != null) { if (g.rounds > 0) addMag(p, d.family, g.rounds); g.rounds = m; }
      r.phase = 'close'; r.t = 0.7; return 'belt';
    }
    if (r.phase === 'close') { g.cover = false; g.reload = null; return 'done'; }
    if (r.phase === 'eject') { addLoose(p, d.cart, g.rounds); g.rounds = 0; g.spent = 0; r.phase = 'single'; r.t = d.reloadS; return 'eject'; }
    if (g.rounds < d.cap && (p.loose[d.cart] || 0) > 0) {
      g.rounds++; p.loose[d.cart]--;
      if (g.rounds < d.cap && p.loose[d.cart] > 0) { r.t = d.reloadS; return 'load'; }
    }
    g.reload = null; return 'done';
  }
  // Take a fallen gun's feed (and the fallen's spares) into the pouch; the
  // chambered round stays in the gun.
  function strip(src, p) {
    const d = src.d, n = src.rounds; let out = '';
    if (n > 0) {
      if (d.family) { addMag(p, d.family, n); out = d.family + ' feed ' + n; } else { addLoose(p, d.cart, n); out = n + 'x ' + d.cart; }
      src.rounds = 0; if (d.feed === 'cylinder') src.spent = d.cap;
    }
    if (src.spare) { mergePouch(p, src.spare); src.spare = null; out += (out ? ' + ' : '') + 'spares'; }
    return out;
  }
  function throwDamage(mass, rel) { return 0.5 * mass * rel * rel / 14; }
  // archetypes.ron (exact); kit weights kits.ron (rifleman, marksman, heavy est)
  const ARCHETYPES = {
    rifleman: { pace: 'Walk', holds: false, shaken: 2.0, aim: 1.0, refire: 0.55, flank: 0.45, kit: { Carbine: 3, Rifle: 2 } },
    pistol_rusher: { pace: 'Run', holds: false, shaken: 2.0, aim: 1.0, refire: 0.55, flank: 0.85, kit: { Pistol: 3, Smg: 1.5, Revolver: 1 } },
    heavy: { pace: 'Walk', holds: false, shaken: 1.0, aim: 0.9, refire: 0.6, flank: 0.15, kit: { Lmg: 1 }, plate: true },
    militia: { pace: 'Walk', holds: false, shaken: 2.5, aim: 1.2, refire: 0.7, flank: 0.35, kit: { Rifle: 3, Bolt: 2, Shotgun: 2, Carbine: 1, Revolver: 1 } },
    guard: { pace: 'Walk', holds: false, shaken: 2.5, aim: 1.1, refire: 0.6, flank: 0.3, kit: { Pistol: 4, Shotgun: 0.7, Revolver: 0.5 } },
    worker: { pace: 'Walk', holds: false, shaken: 3.0, aim: 1.3, refire: 0.8, flank: 0.15, kit: { Shotgun: 3, Pistol: 1, Revolver: 1 } },
    breacher: { pace: 'Run', holds: false, shaken: 1.5, aim: 1.0, refire: 0.65, flank: 0.9, kit: { Shotgun: 4, Smg: 1 } },
    smg_rusher: { pace: 'Run', holds: false, shaken: 1.5, aim: 1.0, refire: 0.5, flank: 0.85, kit: { Smg: 5, Carbine: 1 } },
    marksman: { pace: 'Creep', holds: true, shaken: 2.5, aim: 0.8, refire: 0.9, flank: 0.1, kit: { Dmr: 2, Bolt: 1 } },
  };
  const PACE = { Creep: 1.4, Walk: 3, Run: 5.5 };
  const CLASS_GUNS = { Pistol: ['vireo9', 'wren9'], Revolver: ['magpie357'], Smg: ['skylark9', 'swift9'], Carbine: ['maple_m4'],
    Rifle: ['kestrel_ak', 'maple_c7'], Dmr: ['heron_dmr'], Bolt: ['osprey_bolt'], Shotgun: ['grouse_pump'], Lmg: ['condor_lmg'] };
  function pickWeighted(obj, rnd) { let t = 0; for (const k in obj) t += obj[k]; let x = rnd() * t; for (const k in obj) { x -= obj[k]; if (x <= 0) return k; } return Object.keys(obj)[0]; }
  // ---- collision: world = AABBs [x0,y0,z0,x1,y1,z1]
  function overlapAny(x, y, z, hw, h, w) {
    for (const b of w) if (x + hw > b[0] && x - hw < b[3] && y + h > b[1] && y < b[4] && z + hw > b[2] && z - hw < b[5]) return b;
    return null;
  }
  function moveBody(p, v, hw, h, world, dt) {
    const c = { ground: false, ceil: false, block: null, nx: 0, nz: 0, vx: v[0], vz: v[2] };
    for (const a of [0, 2, 1]) {
      p[a] += v[a] * dt;
      for (let i = 0; i < world.length; i++) {
        const b = world[i];
        if (!(p[0] + hw > b[0] && p[0] - hw < b[3] && p[1] + h > b[1] && p[1] < b[4] && p[2] + hw > b[2] && p[2] - hw < b[5])) continue;
        if (a === 1) { if (v[1] <= 0) { p[1] = b[4]; c.ground = true; } else { p[1] = b[1] - h; c.ceil = true; } v[1] = 0; }
        else {
          const lo = a === 0 ? b[0] : b[2], hi = a === 0 ? b[3] : b[5];
          if (v[a] > 0 || (v[a] === 0 && p[a] < (lo + hi) / 2)) { p[a] = lo - hw - 1e-4; if (a === 0) c.nx = -1; else c.nz = -1; }
          else { p[a] = hi + hw + 1e-4; if (a === 0) c.nx = 1; else c.nz = 1; }
          v[a] = 0; c.block = b;
        }
      }
    }
    return c;
  }
  function rayBox(o, d, b) {
    let t0 = 0, t1 = 1e9;
    for (let a = 0; a < 3; a++) {
      const inv = 1 / d[a]; let ta = (b[a] - o[a]) * inv, tb = (b[a + 3] - o[a]) * inv;
      if (ta > tb) { const t = ta; ta = tb; tb = t; }
      if (ta > t0) t0 = ta; if (tb < t1) t1 = tb; if (t0 > t1) return Infinity;
    }
    return t0;
  }
  function rayWorld(o, d, w, max) { let best = max; for (const b of w) { const t = rayBox(o, d, b); if (t < best) best = t; } return best; }
  // ---- movement (original to RELAY; Gunfight is top-down walk/run/sprint)
  const MOVE = { gravity: 22, jump: 8.2, airJump: 7.2, groundAccel: 12, airAccel: 70, airCap: 1.2, friction: 7, stop: 3,
    slideFriction: 0.45, slideBoost: 3.2, slideMin: 6.5, wallGrav: 5, wallTime: 1.6, wallKick: 7.5, base: 9.5, massPenalty: 0.04 };
  function maxSpeed(mass) { return MOVE.base * Math.max(0.55, 1 - MOVE.massPenalty * mass); }
  function accelerate(v, wx, wz, wish, cap, accel, dt) {
    const add = Math.min(wish, cap) - (v[0] * wx + v[2] * wz); if (add <= 0) return;
    let a = accel * wish * dt; if (a > add) a = add; v[0] += a * wx; v[2] += a * wz;
  }
  function newPlayer(x, y, z) {
    return { pos: [x, y, z], vel: [0, 0, 0], yaw: 0, pitch: 0, onGround: false, crouch: false, sliding: false, slideCd: 0, coyote: 0,
      airJumps: 1, wallN: null, lastWall: '', wallTime: 0, wallrun: false, events: [] };
  }
  function stepPlayer(P, inp, world, dt, mass) {
    const hw = 0.35;
    if (inp.crouch) P.crouch = true; else if (P.crouch && !overlapAny(P.pos[0], P.pos[1] + 0.01, P.pos[2], hw, 1.8, world)) P.crouch = false;
    const h = P.crouch ? 1.1 : 1.8;
    const sy = Math.sin(P.yaw), cy = Math.cos(P.yaw);
    let wx = -sy * inp.f + cy * inp.s, wz = -cy * inp.f - sy * inp.s; const wl = Math.hypot(wx, wz); if (wl > 0) { wx /= wl; wz /= wl; }
    const v = P.vel, hs = Math.hypot(v[0], v[2]), ms = maxSpeed(mass);
    P.slideCd = Math.max(0, P.slideCd - dt); P.coyote = P.onGround ? 0.1 : Math.max(0, P.coyote - dt);
    if (P.onGround) {
      if (inp.crouch && !P.sliding && hs > MOVE.slideMin && P.slideCd <= 0) { P.sliding = true; P.slideCd = 0.8; const k = (hs + MOVE.slideBoost) / hs; v[0] *= k; v[2] *= k; P.events.push('slide'); }
      if (!inp.crouch || hs < 2.5) P.sliding = false;
      const fr = P.sliding ? MOVE.slideFriction : MOVE.friction, drop = Math.max(hs, MOVE.stop) * fr * dt;
      if (hs > 0) { const k = Math.max(0, hs - drop) / hs; v[0] *= k; v[2] *= k; }
      if (wl > 0 && !P.sliding) accelerate(v, wx, wz, P.crouch ? ms * 0.45 : ms, 1e9, MOVE.groundAccel, dt);
      P.airJumps = 1; P.wallTime = 0; P.lastWall = '';
    } else if (wl > 0) accelerate(v, wx, wz, ms, MOVE.airCap, MOVE.airAccel, dt);
    let g = MOVE.gravity; P.wallrun = false;
    if (!P.onGround && P.wallN && hs > 4 && inp.f > 0 && P.wallTime < MOVE.wallTime) {
      P.wallrun = true; P.wallTime += dt; g = MOVE.wallGrav; if (v[1] < -1.5) v[1] = -1.5;
      v[0] -= P.wallN[0] * 2 * dt; v[2] -= P.wallN[1] * 2 * dt;
    }
    if (inp.jump) {
      if (P.onGround || P.coyote > 0) { v[1] = MOVE.jump; P.onGround = false; P.coyote = 0; P.sliding = false; inp.jump = false; P.events.push('jump'); }
      else if (P.wallN) { v[0] += P.wallN[0] * MOVE.wallKick; v[2] += P.wallN[1] * MOVE.wallKick; v[1] = MOVE.jump; P.wallTime = MOVE.wallTime; P.airJumps = 1; inp.jump = false; P.events.push('walljump'); }
      else if (P.airJumps > 0) {
        if (wl > 0) { const s = Math.max(Math.hypot(v[0], v[2]), ms * 0.8); v[0] = v[0] * 0.5 + wx * s * 0.5; v[2] = v[2] * 0.5 + wz * s * 0.5; }
        v[1] = MOVE.airJump; P.airJumps--; inp.jump = false; P.events.push('jump2');
      }
    }
    v[1] -= g * dt;
    const wasGround = P.onGround;
    const c = moveBody(P.pos, v, hw, h, world, dt);
    if (c.block) {
      const rise = c.block[4] - P.pos[1];
      if (rise > 0 && (rise <= 0.5 || (inp.f > 0 && rise <= 1.35))) {
        const nx = P.pos[0] - c.nx * 0.06, nz = P.pos[2] - c.nz * 0.06, ny = c.block[4] + 0.01;
        if (!overlapAny(nx, ny, nz, hw, h, world)) {
          P.pos[0] = nx; P.pos[1] = ny; P.pos[2] = nz; v[0] = c.vx * 0.95; v[2] = c.vz * 0.95;
          if (rise > 0.5) { v[1] = Math.max(v[1], 1.5); P.events.push('mantle'); }
          c.ground = true;
        }
      }
    }
    P.onGround = c.ground;
    if (P.onGround && !wasGround) P.events.push('land');
    P.wallN = null;
    if (!P.onGround) {
      for (const [dx, dz] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
        const b = overlapAny(P.pos[0] + dx * 0.12, P.pos[1] + 0.3, P.pos[2] + dz * 0.12, hw, h - 0.5, world);
        if (b && b[4] > P.pos[1] + 1) {
          P.wallN = [-dx, -dz]; const key = dx + ',' + dz + ',' + b.join(',');
          if (key !== P.lastWall) { P.lastWall = key; P.wallTime = 0; }
          break;
        }
      }
    }
    return c;
  }
  root.RELAY = { WEAPONS, ROWS, PROPELLANT_J, muzzleVelocity, muzzleEnergy, makeGun, loaded, canFire, fire, updateGun, startReload, strip,
    newPouch, addMag, takeMag, addLoose, mergePouch, throwDamage, ARCHETYPES, PACE, CLASS_GUNS, pickWeighted,
    overlapAny, moveBody, rayBox, rayWorld, MOVE, maxSpeed, newPlayer, stepPlayer };
})(typeof window !== 'undefined' ? window : globalThis);
