import package::engine::view::eng;
import package::engine::hash::hash21;
import package::engine::noise::fbm;
struct Settings {
    lens:vec4f, // pan, magnification, bar
    roll:vec4f, // radius, circumference, travel, angle
    light:vec4f, // spectrum, pulse, seconds, wedges written
}
@group(1) @binding(0) var<uniform> s:Settings;
@group(1) @binding(1) var<storage,read> shapes:array<vec4f>;
const FIRE=vec3f(1.0,0.26,0.034);
const GOLD=vec3f(1.3,0.68,0.15);
fn uv(pix:vec4f)->vec2f {
    return (pix.xy-0.5*eng.viewport.xy)*vec2f(2.0,-2.0)*eng.viewport.w/s.lens.z+s.lens.xy;
}
fn ink(d:f32)->f32{return 1.0-smoothstep(-0.003,0.003,d);}
fn grit(p:vec2f)->f32{return 0.86+0.25*hash21(floor(p*380.0))+0.24*fbm(vec3f(p*12.0,5.0),4);}
fn turn(a:f32)->mat2x2f{return mat2x2f(cos(a),sin(a),-sin(a),cos(a));}
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {
    return vec4f(f32((i<<1u)&2u)*2.0-1.0,f32(i&2u)*2.0-1.0,0.5,1.0);
}
