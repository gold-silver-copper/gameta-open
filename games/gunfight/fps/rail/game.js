"use strict";
const clamp = (x, a, b) => max(a, min(b, x)),
  drift = (t) => 6 * sin(0.27 * t),
  keys = new Set();
let p,
  raid,
  t,
  engine,
  active = false,
  end = "",
  audio;
function reset() {
  t = 0;
  engine = 100;
  end = "";
  p = {
    x: 0,
    z: 0,
    vx: 0,
    vz: 0,
    yaw: 0,
    pitch: -0.025,
    low: 0,
    zoom: 0,
    scope: false,
    kick: 0,
    v: 0,
    ammo: 5,
    ready: true,
    task: "",
    clock: 0,
    step: 0,
  };
  raid = [-15, -9, -3, 3, 9, 15].map((home, i) => ({
    home,
    x: home,
    hp: 100,
    bleed: 0,
    fire: 7 + i * 1.6,
    flash: 0,
  }));
}
function tone(f, d, v) {
  if (!audio) return;
  const a = audio.createOscillator(),
    g = audio.createGain(),
    now = audio.currentTime;
  a.type = "triangle";
  a.frequency.value = f;
  a.frequency.exponentialRampToValueAtTime(f * 0.15, now + d);
  g.gain.value = v;
  g.gain.exponentialRampToValueAtTime(0.0001, now + d);
  a.connect(g).connect(audio.destination);
  a.start();
  a.stop(now + d);
}
function pause() {
  active = false;
  p.scope = false;
  keys.clear();
  card.hidden = false;
  start.textContent = end ? "PLAY AGAIN" : "RESUME";
  order.textContent = end || briefing;
}
const briefing = order.textContent;
start.onclick = () => {
  if (end) reset();
  audio ??= new AudioContext();
  audio.resume();
  scene.requestPointerLock();
};
document.onpointerlockchange = () => {
  if (document.pointerLockElement === scene) {
    active = true;
    card.hidden = true;
  } else pause();
};
document.onpointerlockerror = () => (order.textContent = "Allow mouse capture, then click to retry.");
window.onblur = () => {
  if (active) document.exitPointerLock();
};
onkeydown = (e) => {
  if (!active || e.repeat) return;
  keys.add(e.code);
  if (!p.task) {
    if (e.code === "KeyX" && p.ammo) begin("BOLT");
    if (e.code === "KeyR" && p.ammo < 5) begin("LOAD");
  }
};
onkeyup = (e) => keys.delete(e.code);
onmousemove = (e) => {
  if (active) {
    const k = 0.0022 / (1 + 3 * p.zoom);
    p.yaw = clamp(p.yaw + e.movementX * k, -1.52, 1.52);
    p.pitch = clamp(p.pitch - e.movementY * k, -1.54, 1.3);
  }
};
oncontextmenu = (e) => e.preventDefault();
onmouseup = (e) => {
  if (e.button === 2) p.scope = false;
};
scene.onmousedown = (e) => {
  if (!active) return;
  if (e.button === 2) p.scope = true;
  if (!e.button) shoot();
};
function begin(task) {
  p.task = task;
  p.clock = task === "LOAD" ? 0.6 : 0.55;
  tone(730, 0.1, 0.1);
}
function hands(dt) {
  if (!p.task) return;
  p.clock -= dt;
  if (p.clock > 0) return;
  if (p.task === "LOAD") {
    p.ammo++;
    if (p.ammo < 5) {
      begin("LOAD");
      return;
    }
  } else {
    if (p.ready) p.ammo--;
    p.ready = p.ammo > 0;
  }
  p.task = "";
  tone(490, 0.1, 0.12);
}
function speed() {
  return hypot(p.vx, p.vz);
}
function camera() {
  const sway = 0.004 * (1 - 0.4 * p.low) * (1 + 0.9 * speed()),
    a = p.yaw + sway * sin(t * 1.3),
    b = p.pitch + p.kick + sway * cos(1.7 * t);
  const f = [sin(a) * cos(b), sin(b), cos(a) * cos(b)],
    r = [cos(a), 0, -sin(a)],
    u = cross(f, r);
  const eye = [p.x, 1.65 - 0.38 * p.low + (0.012 * sin(2 * p.step) * speed()) / 6, p.z];
  return { eye, f, r, u };
}
// Freight containers on the middle line mask both the target and the shot.
function freight() {
  return Array.from({ length: 11 }, (_, i) => 18 * (i - 5) + 9 - ((t * 4.5) % 18));
}
function screened(eye, f) {
  if (f[2] <= 0) return true;
  const a = add(eye, f, (6.7 - eye[2]) / f[2]),
    b = add(eye, f, (9.3 - eye[2]) / f[2]);
  return freight().some((x) => min(a[0], b[0]) <= x + 3.4 && max(a[0], b[0]) >= x - 3.4);
}
function shoot() {
  if (p.task === "LOAD") p.task = "";
  if (p.task || !p.ready) {
    tone(265, 0.07, 0.08);
    return;
  }
  const { eye, f } = camera();
  p.ammo--;
  p.ready = false;
  // Gunfight weapon/hold::kick with the Osprey's fixed assembly and no injury modifiers.
  p.v += 1.9 * 2.42 * (p.low > 0.395 ? 0.76 : 1) * (1 + 0.12 * min(speed(), 3.5));
  tone(260, 0.39, 0.42);
  tone(1250, 0.1, 0.19);
  if (screened(eye, f)) return;
  const at = add(eye, f, (15.55 - eye[2]) / f[2]);
  for (const b of raid) {
    if (b.hp <= 20 || abs(at[0] - b.x) > 0.29 || at[1] < 0 || at[1] > 1.82) continue;
    const head = at[1] > 1.47,
      leg = at[1] < 0.85,
      damage = 48 * (head ? 2.5 : leg ? 0.6 : 1);
    b.hp -= damage;
    b.bleed += damage * (head ? 0.02 : leg ? 0.012 : 0.015);
    tone(820, 0.16, 0.09);
    break;
  }
}
function tick(dt) {
  t += dt;
  hands(dt);
  p.v += (-720 * p.kick - 1.6 * Math.sqrt(720) * p.v) * dt;
  p.kick += dt * p.v;
  const held = (c) => Number(keys.has(c)),
    x = held("KeyD") - held("KeyA"),
    z = held("KeyW") - held("KeyS");
  p.low += (held("KeyC") - p.low) * dt * 13;
  p.zoom += (Number(p.scope && !p.task) - p.zoom) * dt * 17;
  const pace = (p.low > 0.4 ? 1.3 : held("ShiftLeft") ? 6 : 3) / max(1, hypot(x, z));
  p.vx += (pace * (x * cos(p.yaw) + z * sin(p.yaw)) - p.vx) * dt * 10;
  p.vz += (pace * (z * cos(p.yaw) - x * sin(p.yaw)) - p.vz) * dt * 10;
  p.x = clamp(p.x + p.vx * dt, -18.9, 18.9);
  p.z = clamp(p.z + p.vz * dt, -1.65, 1.65);
  p.step += speed() * dt * 3.6;
  for (const b of raid) {
    if (b.hp <= 20) continue;
    b.hp -= b.bleed * dt;
    b.x = b.home + drift(t) + 0.9 * sin(t * 1.7 + b.home);
    b.flash -= dt;
    if (t > b.fire && b.hp > 20) {
      b.fire += 10;
      engine -= 6;
      b.flash = 0.16;
      tone(130, 0.22, 0.16);
    }
  }
  if (engine <= 0 || t >= 65) end = "Junction lost. The evacuation train never made it.";
  else if (raid.every((b) => b.hp <= 20)) end = `Line open in ${t.toFixed(1)} s · engine ${engine}%`;
  if (end) {
    pause();
    document.exitPointerLock();
  }
}
function raider(b) {
  const x = b.x,
    z = 15.55;
  if (b.hp <= 20) {
    box(x, 0.12, z, 1.62, 0.24, 0.45, ink);
    return;
  }
  for (const s of [-1, 1]) {
    link([x + s * 0.12, 0.91, z], [x + s * 0.17, 0.09, z + s * 0.2 * sin(5 * t + b.home)], 0.17, ink);
    link([x + s * 0.24, 1.38, z], [x + 0.06, 1.26, z - 0.43], 0.14, steel);
  }
  box(x, 1.15, z, 0.48, 0.63, 0.31, ink);
  box(x, 1.32, z, 0.58, 0.16, 0.34, red);
  box(x, 1.6, z, 0.3, 0.31, 0.3, 0xbd8060);
  box(x, 1.74, z, 0.36, 0.15, 0.36, ink);
  box(x, 1.63, z - 0.15, 0.27, 0.054, 0.06, gold);
  box(x + 0.06, 1.31, z - 0.41, 0.09, 0.1, 0.69, ink);
  if (b.flash > 0) box(x + 0.06, 1.31, z - 0.81, 0.24, 0.24, 0.3, 0xffffcc);
}
function drawBody({ eye, f, r, u }) {
  const forward = cross(r, Y),
    hip = [p.x, 0.92 - 0.38 * p.low, p.z],
    chest = add(add(eye, Y, -0.35), forward, -0.17);
  link(hip, chest, 0.32, 0x475048);
  for (let s of [-1, 1]) {
    const h = add(hip, r, s * 0.1),
      phase = s * sin(p.step) * min(1, speed() / 3),
      ankle = add(
        add([p.x, 0.07 + 0.09 * max(0, phase), p.z], r, s * 0.13),
        forward,
        0.12 + 0.27 * phase,
      ),
      knee = add(add(h, add(ankle, h, -1), 0.5), forward, 0.09 + 0.27 * p.low);
    link(h, knee, 0.17, 0x74745c);
    link(knee, ankle, 0.14, 0x555345);
    link(ankle, add(ankle, forward, 0.18), 0.14, ink);
  }
  const rack = p.task === "BOLT" ? 1 - p.clock / 0.55 : 0,
    up = clamp(min(rack, 1 - rack) * 4, 0, 1),
    back = max(0, 1 - abs(0.5 - rack) * 4),
    loading = p.task === "LOAD" ? sin((PI * p.clock) / 0.6) : 0;
  const grip = add(
    add(add(eye, f, 0.35 - 0.42 * p.kick), r, 0.19 + 0.15 * max(0, -p.pitch - 0.5)),
    u,
    -0.22 - 0.04 * loading + 0.01 * sin(p.step),
  );
  const at = (x, y, z) => add(add(add(grip, f, x), r, y), u, z),
    part = (x, y, z, w, h, d, c) => box(...at(x, y, z), w, h, d, c, [r, u, f]);
  // bolt_scoped.ron: local +x bore and +z up. Its 42 cells span 1.09m.
  const wood = 0x9b5835;
  part(-0.03, 0, 0.039, 0.069, 0.092, 0.598, wood);
  part(-0.293, 0, 0.039, 0.09, 0.15, 0.052, wood);
  part(0.05, 0, 0.09, 0.052, 0.05, 0.28, steel);
  part(-0.024, 0, -0.035, 0.058, 0.1, 0.085, wood);
  part(0.51, 0, 0.078, 0.035, 0.035, 0.49, ink);
  for (const x of [-0.026, 0.208]) part(x, 0, 0.135, 0.036, 0.064, 0.04, ink);
  part(0.104, 0, 0.182, 0.09, 0.09, 0.352, ink);
  part(-0.076, 0, 0.182, 0.07, 0.07, 0.008, 0x456872);
  part(0.08, 0, 0.24, 0.05, 0.052, 0.046, steel);
  part(-0.026 - 0.1 * back, 0.049, 0.078, 0.12, 0.025, 0.025, steel);
  part(-0.026 - 0.1 * back, 0.091, 0.078, 0.05, 0.05, 0.05, ink);
  for (const s of [-1, 1]) {
    const shoulder = add(chest, r, s * 0.19),
      hand =
        s === 1
          ? at(0.02 * up - 0.1 * back, 0.07 * up, 0.07 * up)
          : at(0.312 - 0.27 * loading, -0.026, 0.039 + 0.1 * loading),
      elbow = add(add(add(shoulder, add(hand, shoulder, -1), 0.48), Y, -0.18), r, s * 0.074);
    link(shoulder, elbow, 0.139, 0x606755);
    link(elbow, hand, 0.12, 0x74745c);
    box(...hand, 0.108, 0.13, 0.127, ink, [r, u, f]);
  }
}
function draw() {
  const cam = camera(),
    { eye, r, u, f } = cam;
  corridor(t);
  for (const x of freight()) {
    box(x, 0.38, 8, 6.8, 4.4, 2.6, 0x315758);
    for (let j = -3; j <= 3; j += 0.5) box(x + j, 0.4, 6.68, 0.1, 4.3, 0.09, 0x477372);
    for (const y of [-1.35, 2.25]) box(x, y, 6.6, 6.8, 0.15, 0.11, gold);
    for (const side of [-1, 1]) box(x + side * 2, -2, 8, 1.4, 0.8, 2.3, ink);
  }
  raid.forEach(raider);
  if (p.zoom < 0.62) drawBody(cam);
  present(eye, [r, u, f], 1.32 + 4.2 * p.zoom);
  const w = glass.width,
    h = glass.height,
    c = ctx;
  c.clearRect(0, 0, w, h);
  if (!active) return;
  c.save();
  c.translate(w / 2, h / 2);
  if (p.zoom > 0.62) {
    c.fillStyle = "#110e18f7";
    c.beginPath();
    c.rect(-w / 2, -h / 2, w, h);
    c.arc(0, 0, h * 0.46, 0, 2 * PI);
    c.fill("evenodd");
    c.fillStyle = "#180f1a";
    c.fillRect(-w / 2, 0, w, 1);
    c.fillRect(0, -h / 2, 1, h);
  }
  c.fillStyle = "white";
  c.fillRect(-1, -1, 3, 3);
  c.restore();
  c.shadowBlur = 5;
  c.shadowColor = "black";
  c.font = "bold 16px monospace";
  c.fillStyle = "#fff5d4";
  c.fillText(
    `ENGINE ${engine}%   /   ${raid.filter((b) => b.hp > 20).length} RAIDERS   /   ${Math.ceil(65 - t)}s`,
    22,
    34,
  );
  c.fillText(
    `OSPREY 7.62   ${p.ammo} / 5    ${p.task || (!p.ammo ? "R · LOAD" : p.ready ? "READY" : "X · CYCLE BOLT")}`,
    22,
    h - 24,
  );
}
let then = 0,
  lag = 0;
function frame(now) {
  lag += min(0.1, (now - then) / 1000);
  then = now;
  while (lag >= 1 / 120) {
    if (active) tick(1 / 120);
    lag -= 1 / 120;
  }
  draw();
  requestAnimationFrame(frame);
}
reset();
requestAnimationFrame(frame);
