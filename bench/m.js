// For rounds called "stub": Firefox's own question, on which a page may hang, is answered here.
if (location.hash.includes('stub')) for (const C of [window.AudioContext, window.webkitAudioContext]) if (C) Object.defineProperty(C.prototype, 'outputLatency', { configurable: true, get: () => 0.04 });
const M = window.M = { ticks: [], raf: [], audio: [], lands: [] };
const now = () => performance.now();
// What each loop of the page took, and with how much sound handed over (ms) it began: the writer's is the one that asks for 0 ms.
M.left = () => M.end === undefined || !M.ctx[0] ? 9999 : Math.round((M.end - M.ctx[0].currentTime) * 1000);
M.spent = {}; M.low = [];
M.spend = (who, t, d, left) => { const s = M.spent[who] ??= { n: 0, ms: 0, low: 0, lowms: 0, worst: 0 }; s.n++; s.ms += d; s.worst = Math.max(s.worst, d); if (left < 250) { s.low++; s.lowms += d; } if (who === '0' && left < 250) M.low.push([t, d, left]); };
const st = window.setTimeout.bind(window);
window.setTimeout = (f, ms, ...a) => st(typeof f !== 'function' ? f : (...b) => { const t = now(), left = M.left(); try { return f(...b); } finally { const d = now() - t; if (d > 12) M.ticks.push([t, d]); M.spend(String(ms), t, d, left); } }, ms, ...a);
const raf = window.requestAnimationFrame.bind(window);
let last = 0, hash = '', url = '';
const small = document.createElement('canvas'); small.width = 88; small.height = 11;
const pen = small.getContext('2d', { willReadFrequently: true });
window.requestAnimationFrame = (f) => raf((t) => {
  const b = now(); if (last && b - last > 34) M.raf.push([last, b - last]); last = b;
  try { return f(t); } finally {
    const d = now() - b; if (d > 25) M.ticks.push([b, d, 'frame']); M.spend('frame', b, d, M.left());
    const c = document.getElementById('game');
    if (c.width) { pen.fillStyle = '#000'; pen.fillRect(0, 0, 88, 11); pen.drawImage(c, 14, 2, 88, 11, 0, 0, 88, 11);
      const p = pen.getImageData(0, 0, 88, 11).data; let h = 0; for (let i = 0; i < p.length; i += 4) h = (h * 31 + (p[i] + p[i+1] + p[i+2] > 260 ? 1 : 0)) | 0;
      if (h !== hash) { hash = h; M.lands.push([now(), h]); } }
  }
});
M.ctx = []; M.holes = []; M.cuts = [];
const Made = window.AudioContext;
window.AudioContext = function (...a) { const c = new Made(...a); M.ctx.push(c); return c; };
window.AudioContext.prototype = Made.prototype;
const fall = AudioParam.prototype.linearRampToValueAtTime;
AudioParam.prototype.linearRampToValueAtTime = function (v, at) { M.cuts.push([now(), v]); return fall.call(this, v, at); };
const born = BaseAudioContext.prototype.createBufferSource;
BaseAudioContext.prototype.createBufferSource = function () { const s = born.call(this), ctx = this, start = s.start;
  s.start = function (when, ...a) { const c = ctx.currentTime, at = Math.max(when ?? 0, c), d = s.buffer?.duration ?? 0; if (M.end !== undefined && Math.abs(at - M.end) > 0.002) M.holes.push([now(), Math.round((at - M.end) * 1000)]); M.end = at + d; if (!M.loud && s.buffer) M.loud = s.buffer.getChannelData(0).some((x) => Math.abs(x) > 1e-4) || s.buffer.getChannelData(1).some((x) => Math.abs(x) > 1e-4); M.audio.push([now(), (when ?? 0) - c, d]); return start.call(s, when, ...a); }; return s; };
