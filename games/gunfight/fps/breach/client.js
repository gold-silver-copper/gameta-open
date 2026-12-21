/* BREACH client — software slab-raycaster, viewmodel and body, synth audio, HUD, menus. */
(function () {
'use strict';
const B = window.BREACH, { C, SLAB, NS, MATS, rgb, hash3, clamp, angDiff } = B;
const RW = 480, RH = 270;
const cv = document.getElementById('game'), ctx = cv.getContext('2d');
const low = document.createElement('canvas'); low.width = RW; low.height = RH;
const lctx = low.getContext('2d'), img = lctx.createImageData(RW, RH), buf = new Uint32Array(img.data.buffer), dep = new Float32Array(RW * RH);
const rdxA = new Float32Array(RW), rdyA = new Float32Array(RW);
const menu = document.getElementById('menu');
let G = null, seed = (Number(location.hash.slice(1)) || (Math.random() * 1e9)) >>> 0, level = 0, mode = 'title', last = performance.now(), hitT = 0, hitKill = false;
function resize() { cv.width = innerWidth; cv.height = innerHeight; }
addEventListener('resize', resize); resize();

// ------------------------------------------------------------ audio (all synthesized)
const AU = { c: null, n: null, out: null,
  init() { if (this.c) { this.c.resume(); return; } const A = window.AudioContext || window.webkitAudioContext; if (!A) return; const c = this.c = new A();
    const comp = c.createDynamicsCompressor(); comp.connect(c.destination); this.out = c.createGain(); this.out.gain.value = 0.7; this.out.connect(comp);
    this.n = c.createBuffer(1, c.sampleRate * 2, c.sampleRate); const d = this.n.getChannelData(0); for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1; },
  chain(gain, pan, dur, at) { const c = this.c, g = c.createGain(), p = c.createStereoPanner ? c.createStereoPanner() : null; const t = c.currentTime + (at || 0);
    g.gain.setValueAtTime(gain, t); g.gain.exponentialRampToValueAtTime(0.0005, t + dur); if (p) { p.pan.value = clamp(pan || 0, -1, 1); g.connect(p); p.connect(this.out); } else g.connect(this.out); return [g, t]; },
  noise(o) { if (!this.c) return; const c = this.c, s = c.createBufferSource(); s.buffer = this.n; s.playbackRate.value = o.rate || 1; const f = c.createBiquadFilter(); f.type = o.type || 'bandpass'; f.frequency.value = o.f || 1000; f.Q.value = o.q || 0.8;
    const [g, t] = this.chain(o.g || 0.5, o.pan, o.dur || 0.1, o.at); s.connect(f); f.connect(g); s.start(t, Math.random()); s.stop(t + (o.dur || 0.1) + 0.05); },
  tone(o) { if (!this.c) return; const c = this.c, s = c.createOscillator(); s.type = o.type || 'sine'; const [g, t] = this.chain(o.g || 0.3, o.pan, o.dur || 0.1, o.at);
    s.frequency.setValueAtTime(o.f0, t); s.frequency.exponentialRampToValueAtTime(Math.max(20, o.f1 || o.f0), t + (o.dur || 0.1)); s.connect(g); s.start(t); s.stop(t + (o.dur || 0.1) + 0.05); },
};
function place(x, y) { const P = G.p, dx = x - P.x, dy = y - P.y, d = Math.hypot(dx, dy) || 0.01; const lat = (dx * Math.sin(P.yaw) - dy * Math.cos(P.yaw)) / d; return { pan: lat * 0.8, g: 1 / (1 + d * 0.15), d }; }
const SND = {
  shot(kind, slug) { const big = kind === 'shotgun' ? 1.5 : kind === 'revolver' ? 1.2 : 1;
    AU.noise({ f: 1400 / big, q: 0.6, g: 0.9 * big, dur: 0.16 * big, type: 'lowpass' }); AU.tone({ f0: 160, f1: 40, g: 0.7 * big, dur: 0.18 * big, type: 'triangle' });
    AU.noise({ f: 4000, type: 'highpass', g: 0.35, dur: 0.04 }); AU.noise({ f: 600, g: 0.12, dur: 0.6, at: 0.04, type: 'lowpass' });
    if (kind === 'shotgun') { AU.tone({ f0: 900, f1: 500, g: 0.12, dur: 0.05, at: 0.35, type: 'square' }); AU.tone({ f0: 700, f1: 400, g: 0.12, dur: 0.05, at: 0.5, type: 'square' }); }
    if (slug) AU.tone({ f0: 90, f1: 30, g: 0.5, dur: 0.3 }); },
  eshot(x, y, r) { const p = place(x, y), lf = p.d > 12 ? 900 : 2200; AU.noise({ f: lf, type: 'lowpass', g: 0.8 * p.g, dur: 0.14, pan: p.pan }); AU.tone({ f0: r === 'r762' ? 120 : 180, f1: 50, g: 0.5 * p.g, dur: 0.14, pan: p.pan, type: 'triangle' }); },
  impact(m, x, y, ric) { const p = place(x, y), M = MATS[m];
    if (ric) { AU.tone({ f0: 2400 + Math.random() * 1500, f1: 900, g: 0.15 * p.g, dur: 0.25, pan: p.pan, type: 'sawtooth' }); return; }
    if (!M) { AU.noise({ f: 1800, g: 0.1 * p.g, dur: 0.04, pan: p.pan }); return; }
    if (M.snd === 'wood') { AU.noise({ f: 900, q: 2, g: 0.3 * p.g, dur: 0.06, pan: p.pan }); AU.tone({ f0: 320, f1: 160, g: 0.12 * p.g, dur: 0.05, pan: p.pan }); }
    else if (M.snd === 'stone') AU.noise({ f: 2600, q: 1, g: 0.3 * p.g, dur: 0.08, pan: p.pan });
    else AU.tone({ f0: 1900, f1: 1700, g: 0.18 * p.g, dur: 0.3, pan: p.pan, type: 'triangle' }); },
  brk(m, x, y) { const p = place(x, y), M = MATS[m] || MATS[3];
    for (let k = 0; k < 4; k++) AU.noise({ f: M.snd === 'wood' ? 700 + k * 200 : 1600 + k * 400, q: 1.5, g: 0.35 * p.g, dur: 0.12, at: k * 0.03, pan: p.pan });
    AU.noise({ f: 250, type: 'lowpass', g: 0.4 * p.g, dur: 0.4, pan: p.pan }); },
  door(kind, x, y, m) { const p = place(x, y);
    if (kind === 'kick' || kind === 'snap') { AU.tone({ f0: 110, f1: 35, g: 0.9 * p.g, dur: 0.35, pan: p.pan }); for (let k = 0; k < 5; k++) AU.noise({ f: 500 + k * 300, q: 1.2, g: 0.4 * p.g, dur: 0.15, at: k * 0.04, pan: p.pan }); }
    else if (kind === 'thud') { AU.tone({ f0: m === B.M.steel ? 220 : 90, f1: 40, g: 0.6 * p.g, dur: 0.25, pan: p.pan, type: m === B.M.steel ? 'triangle' : 'sine' }); AU.noise({ f: 300, type: 'lowpass', g: 0.4 * p.g, dur: 0.15, pan: p.pan }); }
    else { AU.tone({ f0: kind === 'open' ? 300 : 200, f1: kind === 'open' ? 500 : 120, g: 0.08 * p.g, dur: 0.35, type: 'sawtooth', pan: p.pan }); if (kind === 'close') AU.tone({ f0: 90, f1: 50, g: 0.4 * p.g, dur: 0.12, at: 0.3, pan: p.pan }); } },
  boom(x, y) { const p = place(x, y); AU.noise({ f: 180, type: 'lowpass', g: 1.6 * Math.max(0.3, p.g), dur: 1.6, pan: p.pan }); AU.tone({ f0: 70, f1: 18, g: 1.2, dur: 1.2 }); AU.noise({ f: 3000, type: 'highpass', g: 0.4, dur: 0.15 }); },
};
function handleEvents() {
  for (const e of G.events) switch (e.type) {
    case 'shot': SND.shot(e.kind, e.slug); break;
    case 'eshot': SND.eshot(e.x, e.y, e.round); break;
    case 'impact': if (Math.random() < 0.6) SND.impact(e.m, e.x, e.y, e.ric); break;
    case 'break': SND.brk(e.m, e.x, e.y); break;
    case 'door': SND.door(e.kind, e.x, e.y, e.m); break;
    case 'boom': SND.boom(e.x, e.y); break;
    case 'beep': { const p = place(e.x, e.y); AU.tone({ f0: 2100, g: 0.15 * p.g, dur: 0.06, type: 'square', pan: p.pan }); break; }
    case 'plant': AU.tone({ f0: 600, f1: 900, g: 0.12, dur: 0.08, type: 'square' }); break;
    case 'step': AU.noise({ f: 260, type: 'lowpass', g: e.loud ? 0.22 : 0.12, dur: 0.05 }); break;
    case 'jump': case 'land': AU.noise({ f: 200, type: 'lowpass', g: 0.25, dur: 0.08 }); break;
    case 'slide': AU.noise({ f: 1200, q: 0.5, g: 0.18, dur: 0.6 }); break;
    case 'whiff': AU.noise({ f: 500, q: 0.5, g: 0.08, dur: 0.15 }); break;
    case 'dry': AU.tone({ f0: 3000, g: 0.1, dur: 0.02, type: 'square' }); break;
    case 'reload': case 'mode': case 'swap': AU.tone({ f0: 1200, f1: 800, g: 0.08, dur: 0.04, type: 'square' }); AU.tone({ f0: 900, g: 0.08, dur: 0.03, at: 0.25, type: 'square' }); break;
    case 'shell': AU.tone({ f0: 1500, f1: 1100, g: 0.07, dur: 0.03, type: 'square' }); break;
    case 'reloaded': AU.tone({ f0: 700, f1: 1400, g: 0.1, dur: 0.05, type: 'square' }); break;
    case 'hit': hitT = 0.18; hitKill = e.kill; AU.tone({ f0: e.head ? 2400 : 1700, g: 0.12, dur: 0.04, type: 'square' }); if (e.kill) AU.tone({ f0: 900, f1: 1300, g: 0.15, dur: 0.15, at: 0.05 }); break;
    case 'phurt': AU.tone({ f0: 180, f1: 70, g: 0.4, dur: 0.2, type: 'sawtooth' }); break;
    case 'pdead': setTimeout(() => showMenu('dead'), 900); break;
    case 'won': setTimeout(() => showMenu('won'), 1200); break;
  }
  G.events.length = 0;
}

// ------------------------------------------------------------ renderer
const FOG = [70, 62, 66];
function fogc(r, g, b, d, s) { const f = Math.min(0.85, d / 46); r *= s; g *= s; b *= s; return rgb(r + (FOG[0] - r) * f, g + (FOG[1] - g) * f, b + (FOG[2] - b) * f); }
function wallTex(m, u, z, side, df, i, d, flash) {
  const Mt = MATS[m]; let r = Mt.col[0], g = Mt.col[1], b = Mt.col[2], s = 1;
  if (m === 1) { s = 0.88 + 0.12 * Math.sin((u * 4.1 + Math.sin(z * 3.1 + u) * 0.6) * 9 + Math.sin(z * 17) * 1.5); const sh = ((u % 1.22) + 1.22) % 1.22; if (sh < 0.025) s *= 0.55; if (((z % 1.2) + 1.2) % 1.2 < 0.02) s *= 0.7;
    if (hash3(Math.floor(u * 3), Math.floor(z * 2), 9) > 0.92) { r = 60; g = 60; b = 60; s = 0.9; } /* spray stencils */ }
  else if (m === 2) { const row = Math.floor(z / 0.2), zz = z - row * 0.2, uu = (((u + (row & 1) * 0.2) % 0.4) + 0.4) % 0.4; if (zz < 0.018 || uu < 0.015) { r = 182; g = 176; b = 164; } else s = 0.85 + 0.25 * hash3(Math.floor(u * 30), Math.floor(z * 30), 7); }
  else if (m === 3) { s = 0.85 + 0.25 * hash3(Math.floor(u * 40), Math.floor(z * 40), 3); const tu = ((u % 0.6) + 0.6) % 0.6, tz = ((z % 0.6) + 0.6) % 0.6; if (Math.abs(tu - 0.3) < 0.025 && Math.abs(tz - 0.3) < 0.025) s *= 0.4; if (tz < 0.012) s *= 0.8; }
  else if (m === 4) { const uu = ((u % 1) + 1) % 1, inP = ((uu > 0.12 && uu < 0.45) || (uu > 0.55 && uu < 0.88)) && ((z > 0.2 && z < 1.0) || (z > 1.15 && z < 2.2)); s = (inP ? 0.8 : 1) * (0.92 + 0.08 * Math.sin(z * 40 + u * 3));
    if (z > 0.95 && z < 1.06 && uu > 0.78 && uu < 0.88) { r = 210; g = 186; b = 90; s = 1; } }
  else if (m === 5) { const uu = ((u % 0.25) + 0.25) % 0.25; s = uu < 0.03 ? 0.7 : 1; if (z > 1.0 && z < 1.12 && ((u * 4 + z * 4) % 1 + 1) % 1 < 0.5) { r = 210; g = 170; b = 40; } }
  if (df > 0.04) { const hh = hash3(Math.floor(u * 24), Math.floor(z * 24), i); if (hh < df * 0.55) s *= 0.22; else if (hh < df * 0.85) s *= 0.65; }
  if (side === 1) s *= 0.78;
  s *= (0.72 + 0.28 * Math.min(1, z / 0.5)) * (1 + flash / (1 + d * 0.4));
  return fogc(r, g, b, d, s);
}
function render(cam) {
  const w = RW, h = RH, W = G.W, tanH = Math.tan(cam.fov / 2), f = (w / 2) / tanH, hor = h / 2 + Math.tan(cam.pitch) * f;
  const dx = Math.cos(cam.yaw), dy = Math.sin(cam.yaw), rx = Math.sin(cam.yaw), ry = -Math.cos(cam.yaw);
  dep.fill(1e9);
  for (let x = 0; x < w; x++) {
    const cxs = (2 * (x + 0.5) / w - 1) * tanH, rdx = dx + rx * cxs, rdy = dy + ry * cxs; rdxA[x] = rdx; rdyA[x] = rdy;
    let mx = Math.floor(cam.x / C), my = Math.floor(cam.y / C);
    const sx = rdx > 0 ? 1 : -1, sy = rdy > 0 ? 1 : -1, ddx = rdx !== 0 ? Math.abs(C / rdx) : 1e30, ddy = rdy !== 0 ? Math.abs(C / rdy) : 1e30;
    let tx = rdx > 0 ? ((mx + 1) * C - cam.x) / rdx : rdx < 0 ? (mx * C - cam.x) / rdx : 1e30, ty = rdy > 0 ? ((my + 1) * C - cam.y) / rdy : rdy < 0 ? (my * C - cam.y) / rdy : 1e30;
    let t0 = 0, side = 0, filled = 0;
    for (let s = 0; s < 500; s++) {
      const t1 = Math.min(tx, ty), i = W.idx(mx, my); if (i < 0) break;
      const mask = W.sl[i];
      if (mask && t0 > 0.03) {
        const dn = t0, df = t1, m = W.mat[i], u = side === 0 ? cam.y + rdy * dn : cam.x + rdx * dn, thr = W.thr(i);
        for (let k = 0; k < NS; k++) {
          if (!(mask >> k & 1)) continue;
          const z0 = k * SLAB, z1 = z0 + SLAB, yt = hor - (z1 - cam.z) * f / dn, yb = hor - (z0 - cam.z) * f / dn, dfr = Math.min(1, W.dmg[i * NS + k] / thr);
          const ya = Math.max(0, Math.ceil(yt)), yz = Math.min(h - 1, Math.floor(yb));
          for (let y = ya; y <= yz; y++) { const p = y * w + x; if (dep[p] < 1e8) continue; buf[p] = wallTex(m, u, cam.z + (hor - y) * dn / f, side, dfr, i, dn, cam.flash); dep[p] = dn; filled++; }
          let ca = 0, cb = -1;
          if (cam.z > z1) { ca = Math.max(0, Math.ceil(hor - (z1 - cam.z) * f / df)); cb = Math.min(h - 1, Math.floor(yt)); }
          else if (cam.z < z0) { ca = Math.max(0, Math.ceil(yb)); cb = Math.min(h - 1, Math.floor(hor - (z0 - cam.z) * f / df)); }
          if (cb >= ca) { const M = MATS[m], cs = (k === NS - 1 || !(mask >> (k + 1) & 1)) ? 1.15 : 0.6;
            for (let y = ca; y <= cb; y++) { const p = y * w + x; if (dep[p] < 1e8) continue; buf[p] = fogc(M.col[0], M.col[1], M.col[2], dn, cs * (0.85 + 0.15 * hash3(x, y, k))); dep[p] = dn; filled++; } }
        }
        if (filled >= h) break;
      }
      if (t1 > 70) break;
      t0 = t1; if (tx < ty) { tx += ddx; mx += sx; side = 0; } else { ty += ddy; my += sy; side = 1; }
    }
  }
  // floor and sky
  const yawI = Math.floor(cam.yaw * 300);
  for (let y = 0; y < h; y++) {
    const below = y + 0.5 > hor, rowD = below ? cam.z * f / (y + 0.5 - hor) : 0, v = clamp((hor - y) / (h * 0.9), 0, 1);
    const sr = 222 + (24 - 222) * v, sg = 132 + (28 - 132) * v, sb = 78 + (60 - 78) * v;
    for (let x = 0; x < w; x++) {
      const p = y * w + x; if (dep[p] < 1e8) continue;
      if (below && rowD < 90) {
        const wx = cam.x + rdxA[x] * rowD, wy = cam.y + rdyA[x] * rowD, i = W.at(wx, wy), ft = i >= 0 ? W.floor[i] : 0; let r, g, b, s = 1;
        if (ft === 1) { r = 104; g = 101; b = 97; const fx = ((wx % 1.5) + 1.5) % 1.5, fy = ((wy % 1.5) + 1.5) % 1.5; if (fx < 0.03 || fy < 0.03) s = 0.7; s *= 0.9 + 0.12 * hash3(Math.floor(wx * 20), Math.floor(wy * 20), 1); }
        else if (ft === 2) { r = 120; g = 112; b = 100; s = 0.75 + 0.4 * hash3(Math.floor(wx * 30), Math.floor(wy * 30), 2); }
        else { r = 72; g = 88; b = 50; s = 0.8 + 0.35 * hash3(Math.floor(wx * 14), Math.floor(wy * 14), 3); }
        buf[p] = fogc(r, g, b, rowD, s * (1 + cam.flash / (1 + rowD * 0.4))); dep[p] = rowD;
      } else { let r = sr, g = sg, b = sb; if (v > 0.45 && hash3(x + yawI, y, 77) > 0.996) { r = g = b = 230; } buf[p] = rgb(r, g, b); }
    }
  }
  // sprites
  const sprites = [];
  const proj = (x, y) => { const ox = x - cam.x, oy = y - cam.y, d = ox * dx + oy * dy; return { d, sx: w / 2 + (ox * rx + oy * ry) * f / d }; };
  for (const e of G.enemies) { const pr = proj(e.x, e.y); if (pr.d > 0.2) sprites.push({ d: pr.d, sx: pr.sx, e }); }
  for (const p of G.parts) { const pr = proj(p.x, p.y); if (pr.d > 0.15) sprites.push({ d: pr.d, sx: pr.sx, p }); }
  for (const c of G.charges) { const pr = proj(c.x, c.y); if (pr.d > 0.15) sprites.push({ d: pr.d, sx: pr.sx, c }); }
  sprites.sort((a, b) => b.d - a.d);
  const Y = (z, d) => hor - (z - cam.z) * f / d;
  const quad = (x0, x1, y0, y1, d, col) => { const a = Math.max(0, Math.ceil(Math.min(x0, x1))), b = Math.min(w - 1, Math.floor(Math.max(x0, x1))), c = Math.max(0, Math.ceil(Math.min(y0, y1))), e = Math.min(h - 1, Math.floor(Math.max(y0, y1)));
    for (let y = c; y <= e; y++) for (let x = a; x <= b; x++) { const p = y * w + x; if (dep[p] > d) { buf[p] = col; dep[p] = d; } } };
  for (const s of sprites) {
    const d = s.d, ppm = f / d;
    if (s.p) { const p = s.p, r = Math.max(0.6, p.s * ppm), yy = Y(p.z, d); quad(s.sx - r, s.sx + r, yy - r, yy + r, d, p.c); continue; }
    if (s.c) { const c = s.c, yy = Y(c.z, d), r = 0.09 * ppm; quad(s.sx - r * 1.4, s.sx + r * 1.4, yy - r, yy + r, d, rgb(70, 60, 40)); if ((G.t * 4 | 0) % 2) quad(s.sx - r * 0.4, s.sx + r * 0.4, yy - r * 1.4, yy - r * 0.8, d - 0.01, rgb(255, 30, 20)); continue; }
    const e = s.e, A = e.A, toCam = Math.atan2(cam.y - e.y, cam.x - e.x), rel = angDiff(e.face, toCam), front = Math.cos(rel), ws = 0.55 + 0.45 * Math.abs(front);
    const hurtTint = e.hitT > 0 ? 1.6 : 1, sh = (c, k) => fogc(c[0] * hurtTint, c[1], c[2], d, k || 1);
    const L = (a, b) => [s.sx + a * ws * ppm, s.sx + b * ws * ppm];
    if (e.dead) { const ext = 0.25 + 0.65 * Math.abs(Math.sin(e.fall - Math.atan2(cam.y - e.y, cam.x - e.x))); quad(s.sx - ext * ppm, s.sx + ext * ppm, Y(0.24, d), Y(0, d), d, sh(A.vest, 0.7));
      quad(s.sx + ext * ppm * 0.7, s.sx + ext * ppm, Y(0.26, d), Y(0.02, d), d - 0.01, sh(e.skin, 0.8)); quad(s.sx - ext * ppm * 1.3, s.sx + ext * ppm * 0.2, Y(0.012, d), Y(0, d), d + 0.02, rgb(90, 14, 16)); continue; }
    const sw = Math.sin(e.phase) * 0.09 * (e.moving ? 1 : 0) * (0.3 + Math.abs(Math.sin(rel)));
    let [a, b] = L(-0.14 + sw, -0.03 + sw); quad(a, b, Y(0.86, d), Y(0.1, d), d, sh(A.pants)); quad(a, b, Y(0.12, d), Y(0, d), d, sh([30, 28, 26]));
    [a, b] = L(0.03 - sw, 0.14 - sw); quad(a, b, Y(0.86, d), Y(0.1, d), d, sh(A.pants, 0.9)); quad(a, b, Y(0.12, d), Y(0, d), d, sh([30, 28, 26]));
    [a, b] = L(-0.22, 0.22); quad(a, b, Y(1.46, d), Y(0.84, d), d, sh(A.vest)); quad(a, b, Y(0.9, d), Y(0.84, d), d - 0.001, sh([40, 34, 28]));
    if (front > 0.3) { [a, b] = L(-0.12, 0.12); quad(a, b, Y(1.32, d), Y(1.05, d), d - 0.002, sh(A.vest, 0.75)); }
    [a, b] = L(-0.28, -0.21); quad(a, b, Y(1.44, d), Y(1.0, d), d - 0.003, sh(A.vest, 0.85)); [a, b] = L(0.21, 0.28); quad(a, b, Y(1.44, d), Y(1.0, d), d - 0.003, sh(A.vest, 0.85));
    [a, b] = L(-0.05, 0.05); quad(a, b, Y(1.51, d), Y(1.45, d), d, sh(e.skin, 0.85));
    [a, b] = L(-0.1, 0.1); quad(a, b, Y(1.77, d), Y(1.5, d), d, sh(front > -0.3 ? e.skin : e.hair));
    quad(a, b, Y(1.82, d), Y(1.72, d), d - 0.002, sh(e.hair)); if (e.arch === 'enemy.pistol_rusher' && front > -0.3) quad(a, b, Y(1.72, d), Y(1.68, d), d - 0.003, sh([170, 30, 30]));
    if (e.arch === 'enemy.heavy') quad(a - 0.02 * ppm, b + 0.02 * ppm, Y(1.84, d), Y(1.66, d), d - 0.003, sh([50, 56, 48]));
    if (front > 0.6) { const eyc = sh([20, 20, 20]); quad(s.sx - 0.06 * ppm, s.sx - 0.025 * ppm, Y(1.67, d), Y(1.64, d), d - 0.004, eyc); quad(s.sx + 0.025 * ppm, s.sx + 0.06 * ppm, Y(1.67, d), Y(1.64, d), d - 0.004, eyc); }
    const gl = Math.sin(rel) > 0 ? -1 : 1, glen = (e.arch === 'enemy.pistol_rusher' ? 0.25 : 0.6) * Math.abs(Math.sin(rel));
    if (front > 0.2) { [a, b] = L(-0.05, 0.05); quad(a, b, Y(1.3, d), Y(1.16, d), d - 0.05, rgb(22, 22, 24)); if (e.flash > 0) quad(s.sx - 0.14 * ppm, s.sx + 0.14 * ppm, Y(1.38, d), Y(1.1, d), d - 0.1, rgb(255, 220, 120)); }
    else { const g0 = s.sx + gl * 0.15 * ppm, g1 = s.sx + gl * (0.15 + glen) * ppm; quad(g0, g1, Y(1.3, d), Y(1.2, d), d - 0.05, rgb(22, 22, 24)); if (e.flash > 0) quad(g1 - 0.1 * ppm, g1 + 0.1 * ppm, Y(1.35, d), Y(1.15, d), d - 0.1, rgb(255, 220, 120)); }
  }
  lctx.putImageData(img, 0, 0);
  return { f, hor, dx, dy, rx, ry };
}

// ------------------------------------------------------------ viewmodel, body, HUD
function poly(pts, col) { ctx.fillStyle = col; ctx.beginPath(); ctx.moveTo(pts[0][0], pts[0][1]); for (let i = 1; i < pts.length; i++) ctx.lineTo(pts[i][0], pts[i][1]); ctx.closePath(); ctx.fill(); }
function rect(x, y, w, h, col) { ctx.fillStyle = col; ctx.fillRect(x, y, w, h); }
function drawGun(P, W, H) {
  const D = P.weapons[P.wi].def, s = H / 720, sp = Math.hypot(P.vx, P.vy), bob = P.onGround ? Math.sin(P.bob * 2) : 0;
  const ads = P.ads, swap = P.swap / 0.45, rl = P.reload > 0 ? Math.sin(Math.min(1, P.reload / D.reload) * Math.PI) : 0;
  const ox = W * (0.66 - 0.16 * ads) + bob * 10 * s * (1 - ads) * Math.min(1, sp / 4), oy = H * (0.8 - 0.1 * ads) + Math.abs(bob) * 8 * s + P.recoil * 300 * s + rl * 160 * s + swap * 300 * s + (P.slide > 0 ? 40 * s : 0);
  ctx.save(); ctx.translate(ox, oy); ctx.rotate(-0.3 + 0.25 * ads + P.recoil * 2 + rl * 0.5 - (P.slide > 0 ? 0.25 : 0)); ctx.scale(s * (1 + ads * 0.15), s * (1 + ads * 0.15));
  const sleeve = '#4b5536', sleeve2 = '#3c452b', glove = '#1f1c1a';
  poly([[100, 30], [150, 30], [420, 520], [260, 560]], sleeve2); // right arm
  if (D.kind === 'rifle') {
    poly([[150, -12], [280, -24], [300, 46], [160, 30]], '#25282b');
    rect(-60, -32, 215, 52, '#3a3f44'); rect(-60, -32, 215, 8, '#4c5359');
    rect(60, -52, 70, 20, '#2b2f33'); rect(-220, -24, 160, 40, '#2e3236'); for (let k = 0; k < 6; k++) rect(-210 + k * 24, -14, 14, 8, '#1d2023');
    rect(-330, -12, 110, 12, '#1a1c1e'); poly([[-235, -24], [-222, -24], [-226, -50], [-232, -50]], '#1a1c1e'); rect(-350, -16, 22, 20, '#141516');
    poly([[10, 20], [60, 20], [76, 120], [30, 128]], '#2a2d30'); poly([[100, 18], [134, 18], [150, 92], [116, 98]], '#26292c');
  } else if (D.kind === 'shotgun') {
    const pump = P.pump > 0 ? Math.sin((1 - P.pump / D.cycle) * Math.PI) * 60 : 0;
    poly([[140, -10], [300, -4], [320, 60], [150, 34]], '#6b4a2e'); rect(-40, -30, 190, 46, '#2f3133');
    rect(-360, -26, 330, 14, '#1c1d1f'); rect(-330, -10, 300, 12, '#232426'); rect(-230 + pump, -16, 120, 30, '#5a3e27'); for (let k = 0; k < 5; k++) rect(-225 + pump + k * 22, -14, 6, 26, '#4a321f');
    poly([[100, 14], [130, 14], [146, 84], [114, 90]], '#5a3e27'); rect(-364, -32, 8, 8, '#c9b37a');
  } else {
    rect(-160, -26, 100, 22, '#202224'); ctx.fillStyle = '#2c2f31'; ctx.beginPath(); ctx.arc(-20, -8, 36, 0, 7); ctx.fill(); rect(-60, -40, 120, 40, '#33373a');
    poly([[30, 0], [80, 0], [110, 110], [60, 120]], '#4a3423'); rect(-160, -36, 10, 12, '#111');
  }
  const lh = D.kind === 'revolver' ? [40, 60] : D.kind === 'shotgun' ? [-180 + (P.pump > 0 ? Math.sin((1 - P.pump / D.cycle) * Math.PI) * 60 : 0), 10] : [-150, 12];
  poly([[lh[0] - 30, lh[1]], [lh[0] + 30, lh[1]], [lh[0] + 40 + rl * 40, 600], [lh[0] - 150, 600]], sleeve);
  ctx.fillStyle = glove; ctx.beginPath(); ctx.ellipse(lh[0], lh[1] + 10, 38, 26, 0, 0, 7); ctx.fill(); ctx.beginPath(); ctx.ellipse(120, 50, 34, 30, 0.3, 0, 7); ctx.fill();
  ctx.restore();
  if (P.flash > 0) { ctx.save(); ctx.globalCompositeOperation = 'lighter'; const fx = W * (0.5 + 0.06 * (1 - ads)), fy = H * (0.6 - 0.02 * ads), r = H * 0.07 * (D.kind === 'shotgun' ? 1.5 : 1);
    const gr = ctx.createRadialGradient(fx, fy, 0, fx, fy, r); gr.addColorStop(0, 'rgba(255,250,210,1)'); gr.addColorStop(0.4, 'rgba(255,170,60,0.8)'); gr.addColorStop(1, 'rgba(255,90,0,0)'); ctx.fillStyle = gr; ctx.fillRect(fx - r, fy - r, 2 * r, 2 * r); ctx.restore(); }
}
function drawBody(P, W, H) {
  const look = clamp((-P.pitchA - 0.35) / 0.6, 0, 1), s = H / 720, ph = P.bob * 2, mv = Math.min(1, Math.hypot(P.vx, P.vy) / 4);
  if (look > 0) {
    const base = H + 40 * s, top = H - look * H * 0.55;
    poly([[W * 0.32, H], [W * 0.68, H], [W * 0.62, base - (base - top) * 0.25], [W * 0.38, base - (base - top) * 0.25]], '#3d4630');
    for (let k = 0; k < 3; k++) rect(W * (0.4 + k * 0.075), base - (base - top) * 0.25 - 30 * s * look, W * 0.06, 50 * s * look, '#2f3725');
    for (const side of [-1, 1]) { const swing = Math.sin(ph + (side > 0 ? Math.PI : 0)) * 0.12 * mv, ty = top + (base - top) * (0.05 + swing), cx = W / 2 + side * W * 0.075;
      poly([[cx - 60 * s, base - (base - top) * 0.28], [cx + 60 * s, base - (base - top) * 0.28], [cx + 42 * s, ty + 40 * s], [cx - 42 * s, ty + 40 * s]], '#5a5b44');
      poly([[cx - 46 * s, ty + 46 * s], [cx + 46 * s, ty + 46 * s], [cx + 40 * s, ty - 40 * s], [cx - 40 * s, ty - 40 * s]], '#221e1b'); rect(cx - 40 * s, ty - 40 * s, 80 * s, 10 * s, '#36302a'); }
  }
  if (P.kick > 0) { const k = Math.sin((1 - P.kick / 0.4) * Math.PI), cx = W * 0.52, ty = H - k * H * 0.6;
    poly([[cx - 80 * s, H + 10], [cx + 80 * s, H + 10], [cx + 60 * s, ty + 60 * s], [cx - 60 * s, ty + 60 * s]], '#5a5b44');
    poly([[cx - 90 * s, ty + 70 * s], [cx + 90 * s, ty + 70 * s], [cx + 80 * s, ty - 50 * s], [cx - 80 * s, ty - 50 * s]], '#1d1a17');
    for (let q = 0; q < 5; q++) rect(cx - 70 * s, ty - 40 * s + q * 22 * s, 140 * s, 8 * s, '#2c2722'); }
}
function project(c, x, y, z) { const ox = x - c.x, oy = y - c.y, d = ox * c.dx + oy * c.dy; if (d < 0.1) return null; return [(RW / 2 + (ox * c.rx + oy * c.ry) * c.f / d) * cv.width / RW, (c.hor - (z - c.z) * c.f / d) * cv.height / RH]; }
function drawHUD(P, W, H, cam) {
  const s = H / 720; ctx.font = `${Math.round(18 * s)}px ui-monospace, Menlo, Consolas, monospace`; ctx.textBaseline = 'alphabetic';
  // tracers
  ctx.save(); ctx.globalCompositeOperation = 'lighter';
  for (const t of G.tracers) { const a = project(cam, t.x0, t.y0, t.z0), b = project(cam, t.x1, t.y1, t.z1); if (!a || !b) continue; ctx.strokeStyle = t.mine ? 'rgba(255,230,160,0.55)' : 'rgba(255,120,80,0.7)'; ctx.lineWidth = 2 * s; ctx.beginPath(); ctx.moveTo(a[0], a[1]); ctx.lineTo(b[0], b[1]); ctx.stroke(); }
  ctx.restore();
  const w = P.weapons[P.wi], D = w.def, sp = (D.spread + Math.hypot(P.vx, P.vy) * 0.003 + P.bloom) * (1 - P.ads * 0.65), gap = 6 * s + sp * H * 4, cx = W / 2, cy = H / 2;
  if (P.ads < 0.8) { ctx.strokeStyle = 'rgba(240,240,220,0.85)'; ctx.lineWidth = 2 * s; ctx.beginPath(); ctx.moveTo(cx - gap - 10 * s, cy); ctx.lineTo(cx - gap, cy); ctx.moveTo(cx + gap, cy); ctx.lineTo(cx + gap + 10 * s, cy); ctx.moveTo(cx, cy + gap); ctx.lineTo(cx, cy + gap + 10 * s); ctx.stroke(); }
  else { ctx.fillStyle = '#ff4030'; ctx.beginPath(); ctx.arc(cx, cy, 2.5 * s, 0, 7); ctx.fill(); }
  if (hitT > 0) { ctx.strokeStyle = hitKill ? '#ff3a2a' : '#fff'; ctx.lineWidth = 3 * s; const r0 = 8 * s, r1 = 16 * s; ctx.beginPath(); for (const [a, b] of [[1, 1], [1, -1], [-1, 1], [-1, -1]]) { ctx.moveTo(cx + a * r0, cy + b * r0); ctx.lineTo(cx + a * r1, cy + b * r1); } ctx.stroke(); }
  if (P.hurtT > 0) { const a = P.hurtDir - P.yaw; ctx.save(); ctx.translate(cx, cy); ctx.rotate(-a + Math.PI / 2); ctx.fillStyle = `rgba(220,30,20,${P.hurtT * 1.6})`; poly([[-40 * s, -140 * s], [40 * s, -140 * s], [0, -175 * s]], ctx.fillStyle); ctx.restore();
    ctx.fillStyle = `rgba(160,0,0,${P.hurtT * 0.35})`; ctx.fillRect(0, 0, W, H); }
  if (P.hp < 35) { const g = ctx.createRadialGradient(cx, cy, H * 0.3, cx, cy, H * 0.9); g.addColorStop(0, 'rgba(0,0,0,0)'); g.addColorStop(1, `rgba(120,0,0,${0.5 - P.hp / 100})`); ctx.fillStyle = g; ctx.fillRect(0, 0, W, H); }
  const pad = 22 * s; ctx.fillStyle = 'rgba(10,10,12,0.55)'; ctx.fillRect(pad, H - pad - 64 * s, 260 * s, 64 * s); ctx.fillRect(W - pad - 300 * s, H - pad - 64 * s, 300 * s, 64 * s);
  ctx.fillStyle = '#e8dcc0'; ctx.fillText('HEALTH', pad + 12 * s, H - pad - 40 * s); rect(pad + 12 * s, H - pad - 30 * s, 236 * s, 14 * s, '#3a2a24'); rect(pad + 12 * s, H - pad - 30 * s, 236 * s * P.hp / 100, 14 * s, P.hp > 35 ? '#d8b04a' : '#e04030');
  ctx.fillText(`BANDAGE ${P.bandages} [H]  CHARGE ${P.charges} [G]`, pad + 12 * s, H - pad - 6 * s + 0);
  const pile = D.kind === 'shotgun' && w.mode === 1 ? w.altReserve : w.reserve;
  ctx.font = `${Math.round(30 * s)}px ui-monospace, Menlo, Consolas, monospace`; ctx.fillText(`${w.mag}`, W - pad - 288 * s, H - pad - 22 * s);
  ctx.font = `${Math.round(18 * s)}px ui-monospace, Menlo, Consolas, monospace`; ctx.fillText(`/ ${pile}  ${D.modes[w.mode]}`, W - pad - 230 * s, H - pad - 26 * s); ctx.fillText(`${D.name}${P.reload > 0 ? '  — reloading' : ''}`, W - pad - 288 * s, H - pad - 4 * s);
  const left = G.enemies.filter(e => !e.dead).length; ctx.textAlign = 'center'; ctx.fillStyle = '#f0e2c4';
  ctx.fillText(`HOSTILES ${left}/${G.enemies.length}   ·   SEED ${G.seed}${G.level ? '  LVL ' + (G.level + 1) : ''}   ·   ${G.stats.time.toFixed(1)}s`, W / 2, pad + 10 * s);
  const d = B.doorAhead(G, 1.6); if (d) { ctx.fillText(d.type === 'Heavy' ? '[E] open steel door  ·  [F] kick (3)  ·  [G] charge' : '[E] open quietly  ·  [F] KICK IT IN', W / 2, H * 0.62); }
  if (G.msgT > 0) { ctx.fillStyle = `rgba(255,235,190,${Math.min(1, G.msgT)})`; ctx.fillText(G.msg, W / 2, H * 0.68); }
  for (const c of G.charges) ctx.fillText(`CHARGE ${c.t.toFixed(1)}`, W / 2, H * 0.3);
  ctx.textAlign = 'left';
}
function frame(now) {
  const dt = Math.min(0.05, (now - last) / 1000); last = now; hitT = Math.max(0, hitT - dt);
  if (G) {
    if (mode === 'play') B.step(G, dt); else G.pressed.clear();
    handleEvents();
    const P = G.p, e = B.eyePos(G), sh = G.shake * 0.04;
    const cam = { x: e.x, y: e.y, z: e.z, yaw: P.yaw + (Math.random() - 0.5) * sh, pitch: P.pitchA + (Math.random() - 0.5) * sh, fov: B.FOV * (1 - 0.2 * P.ads), flash: P.flash > 0 ? 0.6 : 0 };
    const r = render(cam); Object.assign(cam, r);
    ctx.imageSmoothingEnabled = false; ctx.drawImage(low, 0, 0, cv.width, cv.height);
    drawBody(P, cv.width, cv.height); drawGun(P, cv.width, cv.height); drawHUD(P, cv.width, cv.height, cam);
  }
  requestAnimationFrame(frame);
}

// ------------------------------------------------------------ input, menus
const HELP = `<p class="keys">WASD move · Mouse look · LMB fire · RMB aim · Shift sprint · Space jump/vault · C crouch (sprint+C slides) · Q/E lean ·
F kick doors &amp; stud walls · E open door · G breaching charge · R reload · V fire mode / buck↔slug · 1-3 / wheel weapons · H bandage · Esc pause</p>`;
function showMenu(m) {
  mode = m; if (document.pointerLockElement) document.exitPointerLock();
  const st = G ? G.stats : null, acc = st && st.shots ? Math.round(100 * Math.min(1, st.hits / st.shots)) : 0;
  const stats = st ? `<p class="stats">${st.kills} down · ${st.broken} slabs broken · ${st.doors} doors breached · ${st.shots} shots (${acc}% hit) · ${st.time.toFixed(1)} s</p>` : '';
  const body = {
    title: `<h1>BREACH</h1><p class="sub">A Gunfight kill house in first person. Plywood stops nothing, block stops pistols, concrete stops everything but a charge. Every wall is a door if you hit it hard enough.</p>${HELP}<button id="go">CLICK TO BREACH</button>`,
    pause: `<h1>PAUSED</h1>${stats}${HELP}<button id="go">RESUME</button> <button id="re">RESTART (R)</button>`,
    dead: `<h1 class="red">YOU'RE DOWN</h1>${stats}<button id="re">RETRY SAME HOUSE (R)</button> <button id="nx">NEW HOUSE (N)</button>`,
    won: `<h1 class="gold">HOUSE CLEAR</h1>${stats}<button id="nx">NEXT, HARDER (N)</button> <button id="re">REPLAY (R)</button>`,
  }[m];
  menu.innerHTML = body + `<p><a href="../index.html">← back to the lobby</a></p>`; menu.style.display = 'flex';
  const bind = (id, fn) => { const el = document.getElementById(id); if (el) el.onclick = ev => { ev.stopPropagation(); AU.init(); fn(); }; };
  bind('go', () => { if (!G) start(seed, 0); resume(); }); bind('re', () => { start(G.seed, G.level); resume(); }); bind('nx', () => { start((Math.random() * 1e9) >>> 0, m === 'won' ? G.level + 1 : 0); resume(); });
}
function start(s, l) { seed = s; G = B.newGame(s, l); level = l; history.replaceState(null, '', '#' + s); }
function resume() { menu.style.display = 'none'; mode = 'play'; cv.requestPointerLock(); }
document.addEventListener('pointerlockchange', () => { if (!document.pointerLockElement && mode === 'play' && G && G.state === 'play') showMenu('pause'); });
cv.addEventListener('click', () => { if (mode === 'play' && !document.pointerLockElement) cv.requestPointerLock(); });
document.addEventListener('mousemove', e => { if (mode !== 'play' || !document.pointerLockElement) return; const P = G.p, k = 0.0022 * (1 - 0.35 * P.ads); P.yaw -= e.movementX * k; P.pitchA = clamp(P.pitchA - e.movementY * k, -1.2, 1.2); });
document.addEventListener('mousedown', e => { if (mode !== 'play' || !G) return; if (e.button === 0) G.mouse = true; if (e.button === 2) G.mouseR = true; });
document.addEventListener('mouseup', e => { if (!G) return; if (e.button === 0) G.mouse = false; if (e.button === 2) G.mouseR = false; });
document.addEventListener('contextmenu', e => e.preventDefault());
document.addEventListener('wheel', e => { if (mode === 'play' && G) G.pressed.add(e.deltaY < 0 ? 'WheelUp' : 'WheelDown'); }, { passive: true });
document.addEventListener('keydown', e => {
  if (['Space', 'Tab', 'ArrowUp', 'ArrowDown'].includes(e.code)) e.preventDefault();
  if (!G) return;
  if (mode !== 'play') { if (e.code === 'KeyR' && mode !== 'title') { AU.init(); start(G.seed, G.level); resume(); } if (e.code === 'KeyN' && (mode === 'won' || mode === 'dead')) { AU.init(); start((Math.random() * 1e9) >>> 0, mode === 'won' ? G.level + 1 : 0); resume(); } return; }
  if (!e.repeat) G.pressed.add(e.code); G.keys[e.code] = true;
});
document.addEventListener('keyup', e => { if (G) G.keys[e.code] = false; });
addEventListener('blur', () => { if (G) { G.keys = {}; G.mouse = false; G.mouseR = false; } });
start(seed, 0); showMenu('title'); requestAnimationFrame(frame);
})();
