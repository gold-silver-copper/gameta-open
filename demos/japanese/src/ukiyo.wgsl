import package::engine::view::eng;
import package::engine::hash::{hash11,hash21};
import package::paper::{s,rot};
const INK=vec3f(0.004,0.023,0.055);
const SHELL=vec3f(1.03,0.91,0.67);
fn paint(c:vec3f,pigment:vec3f,d:f32)->vec3f {
    return mix(c,pigment,1.0-smoothstep(-0.002,0.002,d));
}
fn breaker(base:vec3f,p:vec2f,t:f32)->vec3f {
    let heel=p.y+0.62-0.12*sin(6.3*p.x-t)-0.68*exp(-8.0*(p.x+0.56)*(p.x+0.56));
    var d=heel;var f=0.0;
    for(var i=0;i<24;i++){
        let a=s.wave[i];let b=s.wave[i+1];let v=b.xy-a.xy;
        let h=clamp(dot(p-a.xy,v)/dot(v,v),0.0,1.0);
        let q=mix(a,b,h);let r=length(p-q.xy)-q.z;
        if(r<d){d=r;f=q.w;}
    }
    let line=sin(129.0*d+1.7*sin(p.x*15.0+t));
    var blue=mix(vec3f(0.008,0.071,0.17),vec3f(0.032,0.26,0.41),0.5+0.5*line);
    blue=mix(blue,SHELL,0.52*smoothstep(0.94,1.0,line));
    let rim=0.048+0.019*sin(39.0*p.x+t)+0.012*sin(73.0*p.y-t);
    var c=paint(base,INK,d-0.009);
    c=paint(c,mix(blue,SHELL,smoothstep(-rim-0.004,-rim,d)*smoothstep(0.04,0.21,f)),d);
    // Forked foam fingers sweeping forward off the crest.
    for(var j=5;j<17;j++){
        let a=s.wave[j];let u=normalize(a.xy);let v=vec2f(u.y,-u.x);
        let w=p-a.xy;let x=dot(w,v);let y=dot(w,u)-a.z;
        let k=hash11(f32(j));let h=0.11+0.11*k;
        let claw=max(abs(y-0.068*sin(x*16.0+t*0.4))-0.032*(1.0-x/h),max(-x,x-h));
        c=paint(c,SHELL,claw);
        c=paint(c,SHELL,length(vec2f(x-h*1.28,y-0.1-0.06*sin(t+k*30.0)))-0.015);
    }
    return c;
}
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {
    return vec4f(f32((i<<1u)&2u)*2.0-1.0,f32(i&2u)*2.0-1.0,0.0,1.0);
}
@fragment fn fs(@builtin(position) pix:vec4f)->@location(0) vec4f {
    let m=s.view.w;let t=eng.clock.x;
    let uv=(pix.xy-eng.viewport.xy*0.5)*vec2f(2.0,-2.0)*eng.viewport.w/s.view.z+s.view.xy;
    let p=uv+vec2f(0.12*sin(0.067*t),0.02*sin(t*0.25));
    var c=mix(SHELL,vec3f(0.67,0.28,0.15),smoothstep(0.05,1.32,p.y+0.08*m));
    let sun=length(p-vec2f(0.86,0.76-0.11*m))-0.267;
    c=paint(c,vec3f(1.14,0.055,0.013),sun);
    let x=p.x-0.42;
    let ridge=0.41-0.87*max(abs(x)-0.067,0.0)+0.12*x*x+0.006*sin(67.0*x);
    let cap=0.23+0.031*sin(64.0*x)+0.017*sin(138.0*x);
    c=paint(c,INK,p.y-ridge-0.007);
    c=paint(c,select(vec3f(0.05,0.13,0.2),SHELL,p.y>cap),p.y-ridge);
    for(var i=0;i<5;i++){
        let k=f32(i);let h=p.y+0.16+0.094*k+0.047*sin(p.x*8.0+t*0.55+k)+0.014*sin(p.x*24.0-t);
        c=paint(c,SHELL,h-0.012);c=paint(c,mix(INK,vec3f(0.05,0.31,0.44),k/5.0),h);
    }
    let surge=smoothstep(0.4,1.8,m)*(1.0-smoothstep(3.55,4.95,m));
    let q=(p-vec2f(-0.48+0.1*sin(t*0.34),-0.46+0.63*surge+0.078*sin(t*0.49)))/(0.85+0.4*surge);
    c=breaker(c,q,t);
    c=breaker(c,vec2f(0.94-p.x,p.y+0.79+0.17*cos(t*0.42)-0.35*smoothstep(2.0,3.0,m))*1.42,t+2.5);
    let wind=p*2.2+vec2f(-0.18*t,0.21*t);let seed=hash21(floor(wind));
    let petal=rot(seed*7.0+t)*(fract(wind)-0.5+vec2f(0.2*sin(seed*17.0+t),0.15*cos(t)));
    let petal_d=length(petal*vec2f(1.0,1.9))+0.016*exp(-12000.0*petal.y*petal.y)*step(0.0,petal.x);
    c=paint(c,vec3f(1.36,0.56,0.53),petal_d-0.061*smoothstep(2.76,3.8,m));
    return vec4f(c*(0.9+0.18*hash21(pix.xy)+0.025*sin(p.y*520.0)),1.0);
}
