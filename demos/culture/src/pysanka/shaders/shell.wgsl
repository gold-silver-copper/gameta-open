import package::engine::view::eng;
import package::engine::noise::{gnoise,fbm};
import package::engine::hash::{hash21,hash11,hash13};
import package::engine::math::{PI,TAU,sat};
import package::ornament::{ornament,fold,ink};

struct Settings {
    orbit:vec4f, // yaw, pitch, radius, tradition
    work:vec4f, // writing, bath, melting, constellation
    light:vec4f, // spectrum, axial stretch, taper, petal count
    dyes:array<vec4f,5>,
}
@group(1) @binding(0) var<uniform> s:Settings;
const FIRE=vec3f(1.0,0.39,0.075);

fn rot(a:f32)->mat2x2f {
    return mat2x2f(cos(a),sin(a),-sin(a),cos(a));
}
fn soft(p:vec2f,k:f32)->f32 {return exp(-dot(p,p)*k);}
fn workshop(uv:vec2f,t:f32)->vec3f {
    let clouds=fbm(vec3f(uv*2.6,t*0.04),3);
    var c=vec3f(0.012,0.023,0.042)*(0.9+clouds);
    c+=vec3f(0.02,0.14,0.16)*soft(uv-vec2f(0.54,0.24),2.7);
    c+=FIRE*soft(uv-vec2f(-0.83,-0.07),3.0)*(0.25+0.11*clouds);
    // Out-of-focus votives behind the table.
    for(var i=0;i<3;i++){
        let st=uv*vec2f(3.4,2.1)+f32(i)*5.2;
        let id=floor(st);
        let r=hash21(id);
        let d=length((fract(st)-0.5)*vec2f(1.0,1.62));
        let flick=0.85+0.15*sin(t*3.5+id.x*7.0);
        let radius=0.05+0.21*hash21(id+9.2);
        let glow=exp(-d*d*27.0)+1.5*(1.0-smoothstep(radius*0.6,radius+0.035,d));
        c+=FIRE*glow*flick*max(r-0.71,0.0)*smoothstep(0.51,1.35,abs(uv.x));
    }
    let wood=fbm(vec3f(uv*vec2f(4.0,64.0),1.0),3);
    let linen=sin(uv.x*422.0)*sin(uv.y*626.0);
    let table=vec3f(0.30,0.088,0.034)*(1.0+wood*0.67+0.08*linen)
        *soft((uv+vec2f(0.58,0.8))*vec2f(0.8,2.6),1.8);
    c=mix(c,table,smoothstep(0.48,0.72,-uv.y));
    c*=1.0-0.94*soft((uv+vec2f(0.0,0.82))*vec2f(1.6,10.0),2.2);
    return c;
}

fn sparks(uv:vec2f,t:f32)->vec3f {
    var light=0.0;
    for(var i=1;i<=2;i++){
        let p=uv*(5.0*f32(i))+vec2f(sin(t*0.27+uv.y*4.0)*0.28,-t*0.32);
        let h=hash21(floor(p));
        let d=fract(p)-vec2f(0.16+0.68*h,0.2+0.6*hash11(h*87.0));
        light+=soft(d,1200.0)*(0.5+0.5*sin(h*183.0+t*1.7))*step(0.54,h);
    }
    return FIRE*light*2.1;
}

