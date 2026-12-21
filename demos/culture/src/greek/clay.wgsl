import package::geometry::rows;
import package::tools::{s,tau,grain,rot,line,letter,kalos};

// Wheel profile in the radial plane; hollow neck, rolled lip and ring foot.
fn field(p:vec3f)->f32{
    let r=length(p.xz);
    let h=p.y;
    let belly=(length(vec2f(r,(h-0.16)*0.81))-0.84)*0.86;
    let cone=max((r-0.819-0.52*(h+0.07))*0.83,max(h+0.07,-1.19-h));
    var d=min(max(belly,-h-0.07),cone);
    let neck=max(abs(r-0.325)-0.048,abs(h-1.055)-0.32);
    d=min(d,min(neck,length(vec2f(r-0.36,h-1.39))-0.082));
    d=min(d,max(r-0.38,abs(h+1.21)-0.068));
    let handle=vec2f(abs(p.x)-0.47,(h-0.92)*0.69);
    d=min(d,length(vec2f(length(handle)-0.29,p.z))-0.061);
    return d;
}
fn runner(q:vec2f)->bool{
    let p=q-vec2f(0.5,0.5);
    var d=length(p-vec2f(0.13,0.315))-0.079;
    d=min(d,line(p,vec2f(-0.02,-0.025),vec2f(0.09,0.21))-0.088);
    for(var j=0;j<2;j++){
        let a=f32(j)*2.-1.;
        let knee=vec2f(a*0.182,-0.16+a*0.07);
        let foot=knee+vec2f(-0.129,-0.19);
        let elbow=vec2f(0.08+a*0.175,0.11-a*0.048);
        d=min(d,line(p,vec2f(-0.026,-0.04),knee)-0.056);
        d=min(d,line(p,knee,foot)-0.036);
        d=min(d,line(p,foot,foot+vec2f(0.082,0.))-0.026);
        d=min(d,line(p,vec2f(0.075,0.17),elbow)-0.038);
        d=min(d,line(p,elbow,elbow+vec2f(a*0.11,a*0.13))-0.028);
    }
    return d<0. && length(p-vec2f(0.168,0.332))>0.013;
}
fn slip(a:f32,h:f32)->bool{
    let band=select(h+0.425,h-0.58,h>0.);
    if(abs(band)<0.127){
        let y=u32(clamp((band+0.127)*7./0.254,0.,6.));
        return (rows[y]&(1u<<u32(fract(a*16.)*8.)))!=0u;
    }
    if(h > -0.28 && h<0.43){return runner(vec2f(fract(a*7.),(h+0.28)/0.71))!=(s.shot.x==1. || s.shot.x==2.);}
    if(h>0.72 && h<0.97){
        let v=vec2f(fract(a*10.)-0.5,(h-0.72)*4.);
        let angle=atan2(v.x,v.y);
        let leaf=rot(v,round(angle/0.32)*0.32);
        return length((leaf-vec2f(0.,0.46))*vec2f(16.,2.52))<1.;
    }
    if(abs(h-1.17)<0.084){let x=fract(a*3.)*6.;return x<5. && letter(vec2f(fract(x),(1.254-h)/0.168),kalos[u32(x)%5u]);}
    if(abs(h+0.733)<0.139){
        let v=vec2f(fract(a*21.)-0.5,abs(h+0.733)*3.);
        return v.y<0.035 || length(rot(v-vec2f(0.,0.18),-0.52)*vec2f(3.,12.))<1.;
    }
    return abs(fract(h*17.)-0.5)<0.125 && abs(h)<1.34;
}
fn shade(p:vec3f,n:vec3f,rd:vec3f)->vec3f{
    let a=atan2(p.x,p.z)/tau+0.5;
    let black=vec3f(0.019,0.011,0.016);
    let red=vec3f(0.85,0.189,0.058)*(0.83+0.26*grain(floor(p*480.)));
    let albedo=select(black,red,slip(a,p.y));
    let l=normalize(vec3f(-0.85,0.96,0.74));
    let spec=pow(max(dot(reflect(rd,n),l),0.),50.);
    let rim=pow(1.-clamp(dot(-rd,n),0.,1.),3.);
    return albedo*(0.28+1.45*max(0.,dot(n,l)))+vec3f(1.,0.68,0.38)*(spec*0.48+rim*0.29);
}
fn sky(rd:vec3f)->vec4f{return vec4f(vec3f(0.105,0.029,0.012)*exp(-abs(rd.y)*3.)+vec3f(0.005,0.004,0.009),1.);}
