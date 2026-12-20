import package::engine::view::eng;
import package::engine::noise::fbm;
import package::engine::hash::hash21;
struct Settings {
    time:vec4f, // chapter, chapter progress, seconds, music
    lens:vec4f, // pan, zoom and aspect
    design:vec4f,
    letters:array<vec4u,2>,
}
@group(1) @binding(0) var<uniform> s:Settings;
fn vertex(i:u32)->vec4f {
    return vec4f(f32((i<<1u)&2u)*2.0-1.0,f32(i&2u)*2.0-1.0,0.0,1.0);
}
fn plane(pixel:vec4f)->vec2f {return (pixel.xy*eng.viewport.zw-0.5)*vec2f(2.0*s.lens.w,-2.0);}
fn rot(a:f32)->mat2x2f {return mat2x2f(cos(a),sin(a),-sin(a),cos(a));}
fn marble(p:vec2f)->vec3f {
    let grain=fbm(vec3f(p*vec2f(1.0,2.7),3.2),4);
    let veins=exp(-24.0*abs(sin(p.x*1.8+p.y*3.1+grain*2.8)));
    return mix(vec3f(0.9,0.81,0.68),vec3f(0.38,0.33,0.29),veins*0.54)+grain*0.13+0.085*hash21(floor(p*480.0));
}
