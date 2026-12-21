// Run the browser scripts with drawing and input devices disconnected.
const { readFileSync } = require("node:fs");
const { runInNewContext } = require("node:vm");
const gl = new Proxy({}, { get: () => () => true });
const scripts = ["track.js", "game.js"].map((name) =>
  readFileSync(`${__dirname}/${name}`, "utf8"),
);
runInNewContext([...scripts, `(${exercise})()`].join("\n"), {
  assert: require("node:assert/strict"),
  window: {},
  scene: { getContext: () => gl },
  glass: { getContext() {} },
  order: {},
  card: {},
  start: {},
  document: { exitPointerLock() {} },
  requestAnimationFrame() {},
  onkeydown: null,
  onkeyup: null,
  onmousemove: null,
  onmouseup: null,
  oncontextmenu: null,
});
function exercise() {
  const advance = (n) => {
    for (let i = 0; i < n && !end; i++) tick(1 / 120);
  };
  const press = (code) => {
    onkeydown({ code });
    onkeyup({ code });
  };
  active = true;
  shoot();
  shoot();
  assert.equal(p.ammo, 4);
  assert(!p.ready);
  press("KeyX");
  advance(65);
  assert(!p.ready);
  advance(2);
  assert(p.ready);
  assert.equal(p.ammo, 4);
  press("KeyX");
  advance(70);
  assert.equal(p.ammo, 3);
  press("KeyR");
  advance(75);
  assert.equal(p.ammo, 4);
  assert.equal(p.task, "LOAD");
  shoot();
  assert.equal(p.task, "");
  assert.equal(p.ammo, 3);
  reset();
  assert(!screened([0, 1, 0], Z));
  advance(240);
  assert(screened([0, 1, 0], Z));
  advance(7800);
  assert(end && engine <= 0);
  reset();
  active = true;
  for (let i = 0; i < 7800 && !end; i++) {
    advance(1);
    if (p.task) continue;
    if (!p.ammo) press("KeyR");
    else if (!p.ready) press("KeyX");
    else
      for (const b of raid) {
        if (b.hp <= 20) continue;
        p.yaw = Math.atan2(b.x, 15.55);
        p.pitch = 0;
        const { eye, f } = camera();
        if (!screened(eye, f)) {
          shoot();
          break;
        }
      }
  }
  assert(end && engine > 0 && raid.every((b) => b.hp <= 20));
}
