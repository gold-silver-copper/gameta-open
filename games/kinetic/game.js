"use strict";
const menu = document.querySelector("#menu"),
  choices = document.querySelector("#choices"),
  brief = document.querySelector("#brief");
const clamp = (x, l, h) => min(h, max(l, x)),
  smooth = (a, b, k, t) => a + (b - a) * (1 - Math.exp(-k * t));
let keys = {},
  active = false,
  p,
  bots,
  time,
  hold,
  result,
  hit,
  hurt,
  fire,
  tap,
  ads,
  beam,
  audio,
  feet,
  step,
  turn;
const down = (k) => Number(!!keys[k]);
function sound(f, length, volume, noise = false) {
  if (!audio) return;
  const t = audio.currentTime,
    g = audio.createGain(),
    s = noise ? audio.createBufferSource() : audio.createOscillator();
  if (noise) {
    const b = audio.createBuffer(1, Math.ceil(length * audio.sampleRate), audio.sampleRate),
      a = b.getChannelData(0);
    for (let i = 0; i < a.length; i++) a[i] = Math.random() * 2 - 1;
    s.buffer = b;
  } else {
    s.frequency.value = f;
    s.frequency.exponentialRampToValueAtTime(f * 0.28, t + length);
  }
  g.gain.value = volume;
  g.gain.exponentialRampToValueAtTime(0.0001, t + length);
  s.connect(g).connect(audio.destination);
  s.start();
  s.stop(t + length);
}
function select(i) {
  arena(i);
  build();
  time = hold = hit = hurt = turn = step = 0;
  tap = fire = ads = false;
  beam = result = null;
  p = {
    x: 0,
    z: -13,
    y: 0,
    vx: 0,
    vz: 0,
    vy: 0,
    yaw: 0,
    hips: 0,
    pitch: -0.055,
    lean: 0,
    low: 0,
    sight: 0,
    kick: 0,
    slide: 0,
    dip: 0,
    hp: 100,
    ammo: spec[7],
    reload: 0,
    cool: 0,
    ground: true,
  };
  feet = [
    [-0.14, 0.09, -13.1],
    [0.14, 0.09, -12.9],
  ];
  bots = spawns.map(([x, z], j) => ({
    x,
    z,
    y: floorAt(x, z),
    home: x,
    hp: mode === 4 ? 1 : 3,
    aim: 1.3 + j * 0.31,
    phase: j * 3,
    flash: 0,
  }));
  [...choices.children].forEach((b, n) => b.classList.toggle("active", n === i));
  brief.textContent = spec[2];
}
function enter() {
  if (result) select(mode);
  active = true;
  menu.hidden = true;
  audio ??= new AudioContext();
  audio.resume();
  canvas.requestPointerLock();
}
function pause() {
  active = false;
  keys = {};
  tap = fire = ads = false;
  menu.hidden = false;
  brief.textContent =
    (result || "Paused") + " — click the highlighted trial to " + (result ? "retry." : "resume.");
}
trials.forEach(([name, tag, , color], i) => {
  const b = document.createElement("button");
  b.style.setProperty("--c", color);
  b.innerHTML = `<b>0${i + 1} / ${name}</b>${tag}`;
  b.onclick = () => {
    if (mode !== i) select(i);
    enter();
  };
  choices.append(b);
});
document.onpointerlockerror = () => {
  pause();
  brief.textContent = "Mouse capture blocked. Click the trial to retry.";
};
document.onpointerlockchange = () => {
  if (!document.pointerLockElement) pause();
};
window.onblur = () => {
  if (active) {
    pause();
    document.exitPointerLock();
  }
};
window.onkeydown = (e) => {
  if (e.repeat) return;
  if (/^[1-5]$/.test(e.key)) {
    select(Number(e.key) - 1);
    if (!active) enter();
    return;
  }
  if (e.code === "Enter" && !active) {
    enter();
    return;
  }
  if (!active) return;
  keys[e.code] = true;
  if (e.code === "KeyR" && p.ammo < spec[7] && !p.reload) reload();
  if (e.code === "KeyC" && mode === 1 && p.ground && hypot(p.vx, p.vz) > 4.5) {
    p.slide = 0.83;
    sound(90, 0.55, 0.06, true);
  }
  if (e.code === "Space" && p.ground) {
    p.vy = 3.35;
    p.ground = false;
    p.slide = 0;
  }
};
window.onkeyup = (e) => (keys[e.code] = false);
window.onmousemove = (e) => {
  if (active) {
    const k = 0.0021 / (1 + p.sight);
    p.yaw += e.movementX * k;
    p.pitch = clamp(p.pitch - e.movementY * k, -1.54, 1.45);
    turn = clamp(turn + e.movementX * k, -0.17, 0.17);
  }
};
window.oncontextmenu = (e) => e.preventDefault();
canvas.onmousedown = (e) => {
  if (active) {
    if (e.button === 0) tap = fire = true;
    if (e.button === 2) ads = true;
  }
};
window.onmouseup = (e) => {
  if (e.button === 0) fire = false;
  if (e.button === 2) ads = false;
};
function reload() {
  p.reload = mode === 3 ? 2.2 : 1.15;
  sound(480, 0.13, 0.09, true);
}
function move(dt) {
  const c = cos(p.yaw),
    s = sin(p.yaw),
    x = down("KeyD") - down("KeyA"),
    z = down("KeyW") - down("KeyS");
  const crouch = down("KeyC"),
    run = down("ShiftLeft") && !ads && !crouch;
  const topSpeed =
    ([7.8, 9, 8, 6.9, 10][mode] * (run ? 1 : crouch ? 0.36 : ads ? 0.44 : 0.7)) / max(1, hypot(x, z));
  const dx = (x * c + z * s) * topSpeed - p.vx,
    dz = (z * c - x * s) * topSpeed - p.vz;
  p.slide = crouch ? max(0, p.slide - dt) : 0;
  const traction = !p.ground ? 4 : p.slide ? 2 : mode === 4 && !crouch ? 6 : [37, 26, 29, 19, 33][mode];
  const oldX = p.vx,
    oldZ = p.vz;
  const k = min(1, (traction * dt) / max(0.0001, hypot(dx, dz)));
  p.vx += dx * k;
  p.vz += dz * k;
  for (const a of ["x", "z"]) {
    const v = "v" + a,
      old = p[a];
    p[a] += p[v] * dt;
    const h = floorAt(p.x, p.z, 0.29);
    if (Math.abs(p[a]) > 15.7) {
      p[a] = old;
      p[v] = 0;
      continue;
    }
    if (h > p.y + 0.09) {
      if (mode === 2 && keys.Space && h - p.y < 1.32) {
        // Pull up to the lip, then transfer momentum onto the deck.
        p.vy = min(4.5, Math.sqrt(2 * 9.81 * (h - p.y + 0.09)));
        p.dip = 0.12;
      }
      p[a] = old;
      p[v] = 0;
    }
  }
  p.vy -= 9.81 * dt;
  p.y += p.vy * dt;
  const ground = floorAt(p.x, p.z, 0.285);
  if (p.y <= ground) {
    if (p.vy < -1.4) {
      p.dip = min(0.18, -p.vy * 0.024);
      sound(125, 0.16, 0.12);
    }
    p.y = ground;
    p.vy = 0;
    p.ground = true;
  } else p.ground = false;
  p.low = smooth(p.low, p.slide ? 1.5 : crouch, 16, dt);
  p.dip *= Math.exp(-12 * dt);
  const lean = (down("KeyE") - down("KeyQ")) * 0.34;
  p.lean = smooth(p.lean, lean, 18, dt);
  if (floorAt(p.x + c * p.lean, p.z - s * p.lean, 0.1) > p.y + 0.6) p.lean = 0;
  // Inertia at the shoulders follows actual acceleration, including wall stops.
  const ax = (p.vx - oldX) / dt,
    az = (p.vz - oldZ) / dt;
  p.bank = smooth(p.bank || 0, clamp((ax * c - az * s) * 0.003, -0.11, 0.11), 12, dt);
  p.drive = smooth(p.drive || 0, clamp((ax * s + az * c) * 0.002, -0.08, 0.08), 12, dt);
  p.hips = smooth(p.hips, p.yaw, 10, dt);
  turn *= Math.exp(-16 * dt);
  p.sight = smooth(p.sight, ads && !p.reload ? 1 : 0, 20, dt);
  p.kick *= Math.exp(-15 * dt);
  const speed = hypot(p.vx, p.vz);
  p.speed = speed;
  p.run = smooth(p.run || 0, run ? min(1, speed / 7) : 0, 12, dt);
  // One foot anchors in world space. The other swings towards predicted support.
  const stride = 0.38 + 0.12 * speed,
    prev = step;
  if (p.ground && !p.slide) step += (dt * speed) / stride;
  if (Math.floor(prev) !== Math.floor(step)) sound(110, 0.11, 0.055);
  feet.forEach((foot, i) => {
    const swing = Math.floor(step) % 2 === i,
      u = step % 1,
      side = i ? 0.14 : -0.14;
    const free = !p.ground || p.slide || speed < 0.4 || hypot(foot[0] - p.x, foot[2] - p.z) > 0.69;
    if (!swing && !free) return;
    const reach = p.slide ? 0.68 : !p.ground ? 0.21 : free ? 0 : stride * 0.29;
    const tx = p.x + side * cos(p.hips) + reach * (p.slide ? s : p.vx / max(0.4, speed));
    const tz = p.z - side * sin(p.hips) + reach * (p.slide ? c : p.vz / max(0.4, speed));
    foot[0] = smooth(foot[0], tx, 24, dt);
    foot[2] = smooth(foot[2], tz, 24, dt);
    const lift = p.ground ? (free ? 0 : 0.16 * sin(PI * u)) : 0.16 + i * 0.08;
    foot[1] = p.y + 0.09 + lift;
  });
}
function view() {
  const a = p.yaw,
    b = p.pitch + p.kick * 0.25,
    r = p.lean * 0.32 + turn * 0.13;
  const F = [sin(a) * cos(b), sin(b), cos(a) * cos(b)],
    S = [cos(a), 0, -sin(a)],
    R = plus(
      S.map((x) => x * cos(r)),
      cross(F, S),
      -sin(r),
    );
  const bob = 0.024 * cos(step * 2 * PI) * min(1, p.speed / 4 || 0) * (p.ground && !p.slide ? 1 : 0);
  const eye = plus([p.x, p.y + 1.67 - 0.51 * p.low - p.dip + bob, p.z], S, p.lean);
  // The neck pivots forward over the vest when looking towards the feet.
  const nod = 0.22 * clamp(-b, 0, 1);
  if (floorAt(eye[0] + nod * sin(a), eye[2] + nod * cos(a), 0.05) < eye[1]) {
    eye[0] += nod * sin(a);
    eye[2] += nod * cos(a);
  }
  return { eye, F, R, U: cross(F, R) };
}
function shoot(cam) {
  const { eye } = cam,
    { v, blocked, muzzle } = weapon(cam);
  if (blocked) return;
  p.ammo--;
  p.cool = spec[8];
  sound(175, 0.24, 0.2);
  sound(0, 0.17, 0.18, true);

  let t = obstruction(eye, v),
    target = null;
  for (const b of bots)
    if (b.hp > 0) {
      const dist = ray(eye, v, [b.x - 0.32, b.y, b.z - 0.29], [b.x + 0.32, b.y + 1.85, b.z + 0.29]);
      if (dist < t) {
        target = b;
        t = dist;
      }
    }
  // Zero on the sight ray, but never shoot through cover below the sight.
  beam = plus(eye, v, min(60, t));
  const path = plus(beam, muzzle, -1),
    direction = unit(path);
  const stop = obstruction(muzzle, direction);
  if (stop < hypot(...path) - 0.001) {
    target = null;
    beam = plus(muzzle, direction, stop);
  }
  if (target && !(mode === 4 && target === bots[0] && !gliding())) {
    target.hp -= eye[1] + v[1] * t > target.y + 1.48 ? 3 : mode === 2 ? 2 : 1;
    hit = 0.13;
    sound(990, 0.09, 0.06);
  }
  p.kick += mode === 3 && p.low > 0.7 ? 0.012 : [0.032, 0.023, 0.05, 0.082, 0.12][mode];
}
function gliding() {
  return p.ground && p.speed > 5;
}
function tick(dt) {
  const previousZ = p.z;
  time += dt;
  hit -= dt;
  hurt -= dt;
  move(dt);
  const camera = view();
  p.cool = max(0, p.cool - dt);
  if (p.reload) {
    p.reload = max(0, p.reload - dt);
    if (!p.reload) {
      p.ammo = spec[7];
      sound(340, 0.09, 0.08);
    }
  } else if ((tap || fire) && !p.cool) {
    if (!p.ammo) reload();
    else shoot(camera);
  }
  tap = false;
  bots.forEach((b, j) => {
    if (b.hp <= 0) return;
    if (mode === 4 && !j) {
      b.x = 12 * sin(time * 0.67);
      b.z = 12 * cos(time * 0.67);
    } else if (mode !== 3) {
      const x = b.home + sin(time * (mode === 1 ? 2.3 : 1) + b.phase) * (mode === 2 ? 0.48 : 1.45);
      if (floorAt(x, b.z, 0.3) === b.y) b.x = x;
    }
    const o = [b.x, b.y + 1.45, b.z],
      delta = plus(camera.eye, o, -1);
    b.flash -= dt;
    if (obstruction(o, unit(delta)) < hypot(...delta)) {
      b.aim = max(b.aim, 0.45);
      return;
    }
    b.aim -= dt;
    if (b.aim <= 0) {
      b.aim = 1.55 + 0.25 * cos(time + j);
      b.flash = 0.11;
      sound(102, 0.14, 0.045);
      if (Math.abs(sin(7 * time + j)) > 0.15 + 0.065 * p.speed) {
        p.hp -= mode === 3 ? 4 : 7;
        hurt = 0.22;
      }
    }
  });
  if (
    mode === 1 &&
    goal &&
    p.slide &&
    p.speed > 3 &&
    Math.abs(p.x - goal[0]) < 1.6 &&
    (previousZ - goal[1]) * (p.z - goal[1]) <= 0 &&
    previousZ !== p.z
  ) {
    goal = gates[++hold];
    sound(940, 0.32, 0.12);
  }
  if (mode === 3 && hypot(p.x, p.z) < 3) hold += dt;
  const win =
    mode === 1
      ? !goal
      : mode === 2
        ? p.y >= goal[2] && hypot(p.x - goal[0], p.z - goal[1]) < 1.6
        : mode === 3
          ? hold >= 12
          : mode === 4
            ? bots[0].hp <= 0
            : bots.every((b) => b.hp <= 0);
  if (win || p.hp <= 0 || time >= 45) {
    result = win ? "CLEAR / " + time.toFixed(2) + " s" : p.hp <= 0 ? "DOWN" : "TIME";
    pause();
    document.exitPointerLock();
  }
}
const cloth = 0x62634c,
  armor = 0x393e35,
  boot = 0x24262a,
  metal = 0x303943;
