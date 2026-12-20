import package::engine::view::{eng,ray};

struct Settings {
    world: vec4f, // chapter, local seconds, loudness, selected rune (-1 for score)
    style: vec4f, // material override, bounces, path offset, batch size
}
@group(1) @binding(0) var<uniform> cfg: Settings;
@group(1) @binding(1) var<storage, read> row: array<vec4f>;
@group(1) @binding(2) var history: texture_2d<f32>;
const TAU=6.283185307;
const STONE=1.; const BRONZE=2.; const ICE=3.; const AMBER=4.;
const IRON=5.; const GOLD=6.; const WATER=7.; const FIRE=8.; const AXIS=9.;
var<private> state:u32;
fn rand()->f32 {
    state=state*747796405u+2891336453u;
    let w=((state>>((state>>28u)+4u))^state)*277803737u;
    return f32(((w>>22u)^w)>>8u)/16777216.;
}
fn radical(i:u32,base:u32)->f32 {
    var k=i; var a=1.; var r=0.;
    while(k>0u){a/=f32(base); r+=a*f32(k%base); k/=base;}
    return r;
}
fn hash(p:vec2f)->f32 {
    var q=fract(p.xyx*vec3f(0.1031,0.1030,0.0973));
    q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);
}
fn noise(p:vec2f)->f32 {
    let i=floor(p); let x=fract(p);let f=x*x*(3.-2.*x);
    return mix(mix(hash(i),hash(i+vec2f(1,0)),f.x),mix(hash(i+vec2f(0,1)),hash(i+1.),f.x),f.y);
}
fn rock(p:vec2f)->f32 {
    return 0.5*noise(p)+0.28*noise(p*3.9)+0.15*noise(p*12.6)+0.07*noise(p*55.);
}
fn chapter()->i32{return i32(cfg.world.x);}
fn hero(m:f32)->f32{return select(m,cfg.style.x,cfg.style.x>0.);}
fn rotate(p:vec2f,a:f32)->vec2f{return cos(a)*p+sin(a)*vec2f(-p.y,p.x);}
fn segment(p:vec2f,s:vec4f)->f32 {
    let ab=s.zw-s.xy;let q=p-s.xy;return length(q-ab*clamp(dot(q,ab)/dot(ab,ab),0.,1.));
}
fn glyph(p:vec2f,id:i32)->f32 {
    let off=((id+240)%24)*6;var d=4.;
    for(var i=1;i<=i32(row[off].x);i++){d=min(d,segment(p,row[off+i]));}
    return d;
}
fn light(id:i32)->f32 {
    if(cfg.world.w>=0.){return select(0.22,1.65,(id+240)%24==i32(cfg.world.w));}
    if(chapter()==0){return smoothstep(-1.,0.,cfg.world.y*0.72-f32((id+24)%24));}
    return 1.;
}
fn flame()->vec3f {
    var c=vec3f(8.5,0.86,0.061);
    switch chapter(){
        case 2:{c=vec3f(0.15,4.4,7.6);}
        case 3:{c=vec3f(6.,3.25,0.5);}
        case 4:{c=vec3f(6.,1.92,0.24);}
        default:{}
    }
    return c*(0.86+0.52*cfg.world.z);
}
// A surface carries distance, material and local emission strength.
fn surf(d:f32,m:f32)->vec3f{return vec3f(d,m,0.);}
fn join(a:vec3f,b:vec3f)->vec3f{return select(a,b,b.x<a.x);}
fn bevel(q:vec2f,r:f32)->f32 {
    let d=q+r;return length(max(d,vec2f(0)))+min(max(d.x,d.y),0.)-r;
}
fn inscribe(s:vec3f,uv:vec2f,id:i32,scale:f32)->vec3f {
    if(s.x>scale*0.4 || any(abs(uv)>scale*vec2f(0.8,1.2))){return s;}
    let g=glyph(uv/scale,id)*scale;
    let w=0.091*scale;
    // Subtract the stroke, then close its floor with a recessed emitter.
    let cut=min(w-g,s.x+w*0.62);
    if(cut>s.x){return vec3f(cut,select(s.y,FIRE,g<w*0.67),light(id));}
    return s;
}
fn hex(p:vec2f)->f32{return max(abs(p.y),dot(abs(p),vec2f(0.8660254,0.5)));}
fn frost_id(k:i32)->i32 {
    if(cfg.world.w>=0. && k==0){return i32(cfg.world.w);}
    return array<i32,4>(10,8,14,15)[(k+6)%4];
}
fn height(k:i32)->f32{return 2.85+0.54*cos(f32(k)*2.7);}
fn stone(p:vec3f)->vec3f {
    let ice=chapter()==2;
    let a=TAU/24.;var k=i32(round(atan2(p.x,-p.z)/a));
    var q=rotate(p.xz,-f32(k)*a)+vec2f(0.,6.);
    var id=(k+24)%24;var m=hero(STONE);
    if(ice){
        k=clamp(i32(round(p.x/1.53)),-3,3);
        q=p.xz-vec2f(f32(k)*1.53,0.);id=frost_id(k);
        m=hero(select(ICE,AMBER,abs(k)==2));
    }
    let h=height(k);let y=p.y-h*0.5;
    let r=0.58+0.034*(1.5-p.y);
    let d=bevel(vec2f(hex(q)-r,abs(y)-h*0.5-0.04),0.05);
    let s=surf(d,m);
    // A second luminous inclusion under the crystal. Inside the medium
    // march to whichever comes first: the inclusion or the exit facet.
    if(ice && d<0. && (m==ICE || m==AMBER)){
        let core=length(vec2f(q.x,q.y+0.10))-0.26;
        let lens=bevel(vec2f(core,abs(p.y-0.19)-0.065),0.05);
        if(lens< -d){return vec3f(-lens,FIRE,0.36);}
    }
    if(q.y<0.37){return s;}
    return inscribe(s,vec2f(q.x*1.44,y-0.09),id,0.68);
}
fn triangle(p:vec2f)->f32{return max(-p.y,0.8660254*abs(p.x)+0.5*p.y)-0.37;}
fn forge(p:vec3f)->vec3f {
    let r=length(p.xz);let a=atan2(p.x,-p.z);
    let slab=max(abs(p.x)-3.4,abs(p.z)-2.65);
    let chisel=abs(r-2.48-0.065*sin(a*36.));
    var s=surf(bevel(vec2f(slab,abs(p.y-0.15)-0.19),0.14),STONE);
    s.x=max(s.x,min(0.024-chisel,0.365-p.y));
    let disk=surf(bevel(vec2f(r-1.98,abs(p.y-0.47)-0.13),0.055),IRON);
    s=join(s,disk);
    let k=round(a*24./TAU);
    var rim=surf(bevel(vec2f(abs(r-1.66)-0.28,abs(p.y-0.625)-0.102),0.038),hero(BRONZE));
    if(p.y>0.64){rim=inscribe(rim,vec2f((a-k*TAU/24.)*1.66,r-1.66),i32(k),0.17);}
    s=join(s,rim);
    for(var i=0;i<3;i++){
        let q=p.xz-rotate(vec2f(0.,-0.47),f32(i)*TAU/3.);
        let tri=abs(triangle(q));
        let lift=0.06*sin(3.*atan2(q.x,-q.y));
        let dy=abs(p.y-0.765-lift);
        s=join(s,surf(bevel(vec2f(tri-0.069,dy-0.059),0.022),select(GOLD,BRONZE,tri<0.034)));
    }
    let bead=rotate(p.xz,-round(a*72./TAU)*TAU/72.)+vec2f(0.,1.31);
    s=join(s,surf(length(vec3f(bead,p.y-0.6))-0.044,GOLD));
    let edge=abs(abs(r-1.66)-0.245);
    s=join(s,surf(length(vec2f(edge,p.y-0.723))-0.015,GOLD));
    let moat=length(vec2f(r-2.28,p.y-0.335))-0.022;
    return join(s,vec3f(moat,FIRE,0.55));
}
fn realms(p:vec3f)->vec3f {
    let r=length(p.xz);let a=atan2(p.x,-p.z);let t=cfg.world.y;
    var s=surf(bevel(vec2f(r-0.18,abs(p.y-2.4)-2.4),0.06),AXIS);
    // Project onto the diagonal stack of nine annuli, then refine locally.
    let center=clamp(i32(round(dot(vec2f(r-0.7,3.55-p.y),vec2f(0.4,0.36))/0.2896)),0,8);
    for(var j=max(0,center-1);j<=min(8,center+1);j++){
        let f=f32(j);let dr=r-(0.7+0.4*f);let dy=p.y-(3.55-0.36*f);
        let dist=bevel(abs(vec2f(dr,dy))-vec2f(0.145,0.17),0.035);
        var hoop=surf(dist,hero(select(STONE,GOLD,abs(dy)>0.124)));
        if(dist<0.06 && dr>0.05){
            let turn=a+0.13*t*cos(f*3.14);let k=round(turn*24./TAU);
            hoop=inscribe(hoop,vec2f((turn-k*TAU/24.)*r,dy),i32(k)+j,0.112);
        }
        s=join(s,hoop);
    }
    let b=a-t*0.07;let q=rotate(p.xz,-t*0.07-round(b*9./TAU)*TAU/9.)+vec2f(0.,4.65);
    let h=1.46+0.38*sin(a*3.-0.21*t);
    return join(s,surf(bevel(vec2f(hex(q)-0.24,abs(p.y-h)-0.99),0.04),select(STONE,GOLD,abs(p.y-h)>0.87)));
}
fn jelling(p:vec3f)->vec3f {
    let y=p.y-1.72;let taper=0.116*y+0.25*max(y-0.88,0.);
    let slab=bevel(vec2f(abs(p.x+0.08*y)-1.49+taper,abs(y)-1.83),0.53);
    let chip=0.048*(noise(p.xy*5.)-0.5);
    let d=bevel(vec2f(slab,abs(p.z)-0.54),0.19)+chip;
    var s=surf(d,hero(STONE));
    if(p.z>0.29){
        let uv=vec2f(p.x+0.08*y,y);
        let k=round(uv.x/0.28-0.5);
        let band=round(uv.y/0.62);
        if(abs(band)<=1. && k>=-4. && k<=3.){
            s=inscribe(s,uv-vec2f(0.28*(k+0.5),0.62*band),i32(k+4.+(1.-band)*8.),0.186);
        }
        let frame=abs(bevel(abs(uv)-vec2f(1.15,1.02),0.28));
        let braid=abs(frame-0.058-0.047*sin(33.*atan2(uv.y,uv.x)));
        if(min(frame,braid)<0.016){s.y=GOLD;}
        if(uv.y>1.1){s=inscribe(s,uv-vec2f(0.,1.36),select(23,i32(cfg.world.w),cfg.world.w>=0.),0.2);}
    }
    return s;
}
fn map(p:vec3f)->vec3f {
    switch chapter(){case 1:{return forge(p);}case 3:{return realms(p);}case 4:{return jelling(p);}default:{return stone(p);}}
}