// Orthographic rays. Transform to sphere space, march by a conservative
// fraction of radial error, then transform the gradient by J transpose.
fn sphere(p:vec3f)->vec3f {
    let h=p.y/s.light.y;
    let w=1.0-s.light.z*h;
    return vec3f(p.x/w,h,p.z/w);
}
fn light_shell(p:vec3f,q:vec3f,n:vec3f,style:f32,scale:f32,uv:vec2f)->vec3f {
    let t=eng.clock.x;
    let aa=eng.viewport.w/scale/max(0.28,n.z);
    let speck=hash13(floor(q*530.0));
    let rough=fbm(q*38.0,2);
    let warped=normalize(q+0.003*vec3f(rough,gnoise(q*24.0),0.0));
    let masks=ornament(warped,style,s.work.x,aa,s.light.w);
    let level=s.work.y;
    let dip=fract(level);
    let ripple=uv.y+0.019*sin(12.0*uv.x+t*2.8)+0.009*cos(23.0*uv.x-t*3.2);
    let surface=mix(-1.08,1.08,smoothstep(0.02,0.68,dip));
    let wet=1.0-smoothstep(-0.06,0.06,ripple-surface);
    let bath=u32(floor(level));
    var col=mix(s.dyes[bath].rgb,s.dyes[4].rgb,wet);
    var wax=0.0;
    // Reverse compositing gives the earliest pin stroke priority even
    // at partially covered edges. Deposit new wax as each bath drains.
    for(var j=3;j>=0;j--){
        let stroke=fract(atan2(q.x,q.z)/TAU+0.5);
        let at=f32(j)-0.29+0.23*stroke;
        let deposited=select(smoothstep(at,at+0.045,level),1.0,j==0);
        let coverage=masks[j]*deposited;
        col=mix(col,s.dyes[j].rgb,coverage);
        wax=mix(wax,1.0,coverage);
    }
    let heat=uv.x+0.14*fbm(p*4.0+t*0.15,3)+0.055*sin(uv.y*16.0+t);
    let clear=smoothstep(heat-0.09,heat+0.09,mix(-2.0,2.0,s.work.z));
    let resist=wax*(1.0-clear);
    let beeswax=mix(vec3f(0.16,0.037,0.004),vec3f(0.032,0.008,0.004),smoothstep(0.0,4.0,level));
    col=mix(col,beeswax,resist*(0.91+0.08*rough));
    let l=normalize(vec3f(-0.62,0.68,0.48));
    let key=0.96+0.05*sin(t*8.0)+0.07*gnoise(vec3f(t*4.3));
    let diffuse=sat(0.2+dot(l,n));
    let edge=pow(sat(1.0-n.z),3.0);
    let sheen=sat(dot(reflect(vec3f(0.0,0.0,-1.0),n),l));
    let gloss=0.14+0.71*clear+resist*0.28;
    var c=col*(vec3f(0.25,0.31,0.45)+vec3f(1.45,1.23,0.89)*diffuse*key);
    c*=1.0+rough*0.1+0.09*(speck-0.5);
    c+=vec3f(1.0,0.84,0.56)*gloss*(0.22*pow(sheen,9.0)+1.4*pow(sheen,100.0+rough*60.0));
    c+=edge*mix(vec3f(0.1,0.46,0.63),FIRE*1.75,sat(0.4-n.x));
    c+=FIRE*resist*(0.045+0.15*s.light.x+0.05*eng.clock.w)*(1.0-smoothstep(0.0,2.0,level));
    c+=ink(ripple-surface,0.008,0.012)*vec3f(1.1,0.83,0.38);
    return c;
}

fn egg(bg:vec3f,uv:vec2f,center:vec2f,scale:f32,turn:vec3f,style:f32)->vec3f {
    let v=rot(-turn.z)*(uv-center)/scale;
    if(dot(v,v)>1.86){return bg;}
    let tilt=rot(-turn.y);
    let ro=vec3f(v.x,tilt*vec2f(v.y,1.4));
    let rd=vec3f(0.0,tilt*vec2f(0.0,-1.0));
    var h=0.0;
    for(var i=0;i<56;i++){
        let p=ro+rd*h;
        let q=sphere(p);
        let dist=length(q)-1.0;
        if(dist<0.0005){
            let w=1.0-s.light.z*q.y;
            let dy=(q.y*w+s.light.z*dot(q.xz,q.xz))/s.light.y;
            let normal=normalize(vec3f(q.x,dy,q.z));
            let yz=rot(turn.y)*normal.yz;
            let n=vec3f(rot(turn.z)*vec2f(normal.x,yz.x),yz.y);
            let xz=rot(turn.x)*q.xz;
            return light_shell(p,vec3f(xz.x,q.y,xz.y),n,style,scale,uv);
        }
        h+=dist*0.72;
        if(h>2.85){break;}
    }
    return bg;
}