function body({ eye, F, R, U }) {
  const a = p.hips,
    A = [sin(a), 0, cos(a)],
    S = [cos(a), 0, -sin(a)],
    axes = [S, up, A];
  const hip = [p.x, p.y + 0.96 - 0.35 * p.low - p.dip, p.z],
    chest = plus(
      plus([p.x, eye[1] - 0.39, p.z], S, p.lean * 0.8 + (p.bank || 0)),
      A,
      -0.14 + (p.drive || 0),
    );
  limb(hip, chest, 0.25, cloth, 0.39);
  box(chest, 0.42, 0.34, 0.265, armor, axes);
  for (let i = -1; i <= 1; i++)
    box(plus(plus(chest, S, i * 0.109), A, 0.158), 0.1, 0.16, 0.07, cloth, axes);
  for (let i = 0; i < 2; i++) {
    const s = i ? 1 : -1,
      h = plus(hip, S, s * 0.134),
      ankle = feet[i];
    const leg = plus(ankle, h, -1),
      axis = unit(leg),
      bend = unit(cross(S, axis));
    const knee = plus(
      plus(h, leg, 0.5),
      bend,
      -Math.sqrt(max(0.002, 0.455 ** 2 - hypot(...leg) ** 2 / 4)),
    );
    limb(h, knee, 0.181, cloth);
    limb(plus(h, leg, 0.12), plus(h, leg, 0.18), 0.19, armor);
    box(plus(plus(ankle, A, 0.145), up, 0.045), 0.14, 0.082, 0.126, 0x383432, axes);
    limb(knee, ankle, 0.144, armor);
    box(plus(knee, A, 0.052), 0.174, 0.178, 0.13, boot, axes);
    box(plus(ankle, A, 0.065), 0.146, 0.16, 0.31, boot, axes);
  }
  rifle({ eye, F, R, U }, chest, S);
}
function weapon({ eye, F, R, U }) {
  const low = clamp((-p.pitch - 0.6) * 1.3, 0, 1) * (1 - p.sight),
    aim = p.sight;
  const wave = sin(step * PI) * 0.016 * min(1, (p.speed || 0) / 4);
  const tucked = clamp(0.92 - obstruction(eye, F), 0, 0.62),
    reload = sin((PI * p.reload) / (mode === 3 ? 2.2 : 1.15));
  const v = unit(plus(plus(F, R, -turn * 0.21), U, p.kick * 0.32));
  const bore = unit(plus(v, U, -0.65 * reload - 1.4 * tucked));
  const X = unit(cross(U, bore)),
    Y = cross(bore, X),
    gun = [X, Y, bore];
  const action = plus(
    plus(
      plus(eye, F, 0.39 - 0.24 * tucked - 0.45 * p.kick),
      R,
      (0.175 + wave - (p.bank || 0) * 0.39) * (1 - aim) + 0.21 * low,
    ),
    U,
    -0.192 +
      0.093 * aim -
      0.085 * reload +
      (0.009 * cos(time * 2) - (p.drive || 0) * 0.4 - 0.05 * (p.run || 0)) * (1 - aim) -
      0.09 * tucked,
  );
  const len = [0.46, 0.31, 0.53, 0.59, 0.67][mode];
  const muzzle = plus(action, bore, len + 0.058),
    stock = plus(action, eye, -1);
  const blocked =
    tucked > 0.18 ||
    obstruction(eye, unit(stock)) < hypot(...stock) ||
    obstruction(action, bore) < len + 0.058;
  return { action, bore, X, Y, gun, reload, v, blocked, muzzle, len };
}
function rifle(cam, chest, S) {
  const { action, bore, X, Y, gun, reload, len } = weapon(cam);
  const at = (x, y, z) => plus(plus(plus(action, X, x), Y, y), bore, z);
  const part = (x, y, z, w, h, d, c) => box(at(x, y, z), w, h, d, c, gun);

  part(0, 0, 0, 0.085, 0.093, 0.32, metal);
  part(0, -0.01, -0.21, 0.07, 0.09, 0.19, boot);
  part(0, -0.087, 0.052, 0.061, 0.16, 0.085, boot);
  part(0, 0, 0.24, 0.072, 0.077, 0.25, mode === 0 ? cloth : armor);
  part(0, 0, len * 0.5, 0.034, 0.034, len, boot);
  part(0, 0, len, 0.055, 0.056, 0.115, metal);
  for (let i = 0; i < 15; i++) part(0, 0.049, -0.15 + i * 0.032, 0.064, 0.012, 0.017, boot);
  for (let s of [-1, 1]) part(0.042 * s, 0.096, -0.03, 0.012, 0.085, 0.048, metal);
  part(0, 0.138, -0.03, 0.095, 0.013, 0.048, metal);
  part(-0.044, 0.008, -0.035, 0.005, 0.018, 0.065, accent);
  for (let j = 0; j < 6; j++) part(-0.037, 0.012, 0.16 + 0.032 * j, 0.006, 0.024, 0.019, boot);
  if (mode === 3) part(0, -0.12, 0.07, 0.19, 0.17, 0.15, cloth);
  if (mode === 4) part(0, 0, 0.58, 0.07, 0.07, 0.28, armor);
  if (mode === 1) part(0, 0, 0.28, 0.085, 0.083, 0.11, 0x35747a);
  for (let s of [-1, 1]) {
    const shoulder = plus(chest, S, s * 0.214),
      hand = s > 0 ? at(0, -0.07, -0.085) : at(-0.024, -0.048 - 0.16 * reload, 0.24 - 0.19 * reload);
    const elbow = plus(plus(plus(shoulder, plus(hand, shoulder, -1), 0.49), S, s * 0.09), up, -0.18);
    limb(shoulder, elbow, 0.134, cloth);
    limb(elbow, hand, 0.115, cloth);
    const forearm = plus(hand, elbow, -1);
    limb(plus(elbow, forearm, 0.53), plus(elbow, forearm, 0.64), 0.125, armor);
    if (s < 0) {
      const wrist = plus(plus(elbow, forearm, 0.7), Y, 0.061);
      box(wrist, 0.064, 0.023, 0.075, boot, gun);
      box(plus(wrist, Y, 0.013), 0.046, 0.005, 0.047, accent, gun, true);
    }
    limb(plus(hand, plus(elbow, hand, -1), 0.23), hand, 0.105, boot);
    box(hand, 0.104, 0.119, 0.123, armor, gun);
  }
  if (beam && p.cool > spec[8] - 0.055) {
    box(at(0, 0, len + 0.09), 0.09, 0.09, 0.14, 0xffcf65, gun, true);
    limb(at(0, 0, len + 0.1), beam, 0.009, 0xffce82);
  }
}
function soldier(b, j) {
  const { x, y, z } = b,
    runner = mode === 4 && !j;
  const front = unit([p.x - x, 0, p.z - z]),
    side = cross(up, front),
    axes = [side, up, front];
  const at = (a, h, d) => plus(plus([x, y + h, z], side, a), front, -d);
  const paint = runner ? 0xffb020 : 0xb63c28;
  if (b.hp <= 0) {
    box(at(0, 0.11, 0), 0.55, 0.22, 1.52, armor);
    return;
  }
  for (const s of [-1, 1]) {
    const swing = mode === 3 ? 0 : sin(time * 9 + j) * s * 0.22;
    limb(at(s * 0.114, 0.92, 0), at(s * 0.15, 0.47, swing - 0.08), 0.19, armor);
    limb(at(s * 0.15, 0.47, swing - 0.08), at(s * 0.15, 0.07, swing), 0.154, boot);
    limb(at(s * 0.26, 1.4, 0), at(s * 0.31, 1.1, -0.13), 0.135, paint);
    limb(at(s * 0.31, 1.1, -0.13), at(0.07, 1.34, -0.38), 0.12, boot);
  }
  box(at(0, 1.15, 0), 0.47, 0.62, 0.33, armor, axes);
  box(at(0, 1.35, 0), 0.51, 0.14, 0.36, paint, axes, true);
  box(at(0, 1.62, 0), 0.29, 0.32, 0.3, boot);
  box(at(0, 1.73, 0), 0.33, 0.16, 0.35, paint);
  box(at(0, 1.62, 0), 0.3, 0.055, 0.31, runner ? 0xffde40 : 0xff4521, undefined, true);
  const end = plus(at(0.1, 1.35, 0), unit([p.x - x, p.y - y, p.z - z]), 0.7);
  limb(at(0.1, 1.35, 0), end, 0.087, metal);
  if (runner) box(at(0, 2.1, 0), 0.48, 0.08, 0.48, 0xffc125, undefined, true);
  if (b.flash > 0) box(end, 0.18, 0.18, 0.18, 0xffca73, undefined, true);
}
function paint() {
  const cam = view();
  body(cam);
  bots.forEach(soldier);
  if (mode === 1 && goal) {
    const [x, z] = goal;
    for (const s of [-1, 1]) box([x + s * 1.6, 1, z], 0.12, 2, 0.12, accent, undefined, true);
    box([x, 2, z], 3.32, 0.14, 0.14, accent, undefined, true);
    box([x, 0.014, z], 3.2, 0.028, 0.33, accent, undefined, true);
  } else if (goal) box([goal[0], goal[2] + 2, goal[1]], 0.04, 4, 0.04, accent, undefined, true);
  render(
    cam.eye,
    cam.F,
    cam.R,
    cam.U,
    1.31 + p.sight * (mode === 4 ? 1.6 : 0.53),
    p.cool > spec[8] - 0.055 ? 0.54 : 0,
  );
  const w = hud.width,
    h = hud.height;
  ctx.clearRect(0, 0, w, h);
  if (hurt > 0) {
    ctx.fillStyle = `rgba(255,40,10,${hurt})`;
    ctx.fillRect(0, 0, w, h);
  }
  if (!active) return;
  ctx.shadowBlur = 4;
  ctx.shadowColor = "black";
  ctx.font = "bold 15px monospace";
  ctx.fillStyle = "white";
  ctx.fillText(`0${mode + 1} / ${spec[0]}     ${Math.ceil(45 - time)} s`, 28, 36);
  ctx.fillText(
    ["CLEAR COURT", "SLIDE GATES", "REACH ROOF", "HOLD RELAY", "TAG COURIER"][mode] +
      "   " +
      (mode === 1
        ? hold + " / 3"
        : mode === 4
          ? gliding()
            ? "TAG LIVE"
            : "GLIDE > 5 m/s"
          : mode === 3
            ? hold.toFixed(1) + " / 12 s"
            : mode === 2
              ? p.y.toFixed(1) + " m"
              : bots.filter((b) => b.hp > 0).length + " LEFT"),
    28,
    58,
  );
  if (time < 5) {
    ctx.font = "bold 13px monospace";
    ctx.fillText(spec[2], 28, 84, min(680, w - 56));
  }
  ctx.fillText(
    `${(p.speed || 0).toFixed(1)} m/s   ${weapon(cam).blocked ? "BLOCKED" : p.slide ? "SLIDE" : !p.ground ? "AIR" : p.low > 0.65 ? "LOW" : "READY"}`,
    28,
    h - 58,
  );
  ctx.font = "bold 24px monospace";
  ctx.fillText(`+ ${max(0, p.hp)}`, 28, h - 24);
  ctx.fillText(p.reload ? "RELOAD" : `${p.ammo} / ${spec[7]}`, w - 150, h - 24);
  ctx.fillStyle = spec[3];
  ctx.fillRect(28, h - 16, p.hp * 1.6, 4);
  const target = mode === 4 ? bots[0] : goal ? { x: goal[0], z: goal[1] } : bots.find((b) => b.hp > 0);
  if (target) {
    const a = Math.atan2(target.x - p.x, target.z - p.z) - p.yaw;
    ctx.fillText("•", w / 2 + sin(a) * 46 - 7, 70 - cos(a) * 40);
  }
  const scale = h * 0.5 * (1.31 + p.sight * (mode === 4 ? 1.6 : 0.53));
  const cx = w / 2 - turn * 0.21 * scale,
    cy = h / 2 - p.kick * 0.32 * scale;
  ctx.fillStyle = hit > 0 ? "#ff5638" : "white";
  for (let s of [-1, 1]) {
    ctx.fillRect(cx + s * 7 - 2, cy - 1, 4, 2);
    ctx.fillRect(cx - 1, cy + s * 7 - 2, 2, 4);
  }
}
select(0);
let then = performance.now(),
  debt = 0;
function frame(now) {
  const dt = min(0.1, (now - then) / 1000);
  then = now;
  if (active) {
    debt += dt;
    while (debt >= 1 / 120 && active) {
      tick(1 / 120);
      debt -= 1 / 120;
    }
  }
  paint();
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
