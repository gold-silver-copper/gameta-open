import package::relief::{triangle,screen,cfg,sign_cut,line,hash,noise,GOLD,LAPIS,FAIENCE};
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {return triangle(i);}
// A single elevation, folded at the waterline; only the reflected rays
// acquire the long, fractured highlights of the current.
@fragment fn fs(@builtin(position) pixel:vec4f)->@location(0) vec4f {
    let t=cfg.cue.z;let u=cfg.cue.y;let act=i32(cfg.cue.x);let d=cfg.dims;
    let progress=min(2.9999,3.*u);let hour=act*3+i32(progress)+1;
    let phase=fract(progress);let wake=sin(3.141593*phase);
    var z=1.;var aim=vec2f(0.,0.41);
    if act==1 {z=0.71+0.09*cos(6.*u);aim=vec2f(0.16*sin(t*0.25),0.14);}
    if act==2 {z=0.85;aim=vec2f(0.,0.64+0.23*sin(5.*u));}
    if act==3 {z=1.13-0.16*u;aim.y=0.52;}
    let view=screen(pixel.xy)*z+aim;
    let reflection=view.y<0.;let wave=noise(vec2f(view.x*6.,view.y*94.+t*1.8))-0.5;
    var p=vec2f(view.x,abs(view.y));
    if reflection {p+=vec2f(wave,noise(view*vec2f(5,216)-t)-0.5)*(0.05+0.27*p.y);}
    let dawn=select(0.,smoothstep(0.23,1.,u),act==3);
    var color=LAPIS*(0.13+0.72*exp(-2.*p.y))+GOLD*dawn*exp(-3.*p.y);
    var cover=0.;
    let leaf=GOLD*(0.83+0.36*noise(91.*p)+0.24*sin(19.*p.x+t));
    let gate=vec2f(abs(p.x),p.y)/(0.94+0.12*phase);
    let pillar=abs(gate.x-d.x);let lotus=gate.y-1.12;
    let petal=0.093+0.18*smoothstep(0.,0.27,lotus);
    if pillar<petal && gate.y<d.y {
        cover=1.;color=select(LAPIS,leaf,pillar>petal-0.024 || fract(gate.y*4.)<0.12);
        if lotus>0. && pillar<petal-0.023 {color=select(FAIENCE,leaf,fract(pillar*21.)<0.16);}
        if lotus<0. && sign_cut(vec2f(pillar/0.067,(fract(gate.y*4.)-0.55)*2.7),hour%5)<0. {color=leaf;}
    }
    if gate.x<d.x+0.29 && abs(gate.y-d.y)<0.086 {
        cover=1.;color=select(leaf,FAIENCE,abs(gate.y-d.y)<0.045 && fract(gate.x*14.)<0.67);
    }
    // Winged disc: two ranks of swept flight feathers.
    let sky=vec2f(abs(p.x),p.y-0.94+0.09*cos(t*0.14));
    let feather=fract(24.*(sky.x+0.31*sky.y));
    let arch=sky.y+0.14*sky.x*sky.x-0.055*sin(sky.x*6.);
    if sky.x<1.01 && arch<0.09 && arch> -0.18+0.15*sky.x+0.024*abs(feather-0.5) {
        cover=1.;color=select(FAIENCE,LAPIS,arch< -0.025);
        if feather<0.13 || arch>0.052 || abs(arch+0.025)<0.012 {color=leaf;}
    }
    let sun=length(sky)-0.156;
    color+=GOLD*0.52*exp(-8.*abs(sun));
    if sun<0. {cover=1.;color=select(vec3f(2.5,0.25,0.025),leaf*2.,sun> -0.02);}
    // Twelve hour stars ignite from west to east.
    let idx=round(p.x/0.126+5.5);
    let star=p-vec2f((idx-5.5)*0.126,1.25);
    if idx>=0. && idx<12. {
        let arm=0.021+0.01*cos(5.*atan2(star.x,star.y));
        if length(star)<arm {color=select(LAPIS,leaf*2.,idx<f32(hour));cover=1.;}
    }
    let boat=p-vec2f(d.w*(2.*u-1.),0.016+0.009*sin(t));
    let b=vec2f(abs(boat.x),boat.y);
    let x=b.x/d.z;let sheer=b.y-0.24*pow(x,5.);
    if x<1. && sheer>0. && sheer<0.14-0.055*x {
        cover=1.;color=select(leaf,LAPIS,abs(sheer-0.066)<0.022 && x<0.86);
    }
    if length(b-vec2f(d.z,0.34))<0.048 {color=leaf;cover=1.;}
    if b.x<0.165 && b.y>0.13 && b.y<0.48 {
        cover=1.;color=select(LAPIS,leaf,b.x>0.135 || sign_cut((boat-vec2f(0,0.3))*7.,0)<0.);
    }
    if abs(b.y-0.49)<0.034 && b.x<0.21 {cover=1.;color=leaf;}
    let oar=line(b,vec2f(0.34,0.25),vec2f(0.52+0.085*sin(t*1.6),0.));
    if oar<0.014 {cover=1.;color=leaf;}
    color+=GOLD*(0.1+wake*cfg.cue.w)*exp(-7.*length(boat));
    if reflection {color=color*(0.12+0.47*wave*wave+0.16*hash(pixel.xy))*exp(-1.5*p.y);cover=1.;}
    return vec4f(color,cover);
}