// Parameterise the same four families of lines as grid(), tracking
// the frontmost copy of each paired stroke with a brass funnel.
fn stylus(c:vec3f,uv:vec2f,turn:vec3f)->vec3f {
    let phase=s.work.x*4.0;
    let f=fract(phase);
    var lon=-TAU*f;
    var lat=0.0;
    if(phase>=1.0 && phase<2.0){lon=-PI/5.0;lat=f*PI*0.5;}
    if(phase>=2.0){lat=atan(cos(fold(lon,5.0))/cos(PI/5.0));}
    if(phase>=3.0){lat=atan(sin(fold(lon,5.0))/sin(PI/5.0));}
    let xz=vec2f(sin(lon+turn.x),cos(lon+turn.x))*cos(lat)*(1.0-s.light.z*sin(lat));
    let yz=rot(turn.y)*vec2f(sin(lat)*s.light.y,xz.y);
    let tip=rot(turn.z)*vec2f(xz.x,yz.x)*s.orbit.z;
    let d=rot(-0.61)*(uv-tip);
    let width=clamp(0.30*d.x,0.008,0.068);
    let stripe=ink(fract(d.x*50.0)-0.5,0.31,0.1)*ink(d.x-0.27,0.063,0.003);
    let body=select(vec3f(0.28,0.078,0.016),vec3f(1.3,0.62,0.095),d.x<0.34);
    let metal=body*(0.24+1.5*ink(d.y/width-0.42,0.17,0.26)+stripe);
    let mask=ink(d.y,width,0.003)*step(0.0,d.x);
    let lit=mix(c,metal,mask)+FIRE*(soft(d,2400.0)*8.0+soft(d,86.0)*0.78);
    return mix(c,lit,smoothstep(-0.08,0.12,yz.y)*smoothstep(0.0,0.06,phase)*(1.0-smoothstep(3.89,4.0,phase)));
}

@vertex fn vs_shell(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {
    return vec4f(f32((i<<1u)&2u)*2.0-1.0,f32(i&2u)*2.0-1.0,0.0,1.0);
}
@fragment fn fs_shell(@builtin(position) pix:vec4f)->@location(0) vec4f {
    let t=eng.clock.x;
    let uv=(pix.xy-eng.viewport.xy*0.5)*vec2f(2.0,-2.0)*eng.viewport.w;
    let orbit=s.work.w;
    var c=workshop(uv,t);
    let phase=s.work.x*4.0;
    let spin=TAU*(min(phase,4.0)-clamp(phase-1.0,0.0,1.0));
    let yaw=mix(spin+0.43,s.orbit.x+3.0*TAU-5.15,smoothstep(4.0,4.2,phase));
    let turn=vec3f(yaw,s.orbit.y,-0.11);
    if(orbit>0.0){
        for(var i=0;i<6;i++){
            let a=f32(i)*TAU/6.0+t*0.14;
            let pos=vec2f(cos(a)*1.12,sin(a)*0.7);
            c=egg(c,uv,pos,orbit*(0.196+0.020*sin(a)),vec3f(t*0.33+a,0.31*cos(a),-0.39*cos(a)),f32(i%3+1));
        }
    }
    c=egg(c,uv,vec2f(0.0),s.orbit.z,turn,s.orbit.w);
    if(phase>0.0 && phase<4.0){c=stylus(c,uv,turn);}
    if(s.work.z>0.0 && s.work.z<1.0 && orbit==0.0){
        let fire=uv-vec2f(mix(-2.0,2.0,s.work.z),0.29*sin(t*1.66));
        let wick=fire.x+0.012*sin(fire.y*15.0+t*7.0);
        let p=vec2f(wick*(1.12+2.2*clamp(fire.y,-0.15,0.4)),fire.y*0.38);
        let flame=length(p)-0.059+0.026*fire.y;
        c+=vec3f(3.0,1.2,0.03)*(1.0-smoothstep(0.0,0.009,flame));
        c+=FIRE*(soft(fire,9.0)*0.61+soft(p,168.0)*1.25)+vec3f(3.1,2.7,1.8)*soft(p,610.0);
    }
    return vec4f(c+sparks(uv,t),1.0);
}
