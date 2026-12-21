"use strict";
// Coordinates are metres, +Y up and +Z downrange. Obstacles are shared
// by the depth pass, the movement solver and both sides' fire.
const trials = [
  [
    "PIVOT",
    "Breach / stop & snap",
    "Clear the sun court. Plant hard to reverse direction. Lean out from the shutters and use the carbine.",
    "#ffb353",
    0xffdbc0,
    0xd9b38a,
    0x975f48,
    30,
    0.095,
  ],
  [
    "UNDERTOW",
    "Slalom / slide",
    "Cross three lit gates in order. Sprint with Shift, then hold C to slide through each at speed.",
    "#48eada",
    0x396980,
    0x456376,
    0x1f3841,
    24,
    0.064,
  ],
  [
    "HIGH WIRE",
    "Ascent / vault",
    "Take the roof marked by a beacon. Hold Space into a ledge to mantle. The sentries will contest it.",
    "#f3ef72",
    0xc5e3f2,
    0xe0e9ef,
    0x4a6579,
    12,
    0.19,
  ],
  [
    "DEAD AIR",
    "Defend / brace",
    "Hold the centre of the relay for 12 seconds under fire. Crouch to brace the heavy automatic.",
    "#ff5663",
    0x211b38,
    0x615779,
    0x282437,
    60,
    0.12,
  ],
  [
    "WHITEOUT",
    "Pursuit / glide",
    "Tag the amber courier while gliding above 5 m/s. Crouch to dig in and turn.",
    "#a9ecff",
    0xe1f5ff,
    0xe9faff,
    0x748b9a,
    5,
    0.68,
  ],
];
const gates = [
  [-2, -6.8, 0],
  [2, 1.8, 0],
  [-2, 12, 0],
];
let mode, spec, blocks, spawns, goal;
function arena(i) {
  mode = i;
  spec = trials[i];
  blocks = [];
  goal = null;
  const add = (x, z, w, d, h) => blocks.push({ x, z, w: w / 2, d: d / 2, h });
  add(-16.5, 0, 1, 34, 4);
  add(16.5, 0, 1, 34, 4);
  add(0, -16.5, 32, 1, 4);
  add(0, 16.5, 32, 1, 4);
  spawns = [
    [0, 3],
    [10, 8],
    [-11, 4],
    [0, 13],
    [-6, -4],
    [9, -6],
  ];
  switch (i) {
    case 0:
      for (const s of [-1, 1]) {
        add(s * 5, -6, 6, 1, 3.2);
        add(s * 8, -2, 1, 7, 3.2);
        add(s * 5, 7, 2, 6, 2.7);
        add(s * 12, 0, 3, 2, 1.1);
        add(s * 3, -1, 2, 2, 1);
      }
      break;
    case 1:
      goal = gates[0];
      for (let n = -2; n <= 2; n++) add(n % 2 ? 6 : -6, n * 5, 6, 1.2, 0.99);
      for (const s of [-1, 1]) add(s * 12, 0, 1, 21, 2.8);
      spawns = [
        [0, 1],
        [7, 7],
        [-6, 8],
        [0, 14],
        [8, -2],
        [-9, -4],
      ];
      break;
    case 2:
      add(-2, -5, 6, 4, 1.14);
      add(2, 0, 6, 6, 2.28);
      add(-1, 6, 7, 6, 3.42);
      add(2, 12, 7, 6, 4.56);
      for (const s of [-1, 1]) add(s * 10, 3, 3, 10, 2);
      goal = [2, 12, 4.56];
      spawns = [
        [0, -4],
        [3, 1],
        [-2, 6],
        [2, 13],
        [-7, 5],
        [7, -6],
      ];
      break;
    case 3:
      goal = [0, 0, 0];
      spawns = [];
      for (let n = 0; n < 8; n++) {
        const x = Math.sin((n * Math.PI) / 4),
          z = Math.cos((n * Math.PI) / 4);
        spawns.push([x * 14, z * 14]);
        if (n % 2) add(x * 8, z * 8, 3, 3, 4.8);
      }
      spawns.splice(4, 1);
      add(-2, 1, 1, 3, 1.24);
      add(2, -1, 1, 3, 1.24);
      break;
    case 4:
      spawns = [
        [0, 12],
        [-10, -4],
        [10, 4],
        [0, 0],
      ];
      for (const s of [-1, 1])
        for (let n = -1; n <= 1; n++) add(s * (n === 0 ? 5 : 7), n * 7, 2.3, 2.3, n === 0 ? 4 : 1.45);
  }
}
function inside(b, x, z, r = 0) {
  return Math.abs(x - b.x) < b.w + r && Math.abs(z - b.z) < b.d + r;
}
function floorAt(x, z, r = 0) {
  let h = 0;
  for (const b of blocks) if (inside(b, x, z, r)) h = Math.max(h, b.h);
  return h;
}
// Slab intersection; origin and direction are 3-vectors.
function ray(o, v, lo, hi) {
  let start = 0,
    end = 100;
  for (let j = 0; j < 3; j++) {
    if (Math.abs(v[j]) < 1e-8) {
      if (o[j] < lo[j] || o[j] > hi[j]) return Infinity;
      continue;
    }
    const a = (lo[j] - o[j]) / v[j],
      b = (hi[j] - o[j]) / v[j];
    start = Math.max(start, Math.min(a, b));
    end = Math.min(end, Math.max(a, b));
  }
  return start <= end ? start : Infinity;
}
function obstruction(o, v) {
  let t = v[1] < 0 ? -o[1] / v[1] : Infinity;
  for (const b of blocks)
    t = Math.min(t, ray(o, v, [b.x - b.w, 0, b.z - b.d], [b.x + b.w, b.h, b.z + b.d]));
  return t;
}
