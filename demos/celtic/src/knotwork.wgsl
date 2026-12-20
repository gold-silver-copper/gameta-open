import package::engine::view::{eng,ray};
import package::engine::noise::fbm;
import package::motifs::{s,triangle,triskele};

const GOLD=vec3f(1.5,0.71,0.095);
const JADE=vec3f(0.018,0.42,0.245);
const RUBY=vec3f(0.45,0.016,0.028);
const INK=vec3f(0.027,0.014,0.024);

// Two closed ribbons. Radial weave and height are in quadrature, so each
// crossing swaps the upper strand. Rounded rectangular cross sections.
fn weave(p:vec3f)->vec3f {
    let a=s.braid.z*atan2(p.y,p.x+0.000001);
    let lane=vec2f(length(p.xy)-0.807,p.z-0.096);
    let wave=vec2f(s.braid.w*sin(a),s.braid.x*cos(a));
    let w=vec2f(0.069,s.braid.y)-0.011;
    let q=abs(lane-wave)-w;
    let r=abs(lane+wave)-w;
    let a1=length(max(q,vec2f(0.0)))+min(max(q.x,q.y),0.0)-0.011;
    let a2=length(max(r,vec2f(0.0)))+min(max(r.x,r.y),0.0)-0.011;
    return select(vec3f(a2,0.0,r.x),vec3f(a1,1.0,q.x),a1<a2);
}
fn page(p:vec2f)->vec3f {
    let r=length(p);
    let border=max(abs(p.x)-0.71,abs(p.y));
    let paper=vec3f(0.97,0.68,0.35)*(1.0+0.21*fbm(vec3f(p*9.0,2.0),4));
    var c=paper;
    if border>1.04 && border<1.2 {
        let along=select(p.x,p.y,abs(p.x)-0.71>abs(p.y));
        let tooth=abs(fract(along*8.0)-0.5)*0.12;
        c=select(RUBY,GOLD,abs(abs(border-1.12)-tooth)<0.009 || abs(border-1.12)>0.068);
    }
    if r<1.043 {c=INK;}
    if r<0.566 {c=RUBY;}
    let boss=select(p/0.55,(abs(p)-vec2f(1.37,0.63))/0.32,abs(p.x)>1.04);
    if length(boss)<1.0 {
        let mark=triskele(boss);
        c=mix(GOLD,select(RUBY,JADE,abs(p.x)>1.04),smoothstep(0.024,0.042,mark));
        if length(boss)>0.93 {c=INK;}
    }
    if abs(r-0.558)<0.008 || abs(r-1.038)<0.007 {c=GOLD;}
    let a=atan2(p.y,p.x+0.00001);
    let bead=vec2f((fract(a*7.6394)-0.5)*0.064,r-0.45);
    if length(bead)<0.011 {c=paper;}
    return c;
}
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f{return triangle(i);}
@fragment fn fs(@builtin(position) px:vec4f)->@location(0) vec4f {
    let rd=ray(px.xy*eng.viewport.zw*vec2f(2.0,-2.0)+vec2f(-1.0,1.0));
    let ro=eng.eye.xyz;
    if rd.z>=-0.001 {return vec4f(INK,1.0);}
    let flat=ro-rd*(ro.z/rd.z);
    let light=normalize(vec3f(sin(eng.clock.x*0.48),0.74,1.1));
    var t=(0.176-ro.z)/rd.z;
    for(var i=0;i<64;i++){
        let p=ro+t*rd;
        if p.z<0.016 {break;}
        let hit=weave(p);
        if hit.x<0.0008 {
            let e=vec3f(0.001,0.0,0.0);
            let n=normalize(vec3f(weave(p+e.xyy).x-weave(p-e.xyy).x,weave(p+e.yxy).x-weave(p-e.yxy).x,weave(p+e.yyx).x-weave(p-e.yyx).x));
            let glint=pow(max(dot(n,normalize(light-rd)),0.0),48.0);
            var metal=mix(JADE,GOLD,hit.y);
            if abs(hit.z+0.011)<0.004 {metal=INK;}
            if hit.z>0.0 {metal=GOLD;}
            let sheen=0.75+0.25*sin(25.0*p.x+eng.clock.x*1.7);
            return vec4f(metal*(0.32+max(dot(n,light),0.0)*sheen)+GOLD*glint*(2.0+s.cue.z),1.0);
        }
        t+=hit.x*0.34;
    }
    let stain=1.0-0.67*exp(-18.0*max(weave(flat+light*0.11).x,0.0));
    return vec4f(page(flat.xy)*stain/(1.0+0.14*dot(flat,flat)),1.0);
}