const wait = (ms) => new Promise((r) => st(r, ms));
const key = (k) => { const c = document.getElementById('game'); for (const type of ['keydown', 'keyup']) c.dispatchEvent(new KeyboardEvent(type, { key: k, code: k === ' ' ? 'Space' : /[0-9]/.test(k) ? 'Digit' + k : 'Key' + k.toUpperCase(), bubbles: true, cancelable: true })); };
window.key = key;
const send = (x) => fetch(new URL('/r', import.meta.url), { method: 'POST', mode: 'no-cors', body: JSON.stringify(x) });
window.song = async (name, times) => { await runN(name, times, 8000); };
// Loudness: how soon after the key the page's own gain is asked to move.
window.loud = async (name) => { for (const [k, code] of [['-', 'Minus'], ['-', 'Minus'], ['=', 'Equal']]) { const t = now(); const c = document.getElementById('game'); for (const type of ['keydown', 'keyup']) c.dispatchEvent(new KeyboardEvent(type, { key: k, code, bubbles: true, cancelable: true })); await wait(1000); send({ name, key: k, ramps: M.cuts.filter((x) => x[0] >= t).map((x) => [Math.round(x[0] - t), x[1]]) }); } };
window.beat = async (name, secs) => { const n = M.holes.length, a = M.audio.length, t = M.ctx.map((c) => c.currentTime); await wait(secs * 1000); send({ name, holes: M.holes.slice(n).map((x) => x[1]), blocks: M.audio.length - a, state: M.ctx.map((c, i) => [c.state, +(c.currentTime - t[i]).toFixed(2)]), lead: Math.min(...M.audio.slice(a).map((x) => +x[1].toFixed(3))) }); };
window.all = async (tag) => { await runN(tag + ' rested', 10, 20000); await runN(tag + ' quick', 10, 1500); };
window.runN = async (name, times, rest, k = 'n') => {
  for (let i = 0; i < times; i++) {
    const t = now(), n = M.lands.length; key(k);
    const cut = () => M.cuts.find((c) => c[0] >= t && c[1] === 0)?.[0]; while ((M.lands.length === n || (window.cuts && !cut())) && now() - t < 40000) await wait(5); if (window.cuts) await wait(150);
    const l = window.cuts ? (M.lands.slice(n).find((x) => x[0] >= cut())?.[0] ?? cut()) : M.lands[n]?.[0] ?? -1;
    await wait(rest - 100 + 100);
    const e = now(), inn = (a) => a.filter((x) => x[0] >= t && x[0] < e);
    const au = inn(M.audio).map((x) => x[1]);
    const r = { name, i, took: Math.round(l - t), hashes: M.lands.length - n, img: small.toDataURL(),
      frozeWaiting: Math.round(Math.max(0, ...M.raf.filter((x) => x[0] >= t && x[0] < l).map((x) => x[1]))),
      froze: inn(M.raf).map((x) => [Math.round(x[0] - t), Math.round(x[1])]).filter((x) => x[1] > 50),
      ticks: inn(M.ticks).map((x) => [Math.round(x[0] - t), Math.round(x[1]), x[2] ?? '']).filter((x) => x[1] > 25),
      cuts: inn(M.cuts).map((x) => [Math.round(x[0] - t), x[1]]), first: Math.round((inn(M.audio).find((x) => M.cuts.some((c) => c[0] >= t && c[0] <= x[0]))?.[0] ?? t - 1) - t), holes: inn(M.holes).map((x) => [Math.round(x[0] - t), x[1]]), audioN: au.length, audioLate: inn(M.audio).filter((x) => x[1] < -0.001).map((x) => [Math.round(x[0] - t), Math.round(x[1] * 1000)]), audioMin: Math.min(...au), buf: M.audio.at(-1)?.[2], ctx: 0 };
    r.spent = M.spent; M.spent = {}; r.low = inn(M.low).map((x) => [Math.round(x[0] - t), Math.round(x[1]), x[2]]); r.over = Math.round(e - t);
    send(r); console.log(JSON.stringify({ ...r, img: 0 }).slice(0, 300));
  }
  send({ name, done: true });
};
window.toggle = async (name, times, rest) => { for (let i = 0; i < times; i++) { const t = now(); key(' '); await wait(rest); send({ name, i, at: Math.round(t), state: M.ctx?.map((c) => [c.state, c.currentTime]) }); } };
send({ ready: true, gpu: !!navigator.gpu });
if (location.hash === '#noclick') st(() => document.getElementById('play').click(), 2500);

if (location.hash.startsWith('#run=')) (async () => {
  const tag = location.hash.slice(5);
  while (!M.lands.length) await wait(100);
  await wait(9000);
  window.cuts = !tag.startsWith('old'); await runN(tag + ' to breakcore', 1, 20000, '1'); if (tag.endsWith('quick')) { await runN(tag + ' quick', 10, 1500); send({ name: tag, all: true }); return; }
  await runN(tag + ' rested', 10, 20000);
  await runN(tag + ' quick', 10, 1500);
  await loud(tag + ' loudness');
  await beat(tag + ' left alone', 15);
  await toggle(tag + ' pause', 4, 1500);
  for (const [name, k] of [['living', '8'], ['breakcore again', '1'], ['trap', '2']]) { await runN(tag + ' to ' + name, 1, 9000, k); if (name !== 'breakcore again') await runN(tag + ' ' + name, name === 'trap' ? 8 : 5, 1500); }
  send({ name: tag, all: true });
})();
// A page that starts itself again and again: how often it gets going.
if (location.hash.startsWith('#starts=')) (async () => {
  const tag = location.hash.slice(8), n = +(sessionStorage.n ?? 0); sessionStorage.n = n + 1;
  await wait(400); document.getElementById('play').click(); const t = now();
  while (!M.lands.length && now() - t < 60000) await wait(50);
  const first = Math.round(now() - t);
  await wait(7000);
  send({ name: tag, start: n, first, at: M.ctx[0]?.currentTime, blocks: M.audio.length });
  await wait(100); if (n < 40) location.reload();
})();
// On a machine nobody sits at: starts by itself.
if (location.hash.includes('auto')) st(() => document.getElementById('play').click(), 3000);
// One song, listened to from its start.
if (location.hash.startsWith('#listen=')) (async () => {
  const [tag, secs] = location.hash.slice(8).split(','); const bins = {}, writes = {}, old = M.spend;
  M.spend = (who, t, d, left) => { old(who, t, d, left); if (who === '1') { const k = Math.floor((t - t0) / 1000); bins[k] = (bins[k] ?? 0) + d; } if (who === '0' || who === '4') { const k = Math.floor((t - t0) / 1000); writes[k] = (writes[k] ?? 0) + d; } };
  let t0 = now(); await wait(2500); document.getElementById('play').click(); const pressed = now();
  // (From the first block that is not silence: before that the page is still writing.)
  while (!M.loud && now() - pressed < 170000) await wait(20);
  t0 = now(); M.holes.length = 0; M.spent = {};
  await wait(+secs * 1000);
  send({ listen: tag, secs: +secs, first: Math.round(t0 - pressed), loud: !!M.loud, writing: writes, holes: M.holes.filter((h) => h[1] > 0).map((h) => [Math.round(h[0] - t0), h[1]]), making: bins, spent: M.spent, froze: Math.round(M.raf.filter((x) => x[0] >= t0 && x[1] > 50).reduce((a, x) => a + x[1], 0)) });
})();
