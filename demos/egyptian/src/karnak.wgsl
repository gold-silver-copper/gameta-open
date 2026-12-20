import package::relief::{triangle,screen,cfg,stone,sign_cut,hash,GOLD,LAPIS,FAIENCE};
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {return triangle(i);}
fn cell(p:vec3f)->vec2f {
    let bay=cfg.dims.x;
    return (fract(p.xz/bay+vec2f(0,0.5))-0.5)*bay;
}
// Bound the bud's slope before stepping. The nave has open papyrus
// capitals; the two lower forests close up into buds under the side roof.
fn field(p:vec3f)->f32 {
    let d=cfg.dims;let nave=abs(p.x)<d.x;
    let h=select(d.z,d.w,nave);let y=h-p.y;
    let q=cell(p);let r=length(q);
    let crown=select(smoothstep(0.4,1.9,y),1.,nave)*(1.-smoothstep(0.95,3.65,y));
    let base=1.-smoothstep(0.42,0.93,p.y);
    let radius=d.y*(0.86+0.14*y/h+0.64*crown+0.36*base);
    let shaft=(r-radius)*0.72;
    let slab=max(max(abs(q.x),abs(q.y))-1.69,y-0.7);
    let wall=abs(p.x)-d.x*0.5;
    let roof=min(d.w-p.y,max(d.z-p.y,-wall));
    let grille=max(max(abs(wall)-0.16,d.z-p.y),abs(fract(p.z*0.72)-0.5)-0.14);
    return min(min(p.y,roof),min(grille,min(shaft,slab)));
}
fn beam(p:vec3f,sun:vec3f)->f32 {
    let travel=(cfg.dims.x*0.5-p.x)/sun.x;
    let w=p+travel*sun;
    let opening=smoothstep(cfg.dims.z+0.15,cfg.dims.z+0.52,w.y)*(1.-smoothstep(cfg.dims.w-0.8,cfg.dims.w-0.4,w.y));
    let slit=smoothstep(0.14,0.22,abs(fract(w.z*0.72)-0.5));
    let bay=smoothstep(1.65,2.16,abs(cell(w).y));
    return opening*slit*bay*step(0.,travel);
}
fn surface(p:vec3f,n:vec3f)->vec3f {
    let q=cell(p);let h=select(cfg.dims.z,cfg.dims.w,abs(p.x)<cfg.dims.x);
    let uv=vec2f(atan2(q.x,q.y)*1.27324,p.y);
    let tile=abs(fract(p.xz*0.6)-0.5);
    if abs(n.y)>0.82 {return vec3f(0.57,0.38,0.22)*stone(p.xz*0.36)*(0.55+0.45*smoothstep(0.,0.014,min(tile.x,tile.y)));}
    let course=fract(uv.y/2.2);let band=abs(course-0.5);
    let v=fract(uv.x)-0.5;
    let id=i32(floor(uv.x)+floor(uv.y/2.2)+40.)%5;
    let cut=sign_cut(vec2f(v*2.2,(course-0.5)*3.1),id);
    var color=vec3f(0.67,0.4,0.195);
    if band>0.35 {color=select(LAPIS,GOLD,band>0.44 || band<0.38);}
    if cut<0. && band<0.35 {color=select(FAIENCE,LAPIS,id==2)*0.64;}
    if h-p.y<3.65 {
        let reed=abs(fract(uv.x*3.)-0.5);
        color=mix(LAPIS,FAIENCE,smoothstep(0.,0.19,reed));
        if reed<0.05 || band>0.45 {color=GOLD;}
    }
    return color*stone(uv*0.34)*(1.-0.62*exp(-abs(cut)*28.));
}
@fragment fn fs(@builtin(position) pixel:vec4f)->@location(0) vec4f {
    let a=i32(cfg.cue.x);let u=cfg.cue.y;let t=cfg.cue.z;
    let s=screen(pixel.xy);let x=cfg.dims.x;
    var eye=vec3f(0.,1.52,1.+u*15.);var yaw=0.11*sin(6.*u);var elevation=0.36;
    if a==1 {eye=vec3f(-x,2.+7.*u,2.+6.*u);yaw=0.72+0.41*sin(5.*u);elevation=0.17;}
    if a==2 {eye=vec3f(0.,6.+6.*u,2.5+u*x);yaw=1.26*u;elevation=1.07-0.34*u;}
    if a==3 {eye=vec3f(0.57*sin(6.*u),4.-2.5*u,19.*u);yaw=-0.44+0.58*u;elevation=0.55-0.45*u;}
    let f=vec3f(sin(yaw)*cos(elevation),sin(elevation),cos(yaw)*cos(elevation));
    let right=vec3f(cos(yaw),0.,-sin(yaw));
    let ray=normalize(f+0.71*(right*s.x+cross(f,right)*s.y));
    let sun=normalize(vec3f(0.32+0.15*sin(0.1*t),1.,0.23+0.16*cos(t*0.077)));
    var dist=0.;var dust=0.;let jitter=hash(pixel.xy);
    for(var i=0;i<112;i++) {
        let p=eye+dist*ray;let step_d=field(p);
        if step_d<0.003 || dist>49. {break;}
        dust+=step_d*beam(p+ray*step_d*jitter,sun)*exp(-0.054*dist);
        dist+=step_d;
    }
    let p=eye+dist*ray;let e=vec3f(0.005,0.,0.);
    let n=normalize(vec3f(field(p+e.xyy)-field(p-e.xyy),field(p+e.yxy)-field(p-e.yxy),field(p+e.yyx)-field(p-e.yyx))+vec3f(0.00001));
    let light=beam(p,sun)*max(dot(n,sun),0.);
    let bounce=0.17+0.18*abs(n.y)+0.17*max(0.,-n.x)+0.18*max(0.,-dot(n,ray));
    let stone_rgb=surface(p,n)*(bounce+vec3f(5.,3.6,2.1)*light);
    let mist=vec3f(0.96,0.53,0.22);
    let haze=mix(mist,stone_rgb,exp(-dist*0.033));
    return vec4f(haze+vec3f(1.,0.71,0.34)*dust*(0.71+0.42*cfg.cue.w),1.);
}
