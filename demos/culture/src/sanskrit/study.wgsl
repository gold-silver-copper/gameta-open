import package::engine::view::eng;
import package::engine::math::{PI,TAU,sat};
import package::engine::hash::{hash21,hash11};
import package::engine::noise::fbm;

struct Motion { cue:vec4f, lens:vec4f }
struct Design {
    triangles:array<vec4f,9>,
    houses:array<vec4f,27>,
    // (Sixteen glyphs of 48, in one row: WebGL2 has no arrays of arrays.)
    pens:array<vec4f,768>,
}
@group(1) @binding(0) var<uniform> m:Motion;
@group(1) @binding(1) var<uniform> design:Design;
const GOLD=vec3f(1.0,0.53,0.108);
const FIRE=vec3f(1.0,0.24,0.038);
const BLUE=vec3f(0.3,0.74,1.0);

fn rot(a:f32)->mat2x2f { return mat2x2f(cos(a),sin(a),-sin(a),cos(a)); }
fn seg(p:vec2f,a:vec2f,b:vec2f)->f32 {
    let v=b-a;
    return length(p-a-v*sat(dot(p-a,v)/max(1e-8,dot(v,v))));
}
fn line(d:f32,w:f32)->f32 {
    let aa=1.45*eng.viewport.w/m.lens.z;
    return 1.0-smoothstep(w-aa,w+aa,abs(d));
}
fn lamp(p:vec2f,t:f32)->vec3f {
    let f=0.88+0.07*sin(9.0*t)+0.05*sin(17.5*t);
    let q=p*vec2f(1.0,0.42)+vec2f(0.02*p.y*sin(t*7.0),0.0);
    let r=length(q);
    let wick=length(p*vec2f(0.4,1.0)+vec2f(0.0,0.12));
    return FIRE*f*(0.013/(0.009+dot(p,p))+4.2*exp(-r*53.0))
        +GOLD*(2.0*line(r,0.032*f)+line(wick-0.058,0.006));
}

// Fold each lotus into its fundamental wedge. Two nested cusps per petal.
fn lotus(r:f32,a:f32,count:f32,lo:f32,hi:f32)->f32 {
    let x=abs(fract(a*count/TAU+0.5)-0.5)*2.0;
    let y=(r-lo)/(hi-lo);
    let edge=abs(y-(1.0-pow(x,0.66)))*0.11;
    let inner=abs(y-(0.68-pow(x,0.74)))*0.11;
    return max(line(edge,0.004),0.6*line(inner,0.002))*step(0.0,y)*step(y,1.0);
}
fn gate(p:vec2f)->f32 {
    let q=vec2f(min(abs(p.x),abs(p.y)),max(abs(p.x),abs(p.y)));
    let jamb=seg(q,vec2f(0.108,0.83),vec2f(0.108,0.931));
    let lintel=seg(q,vec2f(0.108,0.931),vec2f(0.183,0.931));
    let wall=seg(q,vec2f(0.108,0.83),vec2f(0.83,0.83));
    return min(min(jamb,lintel),wall);
}
fn lattice(p:vec2f,n:i32)->vec2f {
    let q=vec2f(abs(p.x),p.y)/0.52;
    var d=2.0;
    var layers=0.0;
    for(var i=0;i<n;i++){
        let b=design.triangles[i];
        let top=vec2f(0.0,b.y);
        let side=vec2f(b.z,b.x);
        d=min(d,min(seg(q,top,side),seg(q,vec2f(0.0,b.x),side)));
        let v=(q.y-b.y)/(b.x-b.y);
        if v>0.0 && v<1.0 && q.x<v*b.z {layers+=1.0;}
    }
    return vec2f(d*0.52,layers);
}
fn bronze(uv:vec2f,t:f32,s:i32,u:f32)->vec3f {
    // From bindu through the interlocks and lotus courts to the four doors.
    let mag=array<f32,5>(0.23,0.62,0.81,1.08,1.04)[s];
    let tilt=select(0.12,0.56,s==3)*sin(t*0.14);
    let ray=normalize(vec3f(0.09,tilt,-1.0));
    let xy=rot(0.06*sin(t*0.09))*uv*mag*(1.08-0.08*u);
    let eye=vec3f(xy,0.0)-ray*0.1;
    let count=select(9,clamp(1+i32(u*12.0),1,9),s==1);
    // Sphere trace the raised, round-section bronze wires over the lacquer.
    var p=eye;
    for(var j=0;j<14;j++){
        let wire=lattice(p.xy,count).x;
        let h=min(p.z,length(vec2f(wire,p.z-0.003))-0.0045);
        if h<0.00025 {break;}
        p+=ray*h;
    }
    let r=length(p.xy);
    let a=atan2(p.y,p.x);
    let fig=lattice(p.xy,count);
    let shine=pow(abs(cos(a*2.0+t*0.21)),8.0);
    let brushed=hash11(floor(r*1620.0));
    let light=0.54+0.29*shine+0.17*brushed;
    var c=vec3f(0.095,0.023,0.012)*light;
    if r<0.525 {c=mix(vec3f(0.072,0.009,0.006),vec3f(0.71,0.044,0.012),fract(fig.y*0.5)*2.0)*light;}
    let rings=min(min(abs(r-0.52),abs(r-0.53)),min(abs(r-0.65),abs(r-0.789)));
    let petals=lotus(r,a,8.0,0.53,0.65)+lotus(r,a,16.0,0.65,0.789);
    let g=gate(p.xy);
    let frame=max(line(g,0.005),line(g-0.021,0.003));
    let metal=frame+petals+line(rings,0.004)+line(fig.x,0.0036)*(0.45+p.z*92.0);
    c+=GOLD*(light+0.6*shine)*metal;
    c+=FIRE*(0.002/(r*r+0.001))+vec3f(4.0,2.4,0.8)*line(r,0.011+0.004*m.cue.w);
    c+=lamp(vec2f(abs(uv.x)-1.21,uv.y+0.36),t);
    return c;
}

