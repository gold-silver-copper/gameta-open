// NIGHT SHIFT — own software renderer: column raycaster with y-shear pitch,
// per-pixel baked lamp / moon / torch light, procedural textures and figures.
(function (root) {
'use strict';
const N = root.NIGHT;
const RW = 480, RH = 270, CEIL = 2.6, FOV = 1.3;
let LRr = 0, LGg = 0, LBb = 0, SR = 0, SG = 0, SB = 0;

function light(W, x, y) {
  const LW = N.LW, LH = N.LH;
  const fx = x * 2 - 0.5, fy = y * 2 - 0.5;
  let i = fx | 0, j = fy | 0;
  if (i < 0) i = 0; if (j < 0) j = 0; if (i > LW - 2) i = LW - 2; if (j > LH - 2) j = LH - 2;
  let u = fx - i, v = fy - j; u = u < 0 ? 0 : u > 1 ? 1 : u; v = v < 0 ? 0 : v > 1 ? 1 : v;
  const k = j * LW + i, a = (1 - u) * (1 - v), b = u * (1 - v), c = (1 - u) * v, d = u * v;
  const wa = W.warm, co = W.cool, to = W.torch;
  const wm = wa[k] * a + wa[k + 1] * b + wa[k + LW] * c + wa[k + LW + 1] * d;
  const cm = co[k] * a + co[k + 1] * b + co[k + LW] * c + co[k + LW + 1] * d;
  const tm = to[k] * a + to[k + 1] * b + to[k + LW] * c + to[k + LW + 1] * d;
  const w = Math.min(1.6, Math.sqrt(wm / 0.03)), cl = 0.11 + Math.min(0.5, Math.sqrt(cm / 0.004) * 0.24), t = Math.min(1.8, Math.sqrt(tm / 0.03));
  LRr = w + cl * 0.42 + t * 0.95; LGg = w * 0.74 + cl * 0.55 + t * 0.95; LBb = w * 0.42 + cl * 1.0 + t * 0.88;
}
const pack = (r, g, b) => 0xff000000 | ((b > 255 ? 255 : b) << 16) | ((g > 255 ? 255 : g) << 8) | (r > 255 ? 255 : r);
const hash = (x, y) => (((x * 73856093) ^ (y * 19349663)) >>> 0) % 256 / 255;

function makeRenderer(canvas) {
  const off = document.createElement('canvas'); off.width = RW; off.height = RH;
  const octx = off.getContext('2d'), img = octx.createImageData(RW, RH), buf = new Uint32Array(img.data.buffer);
  const zbuf = new Float32Array(RW), disp = canvas.getContext('2d');
  let floorKind = null, lampCell = null;

  function prep(W) {
    floorKind = new Uint8Array(N.MW * N.MH); lampCell = new Int16Array(N.MW * N.MH).fill(-1);
    for (let y = 0; y < N.MH; y++) for (let x = 0; x < N.MW; x++)
      floorKind[y * N.MW + x] = (x >= 22 && x <= 25 && y >= 4 && y <= 7) ? 2 : (y === 10 || y === 11 || y === 20 || (x >= 18 && y >= 8 && y <= 11) || (x >= 18 && x <= 20)) ? 1 : 0;
    W.lamps.forEach((l, i) => { lampCell[Math.floor(l.y) * N.MW + Math.floor(l.x)] = i; });
  }

  function wallTex(type, edge, u, z) { // sets SR SG SB, returns 2 if emissive
    if (type === 2) {
      SR = 100; SG = 106; SB = 112;
      const du = u - 0.5, dz = z - 1.2, r = Math.hypot(du, dz);
      if (z < 0.3 || z > 2.2) { if (((u * 5 + z * 5) | 0) % 2) { SR = 190; SG = 150; SB = 30; } else { SR = SG = SB = 25; } }
      else if (r < 0.3 && r > 0.25) { SR = 60; SG = 62; SB = 66; }
      else if (Math.abs(du) < 0.06 && Math.abs(z - 1.0) < 0.05) { SR = 255; SG = 40; SB = 30; return 2; }
      return 1;
    }
    if (edge && z > 1.0 && z < 2.1 && u > 0.15 && u < 0.85) {
      if (z < 1.05 || z > 2.05 || u < 0.19 || u > 0.81 || Math.abs(u - 0.5) < 0.015) { SR = 40; SG = 40; SB = 46; return 1; }
      const s = 0.5 + (z - 1.0) * 0.35;
      SR = 14 * s + 6; SG = 22 * s + 8; SB = 52 * s + 14; return 2;
    }
    if (z < 0.12) { SR = 52; SG = 40; SB = 32; }
    else if (z < 1.0) { SR = 62; SG = 78; SB = 76; if ((u * 3) % 1 < 0.04) { SR *= 0.6; SG *= 0.6; SB *= 0.6; } }
    else if (z < 1.05) { SR = 96; SG = 72; SB = 50; }
    else { const st = ((u * 10) | 0) % 2 ? 0.88 : 1; SR = 128 * st; SG = 118 * st; SB = 92 * st; }
    return 1;
  }

  function shadeGuard(g, front, u, z) {
    const lat = (u - 0.5) * 0.8, sw = Math.sin(g.phase) * (g.moving ? 0.05 : 0);
    const hz = z - 1.69;
    if (z > 1.74 && z < 1.86 && Math.abs(lat) < 0.125 && lat * lat + (z - 1.72) * (z - 1.72) < 0.017) { SR = 30; SG = 36; SB = 58; return 1; }
    if (front && z > 1.74 && z < 1.775 && Math.abs(lat) < 0.15) { SR = 20; SG = 24; SB = 40; return 1; }
    if (lat * lat + hz * hz < 0.0121) {
      if (front) { if (Math.abs(z - 1.70) < 0.012 && Math.abs(Math.abs(lat) - 0.04) < 0.014) { SR = SG = SB = 15; return 1; } const c = parseInt(g.skin.slice(1), 16); SR = c >> 16; SG = (c >> 8) & 255; SB = c & 255; }
      else { SR = 40; SG = 30; SB = 24; }
      return 1;
    }
    if (z > 1.55 && z <= 1.6 && Math.abs(lat) < 0.05) { SR = 150; SG = 110; SB = 90; return 1; }
    if (g.torch && Math.abs(lat - (front ? -0.24 : 0.24)) < 0.04 && Math.abs(z - 1.22) < 0.04) { if (front) { SR = 255; SG = 250; SB = 215; return 2; } SR = SG = SB = 50; return 1; }
    if (z > 0.95 && z <= 1.56) {
      const w = 0.19 - (z > 1.48 ? (z - 1.48) * 1.2 : 0);
      if (Math.abs(lat) < w) {
        if (front && Math.abs(lat - 0.09) < 0.025 && Math.abs(z - 1.4) < 0.025) { SR = 200; SG = 160; SB = 60; return 1; }
        SR = 42; SG = 54; SB = 84; return 1;
      }
      if (Math.abs(lat) < 0.265 && z < 1.5) { if (z < 1.02) { SR = 140; SG = 100; SB = 80; } else { SR = 38; SG = 48; SB = 76; } return 1; }
      return 0;
    }
    if (z > 0.9 && z <= 0.95 && Math.abs(lat) < 0.19) { SR = SG = SB = 18; return 1; }
    if (z <= 0.92) {
      const l1 = Math.abs(lat + 0.09 - sw), l2 = Math.abs(lat - 0.09 + sw);
      if (z < 0.07 && (l1 < 0.06 || l2 < 0.06)) { SR = SG = SB = 14; return 1; }
      if (l1 < 0.075 || l2 < 0.075) { SR = 34; SG = 37; SB = 46; return 1; }
    }
    return 0;
  }
  function shadeBody(g, u, z) {
    const lat = (u - 0.5) * 1.8;
    if ((lat - 0.72) ** 2 + (z - 0.12) ** 2 < 0.012) { const c = parseInt(g.skin.slice(1), 16); SR = c >> 16; SG = (c >> 8) & 255; SB = c & 255; return 1; }
    if (Math.abs(lat) < 0.62 && (z - 0.12) ** 2 / 0.016 + (lat * lat) / 0.42 < 1) { SR = 40; SG = 52; SB = 82; return 1; }
    return 0;
  }

  function draw(W, now) {
    if (!floorKind) prep(W);
    const p = W.player, MW = N.MW;
    const bob = Math.sin(p.phase * 2) * 0.03 * Math.min(1, p.speed / 3);
    const ez = N.eyeZ(p) + bob;
    const dirX = Math.cos(p.a), dirY = Math.sin(p.a), pl = Math.tan(FOV / 2), plX = -dirY * pl, plY = dirX * pl;
    const f = (RW / 2) / pl, hz = RH / 2 + (p.pitch + p.recoil * 0.03) * f;
    const px = p.x, py = p.y;
    for (let x = 0; x < RW; x++) {
      const camX = 2 * x / RW - 1, rx = dirX + plX * camX, ry = dirY + plY * camX;
      let mx = Math.floor(px), my = Math.floor(py);
      const ddx = Math.abs(1 / rx), ddy = Math.abs(1 / ry), sx = rx < 0 ? -1 : 1, sy = ry < 0 ? -1 : 1;
      let sdx = (rx < 0 ? px - mx : mx + 1 - px) * ddx, sdy = (ry < 0 ? py - my : my + 1 - py) * ddy, side = 0, type = 0, n = 0;
      while (n++ < 64) {
        if (sdx < sdy) { sdx += ddx; mx += sx; side = 0; } else { sdy += ddy; my += sy; side = 1; }
        if (mx < 0 || my < 0 || mx >= MW || my >= N.MH) { type = 1; break; }
        type = W.grid[my * MW + mx]; if (type) break;
      }
      const perp = Math.max(0.02, side === 0 ? sdx - ddx : sdy - ddy);
      zbuf[x] = perp;
      let u = side === 0 ? py + perp * ry : px + perp * rx; u -= Math.floor(u);
      if ((side === 0 && rx > 0) || (side === 1 && ry < 0)) u = 1 - u;
      const hx = px + rx * perp - (side === 0 ? sx * 0.03 : 0), hy = py + ry * perp - (side === 1 ? sy * 0.03 : 0);
      light(W, hx, hy);
      const fog = Math.exp(-perp / 20), sideK = side ? 0.82 : 1;
      const wr = LRr * fog * sideK, wg = LGg * fog * sideK, wb = LBb * fog * sideK;
      const edge = mx === 0 || my === 0 || mx === MW - 1 || my === N.MH - 1;
      const top = hz - (CEIL - ez) * f / perp, bot = hz + ez * f / perp;
      const y0 = Math.max(0, Math.ceil(top)), y1 = Math.min(RH, Math.ceil(bot));
      for (let y = y0; y < y1; y++) {
        const z = ez - (y - hz) * perp / f, em = wallTex(type, edge, u, z), zk = 0.8 + 0.2 * z / CEIL;
        buf[y * RW + x] = em === 2 ? pack(SR | 0, SG | 0, SB | 0) : pack((SR * wr * zk) | 0, (SG * wg * zk) | 0, (SB * wb * zk) | 0);
      }
      for (let y = 0, ye0 = Math.min(y0, RH); y < ye0; y++) {
        const rd = (CEIL - ez) * f / (hz - y), wx = px + rx * rd, wy = py + ry * rd;
        const cell = Math.floor(wy) * MW + Math.floor(wx), li = lampCell[cell] !== undefined ? lampCell[cell] : -1;
        if (li >= 0) { const l = W.lamps[li]; if (Math.abs(wx - l.x) < 0.38 && Math.abs(wy - l.y) < 0.2) {
          if (N.lampOn(W, l)) { buf[y * RW + x] = pack(255, 232, 175); continue; }
          const cr = l.broken && hash((wx * 30) | 0, (wy * 30) | 0) > 0.7 ? 70 : 32; buf[y * RW + x] = pack(cr, cr, cr + 4); continue; } }
        light(W, wx, wy);
        const g = ((wx / 0.6) % 1 < 0.04 || (wy / 0.6) % 1 < 0.04) ? 0.7 : 1, fg = Math.exp(-rd / 20) * 0.55 * g;
        buf[y * RW + x] = pack((118 * LRr * fg) | 0, (116 * LGg * fg) | 0, (110 * LBb * fg) | 0);
      }
      for (let y = Math.max(0, y1); y < RH; y++) {
        const rd = ez * f / (y - hz), wx = px + rx * rd, wy = py + ry * rd;
        const kind = floorKind[Math.floor(wy) * MW + Math.floor(wx)] || 0;
        let r, g, b;
        if (kind === 1) { const c = ((Math.floor(wx * 2) + Math.floor(wy * 2)) & 1) ? 1 : 0.8; r = 112 * c; g = 110 * c; b = 102 * c; }
        else if (kind === 2) { const c = ((wx * 2) % 1 < 0.04 || (wy * 2) % 1 < 0.04) ? 0.6 : 1; r = 92 * c; g = 98 * c; b = 104 * c; }
        else { const s = 0.75 + hash((wx * 16) | 0, (wy * 16) | 0) * 0.35; r = 58 * s; g = 50 * s; b = 62 * s; }
        light(W, wx, wy);
        const fg = Math.exp(-rd / 20);
        buf[y * RW + x] = pack((r * LRr * fg) | 0, (g * LGg * fg) | 0, (b * LBb * fg) | 0);
      }
    }

    // sprites
    const invDet = 1 / (plX * dirY - dirX * plY), tags = [];
    const sprites = [];
    const add = (x, y, w, z0, z1, shade, data) => sprites.push({ x, y, w, z0, z1, shade, data, d: (x - px) ** 2 + (y - py) ** 2 });
    for (const g of W.guards) {
      if (g.ko || g.dead) { add(g.x, g.y, 1.7, 0, 0.3, (u, z) => shadeBody(g, u, z)); continue; }
      const front = Math.cos(g.a + g.look * 0.5) * (px - g.x) + Math.sin(g.a + g.look * 0.5) * (py - g.y) > 0;
      add(g.x, g.y, 0.8, 0, 1.9, (u, z) => shadeGuard(g, front, u, z), g);
    }
    for (const l of W.loot) if (!l.taken) {
      if (l.kind === 'ledger') add(l.x, l.y, 0.5, 0, 1.0, (u, z) => { if (z < 0.9) { if (Math.abs(u - 0.5) < 0.3) { SR = 120; SG = 118; SB = 112; return 1; } return 0; } if (Math.abs(u - 0.5) < 0.42) { if (z > 0.96) { SR = 255; SG = 210; SB = 90; return 2; } SR = 120; SG = 20; SB = 24; return 1; } return 0; });
      else add(l.x, l.y, 0.32, 0, 0.12, (u, z) => { if (Math.abs(u - 0.5) < 0.06) { SR = 220; SG = 200; SB = 120; return 1; } SR = 60; SG = 120 + (z * 400 % 30); SB = 64; return 1; });
    }
    for (const s of W.switches) { const on = W.circuits[s.c].on; add(s.x, s.y, 0.12, 1.1, 1.3, (u, z) => { if (Math.abs(u - 0.5) < 0.2 && Math.abs(z - 1.24) < 0.02) { if (on) { SR = 40; SG = 255; SB = 90; } else { SR = 255; SG = 50; SB = 30; } return 2; } SR = 170; SG = 165; SB = 150; return 1; }); }
    { const on = W.fuse.on; add(W.fuse.x, W.fuse.y, 0.5, 1.0, 1.8, (u, z) => { if (Math.abs(u - 0.7) < 0.08 && Math.abs(z - (on ? 1.6 : 1.25)) < 0.12) { SR = on ? 200 : 90; SG = on ? 40 : 200; SB = 30; return 1; } if (Math.abs(u - 0.25) < 0.06 && Math.abs(z - 1.7) < 0.03) { SR = on ? 40 : 255; SG = on ? 255 : 40; SB = 40; return 2; } SR = 88; SG = 92; SB = 86; return 1; }); }
    add(W.exit.x - 0.9, W.exit.y, 0.8, 2.05, 2.35, (u, z) => { const t = ((u * 8) | 0) % 2 && Math.abs(z - 2.2) < 0.07; SR = t ? 230 : 20; SG = t ? 255 : 170; SB = t ? 230 : 70; return 2; });
    for (const c of W.coins) add(c.x, c.y, 0.1, 0, 0.05, () => { SR = 255; SG = 210; SB = 90; return 2; });
    for (const c of W.flying) { const k = c.t / c.T, h = 1.4 + Math.sin(k * Math.PI) * 1.0 - k * 1.3; add(c.x0 + (c.x - c.x0) * k, c.y0 + (c.y - c.y0) * k, 0.08, h, h + 0.08, () => { SR = 255; SG = 210; SB = 90; return 2; }); }
    sprites.sort((a, b) => b.d - a.d);
    for (const s of sprites) {
      const rx = s.x - px, ry = s.y - py, tX = invDet * (dirY * rx - dirX * ry), tY = invDet * (-plY * rx + plX * ry);
      if (tY < 0.15) continue;
      const scx = (RW / 2) * (1 + tX / tY), pw = s.w * f / tY, x0 = scx - pw / 2;
      const ytop = hz - (s.z1 - ez) * f / tY, ybot = hz - (s.z0 - ez) * f / tY;
      light(W, s.x, s.y);
      const fog = Math.exp(-tY / 20), lr = LRr * fog, lg = LGg * fog, lb = LBb * fog;
      const xs = Math.max(0, Math.floor(x0)), xe = Math.min(RW, Math.ceil(x0 + pw)), ys = Math.max(0, Math.floor(ytop)), ye = Math.min(RH, Math.ceil(ybot));
      for (let x = xs; x < xe; x++) {
        if (tY >= zbuf[x]) continue;
        const u = (x + 0.5 - x0) / pw;
        for (let y = ys; y < ye; y++) {
          const z = s.z1 - (y + 0.5 - ytop) / (ybot - ytop) * (s.z1 - s.z0), e = s.shade(u, z);
          if (!e) continue;
          buf[y * RW + x] = e === 2 ? pack(SR | 0, SG | 0, SB | 0) : pack((SR * lr) | 0, (SG * lg) | 0, (SB * lb) | 0);
        }
      }
      if (s.data && scx > 0 && scx < RW && tY < zbuf[Math.min(RW - 1, Math.max(0, scx | 0))]) tags.push({ g: s.data, x: scx, y: hz - (2.1 - ez) * f / tY, d: tY });
    }
    octx.putImageData(img, 0, 0);
    disp.imageSmoothingEnabled = false;
    disp.drawImage(off, 0, 0, canvas.width, canvas.height);
    return { tags, scale: canvas.width / RW };
  }
  return { draw, ctx: disp };
}
root.NightRender = { makeRenderer, RW, RH };
})(this);
