// shot.mjs URL OUT TAG FLAGS..: a headless Chrome's own picture of the page once it plays.
import { spawn } from 'node:child_process'; import fs from 'node:fs'; import os from 'node:os';
const [url, out, tag, ...flags] = process.argv.slice(2), wait = (ms) => new Promise((r) => setTimeout(r, ms));
const dir = fs.mkdtempSync(os.tmpdir() + '/c'), c = spawn('google-chrome', ['--headless=new', '--remote-debugging-port=9333', '--user-data-dir=' + dir, '--no-first-run', '--window-size=1280,800', '--autoplay-policy=no-user-gesture-required', ...flags, 'about:blank'], { stdio: 'ignore', detached: true });
try {
  let page; for (let k = 0; k < 40 && !page; k++) { await wait(500); try { page = (await (await fetch('http://127.0.0.1:9333/json')).json()).find((p) => p.type === 'page'); } catch {} }
  const ws = new WebSocket(page.webSocketDebuggerUrl); await new Promise((r) => ws.onopen = r);
  let id = 0; const on = new Map(); ws.onmessage = (e) => { const m = JSON.parse(e.data); on.get(m.id)?.(m.result ?? m.error); };
  const ask = (method, params = {}) => new Promise((r) => { on.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
  await ask('Page.enable'); await ask('Page.navigate', { url });
  let state = ''; for (let k = 0; k < 80; k++) { await wait(1000); const v = await ask('Runtime.evaluate', { expression: 'JSON.stringify([document.body.dataset.game,document.body.dataset.why,!!navigator.gpu])', returnByValue: true }); state = v.result?.value ?? ''; if (/playing|failed|ended/.test(state)) break; }
  await wait(5000); const s = await ask('Page.captureScreenshot', { format: 'png' }); fs.writeFileSync(out, Buffer.from(s.data, 'base64')); console.log('SHOT', tag, state.slice(0, 200));
} catch (e) { console.log('SHOT', tag, 'no picture:', String(e)); }
try { process.kill(-c.pid, 'SIGKILL'); } catch {} process.exit(0);
