// NIGHT SHIFT — input, loop, HUD, first-person body and synthesized sound.
(function () {
'use strict';
const N = window.NIGHT, canvas = document.getElementById('c');
const R = NightRender.makeRenderer(canvas), ctx = R.ctx;
const $ = (id) => document.getElementById(id);
let W = N.makeWorld((Math.random() * 4e9) >>> 0), mode = 'title', last = performance.now();
const keys = new Set(), edge = { crouch: 0, fire: 0, throw: 0, use: 0, reload: 0 };
let dmx = 0, dmy = 0;
function resize() { canvas.width = Math.min(1920, innerWidth); canvas.height = Math.round(canvas.width * 9 / 16); canvas.style.height = (innerWidth * 9 / 16) + 'px'; canvas.style.marginTop = Math.max(0, (innerHeight - innerWidth * 9 / 16) / 2) + 'px'; }
addEventListener('resize', resize); resize();

// ---------- input ----------
const locked = () => document.pointerLockElement === canvas;
addEventListener('keydown', (e) => {
  if (mode === 'end' && e.code === 'KeyR') { restart(); return; }
  if (!locked()) return;
  if (!e.repeat) { if (e.code === 'KeyC') edge.crouch = 1; if (e.code === 'KeyE') edge.use = 1; if (e.code === 'KeyR') edge.reload = 1; if (e.code === 'KeyG') edge.throw = 1; }
  keys.add(e.code); e.preventDefault();
});
addEventListener('keyup', (e) => keys.delete(e.code));
addEventListener('mousemove', (e) => { if (locked()) { dmx += e.movementX * 0.0024; dmy += e.movementY * 0.0024; } });
canvas.addEventListener('mousedown', (e) => { if (!locked()) { if (mode === 'play') lock(); return; } if (e.button === 0) edge.fire = 1; if (e.button === 2) edge.throw = 1; });
addEventListener('contextmenu', (e) => e.preventDefault());
function lock() { audio(); canvas.requestPointerLock(); }
document.addEventListener('pointerlockchange', () => {
  if (locked()) { mode = 'play'; show(null); last = performance.now(); }
  else if (mode === 'play') { mode = 'paused'; keys.clear(); show('pause'); }
});
function show(id) { for (const o of ['title', 'pause', 'end']) $(o).classList.toggle('hidden', o !== id); }
$('start').onclick = () => { mode = 'play'; lock(); };
$('resume').onclick = () => { mode = 'play'; lock(); };
$('restart1').onclick = restart; $('restart2').onclick = restart;
function restart() { W = N.makeWorld((Math.random() * 4e9) >>> 0); mode = 'play'; lock(); }

// ---------- sound: Web Audio, every voice through the game's hearing rule ----------
let AC = null, master = null, noiseBuf = null;
function audio() {
  if (AC) return;
  AC = new (window.AudioContext || window.webkitAudioContext)();
  master = AC.createGain(); master.gain.value = 0.8; master.connect(AC.destination);
  noiseBuf = AC.createBuffer(1, AC.sampleRate, AC.sampleRate);
  const d = noiseBuf.getChannelData(0); for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
  const hum = AC.createBufferSource(); hum.buffer = noiseBuf; hum.loop = true;
  const lp = AC.createBiquadFilter(); lp.type = 'lowpass'; lp.frequency.value = 140;
  const hg = AC.createGain(); hg.gain.value = 0.05; hum.connect(lp).connect(hg).connect(master); hum.start();
}
function out(gain, pan) {
  const g = AC.createGain(); g.gain.value = gain;
  const p = AC.createStereoPanner ? AC.createStereoPanner() : null;
  if (p) { p.pan.value = Math.max(-1, Math.min(1, pan || 0)); g.connect(p).connect(master); } else g.connect(master);
  return g;
}
function burst(gain, pan, type, freq, dur, q) {
  const t = AC.currentTime, s = AC.createBufferSource(); s.buffer = noiseBuf;
  const f = AC.createBiquadFilter(); f.type = type; f.frequency.value = freq; f.Q.value = q || 0.8;
  const e = AC.createGain(); e.gain.setValueAtTime(1, t); e.gain.exponentialRampToValueAtTime(0.001, t + dur);
  s.connect(f).connect(e).connect(out(gain, pan)); s.start(t, Math.random() * 0.5); s.stop(t + dur + 0.05);
}
function tone(gain, pan, freq, dur, type, to) {
  const t = AC.currentTime, o = AC.createOscillator(); o.type = type || 'sine'; o.frequency.setValueAtTime(freq, t);
  if (to) o.frequency.exponentialRampToValueAtTime(to, t + dur);
  const e = AC.createGain(); e.gain.setValueAtTime(1, t); e.gain.exponentialRampToValueAtTime(0.001, t + dur);
  o.connect(e).connect(out(gain, pan)); o.start(t); o.stop(t + dur + 0.05);
}
function spatial(x, y, db) { // the player's ear obeys the same level() as the guards'
  const p = W.player, rx = N.received(W, db, x, y, p.x, p.y), d = Math.hypot(x - p.x, y - p.y) || 1;
  const right = (-(x - p.x) * Math.sin(p.a) + (y - p.y) * Math.cos(p.a)) / d;
  return { g: Math.max(0, Math.min(1, (rx - 22) / 70)) ** 1.6, pan: right };
}
function sounds() {
  if (!AC) { W.events.length = 0; return; }
  for (const e of W.events) {
    switch (e.t) {
      case 'pstep': burst(0.06 + Math.max(0, e.db - 40) * 0.012, 0, 'lowpass', 500 + e.db * 8, 0.07); break;
      case 'sound':
        if (e.kind === 'gstep') { const s = spatial(e.x, e.y, e.db); if (s.g > 0.001) burst(s.g * 2.5, s.pan, 'bandpass', 700, 0.08, 1.2); }
        else if (e.kind === 'coin') { const s = spatial(e.x, e.y, e.db); tone(s.g + 0.05, s.pan, 2900, 0.25); setTimeout(() => tone(s.g + 0.04, s.pan, 3700, 0.2), 90); }
        else if (e.kind === 'callout' || e.kind === 'gunfire' || e.kind === 'restore') {}
        break;
      case 'voice': { const s = spatial(e.x, e.y, 70), b = 110 + e.g * 18; if (s.g > 0.002) { tone(s.g * 0.6, s.pan, b, 0.16, 'sawtooth', b * 1.3); setTimeout(() => tone(s.g * 0.6, s.pan, b * 1.2, 0.2, 'sawtooth', b * 0.8), 170); } break; }
      case 'gshot': { const s = spatial(e.x, e.y, N.SHOT_GUARD_DB); burst(0.2 + s.g, s.pan, 'lowpass', 1800, 0.35); burst(0.1 + s.g * 0.5, s.pan, 'highpass', 3000, 0.08); break; }
      case 'pshot': burst(0.35, 0, 'lowpass', 900, 0.14); tone(0.15, 0, 2400, 0.03, 'square'); break;
      case 'dry': tone(0.12, 0, 1800, 0.02, 'square'); break;
      case 'reload': tone(0.1, 0.3, 900, 0.05, 'square'); setTimeout(() => tone(0.12, 0.3, 700, 0.06, 'square'), 900); break;
      case 'glass': { const s = spatial(e.x, e.y, 90); burst(0.2 + s.g, s.pan, 'highpass', 3500, 0.5); tone(0.1, s.pan, 4200, 0.3); break; }
      case 'hit': burst(0.2, 0, 'lowpass', 300, 0.12); break;
      case 'click': tone(0.15, 0, 2200, 0.02, 'square'); break;
      case 'fuse': tone(0.4, 0, 70, 0.4, 'square', 40); break;
      case 'door': tone(0.25, 0, 300, 0.6, 'sawtooth', 120); break;
      case 'ko': burst(0.25, 0, 'lowpass', 220, 0.3); break;
      case 'throw': burst(0.05, 0, 'bandpass', 2000, 0.05); break;
      case 'slide': burst(0.15, 0, 'bandpass', 900, 0.5); break;
      case 'pickup': tone(0.1, 0, 880, 0.08); setTimeout(() => tone(0.1, 0, 1320, 0.1), 70); break;
      case 'hurt': burst(0.5, 0, 'lowpass', 180, 0.25); break;
      case 'spotted': tone(0.25, 0, 220, 0.6, 'sawtooth'); tone(0.2, 0, 233, 0.6, 'sawtooth'); break;
      case 'win': [523, 659, 784, 1047].forEach((f, i) => setTimeout(() => tone(0.2, 0, f, 0.4, 'triangle'), i * 140)); break;
      case 'lose': tone(0.3, 0, 200, 1.4, 'sawtooth', 50); break;
    }
  }
  W.events.length = 0;
}

// ---------- first-person body ----------
function viewmodel(p, br, w, h) {
  const s = h / 540, k = Math.min(1, p.speed / 3);
  const shade = (r, g, b, m) => `rgb(${Math.min(255, r * br * (m || 1)) | 0},${Math.min(255, g * br * (m || 1)) | 0},${Math.min(255, b * br * (m || 1)) | 0})`;
  // legs and boots when you look down
  if (p.pitch < -0.2) {
    const v = Math.min(1, (-p.pitch - 0.2) / 0.6), lh = h * 0.55 * v;
    for (const side of [-1, 1]) {
      const st = Math.sin(p.phase + (side > 0 ? Math.PI : 0)) * k, fx = w / 2 + side * (70 + p.ch * 50) * s, fy = h - lh + st * 50 * s * v + p.ch * 40 * s;
      ctx.fillStyle = shade(36, 40, 48);
      ctx.beginPath(); ctx.moveTo(fx - 34 * s, fy); ctx.lineTo(fx + 34 * s, fy); ctx.lineTo(fx + side * 40 * s + 70 * s, h + 10); ctx.lineTo(fx + side * 40 * s - 70 * s, h + 10); ctx.fill();
      if (p.ch > 0.5) { ctx.fillStyle = shade(30, 34, 40); ctx.beginPath(); ctx.ellipse(fx + side * 30 * s, h - lh * 0.35, 58 * s, 40 * s, 0, 0, 7); ctx.fill(); }
      ctx.fillStyle = shade(20, 18, 16); ctx.beginPath(); ctx.ellipse(fx, fy - 6 * s, 40 * s, 26 * s, 0, 0, 7); ctx.fill();
    }
  }
  const sway = Math.sin(p.phase) * 14 * s * k, lift = Math.abs(Math.cos(p.phase)) * 12 * s * k;
  const rl = p.reloadT > 0 ? Math.sin(Math.min(1, (1.4 - p.reloadT) / 1.4) * Math.PI) : 0;
  ctx.save();
  ctx.translate(w * 0.64 + sway, h * 0.8 + lift - p.recoil * 26 * s + rl * 160 * s + p.ch * 14 * s - Math.min(0, p.pitch) * 30 * s);
  ctx.rotate(-p.recoil * 0.22 + rl * 0.6);
  ctx.fillStyle = shade(30, 33, 40); // sleeve
  ctx.beginPath(); ctx.moveTo(60 * s, 20 * s); ctx.lineTo(150 * s, 10 * s); ctx.lineTo(330 * s, 300 * s); ctx.lineTo(170 * s, 320 * s); ctx.fill();
  ctx.fillStyle = shade(22, 22, 24); ctx.beginPath(); ctx.ellipse(95 * s, 10 * s, 58 * s, 46 * s, -0.4, 0, 7); ctx.fill(); // glove
  ctx.fillStyle = shade(38, 40, 44); ctx.fillRect(20 * s, -88 * s, 150 * s, 44 * s); // slide
  ctx.fillStyle = shade(58, 60, 66); ctx.fillRect(20 * s, -88 * s, 150 * s, 8 * s);
  ctx.fillStyle = shade(26, 26, 28); ctx.fillRect(-190 * s, -82 * s, 214 * s, 32 * s); // suppressor
  ctx.fillStyle = shade(40, 40, 44); for (let i = 0; i < 5; i++) ctx.fillRect((-180 + i * 40) * s, -82 * s, 4 * s, 32 * s);
  ctx.fillStyle = shade(32, 30, 28); ctx.beginPath(); ctx.moveTo(110 * s, -46 * s); ctx.lineTo(165 * s, -46 * s); ctx.lineTo(150 * s, 40 * s); ctx.lineTo(100 * s, 40 * s); ctx.fill(); // grip
  ctx.fillStyle = 'rgb(240,190,90)'; ctx.fillRect(150 * s, -96 * s, 8 * s, 8 * s); // tritium sight
  ctx.fillStyle = shade(24, 24, 26); ctx.beginPath(); ctx.ellipse(40 * s, -20 * s, 52 * s, 34 * s, 0.3, 0, 7); ctx.fill(); // support hand
  if (p.recoil > 0.75) { const g = ctx.createRadialGradient(-200 * s, -66 * s, 0, -200 * s, -66 * s, 40 * s); g.addColorStop(0, 'rgba(255,220,150,.6)'); g.addColorStop(1, 'rgba(255,160,60,0)'); ctx.fillStyle = g; ctx.fillRect(-250 * s, -116 * s, 100 * s, 100 * s); }
  ctx.restore();
  if (p.throwT > 0) { ctx.fillStyle = shade(24, 24, 26); ctx.beginPath(); ctx.ellipse(w * 0.3, h * 0.72 + p.throwT * 200 * s, 50 * s, 38 * s, 0, 0, 7); ctx.fill(); }
}

// ---------- HUD ----------
function hud(tags, scale) {
  const w = canvas.width, h = canvas.height, p = W.player, ro = N.playerReadout(W), s = h / 540;
  for (const t of tags) {
    const g = t.g, sz = Math.max(10, 26 * scale / Math.max(1, t.d * 0.5)), x = t.x * scale, y = t.y * scale;
    if (g.state === 'hunt') { ctx.fillStyle = '#ff4030'; ctx.font = `bold ${sz * 1.4}px monospace`; ctx.fillText('!', x - sz * 0.2, y); }
    else if (g.aware > 0.1 || g.state === 'suspicious' || g.state === 'investigate' || g.state === 'search') {
      ctx.fillStyle = `rgba(240,200,80,${0.4 + g.aware * 0.6})`; ctx.font = `bold ${sz}px monospace`; ctx.fillText('?', x - sz * 0.25, y);
      ctx.fillRect(x - 15 * s, y + 4 * s, 30 * s * Math.min(1, g.aware), 3 * s);
    }
    if (g.barkT > 0 && t.d < 18) { ctx.fillStyle = 'rgba(230,225,210,.9)'; ctx.font = `${13 * s}px monospace`; ctx.fillText('\u201c' + g.bark + '\u201d', x - 60 * s, y - sz); }
  }
  ctx.fillStyle = 'rgba(240,220,170,.8)'; ctx.fillRect(w / 2 - 1.5 * s, h / 2 - 1.5 * s, 3 * s, 3 * s);
  // light gem
  const gem = Math.min(1, Math.sqrt(ro.L / 0.03));
  const gx = 60 * s, gy = h - 60 * s, gr = ctx.createRadialGradient(gx, gy, 2, gx, gy, 30 * s);
  gr.addColorStop(0, `rgb(${40 + gem * 215 | 0},${40 + gem * 170 | 0},${50 + gem * 70 | 0})`); gr.addColorStop(1, 'rgba(10,12,20,.9)');
  ctx.fillStyle = gr; ctx.beginPath(); ctx.arc(gx, gy, 30 * s, 0, 7); ctx.fill(); ctx.strokeStyle = '#6a6450'; ctx.stroke();
  ctx.font = `${14 * s}px monospace`; ctx.fillStyle = '#d8d2c0';
  ctx.fillText(`SEEN FROM ${ro.seenAt < 0.95 ? '<1' : ro.seenAt.toFixed(1)} m${p.crouch ? '  · crouched' : ''}`, 100 * s, h - 66 * s);
  ctx.fillText(ro.heardAt > 0 ? `STEPS ${ro.db.toFixed(0)} dB · HEARD TO ${ro.heardAt.toFixed(1)} m` : 'STEPS silent', 100 * s, h - 46 * s);
  ctx.fillStyle = '#802020'; ctx.fillRect(100 * s, h - 34 * s, 160 * s, 6 * s); ctx.fillStyle = '#e05040'; ctx.fillRect(100 * s, h - 34 * s, 1.6 * s * p.hp, 6 * s);
  ctx.textAlign = 'right'; ctx.fillStyle = '#d8d2c0';
  ctx.fillText(`${p.reloadT > 0 ? 'RELOADING' : p.ammo + ' | ' + p.reserve}  9x19 SUPPRESSED`, w - 24 * s, h - 66 * s);
  ctx.fillText(`COINS ${p.coins}   CASH ${W.stats.cash}/${N.CASH.length}`, w - 24 * s, h - 46 * s);
  ctx.fillText(`${p.key ? '[KEYCARD]' : ''} ${p.ledger ? '[LEDGER]' : ''}`, w - 24 * s, h - 26 * s);
  ctx.textAlign = 'center';
  const goal = !p.key ? 'Lift the keycard from supervisor Okafor (hall patrol)' : !p.ledger ? 'Open the vault (north-east) and take the ledger' : 'Get back to the van (south-west)';
  ctx.fillStyle = 'rgba(240,200,112,.85)'; ctx.fillText(goal, w / 2, 28 * s);
  const it = N.interactables(W);
  if (it) { ctx.fillStyle = '#f0e8d0'; ctx.font = `${16 * s}px monospace`; ctx.fillText(N.describe(W, it), w / 2, h * 0.64); }
  if (W.msgT > 0) { ctx.fillStyle = `rgba(240,232,208,${Math.min(1, W.msgT)})`; ctx.font = `${15 * s}px monospace`; ctx.fillText(W.msg, w / 2, h * 0.7); }
  if (!W.fuse.on) { ctx.fillStyle = '#80a0ff'; ctx.fillText('MAIN FUSE OUT', w / 2, 50 * s); }
  ctx.textAlign = 'left';
  if (p.hurtT > 0) { ctx.fillStyle = `rgba(160,0,0,${p.hurtT * 0.6})`; ctx.fillRect(0, 0, w, h); }
}

function endScreen() {
  const st = W.stats, won = W.state === 'won', ghost = won && st.spotted === 0 && st.kos === 0 && st.kills === 0;
  $('endT').textContent = won ? (ghost ? 'GHOST — CLEAN HEIST' : 'HEIST COMPLETE') : 'CAUGHT';
  $('endS').textContent = `Time ${W.time.toFixed(0)} s · cash ${st.cash}/${N.CASH.length} · spotted ${st.spotted} · choked out ${st.kos} · killed ${st.kills} · shots ${st.shots} · coins thrown ${st.coins}` + (won ? '' : ' — Gunfight guards hear through doorways; keep to the dark.');
  mode = 'end'; show('end'); if (locked()) document.exitPointerLock();
}

function frame(now) {
  const dt = Math.min(0.05, (now - last) / 1000); last = now;
  if (mode === 'play' && locked()) {
    const inp = { fwd: keys.has('KeyW'), back: keys.has('KeyS'), left: keys.has('KeyA'), right: keys.has('KeyD'), sprint: keys.has('ShiftLeft') || keys.has('ShiftRight'),
      crouch: edge.crouch, fire: edge.fire, throw: edge.throw, use: edge.use, reload: edge.reload, dmx, dmy };
    for (const k in edge) edge[k] = 0; dmx = dmy = 0;
    N.step(W, inp, dt);
    if (W.state !== 'play') { sounds(); endScreen(); }
  } else if (W.lightDirty) N.bakeLight(W);
  const r = R.draw(W, now);
  const br = Math.min(1.25, 0.28 + Math.sqrt(N.lightOn(W, W.player.x, W.player.y) / 0.03) * 0.7);
  viewmodel(W.player, br, canvas.width, canvas.height);
  hud(r.tags, r.scale);
  sounds();
  requestAnimationFrame(frame);
}
show('title'); requestAnimationFrame(frame);
})();
