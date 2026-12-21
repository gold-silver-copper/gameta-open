"use strict";
const canvas = document.querySelector("#world"),
  gl = canvas.getContext("webgl2", { antialias: true });
if (!gl) throw Error("WebGL 2 required");
const hud = document.querySelector("#overlay"),
  ctx = hud.getContext("2d");
const { sin, cos, hypot, min, max, PI } = Math;
const plus = (a, b, k = 1) => [a[0] + k * b[0], a[1] + k * b[1], a[2] + k * b[2]];
const unit = (a) => a.map((x) => x / (hypot(...a) || 1));
const cross = ([a, b, c], [x, y, z]) => [b * z - c * y, c * x - a * z, a * y - b * x];
const rgb = (c) => [(c >> 16) & 255, (c >> 8) & 255, c & 255].map((x) => x / 255);
const up = [0, 1, 0],
  right = [1, 0, 0],
  ahead = [0, 0, 1];
const prog = gl.createProgram();
function shader(type, code) {
  const s = gl.createShader(type);
  gl.shaderSource(s, "#version 300 es\n" + code);
  gl.compileShader(s);
  if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(s));
  gl.attachShader(prog, s);
}
shader(
  gl.VERTEX_SHADER,
  `
layout(location=0) in vec3 p;
layout(location=1) in vec3 n;
layout(location=2) in vec3 c;
uniform vec3 eye,side,top,look;
uniform vec2 lens;
out vec3 pos,normal,tint;
void main(){
 vec3 d=p-eye;float z=dot(d,look);
 gl_Position=vec4(vec2(dot(d,side),dot(d,top))*lens,1.0004*z-.046,z);
 pos=p;normal=n;tint=c;
}`,
);
shader(
  gl.FRAGMENT_SHADER,
  `
precision highp float;
in vec3 pos,normal,tint;
uniform vec3 sky,eye;
uniform float mist,flash;
uniform vec4 cover[16];
uniform float height[16];
uniform int walls,trial;
uniform vec3 actors[8];
out vec4 color;
float grain(vec3 p){p=fract(p*.1031);p+=dot(p,p.yzx+33.33);return fract((p.x+p.y)*p.z);}
void main(){
 vec3 d=pos-eye;float dist=length(d);
 vec3 sun=normalize(vec3(-.6,.85,.55));
 float beam=max(0.,dot(normalize(d),sun));
 vec3 haze=sky*(1.-.44*max(0.,d.y/dist))+vec3(1.,.73,.46)*pow(beam,9.)*.46;
 if(tint.r<0.){color=vec4(haze+smoothstep(.998,.999,beam),1.);return;}
 float light=.52+.16*normal.y+.42*max(0.,dot(normal,sun));
 vec3 albedo=tint*(light+.055*(grain(floor(pos*110.))-.5)+.038*(grain(floor(pos*5.))-.5));
 albedo*=.83+.17*smoothstep(0.,.55,pos.y);
 if(pos.y<.002 && normal.y>.99){
  // Intersect the ray towards the sun with the horizontal footprint of each wall.
  float shade=0.;
  for(int i=0;i<16;i++){
   if(i>=walls)break;
   vec2 delta=cover[i].xy-pos.xz;
   vec2 mid=delta/sun.xz, span=cover[i].zw/abs(sun.xz);
   vec2 lo=mid-span,hi=mid+span;
   float lengthInside=min(height[i]/sun.y,min(hi.x,hi.y))-max(0.,max(lo.x,lo.y));
   shade=max(shade,smoothstep(-.16,.08,lengthInside));
  }
  albedo*=1.-.37*shade;
  if(trial==1||trial==4){
   float ripple=sin(pos.z*35.+sin(pos.x*6.))*.02;
   albedo=mix(albedo,sky,.22)+ripple+pow(1.-abs(d.y/dist),6.)*.16;
  }
  vec2 uv=abs(fract(pos.xz*.5+.5)-.5);
  albedo*=1.-.23*(1.-smoothstep(.002,.009,min(uv.x,uv.y)));
 }
 if(normal.y>.99)for(int i=0;i<8;i++){
  vec3 offset=pos-actors[i];
  albedo*=.46+.54*smoothstep(.08,.74,length(offset*vec3(1.,2.,.84)));
 }
 if(tint.r>1.5)albedo=tint-vec3(2.,0.,0.);
 else albedo+=vec3(1.,.48,.2)*flash/(1.+dist*dist);
 color=vec4(mix(albedo,haze,1.-exp(-mist*dist*dist)),1.);
}`,
);
gl.linkProgram(prog);
if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(prog));
gl.useProgram(prog);
gl.enable(gl.DEPTH_TEST);
const loc = (name) => gl.getUniformLocation(prog, name);
const uniform = (name, v) => gl.uniform3fv(loc(name), v);
const fixed = gl.createBuffer(),
  moving = gl.createBuffer();