// Draw only the occupied part of a glyph cell. An advancing clip point
// travels along each stroke rather than wiping the whole character.
fn pen(p:vec2f,id:i32,progress:f32)->f32 {
    if any(abs(p-0.5)>vec2f(0.62)) {return 1.0;}
    let n=i32(design.pens[id*48].x);
    var d=1.0;
    for(var i=1;i<=n;i++){
        let k=sat(progress*f32(n)-f32(i-1));
        if k<=0.0 {break;}
        let b=design.pens[id*48+i];
        d=min(d,seg(p,b.xy,mix(b.xy,b.zw,k)));
    }
    return d;
}
fn script(uv:vec2f,t:f32,s:i32,u:f32)->vec3f {
    let p=rot(0.027*sin(t*0.11))*uv*(0.98+0.04*cos(t*0.2));
    let stone=smoothstep(1.8,3.2,f32(s)+u);
    let dust=hash21(floor(p*610.0));
    let grain=fbm(vec3f(p*vec2f(6.0,120.0),2.0),3);
    let rock=fbm(vec3f(p*14.0,0.3),4);
    let glint=exp(-6.0*pow(abs(p.x-1.25*sin(t*0.25)),2.0));
    let page=max(abs(p.x)-1.46,abs(p.y)-0.75);
    let shape=1.0-smoothstep(-0.012,0.018,page+grain*0.024);
    let leaf=vec3f(0.027,0.052,0.147)*(1.0+grain+0.16*dust);
    let slab=vec3f(0.46,0.136,0.04)*(0.84+rock+0.37*dust)*(0.46+glint);
    var c=mix(leaf,slab,stone)*(0.14+0.86*shape);
    let rim=abs(p.y)-0.6;
    let curl=abs(fract(p.x*4.0)-0.5);
    let petal=abs(rim)-0.078*sin(PI*curl*2.0);
    let border=max(line(petal,0.005),line(abs(rim)-0.102,0.004))*step(abs(p.x),1.39);
    let hole=length(vec2f(abs(p.x)-1.26,p.y));
    c*=smoothstep(0.048,0.058,hole);
    c+=GOLD*(0.48+0.62*glint)*(border+line(hole-0.076,0.007)+line(page+0.028,0.004));
    let cols=array<i32,5>(1,2,3,3,1)[s];
    let scale=select(0.65,0.91,cols==1);
    let offset=p.x/scale+f32(cols)*0.5;
    let col=clamp(i32(floor(offset)),0,cols-1);
    let id=array<i32,5>(10,11,13,13,10)[s]+col;
    let local=vec2f(offset-f32(col),0.52-p.y/scale);
    let progress=sat(u*1.43*f32(cols)-f32(col));
    let dist=pen(local,id,progress)*scale;
    let ink=line(dist,0.026+0.003*sin(p.y*18.0));
    let shade=line(pen(local+vec2f(0.012,0.019),id,progress)*scale,0.034);
    c*=1.0-shade*0.85;
    let powder=GOLD*(0.92+glint+0.55*dust);
    let engraving=vec3f(0.048,0.009,0.002)+GOLD*(1.0-shade)*(0.85+glint);
    c=mix(c,mix(powder,engraving,stone),ink);
    c+=GOLD*step(0.988,dust)*exp(-14.0*dist)*glint;
    return c+stone*lamp(vec2f(abs(uv.x)-1.38,uv.y+0.72),t);
}

