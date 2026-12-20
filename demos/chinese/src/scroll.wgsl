struct Settings { camera:vec4f, scene:vec4f, joint:vec4f }
@group(1) @binding(0) var<uniform> s:Settings;
@group(1) @binding(1) var planes:texture_2d_array<f32>;
@group(1) @binding(2) var brush:sampler;
@vertex fn vs(@builtin(vertex_index)i:u32)->@builtin(position) vec4f{
    return vec4f(f32((i<<1u)&2u)*2.-1.,f32(i&2u)*2.-1.,0.,1.);
}
fn plate(p:vec2f,i:i32)->vec4f{
    return textureSampleLevel(planes,brush,p/vec2f(640.,400.),i,0.);
}
fn over(c:vec3f,v:vec4f)->vec3f{return mix(c,v.rgb,v.a);}
fn hash(p:vec2f)->f32{
    let a=fract(vec3f(p.xyx)*0.1031);
    let b=a+dot(a,a.yzx+33.33);
    return fract((b.x+b.y)*b.z);
}
fn noise(p:vec2f)->f32{
    let a=floor(p);let b=smoothstep(vec2f(0.),vec2f(1.),fract(p));
    return mix(mix(hash(a),hash(a+vec2f(1.,0.)),b.x),mix(hash(a+vec2f(0.,1.)),hash(a+1.),b.x),b.y);
}
@fragment fn fs(@builtin(position) pos:vec4f)->@location(0) vec4f{
    let size=s.scene.xy;
    let p=s.camera.xy+(pos.xy-size*0.5)/(s.camera.z*max(size.x/640.,size.y/400.));
    let c=paint(p,s.camera.w,s.scene.z,s.scene.w);
    return vec4f(c*(0.96+0.08*hash(floor(p*2.5))),1.);
}