let vertices = [],
  count,
  accent;
function box(o, w, h, d, c, axes = [right, up, ahead], glow = false) {
  const col = c === -1 ? [-1, 0, 0] : rgb(c);
  if (glow) col[0] += 2;
  const half = [w, h, d].map((a, i) => axes[i].map((v) => a * v * 0.5));
  for (let j = 0; j < 3; j++)
    for (const s of [-1, 1]) {
      const n = axes[j].map((v) => v * s),
        center = plus(o, half[j], s),
        u = half[(j + 1) % 3],
        v = half[(j + 2) % 3];
      const a = plus(center, u),
        b = plus(center, u, -1);
      const corners = [plus(a, v), plus(b, v), plus(b, v, -1), plus(a, v, -1)];
      for (const i of [0, 1, 2, 0, 2, 3]) vertices.push(...corners[i], ...n, ...col);
    }
}
function limb(a, b, r, c, width = r) {
  const axis = plus(b, a, -1),
    f = unit(axis),
    x = unit(cross(Math.abs(f[1]) > 0.95 ? ahead : up, f));
  box(plus(a, axis, 0.5), width, r, hypot(...axis) + 0.025, c, [x, cross(f, x), f]);
}
function build() {
  vertices = [];
  accent = parseInt(spec[3].slice(1), 16);
  gl.uniform1i(loc("trial"), mode);
  gl.uniform1i(loc("walls"), blocks.length);
  gl.uniform4fv(
    loc("cover[0]"),
    blocks.flatMap((b) => [b.x, b.z, b.w, b.d]),
  );
  gl.uniform1fv(
    loc("height[0]"),
    blocks.map((b) => b.h),
  );
  const wall = spec[5],
    dark = spec[6];
  box([0, 0, 0], 110, 110, 110, -1);
  box([0, -0.2, 0], 85, 0.4, 85, wall);
  blocks.forEach(({ x, z, w, d, h }, i) => {
    box([x, h / 2, z], 2 * w, h, 2 * d, i % 3 ? dark : wall);
    box([x, h - 0.09, z], 2 * w + 0.015, 0.095, 2 * d + 0.015, accent, undefined, true);
    box([x, 0.1, z], 2 * w + 0.02, 0.2, 2 * d + 0.02, 0x333c42);
    for (const a of [-1, 1])
      for (const b of [-1, 1])
        box([x + a * (w - 0.05), h / 2, z + b * (d - 0.05)], 0.12, h, 0.12, 0x414949);
    if (i >= 4)
      for (let n = 0; n < 4; n++)
        box([x - 0.27 + n * 0.18, h * 0.58, z - d - 0.015], 0.09, 0.24, 0.03, accent);
  });
  for (let s of [-1, 1]) {
    box([s * 1.75, 0.003, 0], 0.045, 0.005, 32, accent);
    for (let j = -15; j < 16; j += 2) {
      box([s * 1.55, 0.003, j], 0.18, 0.005, 0.07, 0xffffee);
      box([s * 15.95, 2, j], 0.1, 4, 0.16, wall);
    }
  }
  for (let j = 0; j < 80; j++) {
    const a = j * 2.4,
      r = 32 + 6 * sin(j * 19),
      x = sin(a) * r,
      z = cos(a) * r,
      h = 7 + 5 * sin(9 * j) + 3 * cos(13 * j);
    if (mode === 4) {
      for (let k = 0; k < 5; k++) box([x, h * k * 0.18, z], 6 - k, h * 0.27, 6 - k, wall);
    } else {
      box([x, h / 2, z], 4, h, 4, dark);
      for (let k = 2; k < h; k += 1.6)
        box([x, k, z], 4.02, 0.3, 4.02, j % 4 ? wall : accent, undefined, j % 4 === 0);
    }
  }
  for (let n = -14; n <= 14; n += 7) {
    if (mode === 1 || mode === 3) {
      box([0, 6, n], 34, 0.55, 1, dark);
      box([0, 5.7, n], 20, 0.08, 0.28, accent, undefined, true);
      for (const x of [-15.9, 15.9]) box([x, 4.9, n], 0.25, 2.2, 1, dark);
    } else if (mode === 0) {
      box([n, 5, 16], 0.54, 5, 0.6, wall);
      box([n, 7, 16], 7, 0.3, 0.6, wall);
      limb([n, 7, 16], [n + 3, 4, 16], 0.26, dark);
    }
  }
  // Skyline silhouettes stay outside the playable volume.
  if (mode === 2)
    for (const s of [-1, 1]) {
      const x = s * 13,
        z = 19,
        h = 15 + s * 3;
      box([x, h / 2, z], 0.7, h, 0.7, accent);
      box([x - s * 6, h, z], 21, 0.67, 0.8, accent);
      limb([x, h + 3, z], [x - s * 16, h, z], 0.097, dark);
      limb([x, h, z], [x, h + 3, z], 0.25, dark);
      limb([x - s * 10, h, z], [x - s * 10, h - 4, z], 0.065, dark);
      box([x - s * 10, h - 4, z], 2, 0.82, 1, dark);
    }
  if (mode === 3)
    for (let j = 0; j < 32; j++) {
      const a = (j * PI) / 16,
        X = [cos(a), 0, -sin(a)],
        Z = [sin(a), 0, cos(a)];
      box([4 * Z[0], 5, 4 * Z[2]], 0.71, 0.14, 0.56, accent, [X, up, Z], true);
      box([4 * Z[0], 5.4, 4 * Z[2]], 0.79, 0.68, 0.71, dark, [X, up, Z]);
    }
  if (mode === 1)
    for (let j = -3; j <= 3; j++)
      for (const s of [-1, 1]) {
        limb([s * 12, 2.8, j * 4], [s * 9, 6, j * 4], 0.32, dark);
        if (j === 0) box([s * 9, 5.9, 0], 0.34, 0.37, 32, dark);
      }
  if (goal && mode !== 1) {
    const [x, z, y] = goal;
    for (let n = 0; n < 40; n++) {
      let a = (n * PI) / 20,
        r = mode === 3 ? 3 : 1.6;
      box([x + r * cos(a), y + 0.013, z + r * sin(a)], 0.14, 0.025, 0.14, accent, undefined, true);
    }
  }
  count = vertices.length / 9;
  gl.bindBuffer(gl.ARRAY_BUFFER, fixed);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(vertices), gl.STATIC_DRAW);
  vertices = [];
}
function batch(buffer, n) {
  gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
  for (let j = 0; j < 3; j++) {
    gl.enableVertexAttribArray(j);
    gl.vertexAttribPointer(j, 3, gl.FLOAT, false, 36, j * 12);
  }
  gl.drawArrays(gl.TRIANGLES, 0, n);
}
function render(eye, F, R, U, fov, flash) {
  if (canvas.width !== innerWidth || canvas.height !== innerHeight) {
    canvas.width = hud.width = innerWidth;
    canvas.height = hud.height = innerHeight;
    gl.viewport(0, 0, innerWidth, innerHeight);
  }
  const actors = [[p.x, p.y, p.z], ...bots.map((b) => [b.x, b.y, b.z])];
  while (actors.length < 8) actors.push([0, -100, 0]);
  uniform("actors[0]", actors.flat());
  uniform("eye", eye);
  uniform("side", R);
  uniform("top", U);
  uniform("look", F);
  uniform("sky", rgb(spec[4]));
  gl.uniform1f(loc("mist"), [0.00075, 0.0012, 0.00062, 0.001, 0.002][mode]);
  gl.uniform1f(loc("flash"), flash);
  gl.uniform2f(loc("lens"), (fov * innerHeight) / innerWidth, fov);
  gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  batch(fixed, count);
  gl.bindBuffer(gl.ARRAY_BUFFER, moving);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(vertices), gl.DYNAMIC_DRAW);
  batch(moving, vertices.length / 9);
  vertices = [];
}