fn armillary(uv:vec2f,t:f32,s:i32,u:f32)->vec4f {
    let zoom=array<f32,5>(1.28,0.89,0.51,0.71,1.12)[s]*(1.05-0.1*u);
    let tilt=0.62+0.29*cos(t*0.09);
    let p=rot(0.17*sin(t*0.085))*uv*zoom+select(vec2f(0.0),vec2f(0.0,0.68),s==2);
    let q=p/vec2f(1.0,select(0.96,tilt,s==0 || s==3));
    let r=length(q);
    let a=fract((atan2(q.y,q.x)+t*0.035)/TAU)*TAU;
    let i=clamp(i32(a/design.houses[0].y),0,26);
    let h=design.houses[i];
    let f=(a-h.x)/h.y;
    let ticks=line(fract(f*4.0)-0.5,0.035)*step(0.86,r)*step(r,0.888);
    let band=step(0.727,r)*step(r,0.896);
    let edge=min(abs(r-0.726),abs(r-0.898));
    let brass=GOLD*(0.28+0.31*pow(abs(sin(a*2.0+t*0.24)),8.0)+0.1*hash21(floor(q*500.0)));
    var c=vec3f(0.008,0.022,0.08)+band*brass;
    let two=i>=9;
    // Positive ecliptic longitude runs right-to-left at the crown.
    let left=two && f>0.5;
    let digit=select((i+1)%10,(i+1)/10,left);
    let x=(0.5-f)*2.45+select(0.5,select(-0.045,1.045,left),two);
    let mark=pen(vec2f(x,(0.85-r)*11.0),digit,1.0);
    c*=1.0-line(mark,0.063);
    let div=line(min(f,1.0-f)*r*h.y,0.003)*band;
    c+=GOLD*(line(edge,0.007)+ticks+div);
    // Asterisms in the inner register. Rahu and Ketu remain antipodal
    // as the line of nodes regresses against the mansions.
    let local=vec2f((f-0.5)*0.145,r-0.628);
    var stars=0.0;
    for(var k=0;k<i32(h.z);k++){
        let b=f32(k)*2.4+f32(i);
        let off=vec2f(cos(b),sin(b))*sqrt(f32(k))*0.019;
        stars+=line(length(local-off),0.006);
    }
    c+=BLUE*1.9*stars;
    let nodes=rot(t*0.059)*q;
    let nd=length(vec2f(abs(nodes.x)-0.51,nodes.y));
    let node=line(nd-0.043,0.007)+line(nd,0.018);
    c+=mix(FIRE,BLUE,step(0.0,nodes.x))*node*2.0;
    var rings=0.0;
    for(var j=0;j<3;j++){
        let b=f32(j)*1.047+t*0.035;
        let z=rot(b)*p;
        let d=length(z/vec2f(1.0,0.32+0.16*cos(b)))-0.49;
        rings+=line(d,0.009)*(0.8+0.37*sin(b+z.x*6.0));
    }
    c+=GOLD*rings;
    let moon=rot(-t*0.21)*q-vec2f(0.51,0.0);
    let disk=line(length(moon),0.061);
    c+=vec3f(1.6,1.7,1.58)*disk*smoothstep(0.042,0.06,length(moon+vec2f(0.034,0.0)));
    c+=FIRE*(0.008/(dot(p,p)+0.003)) + GOLD*line(length(p),0.073);
    let alpha=max(band,sat(0.34+rings+stars+disk+node+line(edge,0.01)+line(length(p),0.09)));
    return vec4f(c,alpha);
}
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {
    return vec4f(f32((i<<1u)&2u)*2.0-1.0,f32(i&2u)*2.0-1.0,0.0,1.0);
}
@fragment fn fs(@builtin(position) px:vec4f)->@location(0) vec4f {
    let uv=(px.xy*2.0-eng.viewport.xy)*vec2f(1.0,-1.0)*eng.viewport.w/m.lens.z+m.lens.xy;
    let s=i32(m.cue.y);
    let u=m.cue.z;
    let t=m.lens.w;
    if m.cue.x<0.5 {return vec4f(bronze(uv,t,s,u),1.0);}
    if m.cue.x<1.5 {return vec4f(script(uv,t,s,u),1.0);}
    return armillary(uv,t,s,u);
}