fn sky(d:vec3f)->vec3f {
    let a=atan2(d.x,-d.z);let y=max(d.y,0.);let t=cfg.world.y;
    let h=exp(-y*6.);
    if(chapter()==1){
        let hot=pow(max(dot(d,normalize(vec3f(-0.7,0.5,-0.6))),0.),9.);
        return vec3f(0.021,0.015,0.018)+vec3f(2.9,0.63,0.12)*(hot+0.12*h)+vec3f(0.42,0.48,0.6)*smoothstep(0.91,0.93,d.y);
    }
    var c=mix(vec3f(0.016,0.028,0.085),vec3f(0.6,0.26,0.17),h);
    if(chapter()==2){c=mix(vec3f(0.05,0.17,0.38),vec3f(1.45,1.76,2.),h);}
    let mountain=0.014+0.22*rock(vec2f(9.*a,7.));
    if(y<mountain){return vec3f(0.018,0.04,0.071)*(0.3+rock(vec2f(a*40.,d.y*30.))*2.)+vec3f(0.18,0.27,0.34)*smoothstep(0.13,0.17,y);}
    let star=hash(floor(d.xy*920.));
    c+=vec3f(0.8,0.93,1.)*smoothstep(0.9984,1.,star)*1.3;
    if(chapter()==4 || chapter()==3){
        for(var j=0;j<3;j++){
            let k=f32(j);let x=a+0.017*t+0.69*k;
            let b=y-0.19-0.076*k-0.07*sin(x*4.)-0.04*sin(x*11.+sin(x*7.)*2.)-0.034*noise(vec2f(x*17.,t*0.08));
            let bands=rock(vec2f((x+0.12*b)*170.,0.21*t));
            let glow=smoothstep(-0.012,0.008,b)*exp(-abs(b)*(8.+k*2.))*(0.12+bands*bands*2.8);
            c+=mix(vec3f(0.03,1.15,0.56),vec3f(0.47,0.13,1.),smoothstep(0.01,0.17,b))*glow*(0.52+cfg.world.z);
        }
    }
    return c;
}
fn march(o:vec3f,d:vec3f,limit:f32)->vec3f {
    var t=0.;
    for(var i=0;i<76;i++){
        let p=o+d*t;
        if(t>=limit || (p.y>5. && d.y>0.) || (length(p.xz)>8. && dot(p.xz,d.xz)>0.)){break;}
        let s=map(p);
        if(abs(s.x)<0.0012){return vec3f(t,s.yz);}
        t+=abs(s.x)*0.86;
    }
    return vec3f(limit,0.,0.);
}
fn normal(p:vec3f)->vec3f {
    var n=vec3f(0.);
    for(var i=0;i<4;i++){
        let f=array<vec3f,4>(vec3f(1,-1,-1),vec3f(-1,-1,1),vec3f(-1,1,-1),vec3f(1,1,1))[i];
        n+=f*map(p+0.0015*f).x;
    }
    return normalize(n+vec3f(0.,1e-9,0.));
}
fn bump(p:vec3f,n:vec3f,m:f32)->vec3f {
    let uv=p.xz+p.y*vec2f(0.4,0.9);
    if(m==WATER){return normalize(vec3f(0.015*(noise(uv*8.)-0.5),1.,0.021*(noise(uv*vec2f(5.,30.))-0.5)));}
    let scale=select(19.,65.,m==STONE);let q=uv*scale;
    let grain=vec3f(noise(q),noise(q+14.),noise(q+32.))-0.5;
    return normalize(n+grain*select(0.095,0.32,m==STONE));
}
fn basis(n:vec3f)->mat3x3f {
    let x=normalize(cross(n,select(vec3f(0,1,0),vec3f(1,0,0),abs(n.y)>0.94)));
    return mat3x3f(x,cross(n,x),n);
}
fn smith(c:f32,a:f32)->f32{return 2.*c/(c+sqrt(a*a+(1.-a*a)*c*c));}
fn fresnel(f:vec3f,c:f32)->vec3f{return f+(1.-f)*pow(1.-clamp(c,0.,1.),5.);}
struct Material{diffuse:vec3f,f0:vec3f,alpha:f32}
fn finish(m:f32,p:vec3f)->Material {
    let grain=rock((p.xz+p.y*vec2f(0.5,1.))*6.);
    switch i32(m){
        case 2:{return Material(vec3f(0),vec3f(0.86,0.43,0.18)*(0.53+0.6*grain),0.065+0.17*grain);}
        case 5:{return Material(vec3f(0),vec3f(0.17,0.21,0.26)*grain,0.24);}
        case 6:{return Material(vec3f(0),vec3f(0.99,0.72,0.26),0.048);}
        case 7:{return Material(vec3f(0.009,0.026,0.036),vec3f(0.09),0.006);}
        default:{return Material(vec3f(0.112,0.135,0.182)*(0.16+1.15*grain*grain),vec3f(0.062),0.13+grain*0.22);}
    }
}
struct Lamp{p:vec3f,n:vec3f,power:vec3f}
// Sample the mouth of a groove, uniformly along a chosen stroke. Power
// includes segment length, width and the inverse discrete selection PDF.
fn lamp(u:f32)->Lamp {
    if(chapter()==3){
        let n=vec3f(cos(TAU*u),0.,sin(TAU*u));
        return Lamp(n*0.18+vec3f(0.,4.8*rand(),0.),n,vec3f(8.,4.7,1.5)*TAU*0.18*4.8);
    }
    var id=i32(u*24.);var origin=vec3f(0.);var n=vec3f(0.,0.,1.);
    var x=vec3f(1.,0.,0.);var y=vec3f(0.,1.,0.);var scale=0.68;var count=24.;
    switch chapter(){
        case 0:{
            let a=f32(id)*TAU/24.;n=vec3f(-sin(a),0.,cos(a));x=vec3f(cos(a),0.,sin(a))/1.44;
            origin=-5.42*n+vec3f(0.,height(id-select(0,24,id>12))*0.5+0.09,0.);
        }
        case 1:{
            let a=f32(id)*TAU/24.;n=vec3f(0,1,0);y=vec3f(sin(a),0.,-cos(a));x=vec3f(cos(a),0.,sin(a));
            origin=1.66*y+0.727*n;scale=0.17;
        }
        case 2:{
            let k=i32(u*7.)-3;id=frost_id(k);count=7.;x/=1.44;
            origin=vec3f(f32(k)*1.53,height(k)*0.5+0.09,0.58);
        }
        default:{origin=vec3f((f32(id%8)-3.5)*0.28,f32(1-id/8)*0.62+1.72,0.54);origin.x-=0.08*(origin.y-1.72);scale=0.186;}
    }
    let num=row[id*6].x;let s=row[id*6+1+i32(rand()*num)];
    let v=s.zw-s.xy;let width=0.12;
    let q=(mix(s.xy,s.zw,rand())+normalize(vec2f(-v.y,v.x))*(rand()-0.5)*width)*scale;
    let area=width*length(v)*scale*scale*num*count*length(x);
    return Lamp(origin+x*q.x+y*q.y+n*0.012,n,flame()*light(id)*area);
}
fn direct(p:vec3f,n:vec3f,v:vec3f,m:Material,u:f32)->vec3f {
    var l=lamp(u);
    // A large suspended softbox, amber in the smithy, blue moon elsewhere.
    let panel=rand()<0.5;
    if(panel){
        let tint=select(vec3f(2.6,3.6,5.),vec3f(2.6,1.2,0.43),chapter()==1);
        l=Lamp(vec3f(-3.+4.*u,6.,1.+3.*rand()),vec3f(0,-1,0),12.*tint);
    }
    let delta=l.p-p;let r=length(delta);let d=delta/r;
    let nl=dot(n,d);let cl=dot(l.n,-d);
    if(nl<=0. || cl<=0. || march(p,d,r-0.064).y>0.){return vec3f(0.);}
    let h=normalize(d+v);let nv=max(dot(n,v),0.001);let nh=max(dot(n,h),0.);
    let a=m.alpha;let den=nh*nh*(a*a-1.)+1.;let distribution=a*a/(0.5*TAU*den*den);
    let f=fresnel(m.f0,dot(v,h));
    let spec=f*distribution*smith(nl,a)*smith(nv,a)/(4.*nl*nv);
    // Glossy paths find the rune directly; don't also count its NEE specular.
    let brdf=(1.-f)*m.diffuse*(2./TAU)+select(vec3f(0.),spec,panel);
    return brdf*l.power*(2.*nl*cl/max(r*r,0.001));
}
fn path(dir:vec3f,u:f32)->vec4f {
    var o=eng.eye.xyz;var d=dir;var weight=vec3f(1.);var sum=vec3f(0.);
    var depth=32.;var medium=0.;var diffuse=false;
    for(var bounce=0;bounce<=i32(cfg.style.y);bounce++){
        let floor_t=select(300.,-o.y/d.y,d.y< -0.001);
        var hit=march(o,d,floor_t);let floor_hit=hit.y==0. && floor_t<300.;
        if(floor_hit){hit.y=select(STONE,WATER,chapter()==0 || chapter()>=3);}
        if(hit.y==0.){sum+=weight*sky(d);break;}
        if(bounce==0){depth=hit.x;}
        let p=o+d*hit.x;
        if(medium>0.){
            let sigma=select(vec3f(1.17,0.28,0.1),vec3f(0.07,1.21,3.4),medium==AMBER);
            weight*=exp(-sigma*hit.x);
        }
        if(hit.y==FIRE || hit.y==AXIS){
            if(!diffuse || (chapter()==3 && hit.y==FIRE)){
                let emission=select(flame(),vec3f(9.,2.2,0.21),medium==AMBER);
                sum+=weight*select(emission*hit.z,vec3f(8.,4.7,1.5),hit.y==AXIS);
            }
            break;
        }
        if(bounce==i32(cfg.style.y)){break;}
        var n=vec3f(0.,1.,0.);if(!floor_hit){n=normal(p);}
        if(dot(d,n)>0.){n=-n;}
        diffuse=false;
        if(hit.y==ICE || hit.y==AMBER){
            let ior=select(1.31,1.54,hit.y==AMBER);
            let eta=select(1./ior,ior,medium>0.);let transmitted=refract(d,n,eta);
            let f0=(ior-1.)/(ior+1.);
            if(dot(transmitted,transmitted)<0.1 || rand()<fresnel(vec3f(f0*f0),dot(-d,n)).x){
                d=reflect(d,n);o=p+n*0.006;
            }else{
                d=transmitted;o=p-n*0.006;medium=select(hit.y,0.,medium>0.);
            }
            continue;
        }
        o=p+n*0.006;
        let geom=n;let micro=bump(p,n,hit.y);if(dot(micro,-d)>0.001){n=micro;}
        let m=finish(hit.y,p);let nv=max(dot(n,-d),0.001);
        sum+=weight*min(direct(o,n,-d,m,fract(u+f32(bounce)*0.38197)),vec3f(4.));
        let prob=select(0.28,1.,m.diffuse.x==0. || hit.y==WATER);
        let phi=TAU*rand();let z=rand();let frame=basis(n);
        if(rand()<prob){
            // GGX NDF inversion; D cancels the half-vector sampling density.
            let c=sqrt((1.-z)/(1.+(m.alpha*m.alpha-1.)*z));
            let h=frame*vec3f(vec2f(cos(phi),sin(phi))*sqrt(max(0.,1.-c*c)),c);
            let vh=dot(-d,h);d=reflect(d,h);let nl=dot(d,n);
            if(nl<=0. || vh<=0.){break;}
            weight*=fresnel(m.f0,vh)*smith(nv,m.alpha)*smith(nl,m.alpha)*vh/(nv*c*prob);
        }else{
            diffuse=true;
            d=frame*vec3f(vec2f(cos(phi),sin(phi))*sqrt(z),sqrt(1.-z));
            weight*=m.diffuse*(1.-fresnel(m.f0,nv))/(1.-prob);
        }
        if(dot(geom,d)<=0.){break;}
    }
    return vec4f(min(sum,vec3f(16.)),depth);
}
@vertex fn vs(@builtin(vertex_index)i:u32)->@builtin(position) vec4f{
    return vec4f(f32((i<<1u)&2u)*2.-1.,f32(i&2u)*2.-1.,0.,1.);
}
@fragment fn fs(@builtin(position) pos:vec4f)->@location(0) vec4f {
    let pixel=u32(pos.x)+u32(pos.y)*u32(eng.viewport.x);
    let offset=u32(cfg.style.z);let spp=u32(cfg.style.w);
    state=pixel*2246822519u;let shift=vec2f(rand(),rand());
    var batch=vec4f(0.);
    for(var i=0u;i<spp;i++){
        let k=offset+i+1u;state=pixel*2246822519u+k*3266489917u;
        let jitter=fract(shift+vec2f(radical(k,2u),radical(k,3u)))-0.5;
        let ndc=((pos.xy+jitter)*eng.viewport.zw-0.5)*vec2f(2.,-2.);
        batch+=path(ray(ndc),(f32(i)+rand())/f32(spp));
    }
    let prev=textureLoad(history,vec2i(pos.xy),0);
    return mix(prev,batch/f32(spp),f32(spp)/f32(min(offset,1024u)+spp));
}
