import package::stone::{s,vertex,marble};
import package::engine::view::{eng,ray};
import package::engine::math::TAU;
import package::engine::hash::hash21;
import package::engine::noise::fbm;
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {return vertex(i);}
// A barrel below the springing, a hemisphere above it. Longitude is
// shared by the coffers; the circles of latitude shorten towards the eye.
// March starts exactly on the rotunda axis, where azimuth is undefined.
fn azimuth(p:vec2f)->f32 {
    if(dot(p,p)<1e-12){return 0.0;}
    return atan2(p.y,p.x);
}
fn grid(p:vec3f)->vec2f {
    return vec2f(azimuth(p.xz)/TAU*s.design.y,atan2(p.y,length(p.xz))*s.design.x/s.design.z);
}
fn pocket(cell:vec2f)->f32 {
    let f=abs(fract(cell)-0.5);
    let d=max(f.x,f.y);
    return 0.009*(1.0-smoothstep(0.39,0.43,d)+1.0-smoothstep(0.31,0.35,d)+1.0-smoothstep(0.23,0.27,d));
}
fn niche(p:vec3f)->f32 {
    let a=fract(8.0*azimuth(p.xz)/TAU)-0.5;
    return length(vec2f(a*0.78,max(0.0,p.y+0.54)))-0.18;
}
fn room(p:vec3f)->f32 {
    if(p.y<0.0){
        let inset=0.108*(1.0-smoothstep(-0.055,0.0,niche(p)));
        let cornice=0.036*(1.0-smoothstep(0.015,0.046,abs(p.y+0.084)));
        return min(1.0+inset-length(p.xz)-cornice,p.y+1.0);
    }
    let g=grid(p);
    let coffer=select(0.0,pocket(g),g.y<s.design.x);
    return 1.0+coffer-length(p);
}
fn surface(p:vec3f)->vec3f {
    let h=vec2f(0.0015,0.0);
    let n=vec3f(room(p+h.xyy)-room(p-h.xyy),room(p+h.yxy)-room(p-h.yxy),room(p+h.yyx)-room(p-h.yyx));
    return n/max(length(n),0.00001);
}
// Integrate the cone of dusty air visible through the aperture, clipping
// the integral at the first intersection with the architecture.
fn shaft(p:vec3f,sun:vec3f)->f32 {
    let h=1.0-p.y;
    let r=length(p.xz+h*sun.xz/sun.y);
    return 1.0-smoothstep(0.136,0.174+0.055*h,r);
}
@fragment fn fs(@builtin(position) pos:vec4f)->@location(0) vec4f {
    let ndc=(pos.xy*eng.viewport.zw-0.5)*vec2f(2.0,-2.0);
    let rd=ray(ndc);
    let eye=eng.eye.xyz;
    var dist=0.0;
    for(var i=0;i<75;i++){
        let d=room(eye+rd*dist);
        if(d<0.00028){break;}
        dist+=0.55*d;
    }
    let p=eye+rd*dist;
    let day=(s.time.x+s.time.y)*0.2;
    let dusk=smoothstep(0.68,0.97,day);
    let sun=normalize(vec3f(0.21+day*1.19,1.0,0.66*sin(day*5.4)));
    let fire=vec3f(1.0,0.75,0.38)*(1.0-dusk);
    let radial=length(p.xz);
    if(p.y>0.94 && radial<0.16){
        return vec4f(vec3f(0.57,1.24,2.5)*(1.0-dusk)+fire*pow(max(dot(rd,sun),0.0),80.0)*16.0,1.0-dusk);
    }
    var dust=0.0;
    let jitter=hash21(pos.xy);
    for(var i=0;i<26;i++){
        let x=eye+rd*dist*((f32(i)+jitter)/26.0);
        dust+=shaft(x,sun);
    }
    let n=surface(p);
    let g=grid(p);
    let q=fract(g)-0.5;
    let petal=length(q)-0.084-0.027*cos(8.0*azimuth(q));
    let recess=pocket(g);
    var metal=0.0;
    var albedo=vec3f(0.73,0.54,0.34)*(0.91+0.23*fbm(p*31.0,3));
    if(p.y<=0.0){
        let angle=azimuth(p.xz)/TAU;
        albedo=marble(vec2f(angle*13.0,p.y*2.1))*(0.57+0.36*cos(angle*TAU*16.0));
        metal=select(0.0,1.0,abs(niche(p)-0.012)<0.011 || abs(p.y+0.11)<0.016);
        if(p.y< -0.998){albedo=marble(p.xz*3.0)*(0.3+0.7*step(0.5,fract(p.x*4.0+p.z*4.0)));}
    }else if(g.y<s.design.x){
        metal=1.0-smoothstep(-0.01,0.005,petal);
        albedo*=exp(-recess*31.0);
    }else{metal=select(0.0,1.0,radial<0.193 || abs(radial-0.231)<0.006);}
    let bounce=0.33+0.37*dot(n,normalize(vec3f(-0.8,-0.6,0.2)));
    let ambient=mix(vec3f(0.88,0.67,0.44),vec3f(0.16,0.25,0.47),dusk)*max(0.12,bounce);
    let direct=fire*shaft(p,sun)*max(dot(n,sun),0.0)*5.0;
    let bronze=vec3f(1.0,0.53,0.13)*(0.73+0.31*cos(54.0*length(q))+s.time.w);
    let body=mix(albedo,bronze,metal)*(ambient+direct+metal*0.84);
    return vec4f(body+fire*dust*dist*0.057,1.0);
}
