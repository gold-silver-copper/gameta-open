// RELAY game layer: own WebGL renderer, input, AI, waves, HUD, audio.
(function () {
'use strict';
const R = window.RELAY, $ = (id) => document.getElementById(id);
const cv = $('gl'), hud = $('hud'), hx = hud.getContext('2d'), ov = $('overlay');
const gl = cv.getContext('webgl', { antialias: true });
if (!gl) { ov.innerHTML = '<h1>WebGL unavailable</h1>'; return; }
const add = (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]], sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const scl = (a, s) => [a[0] * s, a[1] * s, a[2] * s], dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const len = (a) => Math.hypot(a[0], a[1], a[2]), norm = (a) => { const l = len(a) || 1; return [a[0] / l, a[1] / l, a[2] / l]; };
const clamp = (x, a, b) => Math.max(a, Math.min(b, x)), rnd = Math.random, gauss = () => (rnd() + rnd() + rnd() - 1.5) * 1.15;
// ---------- GL
const VS = `attribute vec3 aP;attribute vec3 aN;attribute vec4 aC;uniform mat4 uVP;varying vec3 vN;varying vec4 vC;varying vec3 vW;
void main(){vN=aN;vC=aC;vW=aP;gl_Position=uVP*vec4(aP,1.);}`;
const FS = `precision mediump float;varying vec3 vN;varying vec4 vC;varying vec3 vW;uniform vec3 uEye;uniform vec3 uFog;
void main(){vec3 n=normalize(vN);vec3 sun=normalize(vec3(.45,.8,.3));float d=max(dot(n,sun),0.);
vec3 hemi=mix(vec3(.25,.16,.3),vec3(.72,.7,.86),n.y*.5+.5);vec3 b=vC.rgb;
if(n.y>.9&&vC.a<.01){vec2 g=abs(fract(vW.xz*.5)-.5);b=mix(b,b*.72,step(.47,max(g.x,g.y)));}
if(abs(n.y)<.1&&vC.a<.01){b*=.88+.12*step(.5,fract(vW.y*1.));}
vec3 c=b*(hemi*.72+vec3(1.,.84,.62)*d*.85);c=mix(c,vC.rgb*1.5,clamp(vC.a,0.,1.));
vec3 dv=vW-uEye;float dist=length(dv);float f=1.-exp(-dist*.013);
vec3 fc=mix(uFog,vec3(1.,.5,.32),clamp(1.-abs(dv.y/dist)*3.,0.,1.)*.35);gl_FragColor=vec4(mix(c,fc,f),1.);}`;
function sh(t, s) { const o = gl.createShader(t); gl.shaderSource(o, s); gl.compileShader(o); if (!gl.getShaderParameter(o, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(o)); return o; }
const prog = gl.createProgram(); gl.attachShader(prog, sh(gl.VERTEX_SHADER, VS)); gl.attachShader(prog, sh(gl.FRAGMENT_SHADER, FS)); gl.linkProgram(prog); gl.useProgram(prog);
const aP = gl.getAttribLocation(prog, 'aP'), aN = gl.getAttribLocation(prog, 'aN'), aC = gl.getAttribLocation(prog, 'aC');
const uVP = gl.getUniformLocation(prog, 'uVP'), uEye = gl.getUniformLocation(prog, 'uEye'), uFog = gl.getUniformLocation(prog, 'uFog');
gl.enableVertexAttribArray(aP); gl.enableVertexAttribArray(aN); gl.enableVertexAttribArray(aC); gl.enable(gl.DEPTH_TEST);
const FOG = [0.16, 0.1, 0.2];
class Mesh {
  constructor(cap) { this.a = new Float32Array(cap * 10); this.cap = cap; this.n = 0; this.buf = gl.createBuffer(); this.up = false; }
  reset() { this.n = 0; this.up = false; }
  v(p, nn, c) { if (this.n >= this.cap) return; const a = this.a, o = this.n * 10; a[o] = p[0]; a[o + 1] = p[1]; a[o + 2] = p[2]; a[o + 3] = nn[0]; a[o + 4] = nn[1]; a[o + 5] = nn[2]; a[o + 6] = c[0]; a[o + 7] = c[1]; a[o + 8] = c[2]; a[o + 9] = c[3] || 0; this.n++; }
  quad(c, u, v, w, col) {
    const nn = norm(u), p = (s, t) => [c[0] + u[0] + s * v[0] + t * w[0], c[1] + u[1] + s * v[1] + t * w[1], c[2] + u[2] + s * v[2] + t * w[2]];
    const a = p(-1, -1), b = p(1, -1), d = p(1, 1), e = p(-1, 1);
    this.v(a, nn, col); this.v(b, nn, col); this.v(d, nn, col); this.v(a, nn, col); this.v(d, nn, col); this.v(e, nn, col);
  }
  box(c, ax, ay, az, col) {
    const n = (x) => scl(x, -1);
    this.quad(c, ax, ay, az, col); this.quad(c, n(ax), ay, az, col); this.quad(c, ay, ax, az, col);
    this.quad(c, n(ay), ax, az, col); this.quad(c, az, ax, ay, col); this.quad(c, n(az), ax, ay, col);
  }
  aabb(b, col) { this.box([(b[0] + b[3]) / 2, (b[1] + b[4]) / 2, (b[2] + b[5]) / 2], [(b[3] - b[0]) / 2, 0, 0], [0, (b[4] - b[1]) / 2, 0], [0, 0, (b[5] - b[2]) / 2], col); }
  draw() {
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buf);
    if (!this.up) { gl.bufferData(gl.ARRAY_BUFFER, this.a.subarray(0, this.n * 10), gl.DYNAMIC_DRAW); this.up = true; }
    gl.vertexAttribPointer(aP, 3, gl.FLOAT, false, 40, 0); gl.vertexAttribPointer(aN, 3, gl.FLOAT, false, 40, 12); gl.vertexAttribPointer(aC, 4, gl.FLOAT, false, 40, 24);
    gl.drawArrays(gl.TRIANGLES, 0, this.n);
  }
}
const frame = (o, X, Y, Z, k) => ({ o, X, Y, Z, k: k || 1 });
const FP = (F, x, y, z) => add(F.o, scl(add(add(scl(F.X, x), scl(F.Y, y)), scl(F.Z, z)), F.k));
function fbox(m, F, x, y, z, hx, hy, hz, col) { m.box(FP(F, x, y, z), scl(F.X, hx * F.k), scl(F.Y, hy * F.k), scl(F.Z, hz * F.k), col); }
function limb(m, F, px, py, pz, L, hw, a, col) {
  const ca = Math.cos(a), sa = Math.sin(a), d = add(scl(F.Y, -ca), scl(F.Z, -sa)), pp = add(scl(F.Y, -sa), scl(F.Z, ca)), k = F.k;
  m.box(add(FP(F, px, py, pz), scl(d, L * k / 2)), scl(F.X, hw * k), scl(d, L * k / 2), scl(pp, hw * k), col);
}
function yawFrame(o, yaw, k) { const c = Math.cos(yaw), s = Math.sin(yaw); return frame(o, [c, 0, -s], [0, 1, 0], [s, 0, c], k); }
function tip(F, t) { const c = Math.cos(t), s = Math.sin(t); return frame(F.o, F.X, add(scl(F.Y, c), scl(F.Z, s)), sub(scl(F.Z, c), scl(F.Y, s)), F.k); }
function seg(m, a, b, hw, col) {
  const d = sub(b, a), L = len(d) || 1e-3, dn = scl(d, 1 / L); let s = cross(dn, [0, 1, 0]); if (len(s) < 1e-3) s = [1, 0, 0]; s = norm(s);
  m.box(scl(add(a, b), 0.5), scl(s, hw), scl(cross(s, dn), hw), scl(dn, L / 2), col);
}
// ---------- world
const C = { floor: [0.3, 0.28, 0.33, 0], wall: [0.5, 0.47, 0.53, 0], plat: [0.8, 0.73, 0.64, 0], panel: [0.16, 0.5, 0.55, 0],
  pillar: [0.42, 0.37, 0.47, 0], crate: [0.6, 0.4, 0.25, 0], walk: [0.3, 0.3, 0.37, 0], orange: [1, 0.48, 0.18, 1], teal: [0.2, 0.95, 0.85, 1] };
const FEEDCOL = { box: [1, 0.7, 0.2, 1], belt: [1, 0.25, 0.2, 1], tube: [0.4, 1, 0.35, 1], cylinder: [0.75, 0.45, 1, 1], internal: [0.3, 0.6, 1, 1] };
let world = [], spawns = [];
const stat = new Mesh(60000), dyn = new Mesh(90000), vm = new Mesh(8000);
function buildWorld() {
  world = []; spawns = []; stat.reset(); let seed = 7; const sr = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
  const B = (x0, y0, z0, x1, y1, z1, col, trim) => {
    const b = [x0, y0, z0, x1, y1, z1]; world.push(b); stat.aabb(b, col);
    if (trim) { const t = 0.05, y = y1 + 0.02; stat.aabb([x0 - t, y - 0.1, z0 - t, x1 + t, y, z0 + t], trim); stat.aabb([x0 - t, y - 0.1, z1 - t, x1 + t, y, z1 + t], trim);
      stat.aabb([x0 - t, y - 0.1, z0, x0 + t, y, z1], trim); stat.aabb([x1 - t, y - 0.1, z0, x1 + t, y, z1], trim); }
    return b;
  };
  const S = 46;
  B(-S, -1, -S, S, 0, S, C.floor);
  B(-S - 1, 0, -S - 1, S + 1, 14, -S, C.wall, C.teal); B(-S - 1, 0, S, S + 1, 14, S + 1, C.wall, C.teal);
  B(-S - 1, 0, -S, -S, 14, S, C.wall, C.teal); B(S, 0, -S, S + 1, 14, S, C.wall, C.teal);
  B(-6, 0, -6, 6, 4, 6, C.plat, C.orange); B(-2.5, 4, -2.5, 2.5, 7.5, 2.5, C.pillar, C.teal);
  for (let i = 1; i <= 8; i++) { const z0 = 6 + (8 - i) * 0.9; B(-2, 0, z0, 2, i * 0.45, z0 + 0.9, C.plat); B(-2, 0, -z0 - 0.9, 2, i * 0.45, -z0, C.plat); }
  for (let k = 0; k < 8; k++) {
    const a = k * Math.PI / 4 + Math.PI / 8, x = Math.cos(a) * 30, z = Math.sin(a) * 30, h = 2 + (k % 3) * 1.6;
    B(x - 4, 0, z - 4, x + 4, h, z + 4, C.plat, C.orange); spawns.push([x, h + 0.1, z]);
    const px = Math.cos(a) * 16, pz = Math.sin(a) * 16; B(px - 1, 0, pz - 1, px + 1, 10, pz + 1, C.pillar, C.teal);
  }
  B(-8, 1.2, 21.6, 8, 8, 22.4, C.panel, C.teal); B(-8, 1.2, -22.4, 8, 8, -21.6, C.panel, C.teal);
  B(21.6, 1.2, -8, 22.4, 8, 8, C.panel, C.teal); B(-22.4, 1.2, -8, -21.6, 8, 8, C.panel, C.teal);
  B(-30, 6, -45.9, 30, 6.5, -42.5, C.walk, C.orange); B(-30, 6, 42.5, 30, 6.5, 45.9, C.walk, C.orange);
  for (let i = 0; i < 34; i++) {
    const x = (sr() * 2 - 1) * 40, z = (sr() * 2 - 1) * 40; if (Math.hypot(x, z) < 11) continue;
    const s = 0.6 + sr() * 0.8, h = 0.9 + sr() * 0.8; B(x - s, 0, z - s, x + s, h, z + s, C.crate);
  }
  for (let i = 0; i < 12; i++) { const a = i / 12 * Math.PI * 2 + 0.2, x = Math.cos(a) * 38, z = Math.sin(a) * 38; spawns.push([x, 0.1, z]); }
  for (let i = 0; i < 40; i++) { // skyline outside, render only
    const a = i / 40 * Math.PI * 2, r = 80 + sr() * 60, x = Math.cos(a) * r, z = Math.sin(a) * r, w = 5 + sr() * 9, h = 20 + sr() * 70;
    stat.aabb([x - w, 0, z - w, x + w, h, z + w], [0.2, 0.15, 0.26, 0]); stat.aabb([x - w - 0.2, h, z - w - 0.2, x + w + 0.2, h + 0.4, z + w + 0.2], sr() < 0.5 ? C.orange : C.teal);
  }
}
// ---------- audio
let AC = null, master, noise, wind;
function audio() {
  if (AC) { if (AC.state === 'suspended') AC.resume(); return; }
  AC = new (window.AudioContext || window.webkitAudioContext)(); master = AC.createGain(); master.gain.value = 0.5; master.connect(AC.destination);
  noise = AC.createBuffer(1, AC.sampleRate, AC.sampleRate); const d = noise.getChannelData(0); for (let i = 0; i < d.length; i++) d[i] = rnd() * 2 - 1;
  const src = AC.createBufferSource(); src.buffer = noise; src.loop = true; const f = AC.createBiquadFilter(); f.type = 'bandpass'; f.frequency.value = 500;
  wind = AC.createGain(); wind.gain.value = 0; src.connect(f).connect(wind).connect(master); src.start();
}
function burst(freq, dur, vol, type) {
  if (!AC) return; const t = AC.currentTime, s = AC.createBufferSource(); s.buffer = noise; const f = AC.createBiquadFilter(); f.type = type || 'lowpass'; f.frequency.value = freq;
  const g = AC.createGain(); g.gain.setValueAtTime(vol, t); g.gain.exponentialRampToValueAtTime(0.001, t + dur); s.connect(f).connect(g).connect(master); s.start(t, rnd() * 0.5); s.stop(t + dur);
}
function tone(f0, f1, dur, vol, type) {
  if (!AC) return; const t = AC.currentTime, o = AC.createOscillator(); o.type = type || 'sine'; o.frequency.setValueAtTime(f0, t); o.frequency.exponentialRampToValueAtTime(f1, t + dur);
  const g = AC.createGain(); g.gain.setValueAtTime(vol, t); g.gain.exponentialRampToValueAtTime(0.001, t + dur); o.connect(g).connect(master); o.start(t); o.stop(t + dur);
}
const sfx = {
  shot(d, dist) { const a = 1 / (1 + (dist || 0) * 0.06); burst(900 + Math.sqrt(d.energy) * 60, 0.12 + Math.sqrt(d.energy) / 300, 0.9 * a); tone(160, 40, 0.15, 0.6 * a); },
  click(f) { tone(f || 1800, (f || 1800) * 0.6, 0.04, 0.25, 'square'); },
  rack() { tone(500, 250, 0.08, 0.3, 'square'); setTimeout(() => tone(700, 400, 0.06, 0.3, 'square'), 90); },
  hit() { tone(1400, 900, 0.06, 0.25, 'triangle'); }, kill() { tone(500, 1600, 0.18, 0.3, 'triangle'); },
  hurt() { burst(400, 0.2, 0.6); }, jump() { burst(2500, 0.08, 0.15, 'highpass'); }, land() { burst(300, 0.1, 0.4); },
  thud() { tone(120, 50, 0.12, 0.6); burst(600, 0.08, 0.4); },
};
// ---------- state
const STEP = 1 / 120, keys = {};
let S = { mode: 'title' }, P;
const WAVES = [
  { n: 4, pool: ['militia', 'worker', 'guard', 'pistol_rusher'] },
  { n: 6, pool: ['militia', 'guard', 'pistol_rusher', 'rifleman', 'smg_rusher'] },
  { n: 7, pool: ['rifleman', 'smg_rusher', 'breacher', 'marksman', 'militia'] },
  { n: 9, pool: ['rifleman', 'smg_rusher', 'breacher', 'marksman', 'pistol_rusher', 'guard'] },
  { n: 10, pool: ['rifleman', 'smg_rusher', 'breacher', 'marksman', 'heavy'], heavy: 2 },
];
const PREF = { Pistol: 12, Revolver: 12, Smg: 10, Carbine: 20, Rifle: 22, Dmr: 32, Bolt: 34, Shotgun: 6, Lmg: 18 };
const SKIN = [[0.96, 0.84, 0.76], [0.9, 0.74, 0.62], [0.78, 0.6, 0.45], [0.6, 0.44, 0.32], [0.4, 0.28, 0.2], [0.26, 0.18, 0.13]];
const HAIR = [[0.05, 0.05, 0.05], [0.2, 0.12, 0.07], [0.45, 0.3, 0.15], [0.7, 0.55, 0.3], [0.55, 0.2, 0.1], [0.6, 0.6, 0.6]];
const JACKET = { rifleman: [0.25, 0.3, 0.2], pistol_rusher: [0.35, 0.2, 0.2], heavy: [0.15, 0.15, 0.17], militia: [0.4, 0.33, 0.25], guard: [0.15, 0.2, 0.35],
  worker: [0.55, 0.42, 0.12], breacher: [0.2, 0.22, 0.25], smg_rusher: [0.3, 0.15, 0.3], marksman: [0.3, 0.32, 0.25] };
function newGame() {
  buildWorld(); P = R.newPlayer(0, 4.1, -4.5); P.pitch = -0.14;
  S = { mode: 'play', t: 0, gun: R.makeGun('wren9'), pouch: R.newPouch(), hp: 100, hurtT: 9, enemies: [], picks: [], tracers: [], sparks: [], toasts: [], feed: [],
    wave: 0, waveT: 2.5, chain: 0, chainT: 0, score: 0, kills: 0, steals: 0, relays: 0, throws: 0, hist: [], jumpBuf: 0, trigBuf: 0, mouse: false, burst: 0,
    meleeCd: 0, kick: 0, flash: 0, hitT: 0, dmgFlash: 0, fov: 90, eyeH: 1.6, zoom: false, bob: 0, dry: 0, roll: 0, best: 0 };
  R.addMag(S.pouch, 'wren12', 12);
}
function toast(t, c) { S.toasts.push({ t, c: c || '#ffd9a0', life: 2.2 }); if (S.toasts.length > 4) S.toasts.shift(); }
function kfeed(t) { S.feed.push({ t, life: 4 }); if (S.feed.length > 5) S.feed.shift(); }
function camBasis() {
  const cy = Math.cos(P.yaw), sy = Math.sin(P.yaw), cp = Math.cos(P.pitch), sp = Math.sin(P.pitch);
  const f = [-sy * cp, sp, -cy * cp]; let r = [cy, 0, -sy]; let u = cross(r, f);
  const cr = Math.cos(S.roll), sr = Math.sin(S.roll); const r2 = add(scl(r, cr), scl(u, sr)), u2 = sub(scl(u, cr), scl(r, sr));
  return { f, r: r2, u: u2 };
}
const eye = () => [P.pos[0], P.pos[1] + S.eyeH, P.pos[2]];
const hspeed = () => Math.hypot(P.vel[0], P.vel[2]);
const tempo = () => 1 + clamp((hspeed() - 8) / 20, 0, 0.5);
function spawnEnemy(arch) {
  const a = R.ARCHETYPES[arch]; let sp = spawns[0], best = -1;
  for (let i = 0; i < 6; i++) { const s = spawns[(rnd() * spawns.length) | 0]; const d = Math.hypot(s[0] - P.pos[0], s[2] - P.pos[2]); if (d > best) { best = d; sp = s; } }
  const cls = R.pickWeighted(a.kit, rnd), ids = R.CLASS_GUNS[cls], id = ids[(rnd() * ids.length) | 0], d = R.WEAPONS[id];
  const gun = R.makeGun(id, Math.max(1, Math.round(d.cap * (0.45 + rnd() * 0.55))));
  const e = { arch, a, gun, pouch: enemyPouch(d), pos: [sp[0] + gauss(), sp[1], sp[2] + gauss()], vel: [0, 0, 0], yaw: 0, hp: a.plate ? 150 : 100,
    shaken: 0, refire: 0.5, react: 0.8 + rnd() * 0.6, burstN: 0, strafe: rnd() < 0.5 ? -1 : 1, strafeT: 1, phase: 0, flash: 0, kickCd: 0, dead: false, deadT: 0,
    skin: SKIN[(rnd() * SKIN.length) | 0], hair: HAIR[(rnd() * HAIR.length) | 0] };
  S.enemies.push(e);
}
function enemyPouch(d) { const p = R.newPouch(); if (d.family) R.addMag(p, d.family, Math.round(d.cap * (0.5 + rnd() * 0.5))); else R.addLoose(p, d.cart, d.cap); return p; } // gunfight.ron loadout.spare_feeds (1, est)
function nextWave() {
  const w = WAVES[S.wave]; if (!w) return;
  for (let i = 0; i < (w.heavy || 0); i++) spawnEnemy('heavy');
  for (let i = (w.heavy || 0); i < w.n; i++) spawnEnemy(w.pool[(rnd() * w.pool.length) | 0]);
  S.wave++; toast('WAVE ' + S.wave + ' / ' + WAVES.length, '#7ff');
}
function hurt(n) {
  if (S.mode !== 'play') return; S.hp -= n; S.hurtT = 0; S.dmgFlash = Math.min(1, S.dmgFlash + n / 40); sfx.hurt();
  if (S.hp <= 0) { S.hp = 0; end(false); }
}
function end(win) {
  S.mode = 'end'; S.win = win; if (document.pointerLockElement) document.exitPointerLock();
  showOverlay(win ? 'RELAY COMPLETE' : 'DROPPED', (win ? 'Every hand that held a gun is empty but yours.' : 'You ran out of other people\'s guns.') +
    `<br><br>score <b>${Math.round(S.score)}</b> · kills ${S.kills} · steals ${S.steals} · relays ${S.relays} · throws ${S.throws} · best chain x${S.best} · ${S.t.toFixed(0)} s`, 'Click or press Enter to run again');
}
// ---------- shooting
function sceneRay(o, d, max) {
  let t = R.rayWorld(o, d, world, max), hitE = null, head = false;
  for (const e of S.enemies) {
    if (e.dead) continue; const p = e.pos;
    const th = R.rayBox(o, d, [p[0] - 0.17, p[1] + 1.45, p[2] - 0.17, p[0] + 0.17, p[1] + 1.82, p[2] + 0.17]);
    if (th < t) { t = th; hitE = e; head = true; }
    const tb = R.rayBox(o, d, [p[0] - 0.3, p[1], p[2] - 0.3, p[0] + 0.3, p[1] + 1.45, p[2] + 0.3]);
    if (tb < t) { t = tb; hitE = e; head = false; }
  }
  return { t, e: hitE, head };
}
function damageEnemy(e, dmg, head, why) {
  if (e.dead) return; if (e.a.plate && !head) dmg *= 0.55; // armor.ron plate on the heavy
  e.hp -= dmg; e.flash = 0.08; e.shaken = Math.max(e.shaken, e.a.shaken); S.hitT = 0.15; sfx.hit(); S.score += dmg;
  if (e.hp <= 0) kill(e, head, why);
}
function kill(e, head, why) {
  e.dead = true; e.deadT = 0; S.kills++; sfx.kill();
  S.chain = S.chainT > 0 ? S.chain + 1 : 1; S.chainT = 3; S.best = Math.max(S.best, S.chain);
  S.score += 100 * S.chain * (head ? 1.5 : 1) * tempo();
  const g = e.gun; g.reload = null; g.cover = false; g.spare = e.pouch;
  const to = norm(sub(P.pos, e.pos));
  S.picks.push({ g, pos: [e.pos[0], e.pos[1] + 1.2, e.pos[2]], vel: [to[0] * 2 + gauss(), 5.5, to[2] * 2 + gauss()], air: true, spin: rnd() * 6, armed: false });
  kfeed(`${why} ✕ ${e.arch.replace('_', ' ')}${head ? ' (head)' : ''}${S.chain > 1 ? '  x' + S.chain : ''}`);
}
function shoot(g) {
  R.fire(g); const d = g.d, o = eye(), B = camBasis(), tm = tempo();
  const muzzle = add(add(add(o, scl(B.r, 0.2)), scl(B.u, -0.15)), scl(B.f, 0.7));
  const sp = d.spread * (S.zoom ? 0.4 : 1) * (P.onGround ? 1 : 1.3);
  for (let i = 0; i < d.pellets; i++) {
    const dir = norm(add(B.f, add(scl(B.r, gauss() * sp), scl(B.u, gauss() * sp))));
    const h = sceneRay(o, dir, 200), end = add(o, scl(dir, h.t));
    S.tracers.push({ a: muzzle, b: end, life: 0.05, col: [1, 0.85, 0.5, 1] });
    if (h.e) damageEnemy(h.e, d.dmg * tm * (h.head ? 2 : 1), h.head, d.name); else if (h.t < 200) spark(end);
  }
  P.pitch = clamp(P.pitch + d.kick * 0.6, -1.55, 1.55); P.yaw += gauss() * d.kick * 0.2; S.kick = Math.min(1, S.kick + d.kick * 6);
  S.flash = 0.05; sfx.shot(d, 0); if (d.byHand) setTimeout(() => sfx.rack(), 140);
}
function spark(p) { for (let i = 0; i < 4; i++) S.sparks.push({ p: p.slice(), v: [gauss() * 3, rnd() * 4, gauss() * 3], life: 0.3 }); }
function tryFire() {
  const g = S.gun; if (R.canFire(g)) { shoot(g); return true; }
  if (R.loaded(g) === 0 && !g.reload && S.dry <= 0) {
    sfx.click(); S.dry = 0.35;
    if (!R.startReload(g, S.pouch)) toast('EMPTY — [E] steal a gun · [G] strip its feed · [Q] throw this one', '#f88');
  }
  return false;
}
function melee() {
  if (S.meleeCd > 0) return; S.meleeCd = 0.45; S.punch = 0.25; const B = camBasis(), hs = hspeed();
  for (const e of S.enemies) {
    if (e.dead) continue; const d = sub(add(e.pos, [0, 1, 0]), eye()), L = len(d);
    if (L < 2.4 && dot(scl(d, 1 / L), B.f) > 0.5) { damageEnemy(e, 35 + hs * 2.5, false, 'fist'); e.vel = add(e.vel, scl(B.f, 4 + hs * 0.4)); sfx.thud(); }
  }
}
function target() {
  const o = eye(), B = camBasis(); let best = null, bs = 1e9; const range = P.onGround ? 2.6 : 4;
  for (const p of S.picks) {
    if (!p.g) continue; const d = sub(p.pos, o), L = len(d); if (L > range) continue; const a = dot(scl(d, 1 / L), B.f);
    if (a < 0.55 && L > 1.4) continue; const s = L * (2 - a); if (s < bs) { bs = s; best = p; }
  }
  return best;
}
function take() {
  const t = target(); if (!t) return; const B = camBasis();
  if (S.gun) S.picks.push({ g: S.gun, pos: add(eye(), scl(B.f, 0.5)), vel: add(scl(B.f, 2), [0, 1, 0]), air: true, spin: 0, armed: false });
  S.picks.splice(S.picks.indexOf(t), 1); S.gun = t.g; S.gun.reload = null; S.steals++; S.burst = 0; sfx.rack();
  if (!P.onGround || t.air) {
    S.relays++; S.gun.cool = 0; S.gun.cycle = 0;
    if (S.chain >= 2) { const d = S.gun.d; if (d.feed === 'box') { S.gun.chamber = true; S.gun.rounds = d.cap; } else { S.gun.rounds = d.cap; S.gun.spent = 0; } toast('RELAY RELOAD — chain x' + S.chain + ' topped the feed', '#7ff'); }
    else toast('RELAY CATCH', '#7ff');
  } else toast('took ' + t.g.d.name);
}
function stripTarget() { const t = target(); if (!t) return; const s = R.strip(t.g, S.pouch); toast(s ? 'stripped ' + s : 'nothing to strip'); if (s) sfx.click(900); }
function throwGun() {
  if (!S.gun) return; const B = camBasis();
  S.picks.push({ g: S.gun, pos: add(eye(), scl(B.f, 0.6)), vel: add(add(P.vel, scl(B.f, 24)), [0, 2, 0]), air: true, spin: 0, armed: true, thrown: true });
  S.gun = null; S.throws++; burst(1500, 0.15, 0.3, 'bandpass');
}
// ---------- simulation
function step(dt) {
  S.t += dt; const hs0 = hspeed();
  const inp = { f: (keys.KeyW ? 1 : 0) - (keys.KeyS ? 1 : 0), s: (keys.KeyD ? 1 : 0) - (keys.KeyA ? 1 : 0), crouch: !!(keys.KeyC || keys.ShiftLeft || keys.ShiftRight), jump: S.jumpBuf > 0 };
  R.stepPlayer(P, inp, world, dt, S.gun ? S.gun.d.mass : 0);
  if (!inp.jump) S.jumpBuf = 0; S.jumpBuf = Math.max(0, S.jumpBuf - dt);
  for (const ev of P.events) { if (ev === 'land') sfx.land(); else if (ev === 'walljump' || ev === 'jump2' || ev === 'jump') sfx.jump(); else if (ev === 'slide') burst(700, 0.4, 0.3, 'bandpass'); else if (ev === 'mantle') sfx.land(); }
  P.events.length = 0;
  if (P.pos[1] < -20) { P.pos = [0, 4.1, 3]; P.vel = [0, 0, 0]; hurt(20); }
  S.hist.push([P.pos[0], P.pos[1] + 1.1, P.pos[2]]); if (S.hist.length > 40) S.hist.shift();
  // weapon
  const g = S.gun; S.trigBuf = Math.max(0, S.trigBuf - dt); S.dry -= dt; S.meleeCd -= dt;
  if (g) {
    const ev = R.updateGun(g, dt, S.pouch);
    if (ev === 'done') sfx.rack(); else if (ev === 'load' || ev === 'eject' || ev === 'belt') sfx.click(1200);
    if (g.dropped > 0) { S.picks.push({ mag: { fam: g.d.family, n: g.dropped }, pos: add(eye(), [0, -0.6, 0]), vel: [0, 0, 0], air: true, spin: 0 }); g.dropped = 0; }
    const mode = g.d.modes[g.mode];
    if (mode === 'Auto' && S.mouse) tryFire();
    else if (S.trigBuf > 0 && (R.canFire(g) || R.loaded(g) === 0)) { S.trigBuf = 0; if (mode === 'Burst') S.burst = 3; else tryFire(); }
    if (S.burst > 0 && R.canFire(g)) { shoot(g); S.burst--; }
  } else if (S.trigBuf > 0) { S.trigBuf = 0; melee(); }
  S.zoom = S.rmb && g && (g.d.cls === 'Dmr' || g.d.cls === 'Bolt');
  S.hurtT += dt; if (S.hurtT > 3.5) S.hp = Math.min(100, S.hp + 18 * dt);
  S.chainT -= dt; if (S.chainT <= 0) S.chain = 0;
  // slide kick (momentum as a weapon)
  const hs = hspeed();
  for (const e of S.enemies) {
    if (e.dead || e.kickCd > 0) continue; const dx = e.pos[0] - P.pos[0], dz = e.pos[2] - P.pos[2];
    if (Math.hypot(dx, dz) < 1.0 && Math.abs(e.pos[1] - P.pos[1]) < 1.2 && (P.sliding || !P.onGround) && hs > 8) {
      e.kickCd = 0.6; damageEnemy(e, 20 + hs * 3, false, P.sliding ? 'slide kick' : 'dropkick'); e.vel = add(e.vel, [P.vel[0] * 0.6, 3, P.vel[2] * 0.6]); sfx.thud();
    }
  }
  // pickups
  for (let i = S.picks.length - 1; i >= 0; i--) {
    const p = S.picks[i];
    if (!p.air) continue;
    p.vel[1] -= 22 * dt; p.spin += dt * (p.armed ? 18 : 5);
    const sp = len(p.vel), c = R.moveBody(p.pos, p.vel, 0.15, 0.15, world, dt);
    if (c.block) { p.vel[0] *= -0.3; p.vel[2] *= -0.3; if (sp > 8) sfx.thud(); }
    if (c.ground) { p.vel[0] *= 0.8; p.vel[2] *= 0.8; p.armed = false; if (Math.hypot(p.vel[0], p.vel[2]) < 0.5) p.air = false; }
    if (p.armed && p.g) for (const e of S.enemies) {
      if (e.dead) continue; const d = sub(p.pos, add(e.pos, [0, 1, 0]));
      if (Math.hypot(d[0], d[2]) < 0.55 && Math.abs(d[1]) < 0.95) {
        const rel = len(sub(p.vel, e.vel)), dmg = R.throwDamage(p.g.d.mass, rel);
        damageEnemy(e, dmg, d[1] > 0.45, 'thrown ' + p.g.d.name); e.shaken = Math.max(e.shaken, 1.5); e.vel = add(e.vel, scl(p.vel, 0.15));
        p.vel = scl(p.vel, -0.25); p.armed = false; sfx.thud(); break;
      }
    }
  }
  // dropped emergency mags: walk over to pocket them back
  for (let i = S.picks.length - 1; i >= 0; i--) { const p = S.picks[i]; if (p.mag && !p.air && Math.hypot(p.pos[0] - P.pos[0], p.pos[2] - P.pos[2]) < 1.0) { R.addMag(S.pouch, p.mag.fam, p.mag.n); S.picks.splice(i, 1); sfx.click(900); } }
  while (S.picks.length > 28) { const j = S.picks.findIndex((p) => p.mag || (p.g && R.loaded(p.g) === 0)); S.picks.splice(j < 0 ? 0 : j, 1); }
  for (const e of S.enemies) updEnemy(e, dt);
  S.enemies = S.enemies.filter((e) => !e.dead || e.deadT < 8);
  if (S.enemies.every((e) => e.dead)) {
    if (S.wave >= WAVES.length) { end(true); return; }
    S.waveT -= dt; if (S.waveT <= 0) { nextWave(); S.waveT = 3; }
  }
  if (wind) wind.gain.value = clamp((hs - 5) / 25, 0, 0.5);
  void hs0;
}
function los(o, d, L) { return R.rayWorld(o, d, world, L) >= L - 0.05; }
function updEnemy(e, dt) {
  if (e.dead) { e.deadT += dt; return; }
  e.shaken = Math.max(0, e.shaken - dt); e.refire -= dt; e.react -= dt; e.kickCd -= dt; e.flash -= dt;
  const g = e.gun; R.updateGun(g, dt, e.pouch);
  if (R.loaded(g) === 0 && !g.reload && !R.startReload(g, e.pouch)) e.pouch = enemyPouch(g.d);
  const to = sub(P.pos, e.pos); to[1] = 0; const dist = Math.max(0.01, len(to)), dir = scl(to, 1 / dist);
  const ty = Math.atan2(-dir[0], -dir[2]); let dy = ty - e.yaw; while (dy > Math.PI) dy -= 2 * Math.PI; while (dy < -Math.PI) dy += 2 * Math.PI; e.yaw += dy * Math.min(1, dt * 8);
  let mv = [0, 0, 0]; const want = PREF[g.d.cls];
  if (e.shaken > 0) mv = scl(dir, -1);
  else if (!e.a.holds) {
    if (dist > want + 3) mv = dir; else if (dist < want - 3) mv = scl(dir, -0.7);
    mv = add(mv, scl([-dir[2], 0, dir[0]], e.strafe * e.a.flank));
  }
  e.strafeT -= dt; if (e.strafeT <= 0) { e.strafe = -e.strafe; e.strafeT = 1.2 + rnd() * 2; }
  const pace = R.PACE[e.a.pace] * (e.shaken > 0 ? 0.7 : 1), ml = len(mv); if (ml > 0) mv = scl(mv, pace / Math.max(1, ml));
  e.vel[0] += (mv[0] - e.vel[0]) * Math.min(1, dt * 6); e.vel[2] += (mv[2] - e.vel[2]) * Math.min(1, dt * 6); e.vel[1] -= 22 * dt;
  const c = R.moveBody(e.pos, e.vel, 0.3, 1.8, world, dt);
  if (c.block) { const rise = c.block[4] - e.pos[1]; if (rise > 0 && rise < 0.55 && !R.overlapAny(e.pos[0] - c.nx * 0.05, c.block[4] + 0.01, e.pos[2] - c.nz * 0.05, 0.3, 1.8, world)) e.pos[1] = c.block[4] + 0.01; else e.strafe = -e.strafe; }
  e.phase += Math.hypot(e.vel[0], e.vel[2]) * dt * 2.4;
  if (e.pos[1] < -10) { e.dead = true; e.deadT = 9; }
  if (e.react > 0 || e.shaken > 0 || e.refire > 0 || !R.canFire(g)) return;
  const o = [e.pos[0], e.pos[1] + 1.6, e.pos[2]], lag = S.hist[Math.max(0, S.hist.length - 30)] || [P.pos[0], P.pos[1] + 1.1, P.pos[2]];
  const dv = sub(lag, o), dd = len(dv);
  if (dd > 70 || !los(o, scl(dv, 1 / dd), dd)) { e.refire = 0.25; return; }
  R.fire(g); const d = g.d, sp = d.spread + 0.016 * e.a.aim, f = scl(dv, 1 / dd);
  let r = norm(cross(f, [0, 1, 0])); const u = cross(r, f); const h = P.crouch ? 1.1 : 1.8, pb = [P.pos[0] - 0.35, P.pos[1], P.pos[2] - 0.35, P.pos[0] + 0.35, P.pos[1] + h, P.pos[2] + 0.35];
  for (let i = 0; i < d.pellets; i++) {
    const dir = norm(add(f, add(scl(r, gauss() * sp), scl(u, gauss() * sp)))), tw = R.rayWorld(o, dir, world, 120), tp = R.rayBox(o, dir, pb);
    S.tracers.push({ a: add(o, scl(dir, 0.6)), b: add(o, scl(dir, Math.min(tw, tp))), life: 0.07, col: [1, 0.25, 0.2, 1] });
    if (tp < tw) hurt(d.dmg * 0.3);
  }
  sfx.shot(d, dd);
  if (d.modes.includes('Auto') && e.burstN > 0) { e.burstN--; e.refire = 60 / d.rpm; }
  else { e.burstN = d.modes.includes('Auto') ? 2 + ((rnd() * 3) | 0) : 0; e.refire = e.a.refire * (1 + rnd() * 0.6) + d.cycleS; }
}
// ---------- drawing
function drawGun(m, F, d, g) {
  const c = d.color, col = [c[0], c[1], c[2], 0], dark = [c[0] * 0.6, c[1] * 0.6, c[2] * 0.6, 0], hand = d.cls === 'Pistol' || d.cls === 'Revolver';
  const rl = hand ? 0.09 : 0.17, bl = d.barrel * 0.32 + 0.03, bz = -rl * 2 + 0.06 - bl;
  fbox(m, F, 0, 0.03, -rl + 0.04, 0.025, 0.035, rl, col); fbox(m, F, 0, -0.05, 0.0, 0.02, 0.05, 0.025, dark);
  fbox(m, F, 0, 0.04, bz, 0.012, 0.012, bl, dark); fbox(m, F, 0, 0.068, -rl + 0.04, 0.007, 0.004, rl * 0.8, FEEDCOL[d.feed]);
  if (!hand) fbox(m, F, 0, 0.015, 0.17, 0.02, 0.04, 0.11, col);
  const cyc = g && g.cycle > 0 ? Math.sin(g.cycle / d.cycleS * Math.PI) : 0, rel = g && g.reload ? 1 : 0;
  if (d.feed === 'box' && !hand && !(rel && g.reload.phase === 'swap' && g.reload.t < 0.9)) fbox(m, F, 0, -0.07 - d.cap * 0.001, -0.14, 0.018, 0.045 + d.cap * 0.0012, 0.026, dark);
  if (d.feed === 'belt') { fbox(m, F, -0.07, -0.04, -0.12, 0.04, 0.05, 0.07, [0.25, 0.3, 0.15, 0]); if (!g || g.rounds > 0) for (let i = 0; i < 4; i++) fbox(m, F, -0.03, 0.0 - i * 0.01, -0.1 - i * 0.01, 0.01, 0.006, 0.012, [0.8, 0.6, 0.2, 0]);
    if (g && g.cover) fbox(m, F, 0, 0.12, -0.08, 0.03, 0.05, 0.005, FEEDCOL.belt); }
  if (d.feed === 'tube') { fbox(m, F, 0, 0.005, bz + 0.05, 0.014, 0.014, bl * 0.8, dark); fbox(m, F, 0, 0.0, -0.32 + cyc * 0.09, 0.024, 0.024, 0.07, [0.3, 0.2, 0.12, 0]); }
  if (d.feed === 'cylinder') fbox(m, F, 0, 0.035, -0.05, 0.033, 0.033, 0.04, [c[0] * 1.1, c[1] * 1.1, c[2] * 1.1, 0]);
  if (d.feed === 'internal') fbox(m, F, 0.045, 0.045, -0.02 + cyc * 0.08, 0.025, 0.008, 0.008, [0.7, 0.7, 0.7, 0]);
}
function drawEnemy(e) {
  let F = yawFrame(e.pos, e.yaw, 1); if (e.dead) { F = tip(F, Math.min(1, e.deadT / 0.4) * 1.5); F.o = [e.pos[0], e.pos[1] - Math.max(0, e.deadT - 5) * 0.3, e.pos[2]]; }
  const hs = Math.hypot(e.vel[0], e.vel[2]), sw = Math.sin(e.phase) * 0.6 * Math.min(1, hs / 3);
  const j = e.flash > 0 ? [1, 1, 1, 1] : [...JACKET[e.arch], 0], pants = [0.12, 0.12, 0.15, 0], skin = [...e.skin, 0];
  limb(dyn, F, -0.12, 0.95, 0, 0.95, 0.09, sw, pants); limb(dyn, F, 0.12, 0.95, 0, 0.95, 0.09, -sw, pants);
  fbox(dyn, F, 0, 1.2, 0, 0.25, 0.27, 0.15, j); fbox(dyn, F, -0.3, 1.33, 0, 0.06, 0.05, 0.08, [1, 0.2, 0.15, 1]);
  if (e.a.plate) fbox(dyn, F, 0, 1.22, -0.16, 0.21, 0.21, 0.03, [0.35, 0.37, 0.3, 0]);
  fbox(dyn, F, 0, 1.63, 0, 0.13, 0.15, 0.13, skin); fbox(dyn, F, 0, 1.77, 0.01, 0.14, 0.03, 0.14, [...e.hair, 0]);
  if (!e.dead) {
    limb(dyn, F, 0.29, 1.42, 0, 0.55, 0.06, 1.35, j); limb(dyn, F, -0.29, 1.42, 0, 0.6, 0.06, 1.2, j);
    drawGun(dyn, frame(FP(F, 0.1, 1.36, -0.42), F.X, F.Y, F.Z, 1.25), e.gun.d, e.gun);
  } else { limb(dyn, F, 0.29, 1.42, 0, 0.6, 0.06, -0.3, j); limb(dyn, F, -0.29, 1.42, 0, 0.6, 0.06, 0.3, j); }
}
function render(dt) {
  const W = innerWidth, H = innerHeight, dpr = Math.min(2, devicePixelRatio || 1);
  if (cv.width !== (W * dpr | 0) || cv.height !== (H * dpr | 0)) { cv.width = W * dpr | 0; cv.height = H * dpr | 0; hud.width = W * dpr | 0; hud.height = H * dpr | 0; }
  gl.viewport(0, 0, cv.width, cv.height); gl.clearColor(FOG[0], FOG[1], FOG[2], 1); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  if (!P) return;
  const hs = hspeed();
  S.eyeH += ((P.crouch ? 1.0 : 1.6) - S.eyeH) * Math.min(1, dt * 14);
  const tr = P.wallrun && P.wallN ? -(P.wallN[0] * Math.cos(P.yaw) - P.wallN[1] * Math.sin(P.yaw)) * 0.14 : (P.sliding ? 0.05 : 0);
  S.roll += (tr - S.roll) * Math.min(1, dt * 8);
  const tf = S.zoom ? 40 : 90 + Math.min(20, Math.max(0, hs - 6) * 0.9); S.fov += (tf - S.fov) * Math.min(1, dt * 8);
  S.kick *= Math.exp(-dt * 10); S.flash -= dt; S.hitT -= dt; S.dmgFlash = Math.max(0, S.dmgFlash - dt * 1.2);
  if (S.punch) S.punch = Math.max(0, S.punch - dt);
  if (P.onGround && !P.sliding) S.bob += hs * dt * 1.4;
  const B = camBasis(), e = eye();
  const fy = 1 / Math.tan(S.fov * Math.PI / 360), asp = cv.width / cv.height, n = 0.04, f = 600;
  const Pm = [fy / asp, 0, 0, 0, 0, fy, 0, 0, 0, 0, (f + n) / (n - f), -1, 0, 0, 2 * f * n / (n - f), 0];
  const r = B.r, u = B.u, b = scl(B.f, -1);
  const V = [r[0], u[0], b[0], 0, r[1], u[1], b[1], 0, r[2], u[2], b[2], 0, -dot(r, e), -dot(u, e), -dot(b, e), 1];
  const M = new Float32Array(16); for (let i = 0; i < 4; i++) for (let j = 0; j < 4; j++) { let s = 0; for (let k = 0; k < 4; k++) s += Pm[k * 4 + j] * V[i * 4 + k]; M[i * 4 + j] = s; }
  gl.uniformMatrix4fv(uVP, false, M); gl.uniform3fv(uEye, e); gl.uniform3fv(uFog, FOG);
  dyn.reset();
  for (const en of S.enemies) drawEnemy(en);
  for (const p of S.picks) {
    if (p.mag) { dyn.aabb([p.pos[0] - 0.05, p.pos[1], p.pos[2] - 0.03, p.pos[0] + 0.05, p.pos[1] + 0.18, p.pos[2] + 0.03], FEEDCOL.box); continue; }
    const F = yawFrame(add(p.pos, [0, p.air ? 0 : 0.25 + Math.sin(S.t * 3 + p.spin) * 0.05, 0]), p.spin, 1.6);
    drawGun(dyn, p.armed ? tip(F, p.spin) : F, p.g.d, p.g);
    if (!p.air) { const fc = R.loaded(p.g) > 0 ? FEEDCOL[p.g.d.feed] : [0.4, 0.4, 0.45, 1]; dyn.aabb([p.pos[0] - 0.02, p.pos[1], p.pos[2] - 0.02, p.pos[0] + 0.02, p.pos[1] + 2.4, p.pos[2] + 0.02], fc); }
  }
  for (const t of S.tracers) seg(dyn, t.a, t.b, 0.012, t.col);
  for (const s of S.sparks) dyn.aabb([s.p[0] - 0.04, s.p[1] - 0.04, s.p[2] - 0.04, s.p[0] + 0.04, s.p[1] + 0.04, s.p[2] + 0.04], [1, 0.7, 0.3, 1]);
  // own body: legs and torso, seen looking down
  const BF = yawFrame(P.pos, P.yaw, 1), jk = [0.1, 0.4, 0.43, 0], pn = [0.15, 0.14, 0.18, 0];
  let la = Math.sin(S.bob * 2) * 0.7 * Math.min(1, hs / 5), ra = -la;
  if (P.sliding) { la = 1.35; ra = 1.1; } else if (!P.onGround) { la = 0.7; ra = -0.3; }
  const hip = P.crouch ? 0.6 : 0.95; limb(dyn, BF, -0.13, hip, 0.12, hip, 0.09, la, pn); limb(dyn, BF, 0.13, hip, 0.12, hip, 0.09, ra, pn);
  if (!P.sliding) fbox(dyn, BF, 0, hip + 0.25, 0.22, 0.24, 0.25, 0.12, jk);
  stat.draw(); dyn.draw();
  // viewmodel
  gl.clear(gl.DEPTH_BUFFER_BIT); vm.reset();
  const CF = frame(e, B.r, B.u, b, 1), bobx = Math.sin(S.bob) * 0.018 * Math.min(1, hs / 4), boby = -Math.abs(Math.cos(S.bob)) * 0.02 * Math.min(1, hs / 4);
  const g = S.gun, rel = g && g.reload ? 1 : 0, sleeve = [0.1, 0.4, 0.43, 0], skin = [0.85, 0.66, 0.5, 0], cuff = [1, 0.48, 0.18, 1];
  if (g) {
    const gx = (S.zoom ? 0 : 0.2) + bobx, gy = (S.zoom ? -0.1 : -0.21) + boby - rel * 0.08, gz = -0.45 + S.kick * 0.08;
    let GF = frame(FP(CF, gx, gy, gz), B.r, B.u, b, 1); GF = tip(GF, -S.kick * 0.25 - rel * 0.5 + (P.sliding ? 0.1 : 0));
    drawGun(vm, GF, g.d, g);
    const grip = FP(GF, 0, -0.06, 0.01), fore = FP(GF, 0, -0.02, g.d.cls === 'Pistol' || g.d.cls === 'Revolver' ? 0.0 : -0.3);
    seg(vm, FP(CF, 0.34, -0.5, -0.15), grip, 0.035, sleeve); vm.box(grip, scl(B.r, 0.03), scl(B.u, 0.035), scl(b, 0.035), skin);
    const lh = rel && g.d.feed === 'box' ? FP(GF, 0, -0.14, -0.14) : fore;
    seg(vm, FP(CF, -0.3, -0.5, -0.2), lh, 0.035, sleeve); vm.box(lh, scl(B.r, 0.03), scl(B.u, 0.03), scl(b, 0.035), skin);
    vm.box(FP(CF, 0.33, -0.47, -0.17), scl(B.r, 0.04), scl(B.u, 0.04), scl(b, 0.01), cuff);
  } else {
    const p = S.punch ? Math.sin(S.punch / 0.25 * Math.PI) : 0;
    for (const s of [-1, 1]) { const fist = FP(CF, s * 0.17 + bobx, -0.2 + boby, -0.35 - (s > 0 ? p * 0.25 : 0)); seg(vm, FP(CF, s * 0.32, -0.5, -0.1), fist, 0.035, sleeve); vm.box(fist, scl(B.r, 0.04), scl(B.u, 0.04), scl(b, 0.045), skin); }
  }
  vm.draw();
}
function drawHud(dt) {
  const W = hud.width, H = hud.height, k = W / innerWidth; hx.setTransform(k, 0, 0, k, 0, 0); hx.clearRect(0, 0, innerWidth, innerHeight);
  if (!P || S.mode === 'title') return;
  const w = innerWidth, h = innerHeight, cx = w / 2, cy = h / 2, g = S.gun, hs = hspeed();
  for (const arr of [S.tracers, S.sparks, S.toasts, S.feed]) for (let i = arr.length - 1; i >= 0; i--) { arr[i].life -= dt; if (arr[i].v) { arr[i].v[1] -= 15 * dt; arr[i].p = add(arr[i].p, scl(arr[i].v, dt)); } if (arr[i].life <= 0) arr.splice(i, 1); }
  if (S.dmgFlash > 0) { const gr = hx.createRadialGradient(cx, cy, h * 0.2, cx, cy, h * 0.8); gr.addColorStop(0, 'rgba(255,0,0,0)'); gr.addColorStop(1, `rgba(255,30,30,${S.dmgFlash * 0.6})`); hx.fillStyle = gr; hx.fillRect(0, 0, w, h); }
  hx.strokeStyle = S.hitT > 0 ? '#fff' : 'rgba(255,230,200,.85)'; hx.lineWidth = 2; const gap = 6 + (g ? g.d.spread * 400 : 4) + hs * 0.3;
  hx.beginPath(); hx.moveTo(cx - gap - 8, cy); hx.lineTo(cx - gap, cy); hx.moveTo(cx + gap, cy); hx.lineTo(cx + gap + 8, cy); hx.moveTo(cx, cy + gap); hx.lineTo(cx, cy + gap + 8); hx.stroke();
  if (S.hitT > 0) { hx.beginPath(); for (const [a, b2] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) { hx.moveTo(cx + a * 5, cy + b2 * 5); hx.lineTo(cx + a * 11, cy + b2 * 11); } hx.stroke(); }
  hx.font = '600 14px ui-monospace,monospace'; hx.textAlign = 'center';
  const t = target(); if (t && S.mode === 'play') { hx.fillStyle = '#fff'; const ld = R.loaded(t.g); hx.fillText(`[E] take ${t.g.d.name} (${ld})   [G] strip feed${t.g.spare ? ' + spares' : ''}`, cx, cy + 46); }
  hx.fillStyle = '#7ff'; hx.font = '700 16px ui-monospace,monospace'; const left = S.enemies.filter((e) => !e.dead).length;
  hx.fillText(`WAVE ${S.wave}/${WAVES.length} · ${left} hostile · score ${Math.round(S.score)}`, cx, 28);
  if (S.chain > 1) { hx.fillStyle = '#ffb060'; hx.font = '800 26px ui-monospace,monospace'; hx.fillText(`CHAIN x${S.chain}`, cx, 60); hx.fillRect(cx - 50, 66, 100 * S.chainT / 3, 4); }
  hx.font = '600 15px ui-monospace,monospace'; S.toasts.forEach((o, i) => { hx.fillStyle = o.c; hx.globalAlpha = Math.min(1, o.life); hx.fillText(o.t, cx, h * 0.3 + i * 22); }); hx.globalAlpha = 1;
  // speed / tempo
  hx.fillStyle = 'rgba(0,0,0,.4)'; hx.fillRect(cx - 120, h - 46, 240, 10); hx.fillStyle = hs > 8 ? '#ffb060' : '#7ff'; hx.fillRect(cx - 120, h - 46, 240 * Math.min(1, hs / 28), 10);
  hx.fillStyle = '#fff'; hx.fillText(`${hs.toFixed(1)} m/s · tempo x${tempo().toFixed(2)}${P.wallrun ? ' · WALLRUN' : P.sliding ? ' · SLIDE' : ''}`, cx, h - 54);
  hx.textAlign = 'left'; hx.fillStyle = 'rgba(0,0,0,.45)'; hx.fillRect(24, h - 50, 220, 16); hx.fillStyle = S.hp > 35 ? '#e8e0d0' : '#f55'; hx.fillRect(24, h - 50, 2.2 * S.hp, 16);
  hx.fillStyle = '#fff'; hx.fillText(`HP ${Math.ceil(S.hp)}`, 24, h - 58);
  S.feed.forEach((o, i) => { hx.globalAlpha = Math.min(1, o.life); hx.fillStyle = '#ffd9a0'; hx.fillText(o.t, 24, 30 + i * 20); }); hx.globalAlpha = 1;
  hx.textAlign = 'right'; const X = w - 24;
  if (!g) { hx.fillStyle = '#f88'; hx.font = '700 18px ui-monospace,monospace'; hx.fillText('UNARMED — click to punch, grab a gun', X, h - 40); return; }
  const d = g.d; let line = '';
  if (d.feed === 'box') line = `${g.rounds}+${g.chamber ? 1 : 0} MAG ${d.family}`;
  else if (d.feed === 'belt') line = g.cover ? 'FEED COVER OPEN' : `BELT ${g.rounds}`;
  else if (d.feed === 'tube') line = `TUBE ${g.rounds}/${d.cap}${g.cycle > 0 ? ' · PUMP' : ''}`;
  else if (d.feed === 'cylinder') line = `CYL ${g.rounds} live · ${g.spent} spent`;
  else line = `INTERNAL ${g.rounds}/${d.cap}${g.cycle > 0 ? ' · BOLT' : ''}`;
  if (g.reload) line += ' · ' + (g.reload.phase === 'swap' ? (g.reload.emergency ? 'EMERGENCY SWAP' : 'SWAP') : g.reload.phase.toUpperCase());
  hx.font = '800 20px ui-monospace,monospace'; hx.fillStyle = '#fff'; hx.fillText(`${d.name} · ${d.modes[g.mode].toUpperCase()}`, X, h - 82);
  hx.font = '700 16px ui-monospace,monospace'; hx.fillStyle = 'rgb(' + FEEDCOL[d.feed].slice(0, 3).map((v) => v * 255 | 0).join(',') + ')'; hx.fillText(line, X, h - 60);
  const spare = d.family ? (S.pouch.mags[d.family] || []).map((n) => `[${n}]`).join('') || 'no spare feeds' : `${S.pouch.loose[d.cart] || 0} loose ${d.cart}`;
  hx.fillStyle = '#ccc'; hx.font = '600 13px ui-monospace,monospace'; hx.fillText(`${spare} · ${d.mass} kg · ${d.mv.toFixed(0)} m/s`, X, h - 40);
  const n = R.loaded(g), cap = d.cap + (d.feed === 'box' ? 1 : 0), pw = Math.min(6, 220 / cap);
  for (let i = 0; i < cap; i++) { hx.fillStyle = i < n ? '#ffd080' : 'rgba(255,255,255,.15)'; hx.fillRect(X - (i + 1) * pw, h - 30, pw - 1, 10); }
}
// ---------- overlay & input
function showOverlay(title, body, cta) { ov.style.display = 'flex'; ov.innerHTML = `<h1>${title}</h1><p>${body}</p><p class="cta">${cta}</p><p><a href="../index.html">← lobby</a></p>`; }
function title() {
  showOverlay('RELAY', 'Parkour gunplay where your ammo is in their hands.<br>Every fallen hostile drops the gun they carried — with whatever was left in it. Steal it, strip it, throw it.<br><br>' +
    '<span class="k">WASD</span> move · <span class="k">mouse</span> look · <span class="k">Space</span> jump / walljump / double jump · <span class="k">Shift/C</span> slide · <span class="k">LMB</span> fire · <span class="k">RMB</span> scope (DMR/bolt)<br>' +
    '<span class="k">E</span> take (works mid-air = RELAY) · <span class="k">G</span> strip feed · <span class="k">Q</span> throw gun · <span class="k">F</span> melee · <span class="k">R</span> reload · <span class="k">B</span> fire mode · <span class="k">Esc</span> pause', 'Click to run');
}
function lock() { try { audio(); } catch (err) { AC = null; } if (cv.requestPointerLock) cv.requestPointerLock(); }
ov.addEventListener('click', (ev) => { if (ev.target.tagName === 'A') return; if (S.mode === 'title' || S.mode === 'end') newGame(); S.mode = 'play'; ov.style.display = 'none'; lock(); });
document.addEventListener('pointerlockchange', () => { if (!document.pointerLockElement && S.mode === 'play') { S.mode = 'paused'; S.mouse = false; showOverlay('PAUSED', `wave ${S.wave}/${WAVES.length} · score ${Math.round(S.score)}`, 'Click to resume'); } });
document.addEventListener('mousemove', (e) => { if (S.mode !== 'play' || !P) return; const s = 0.0022 * (S.zoom ? 0.45 : 1); P.yaw -= e.movementX * s; P.pitch = clamp(P.pitch - e.movementY * s, -1.55, 1.55); });
document.addEventListener('mousedown', (e) => { if (S.mode !== 'play') return; if (e.button === 0) { S.mouse = true; S.trigBuf = 0.15; } if (e.button === 2) S.rmb = true; });
document.addEventListener('mouseup', (e) => { if (e.button === 0) S.mouse = false; if (e.button === 2) S.rmb = false; });
document.addEventListener('contextmenu', (e) => e.preventDefault());
document.addEventListener('keydown', (e) => {
  if (S.mode === 'end' && e.code === 'Enter') { newGame(); ov.style.display = 'none'; lock(); return; }
  if (S.mode !== 'play') return; keys[e.code] = true; if (e.repeat) return;
  if (e.code === 'Space') { S.jumpBuf = 0.15; e.preventDefault(); }
  else if (e.code === 'KeyR' && S.gun) { if (!R.startReload(S.gun, S.pouch)) toast(S.gun.d.family ? 'no spare ' + S.gun.d.family + ' feed — strip one [G]' : 'no loose ' + S.gun.d.cart, '#f88'); }
  else if (e.code === 'KeyE') take(); else if (e.code === 'KeyG') stripTarget(); else if (e.code === 'KeyQ') throwGun(); else if (e.code === 'KeyF') melee();
  else if (e.code === 'KeyB' && S.gun) { S.gun.mode = (S.gun.mode + 1) % S.gun.d.modes.length; sfx.click(); }
});
document.addEventListener('keyup', (e) => { keys[e.code] = false; });
addEventListener('blur', () => { for (const k in keys) keys[k] = false; });
let last = performance.now(), acc = 0;
function loop(now) {
  requestAnimationFrame(loop); const dt = Math.min(0.1, (now - last) / 1000); last = now;
  if (S.mode === 'play') { acc += dt; while (acc >= STEP && S.mode === 'play') { step(STEP); acc -= STEP; } } else acc = 0;
  render(S.mode === 'play' ? dt : 0); drawHud(S.mode === 'play' ? dt : 0);
}
buildWorld(); title(); requestAnimationFrame(loop);
window.__relay = { get S() { return S; }, get P() { return P; }, newGame };
})();
