struct Settings {
    view: vec4f, // drag, zoom, movement
    basis: vec4f,
    sites: array<vec4f,18>,
    wave: array<vec4f,25>,
}
@group(1) @binding(0) var<uniform> s: Settings;
fn rot(a:f32)->mat2x2f {return mat2x2f(cos(a),sin(a),-sin(a),cos(a));}
fn segment(p:vec2f,a:vec2f,b:vec2f)->f32 {
    let d=b-a;
    return length(p-a-d*clamp(dot(p-a,d)/dot(d,d),0.0,1.0));
}
