// Ten Days Out: a tiny WebGL1 box renderer of our own. Vertex = pos3 nrm3 col3 emissive1.
(function (root) {
'use strict';
const M4 = {
  mul: function (a, b) { const o = new Float32Array(16); for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) { let s = 0; for (let k = 0; k < 4; k++) s += a[k * 4 + r] * b[c * 4 + k]; o[c * 4 + r] = s; } return o; },
  persp: function (fy, a, n, f) { const t = 1 / Math.tan(fy / 2); return new Float32Array([t / a, 0, 0, 0, 0, t, 0, 0, 0, 0, (f + n) / (n - f), -1, 0, 0, 2 * f * n / (n - f), 0]); },
  look: function (e, t) { let z = [e[0] - t[0], e[1] - t[1], e[2] - t[2]]; let l = Math.hypot(z[0], z[1], z[2]); z = z.map(function (v) { return v / l; });
    let x = [z[2], 0, -z[0]]; l = Math.hypot(x[0], x[2]) || 1; x = [x[0] / l, 0, x[2] / l]; const y = [z[1] * x[2] - z[2] * x[1], z[2] * x[0] - z[0] * x[2], z[0] * x[1] - z[1] * x[0]];
    return new Float32Array([x[0], y[0], z[0], 0, x[1], y[1], z[1], 0, x[2], y[2], z[2], 0, -(x[0] * e[0] + x[1] * e[1] + x[2] * e[2]), -(y[0] * e[0] + y[1] * e[1] + y[2] * e[2]), -(z[0] * e[0] + z[1] * e[1] + z[2] * e[2]), 1]); },
  basis: function (yaw, x, y, z) { const c = Math.cos(yaw), s = Math.sin(yaw); return new Float32Array([c, 0, s, 0, 0, 1, 0, 0, -s, 0, c, 0, x, y, z, 1]); },
  T: function (x, y, z) { return new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1]); },
  rz: function (a) { const c = Math.cos(a), s = Math.sin(a); return new Float32Array([c, s, 0, 0, -s, c, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]); },
  rx: function (a) { const c = Math.cos(a), s = Math.sin(a); return new Float32Array([1, 0, 0, 0, 0, c, s, 0, 0, -s, c, 0, 0, 0, 0, 1]); },
  ry: function (a) { const c = Math.cos(a), s = Math.sin(a); return new Float32Array([c, 0, -s, 0, 0, 1, 0, 0, s, 0, c, 0, 0, 0, 0, 1]); },
  align: function (p, d) { const l = Math.hypot(d[0], d[1], d[2]) || 1; const x = [d[0] / l, d[1] / l, d[2] / l]; let z = [-x[2], 0, x[0]]; const zl = Math.hypot(z[0], z[2]) || 1; z = [z[0] / zl, 0, z[2] / zl];
    const y = [z[1] * x[2] - z[2] * x[1], z[2] * x[0] - z[0] * x[2], z[0] * x[1] - z[1] * x[0]]; return new Float32Array([x[0], x[1], x[2], 0, y[0], y[1], y[2], 0, z[0], z[1], z[2], 0, p[0], p[1], p[2], 1]); },
};
function Mesh(cap) { this.a = new Float32Array((cap || 4096) * 10); this.n = 0; }
Mesh.prototype.clear = function () { this.n = 0; };
Mesh.prototype.v = function (x, y, z, nx, ny, nz, r, g, b, e) {
  if ((this.n + 1) * 10 > this.a.length) { const b2 = new Float32Array(this.a.length * 2); b2.set(this.a); this.a = b2; }
  const a = this.a, i = this.n * 10; a[i] = x; a[i + 1] = y; a[i + 2] = z; a[i + 3] = nx; a[i + 4] = ny; a[i + 5] = nz; a[i + 6] = r; a[i + 7] = g; a[i + 8] = b; a[i + 9] = e; this.n++;
};
// Box centred (cx,cy,cz), half extents (hx,hy,hz), through matrix M (or none).
Mesh.prototype.box = function (M, cx, cy, cz, hx, hy, hz, col, e) {
  const c = [cx, cy, cz], h = [hx, hy, hz]; e = e || 0;
  for (let ax = 0; ax < 3; ax++) for (let sg = -1; sg <= 1; sg += 2) {
    const u = (ax + 1) % 3, w = (ax + 2) % 3; const n = [0, 0, 0]; n[ax] = sg;
    const shade = ax === 1 ? (sg > 0 ? 1 : 0.6) : (ax === 0 ? 0.9 : 0.82);
    const q = []; const s4 = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
    for (const s of s4) { const p = c.slice(); p[ax] += sg * h[ax]; p[u] += s[0] * h[u]; p[w] += s[1] * h[w]; q.push(p); }
    let nn = n;
    if (M) { for (let k = 0; k < 4; k++) { const p = q[k]; q[k] = [M[0] * p[0] + M[4] * p[1] + M[8] * p[2] + M[12], M[1] * p[0] + M[5] * p[1] + M[9] * p[2] + M[13], M[2] * p[0] + M[6] * p[1] + M[10] * p[2] + M[14]]; }
      nn = [M[0] * n[0] + M[4] * n[1] + M[8] * n[2], M[1] * n[0] + M[5] * n[1] + M[9] * n[2], M[2] * n[0] + M[6] * n[1] + M[10] * n[2]]; }
    const r = col[0] * (e ? 1 : shade * 0.15 + 0.85), g = col[1] * (e ? 1 : shade * 0.15 + 0.85), b = col[2] * (e ? 1 : shade * 0.15 + 0.85);
    for (const k of [0, 1, 2, 0, 2, 3]) this.v(q[k][0], q[k][1], q[k][2], nn[0], nn[1], nn[2], r, g, b, e);
  }
};
Mesh.prototype.aabb = function (x0, y0, z0, x1, y1, z1, col, e) { this.box(null, (x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2, (x1 - x0) / 2, (y1 - y0) / 2, (z1 - z0) / 2, col, e); };
const VS = 'attribute vec3 p;attribute vec3 n;attribute vec3 c;attribute float e;uniform mat4 vp;varying vec3 vc;varying vec3 vn;varying vec3 vw;varying float ve;void main(){vc=c;vn=n;vw=p;ve=e;gl_Position=vp*vec4(p,1.);}';
const FS = 'precision mediump float;varying vec3 vc;varying vec3 vn;varying vec3 vw;varying float ve;uniform vec3 sun;uniform vec3 sunc;uniform vec3 amb;uniform vec3 fog;uniform vec3 eye;uniform vec2 fr;' +
  'void main(){vec3 nn=normalize(vn);float d=max(dot(nn,sun),0.);vec3 l=amb*(0.7+0.3*nn.y)+sunc*d;' +
  'float g=fract(sin(dot(floor(vw.xz*3.0+vw.y*2.0),vec2(12.9898,78.233)))*43758.5);vec3 col=vc*(0.94+0.12*g)*l;col=mix(col,vc,ve);' +
  'float f=clamp((distance(vw,eye)-fr.x)/(fr.y-fr.x),0.,1.);gl_FragColor=vec4(mix(col,fog,f*f*(1.-ve*0.6)),1.);}';
function Renderer(canvas) {
  const gl = canvas.getContext('webgl', { antialias: true }); if (!gl) throw new Error('WebGL unavailable');
  this.gl = gl; const sh = function (t, s) { const o = gl.createShader(t); gl.shaderSource(o, s); gl.compileShader(o); if (!gl.getShaderParameter(o, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(o)); return o; };
  const pr = gl.createProgram(); gl.attachShader(pr, sh(gl.VERTEX_SHADER, VS)); gl.attachShader(pr, sh(gl.FRAGMENT_SHADER, FS)); gl.linkProgram(pr); gl.useProgram(pr); this.pr = pr;
  this.loc = {}; for (const a of ['p', 'n', 'c', 'e']) this.loc[a] = gl.getAttribLocation(pr, a);
  for (const u of ['vp', 'sun', 'sunc', 'amb', 'fog', 'eye', 'fr']) this.loc[u] = gl.getUniformLocation(pr, u);
  this.sbuf = gl.createBuffer(); this.sn = 0; this.dbuf = gl.createBuffer(); gl.enable(gl.DEPTH_TEST);
}
Renderer.prototype.setStatic = function (mesh) { const gl = this.gl; gl.bindBuffer(gl.ARRAY_BUFFER, this.sbuf); gl.bufferData(gl.ARRAY_BUFFER, mesh.a.subarray(0, mesh.n * 10), gl.STATIC_DRAW); this.sn = mesh.n; };
Renderer.prototype.bind = function (buf) { const gl = this.gl, L = this.loc; gl.bindBuffer(gl.ARRAY_BUFFER, buf);
  gl.enableVertexAttribArray(L.p); gl.vertexAttribPointer(L.p, 3, gl.FLOAT, false, 40, 0); gl.enableVertexAttribArray(L.n); gl.vertexAttribPointer(L.n, 3, gl.FLOAT, false, 40, 12);
  gl.enableVertexAttribArray(L.c); gl.vertexAttribPointer(L.c, 3, gl.FLOAT, false, 40, 24); gl.enableVertexAttribArray(L.e); gl.vertexAttribPointer(L.e, 1, gl.FLOAT, false, 40, 36); };
Renderer.prototype.begin = function (w, h, env) { const gl = this.gl, L = this.loc; gl.viewport(0, 0, w, h); gl.clearColor(env.fog[0], env.fog[1], env.fog[2], 1); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  gl.uniform3fv(L.sunc, env.sunc); gl.uniform3fv(L.amb, env.amb); gl.uniform3fv(L.fog, env.fog); };
Renderer.prototype.pass = function (vp, eye, sun, fr) { const gl = this.gl, L = this.loc; gl.uniformMatrix4fv(L.vp, false, vp); gl.uniform3fv(L.eye, eye); gl.uniform3fv(L.sun, sun); gl.uniform2fv(L.fr, fr); };
Renderer.prototype.drawStatic = function () { if (!this.sn) return; this.bind(this.sbuf); this.gl.drawArrays(this.gl.TRIANGLES, 0, this.sn); };
Renderer.prototype.drawMesh = function (m) { if (!m.n) return; const gl = this.gl; this.bind(this.dbuf); gl.bufferData(gl.ARRAY_BUFFER, m.a.subarray(0, m.n * 10), gl.STREAM_DRAW); gl.drawArrays(gl.TRIANGLES, 0, m.n); };
Renderer.prototype.clearDepth = function () { this.gl.clear(this.gl.DEPTH_BUFFER_BIT); };
root.R = { M4: M4, Mesh: Mesh, Renderer: Renderer };
})(this);
