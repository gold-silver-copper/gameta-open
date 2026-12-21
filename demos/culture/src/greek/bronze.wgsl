import package::geometry::teeth;
import package::tools::{s,tau,grain,rot,letter,zodiac};

// A compact demonstrator, not a facsimile of the surviving fragments.
// One pitch per lunar month. Opposite signs reverse adjacent gears;
// a half pitch on the idler puts a valley opposite each driving tooth.
fn centre(i:i32)->vec2f{
    return vec2f(f32(i-1)*0.0175*(abs(teeth[i])+abs(teeth.y)),0.);
}
fn local(p:vec2f,i:i32)->vec2f{
    return rot(p-centre(i),-tau*(s.cycles.x+select(0.,0.5,i==1))/teeth[i]);
}
fn wheel(p:vec3f,i:i32)->f32{
    let q=local(p.xy,i);
    let r=length(q);
    let a=atan2(q.y,q.x);
    let radius=abs(teeth[i])*0.0175;
    let tip=radius+0.024*cos(a*teeth[i]);
    let radial=max((r-tip)*0.52,r-radius-0.024);
    let spoke=min(abs(sin(3.*a))*r/3.-0.036,0.61*radius-r);
    let web=min(max(radial,spoke),r-0.115);
    let disk=max(web,abs(p.z)-0.064);
    let axle=max(r-0.046,abs(p.z)-0.132);
    return min(axle,disk)+0.0015;
}
fn field(p:vec3f)->f32{
    let plate=max(length(p.xy)-1.83,abs(p.z+0.19)-0.04);
    let bound=max(length(p.xy)-1.86,abs(p.z)-0.24);
    if(bound>0.03){return bound;}
    return min(plate,min(wheel(p,0),min(wheel(p,1),wheel(p,2))));
}
fn engraved(q:vec2f,radius:f32,turn:f32,div:f32)->bool{
    let r=length(q)/radius;
    let a=fract(atan2(q.x,q.y)/tau+1.);
    let ticks=r>0.9 && r<0.954 && fract(a*div)<0.33;
    let band=abs(r-0.89)<0.009 || abs(r-0.654)<0.008;
    let hand=rot(q,tau*turn)/radius;
    let x=fract(a*12.)*4.;
    let idx=(u32(a*12.)*3u+u32(x))%36u;
    let glyph=r>0.684 && r<0.85 && x<3. && letter(vec2f(fract(x),(0.85-r)*6.),zodiac[idx]);
    return ticks || band || glyph || (abs(hand.x)<0.015 && hand.y>0. && hand.y<0.97);
}
fn shade(p:vec3f,n:vec3f,rd:vec3f)->vec3f{
    var i=1;
    if(p.x < -0.42){i=0;}else if(p.x>0.42){i=2;}
    let q=p.xy-centre(i);
    let r=abs(teeth[i])*0.0175;
    let cycle=vec3f(s.cycles.y,s.cycles.w,s.cycles.z);
    let counts=vec3f(235.,19.,223.);
    let plate=p.z < -0.14;
    let cut=select(engraved(q,r,cycle[i],counts[i]),engraved(p.xy,1.83,s.cycles.w,360.),plate);
    let v=select(local(p.xy,i),p.xy,plate);
    let grit=grain(floor(vec3f(v*360.,5.)));
    let flecks=0.25*grit+0.32*sin(19.*v.x+3.*sin(27.*v.y))+0.22*cos(43.*v.y+sin(v.x*72.));
    let age=1.-smoothstep(0.6,4.3,s.shot.x+s.shot.y);
    let patina=smoothstep(0.32,0.81,age+flecks-0.19);
    let brass=vec3f(0.78,0.39,0.087);
    var metal=mix(brass,vec3f(0.027,0.32,0.26),patina)*(0.83+0.24*grit);
    if(plate){metal*=0.19;}
    let l=normalize(vec3f(-0.69+0.49*sin(s.shot.w*0.45),0.72,0.87));
    let reflected=reflect(rd,n);
    let glint=pow(max(0.,dot(l,reflected)),22.)*2.5;
    let strip=exp(-abs(reflected.x+0.47*reflected.y-0.1)*8.);
    let light=0.22+0.57*max(0.,dot(n,l))+(1.-patina)*(glint+strip);
    return select(metal*light,vec3f(1.,0.58,0.17)*(1.2+s.shot.z),cut);
}
fn sky(rd:vec3f)->vec4f{return vec4f(vec3f(0.008,0.055,0.068)*(0.8+rd.y),1.);}
