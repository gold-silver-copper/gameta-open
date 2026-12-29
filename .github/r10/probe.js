// Measures the page it is put into: the first sound, holes, the work of each second, pictures. #TAG,SECONDS,NEXTS
const now = () => performance.now(), wait = (ms) => new Promise((r) => st(r, ms)), st = window.setTimeout.bind(window);
const send = (x) => fetch('/r', { method: 'POST', body: JSON.stringify(x) });
const [tag, secs, nexts] = decodeURIComponent(location.hash.slice(1)).split(',');
const oops = []; const keep = (k, x) => { if (oops.length < 20) oops.push([k, String(x?.stack ?? x?.message ?? x).slice(0, 300)]); };
for (const k of ['error', 'warn']) { const was = console[k].bind(console); console[k] = (...a) => { keep(k, a.map(String).join(' ')); was(...a); }; }
addEventListener('error', (e) => keep('uncaught', e.error ?? e.message)); addEventListener('unhandledrejection', (e) => keep('rejected', e.reason));
let t0 = null, loud = null, end, holes = [], work = {}, pics = {}, power = {}, landed = [];
const sec = () => Math.floor((now() - t0) / 1000);
window.setTimeout = (f, ms, ...a) => st(typeof f !== 'function' ? f : (...b) => { const t = now(); try { return f(...b); } finally { if (t0 !== null) { const w = work[ms] ??= {}; w[sec()] = (w[sec()] ?? 0) + now() - t; } } }, ms, ...a);
const raf = window.requestAnimationFrame.bind(window);
window.requestAnimationFrame = (f) => raf((t) => { const b = now(); if (t0 !== null) pics[sec()] = (pics[sec()] ?? 0) + 1; try { return f(t); } finally { if (t0 !== null) { const w = work.frame ??= {}; w[sec()] = (w[sec()] ?? 0) + now() - b; } } });
let blocks = 0, state = null;
const born = BaseAudioContext.prototype.createBufferSource;
BaseAudioContext.prototype.createBufferSource = function () { const s = born.call(this), ctx = this, start = s.start; state = ctx;
  s.start = function (when, ...a) { const c = ctx.currentTime, at = Math.max(when ?? 0, c), b = s.buffer; blocks++;
    if (end !== undefined && at - end > 0.002) holes.push([now(), Math.round((at - end) * 1000)]); end = at + (b?.duration ?? 0);
    if (b) { const x = b.getChannelData(0); let p = 0; for (const v of x) p += v * v; p /= x.length; if (loud === null && p > 1e-9) loud = now(); if (loud !== null) { const k = Math.floor((now() - loud) / 1000), q = power[k] ??= [0, 0]; q[0] += p; q[1]++; } }
    return start.call(s, when, ...a); }; return s; };
const key = (k) => { const c = document.getElementById('game'); for (const type of ['keydown', 'keyup']) c.dispatchEvent(new KeyboardEvent(type, { key: k, code: 'Key' + k.toUpperCase(), bubbles: true, cancelable: true })); };
(async () => {
  await new Promise((d) => document.readyState === 'complete' ? d() : addEventListener('load', d)); const load = now();
  while (!document.getElementById('pitch').textContent) await wait(2); const words = now();
  await wait(3000 - (now() - load)); const pressed = now(); document.getElementById('play').click();
  while (loud === null && now() - pressed < 120000 && document.body.dataset.game !== 'failed') await wait(4);
  const w = performance.getEntriesByType('resource').find((x) => x.name.includes('.wasm')), paint = performance.getEntriesByName('first-contentful-paint')[0]?.startTime;
  const out = { tag, load: Math.round(load), words: Math.round(words), paint: Math.round(paint ?? -1), wasm: [Math.round(w?.startTime ?? -1), Math.round(w?.responseEnd ?? -1)], heard: loud === null ? null : Math.round(loud - pressed), game: document.body.dataset.game, why: document.body.dataset.why };
  if (loud !== null && +secs) { t0 = now(); holes = [];
    if (+nexts) for (let i = 0; i < +nexts; i++) { await wait(12000); landed.push(Math.round(now() - t0)); key('n'); }
    await wait(+secs * 1000 - (now() - t0));
    out.holes = holes.map((h) => [Math.round(h[0] - t0), h[1]]); out.work = work; out.pics = pics; out.nexts = landed; out.db = Object.values(power).map(([p, n]) => Math.round(100 * Math.log10(p / n + 1e-12)) / 10); }
  out.secs = +secs; out.blocks = blocks; out.audio = state && [state.state, +state.currentTime.toFixed(1)]; out.gpu = !!navigator.gpu; out.oops = oops;
  await send(out);
})();
