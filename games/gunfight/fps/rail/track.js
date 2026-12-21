"use strict";
// The camera rides the car. Positive Z looks across the gap, X follows the rails.
const gl = scene.getContext("webgl2"),
  ctx = glass.getContext("2d"),
  { cos, sin, hypot, min, max, abs, PI } = Math;
const program = gl.createProgram();
function compile(type, src) {
  const s = gl.createShader(type);
  gl.shaderSource(s, "#version 300 es\n" + src);
  gl.compileShader(s);
  if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(s));
  gl.attachShader(program, s);
}
compile(
  gl.VERTEX_SHADER,
  `
layout(location=0) in vec3 base;
layout(location=1) in mat3 axis;
layout(location=4) in vec3 tint;
uniform mat3 view;
uniform vec3 eye;
uniform vec2 lens;
out vec3 color,pos;
void main(){
 int i=gl_VertexID/6,j=(i+1)%3,k=(i+2)%3; i%=3;
 float signFace=gl_VertexID<18?1.:-1.;
 int corner=int[6](0,1,2,0,2,3)[gl_VertexID%6];
 pos=base+.5*(axis[i]*signFace+axis[j]*(corner==0||corner==3?-1.:1.)+axis[k]*(corner<2?-1.:1.));
 vec3 normal=normalize(axis[i])*signFace;
 color=tint*(.48+.19*normal.y+vec3(.67,.49,.23)*max(0.,dot(normal,normalize(vec3(.6,.45,.7)))));
 vec3 d=transpose(view)*(pos-eye);gl_Position=vec4(d.xy*lens,d.z*1.0002-.042,d.z);
}`,
);
compile(
  gl.FRAGMENT_SHADER,
  `
precision highp float;
in vec3 color,pos;
uniform vec3 eye;
out vec4 pixel;
void main(){vec3 d=pos-eye;vec3 n=normalize(d);float sun=max(0.,dot(n,normalize(vec3(.32,.21,1.))));
 vec3 haze=mix(vec3(1.,.64,.38),vec3(.28,.26,.46),smoothstep(-.09,.47,n.y))+vec3(1.,.77,.38)*(pow(sun,21.)*.58+smoothstep(.997,.998,sun));
 vec3 c=mix(color,haze,1.-exp(-.0048*length(d)));
 if(color.r<0.)c=haze;
 float noise=fract(52.982*fract(dot(gl_FragCoord.xy,vec2(.06711,.00584))));
 pixel=vec4(c+.033*(noise-.5),1.);
}`,
);
gl.linkProgram(program);
if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(program));
gl.useProgram(program);
gl.enable(gl.DEPTH_TEST);
const loc = (x) => gl.getUniformLocation(program, x),
  instances = new Float32Array(15 * 4096);
let size = 0;
gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
for (let i = 0; i < 5; i++) {
  gl.enableVertexAttribArray(i);
  gl.vertexAttribPointer(i, 3, gl.FLOAT, false, 60, i * 12);
  gl.vertexAttribDivisor(i, 1);
}
const add = (a, b, k = 1) => a.map((v, i) => v + k * b[i]),
  mul = (v, k) => v.map((x) => x * k),
  unit = (v) => mul(v, 1 / (hypot(...v) || 1)),
  cross = ([x, y, z], [a, b, c]) => [y * c - z * b, z * a - x * c, x * b - y * a];
const X = [1, 0, 0],
  Y = [0, 1, 0],
  Z = [0, 0, 1],
  world = [X, Y, Z];
function box(x, y, z, w, h, d, col, axes = world) {
  instances.set(
    [
      x,
      y,
      z,
      ...mul(axes[0], w),
      ...mul(axes[1], h),
      ...mul(axes[2], d),
      col < 0 ? -1 : (col >> 16) / 255,
      ((col >> 8) & 255) / 255,
      (col & 255) / 255,
    ],
    size,
  );
  size += 15;
}
function link(a, b, w, c) {
  const d = add(b, a, -1),
    f = unit(d),
    r = unit(cross(abs(f[1]) > 0.95 ? Z : Y, f));
  box(...add(a, d, 0.5), w, w, hypot(...d) + 0.018, c, [r, cross(f, r), f]);
}
function present(eye, axes, lens) {
  if (scene.width !== innerWidth || scene.height !== innerHeight) {
    scene.width = glass.width = innerWidth;
    scene.height = glass.height = innerHeight;
    gl.viewport(0, 0, innerWidth, innerHeight);
  }
  gl.uniform3fv(loc("eye"), eye);
  gl.uniformMatrix3fv(loc("view"), false, axes.flat());
  gl.uniform2f(loc("lens"), (lens * innerHeight) / innerWidth, lens);
  gl.bufferData(gl.ARRAY_BUFFER, instances.subarray(0, size), gl.STREAM_DRAW);
  gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  gl.drawArraysInstanced(gl.TRIANGLES, 0, 36, size / 15);
  size = 0;
}
const ink = 0x262437,
  red = 0xd64a27,
  gold = 0xffc45e,
  steel = 0x626070;
function corridor(t) {
  box(0, 0, 0, 340, 340, 340, -1);
  box(0, -2.65, 0, 280, 0.3, 280, 0xa45139);
  for (let i = 0; i < 92; i++) {
    const x = ((i * 113 + t * 19) % 240) - 120,
      z = (i % 2 ? 1 : -1) * (35 + 32 * (1 + sin(i * 43))),
      h = 9 + 8 * cos(i * 17) + 6 * sin(i * 71);
    box(x, h * 0.5 - 4, z, 17, h + 6, 13, 0x894042);
    box(x, h - 2, z, 13, 5, 10, 0xb35a39);
  }
  for (let i = 0; i < 18; i++) {
    const x = i * 9 + ((t * 19) % 9) - 81;
    box(x, 2, 25, 0.22, 10, 0.25, ink);
    box(x, 6, 25, 0.34, 0.23, 4, ink);
    for (let z of [24, 26]) box(x, 6.2, z, 9, 0.06, 0.06, ink);
  }
  for (let z of [0, 16]) {
    for (let s of [-1, 1]) box(0, -2.3, z + s, 145, 0.22, 0.16, steel);
    for (let i = -40; i < 40; i++) box(i * 1.5 + ((t * 19) % 1.5), -2.45, z, 0.37, 0.17, 3.4, ink);
    for (let i = -5; i <= 5; i++) {
      const x = i * 13 + (z ? drift(t) : 0);
      box(x, -0.75, z, 12.9, 1.4, 3.8, z ? red : 0x316563);
      box(x, -0.24, z, 12.9, 0.12, 3.84, gold);
      for (let s of [-1, 1]) {
        box(x + s * 4, -1.75, z, 2, 0.9, 3.6, ink);
        box(x + s * 6.1, 0.01, z, 0.18, 0.03, 3.8, gold);
      }
      if (!z) for (let j = -6; j <= 6; j++) box(x + j, 0.002, z, 0.037, 0.01, 3.78, ink);
      if (!z && abs(i) > 1) {
        box(x, 1.2, z, 12, 2.4, 3.6, 0x3e5557);
        for (let j = -5; j <= 5; j++) box(x + j, 1.6, z, 0.8, 0.8, 3.7, ink);
      }
    }
  }
  for (let i = -4; i <= 4; i++) {
    const x = i * 11 + drift(t);
    box(x, 0.43, 17, 3, 0.86, 1.3, 0x675e56);
    box(x, 0.5, 17, 3.03, 0.13, 1.32, gold);
  }
}
