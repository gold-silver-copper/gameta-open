import package::relief::{triangle,screen,cfg,sign_cut,line,noise,stone,GOLD,LAPIS,FAIENCE};
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {return triangle(i);}
@fragment fn fs(@builtin(position) pixel:vec4f)->@location(0) vec4f {
    let a=i32(cfg.cue.x);let u=cfg.cue.y;let t=cfg.cue.z;
    let pitch=cfg.dims.x;let r=cfg.dims.y;let h=cfg.dims.z;let s=cfg.dims.w;
    var z=1.25-0.16*u;var offset=vec2f(0.22*sin(5.*u),0.);
    if a==1 { z=0.52+0.16*u;offset=vec2f(0.1*cos(5.*u),h*(1.-u)); }
    if a==2 { z=0.69-0.2*u;offset=vec2f(-pitch+0.13*sin(6.*u),-h*(1.-u)); }
    if a==3 { z=0.45+0.88*u*u;offset=vec2f(pitch*(1.-u*u),0.); }
    let p=screen(pixel.xy)*z+offset;
    let col=round(p.x/pitch);let q=p-vec2f(col*pitch,0.);
    let row=clamp(round(q.y/h),-1.,1.);
    let id=(i32(col)*3+select(0,4,col<0.)+i32(row)+50)%5;
    let g=(q-vec2f(0,row*h))/s;
    let ring=length(vec2f(q.x,max(abs(q.y)-h,0.)))-r;
    let tie=line(q,vec2f(-0.38,-h-r),vec2f(0.38,-h-r))-0.038;
    let border=min(abs(abs(ring)-0.029)-0.013,tie);
    let reg=abs(abs(q.y)-1.135);
    let frieze=min(reg-0.012,max(reg-0.077,abs(fract(p.x*9.)-0.5)*0.1-0.038));
    let cut=min(min(border,frieze),s*sign_cut(g,id));
    let grain=stone(p);let d=cut+0.003*(grain-0.92);
    let grad=vec2f(dpdx(d),-dpdy(d));let aa=max(length(grad),0.001);
    let bevel=smoothstep(-0.012,0.005,d)*(1.-smoothstep(0.005,0.013,d));
    let normal=normalize(vec3f(-grad*bevel/aa,0.29));
    let sun=normalize(vec3f(sin(0.117*t),0.55,0.47));
    let fire=exp(-2.7*length(vec2f(abs(p.x)-1.14,p.y+0.97)))*(2.5+noise(vec2f(9.*t,3.)));
    let light=vec3f(1.,0.84,0.59)*(0.27+1.6*max(dot(normal,sun),0.))*smoothstep(-1.6,0.45,0.45+p.y+0.6*p.x+sin(t*0.17))+fire*vec3f(1.,0.27,0.045)+0.14;
    var inlay=select(FAIENCE,LAPIS,id==1 || id==3);
    if border<0. || id==4 { inlay=GOLD; }
    let gild=mix(inlay,GOLD,smoothstep(-0.017,-0.01,d));
    let glint=pow(max(0.,dot(normal,normalize(sun+vec3f(0,0,1)))),46.);
    let base=vec3f(0.76,0.47,0.24)*grain;
    let jewel=gild*(0.84+0.13*grain)+GOLD*(4.*glint+0.33*sin(24.*p.x+13.*p.y-t)+cfg.cue.w)*0.45;
    var color=mix(jewel,base,smoothstep(-aa,aa,d))*light*(1.-0.82*exp(-abs(d)*227.));
    // Bronze fire cups flank the seal. Shear the flame, not its base.
    let cup=vec2f(abs(p.x)-1.14,p.y+1.02);
    if cup.y<0. && (length(cup*vec2f(0.68,1.))<0.105 || abs(cup.x)<0.028) {
        color=GOLD*(0.11+0.9*exp(-abs(cup.x+0.035)*47.)+1.4*exp(110.*cup.y));
    }
    if cup.y>0. && cup.y<0.36 {
        let flicker=noise(vec2f(cup.x*23.,9.*t-10.*cup.y));
        let flame=vec2f(cup.x+cup.y*(flicker-0.5)*0.41,cup.y*0.29);
        color+=vec3f(5.,1.3,0.08)*(1.-smoothstep(0.015,0.067+flicker*0.037,length(flame)));
    }
    return vec4f(max(color,vec3f(0.)),1.);
}
