import package::engine::view::eng;
struct Settings { cue:vec4f, pan:vec4f, dims:vec4f }
@group(1) @binding(0) var<uniform> cfg:Settings;
const GOLD=vec3f(1.38,0.63,0.105);
const LAPIS=vec3f(0.013,0.053,0.24);
const FAIENCE=vec3f(0.025,0.53,0.5);
fn triangle(i:u32)->vec4f {
    return vec4f(f32((i<<1u)&2u)*2.-1.,f32(i&2u)*2.-1.,0.,1.);
}
fn screen(p:vec2f)->vec2f {
    return (p-0.5*eng.viewport.xy)*vec2f(2.,-2.)*eng.viewport.w*cfg.pan.z+cfg.pan.xy;
}
fn hash(p:vec2f)->f32 {
    var q=fract(p.xyx*vec3f(0.1031,0.1030,0.0973));
    q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);
}
fn noise(p:vec2f)->f32 {
    let i=floor(p);let x=fract(p);let f=x*x*(3.-2.*x);
    return mix(mix(hash(i),hash(i+vec2f(1,0)),f.x),mix(hash(i+vec2f(0,1)),hash(i+1.),f.x),f.y);
}
fn stone(p:vec2f)->f32 {
    let q=p+0.08*noise(p*4.);
    return 0.48+0.28*noise(p*7.)+0.19*noise(q*vec2f(14,125))+0.23*noise(q*400.)+0.16*hash(floor(p*760.));
}
fn line(p:vec2f,a:vec2f,b:vec2f)->f32 {
    let v=b-a;return length(p-a-v*clamp(dot(p-a,v)/dot(v,v),0.,1.));
}
// Signs in a two-unit square, positive y up. Negative inside the cut.
fn sign_cut(p:vec2f,id:i32)->f32 {
    let x=abs(p.x);let q=vec2f(x,p.y);
    if id==0 { // ankh: tapered loop and flaring stem
        let loop_d=abs(length(vec2f(p.x*(1.5-0.42*p.y),p.y-0.43))-0.396)-0.085;
        let cross_d=line(p,vec2f(-0.64,0),vec2f(0.64,0))-0.1;
        return min(loop_d,min(cross_d,line(p,vec2f(0),vec2f(0,-0.8))-0.08+0.095*p.y));
    }
    if id==1 { // djed, four superposed crossbars
        let j=clamp(round(p.y/0.245),0.,3.);
        let bars=max(abs(p.y-0.245*j)-0.076,x-0.45-0.048*j);
        return min(bars,max(abs(p.y+0.09)-0.81,x-0.21+0.094*p.y));
    }
    if id==2 { // wedjat, brow, falcon marking and returning curl
        let almond=abs(abs(p.y-0.14)-0.29+0.55*x*x)-0.069;
        var d=min(max(almond,x-0.76),length(p-vec2f(0,0.14))-0.19);
        d=min(d,max(abs(p.y-0.66+0.34*x*x)-0.073,x-0.91));
        d=min(d,line(p,vec2f(-0.18,-0.11),vec2f(-0.26,-0.78))-0.07);
        d=min(d,line(p,vec2f(0.05,-0.14),vec2f(0.39,-0.62))-0.062);
        let c=p-vec2f(0.55,-0.51);
        return min(d,max(abs(length(c)-0.19)-0.059,min(-c.y,-c.x)));
    }
    if id==3 { // scarab, divided wing cases, tibiae
        let shell=length(q*vec2f(1.27,0.94)+vec2f(0,0.1))-0.56;
        var d=max(shell,max(min(0.039-x,0.19-p.y),0.032-abs(p.y-0.23)));
        d=min(d,length(q-vec2f(0,0.55))-0.2);
        for(var i=-1;i<=1;i++) {
            let y=f32(i);let knee=vec2f(0.69,0.51*y);
            d=min(d,min(line(q,vec2f(0.32,0.29*y),knee),line(q,knee,vec2f(0.59+0.28*(1.-abs(y)),0.81*y-0.07)))-0.055);
        }
        return d;
    }
    return min(abs(length(p)-0.69)-0.087,length(p)-0.21);
}
