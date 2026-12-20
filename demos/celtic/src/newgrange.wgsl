import package::engine::view::{eng,ray};
import package::engine::noise::{fbm,gnoise};
import package::engine::hash::hash21;
import package::motifs::{s,triangle,triskele};

// Positive distance inside the gallery. Each corbel overhangs the course
// below; the ceiling is closed with a single capstone.
fn chamber(p:vec3f)->f32 {
    let radius=max(max(abs(p.x),abs(p.z)),0.72*(abs(p.x)+abs(p.z)));
    var d=min(2.86-radius,4.52-p.y);
    for(var j=0;j<8;j++){
        let i=f32(j);
        d=min(d,max(2.6-0.27*i-radius,2.0+i*0.31-p.y));
    }
    let gallery=min(min(0.86-abs(p.x),2.23-p.y),min(p.z,9.0-p.z));
    let aperture=min(min(0.39-abs(p.x),0.19-abs(p.y-1.89)),p.z-8.6);
    return min(p.y,max(d,max(gallery,aperture)));
}
fn carving(p:vec3f)->f32 {
    let q=select(p.xy,p.zy,abs(p.x)>abs(p.z));
    let panel=vec2f(q.x-round(q.x/1.65)*1.65,q.y-1.01);
    return triskele(panel/0.77)*0.77;
}
fn masonry(p:vec3f)->f32 {
    let d=chamber(p);
    if d>0.12 {return d-0.065;}
    let a=select(p.x,p.z,abs(p.x)>abs(p.z) || p.z>2.86);
    let course=max(0.0,floor((p.y-2.0)/0.31)+1.0);
    let seam=abs(fract(a/1.65+0.5+0.37*course)-0.5);
    let bed=abs(fract((p.y-2.0)/0.31+0.5)-0.5);
    let gap=min(0.5-seam,select(1.0,bed*0.26,p.y>1.9));
    let chip=0.036*(1.0-smoothstep(0.0,0.035,gap));
    let groove=select(0.0,0.022*(1.0-smoothstep(0.0,0.03,carving(p))),p.z<2.86 && p.y<1.9);
    return d+chip+groove+0.029*gnoise(p*5.0);
}
// Project the roof-box rectangle onto the floor, air and backstone with
// the same rising sun. Its last ray comes to rest on the central spiral.
fn beam(p:vec3f,dawn:f32)->f32 {
    let q=abs(p.xy-vec2f((9.0-p.z)*(1.0-dawn)*0.085,1.89-(9.0-p.z)*mix(0.022,0.076,dawn)));
    return 1.0-smoothstep(-0.04,0.11,max(q.x-0.36,q.y-0.175));
}
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f{return triangle(i);}
@fragment fn fs(@builtin(position) px:vec4f)->@location(0) vec4f {
    let rd=ray(px.xy*eng.viewport.zw*vec2f(2.0,-2.0)+vec2f(-1.0,1.0));
    let ro=eng.eye.xyz;
    let dawn=smoothstep(2.0,3.8,s.cue.x+s.cue.y);
    let sun=vec3f(1.0,0.53,0.12)*(0.018+3.2*dawn);
    var t=0.0;
    var dust=0.0;
    for(var i=0;i<128;i++){
        let p=ro+rd*t;
        if p.z>9.18 {return vec4f(sun*5.0,1.0);}
        let d=masonry(p);
        if d<0.002 {break;}
        let step_len=min(0.55*d,0.31);
        dust+=beam(p+rd*step_len*0.5,dawn)*step_len;
        t+=step_len;
    }
    let p=ro+rd*t;
    let e=vec3f(0.004,0.0,0.0);
    let n=normalize(vec3f(masonry(p+e.xyy)-masonry(p-e.xyy),masonry(p+e.yxy)-masonry(p-e.yxy),masonry(p+e.yyx)-masonry(p-e.yyx)));
    let veins=fbm(p*14.0,4);
    let rock=mix(vec3f(0.35,0.26,0.19),vec3f(0.52,0.49,0.43),0.5+veins);
    let skylight=vec3f(0.13,0.2,0.31)*(0.31+0.82*max(dot(n,normalize(ro-p+vec3f(0.0,0.45,0.0))),0.0));
    let bounce=exp(-0.66*length(p-vec3f(0.0,1.0,-2.7)));
    let direct=beam(p,dawn)*(0.28+max(n.z,0.0));
    var c=rock*(skylight+sun*(0.26*bounce+direct))*(1.0+veins);
    if p.z<2.86 && p.y<1.9 {
        let line=1.0-smoothstep(0.012,0.033,carving(p));
        c=mix(c,vec3f(0.013)+sun*(direct+0.27*bounce)*(1.2+s.cue.z),line);
    }
    let mote=hash21(floor(px.xy*0.5+vec2f(0.0,eng.clock.x*3.0)));
    return vec4f(c+sun*dust*(0.095+0.27*pow(mote,63.0)),1.0);
}
