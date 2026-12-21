import package::engine::view::eng;

struct Settings {
    view:vec4f, // pan.xy, zoom, scene
    light:vec4f, // scene progress, music energy
}
@group(1) @binding(0) var<uniform> s:Settings;
@group(1) @binding(1) var design:texture_2d<f32>;
@group(1) @binding(2) var linear_tex:sampler;

fn triangle(i:u32)->vec4f {
    return vec4f(f32((i<<1u)&2u)*2.0-1.0,f32(i&2u)*2.0-1.0,0.0,1.0);
}
fn surface(pixel:vec2f)->vec2f {
    let xy=(pixel-0.5*eng.viewport.xy)*vec2f(2.0,-2.0)*eng.viewport.w;
    return xy/s.view.z+s.view.xy;
}
fn mask(p:vec2f)->vec4f {
    return textureSampleLevel(design,linear_tex,p*vec2f(0.25,0.5)+0.5,0.0);
}
fn relief(p:vec2f,depth:f32)->vec3f {
    let d=vec2f(0.003,0.0);
    let dx=mask(p+d).a-mask(p-d).a;
    let dy=mask(p+d.yx).a-mask(p-d.yx).a;
    return normalize(vec3f(dx*depth,dy*depth,1.0));
}
