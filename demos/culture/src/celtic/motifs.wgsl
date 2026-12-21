struct Settings {
    cue:vec4f, // chapter, progress, audio energy, beat
    braid:vec4f, // lift, half thickness, winding, radial excursion
    rows:vec4f, // first centre, pitch, stroke spacing, letters per aicme
    strokes:array<vec4f,4>,
    lobes:array<vec4f,3>,
}
@group(1) @binding(0) var<uniform> s:Settings;

fn triangle(i:u32)->vec4f {
    return vec4f(f32((i<<1u)&2u)*2.0-1.0,f32(i&2u)*2.0-1.0,0.0,1.0);
}

// Three Archimedean scrolls. Measure radial phase modulo one turn.
fn triskele(p:vec2f)->f32 {
    var d=1.0;
    for(var i=0;i<3;i++){
        let b=s.lobes[i];
        let q=vec2f(dot(p,b.xy),dot(p,b.zw))-vec2f(0.49,0.0);
        let r=length(q);
        let phase=r*6.2-atan2(q.y,q.x+0.00001)/6.2831853;
        let wire=abs(fract(phase+0.5)-0.5)/6.2;
        d=min(d,max(r-0.425,wire));
    }
    return d;
}
