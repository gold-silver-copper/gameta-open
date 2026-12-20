import package::engine::view::eng;
import package::engine::hash::{hash13,hash21};
import package::paper::{s,rot};

// The lathe profile is a rounded quarter circle tangent to a straight lip.
fn clay(p:vec3f)->f32 {
    let r=length(p.xz)+0.008*sin(p.y*26.0+p.z*3.0)+0.009*sin(13.0*p.x+7.0*p.z);
    let q=vec2f(r-0.48,p.y-0.04);
    let d=length(max(q*vec2f(1.0,-1.0),vec2f(0.0)))-0.53;
    let lip=p.y-0.50+0.012*sin(8.0*p.z+4.0*p.x);
    let foot=max(abs(r-0.42)-0.05,abs(p.y+0.58)-0.065);
    return min(foot,max(abs(d)-0.054,lip));
}
// F2-F1 is 2-Lipschitz. Cut back each cell on both sides of the bisector.
fn fracture(p:vec3f)->vec4f {
    let x=p+0.018*sin(p.yzx*19.0)+0.006*sin(p.zxy*51.0);
    var near=20.0;var far=20.0;var seed=vec3f(0.0);
    for(var i=0;i<18;i++){
        let v=s.sites[i].xyz;let r=dot(x-v,x-v);
        if(r<near){far=near;near=r;seed=v;}else{far=min(far,r);}
    }
    return vec4f(seed,0.5*(sqrt(far)-sqrt(near)));
}
fn shape(p:vec3f,gap:f32)->f32 {
    if(gap<=0.0){return clay(p);}
    let f=fracture(p);
    return max(clay(p-gap*f.xyz),0.32*gap-f.w);
}
fn candle(n:vec3f,v:vec3f,l:vec3f)->f32 {
    let h=normalize(v+l);
    let nh=max(dot(n,h),0.0);let nv=max(dot(v,n),0.001);let nl=max(dot(n,l),0.0);
    let a2=0.007;
    let d=1.0+(a2-1.0)*nh*nh;
    let ggx=a2/(3.14159*d*d);
    return ggx*nl/(4.0*(nv*0.95+0.05)*(nl*0.95+0.05));
}
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {
    return vec4f(f32((i<<1u)&2u)*2.0-1.0,f32(i&2u)*2.0-1.0,0.0,1.0);
}
@fragment fn fs(@builtin(position) pix:vec4f)->@location(0) vec4f {
    let t=eng.clock.x;let m=s.view.w;
    let uv=(pix.xy-eng.viewport.xy*0.5)*vec2f(2.0,-2.0)*eng.viewport.w/s.view.z;
    let gap=0.31*smoothstep(0.88,1.82,m)*(1.0-smoothstep(2.1,2.86,m));
    let pitch=clamp(0.37+0.17*sin(t*0.098)+s.view.y+0.4*gap,0.02,1.48);
    let yaw=rot(t*0.064+s.view.x*2.5);
    let eye=vec3f(0.0,sin(pitch),cos(pitch));
    let up=vec3f(0.0,eye.z,-eye.y);
    let z=1.0+0.19*gap-0.24*sin(3.14159*clamp(m-3.0,0.0,1.0));
    let ray=normalize((vec3f(uv.x,0.0,0.0)+uv.y*up)*z-3.8*eye);
    let flick=1.0+0.05*sin(t*7.0)+0.07*sin(t*3.3);
    let gold=vec3f(1.0,0.48,0.068);
    var c=vec3f(0.009,0.014,0.018)+gold*0.16*exp(-2.0*length(uv+vec2f(1.2,-0.2)));
    for(var j=0;j<6;j++){
        let a=f32(j);let d=length(uv-vec2f(select(-1.0,1.0,j%2==0)*(1.18+0.21*sin(a*7.0)),0.24+0.43*sin(a*2.2)));
        c+=gold*flick*(0.6*exp(-22.0*d*d)+1.6*(1.0-smoothstep(0.018,0.084,d)));
    }
    let ground=(-0.65-4.0*eye.y)/min(-0.001,ray.y);
    let floorp=(eye*4.0+ground*ray).xz;
    c+=gold*vec3f(0.26,0.1,0.06)*exp(-abs(floorp.y)*0.75)*smoothstep(0.44,1.03,length(floorp))*(1.0+0.16*sin(142.0*floorp.y));
    var dist=2.35;
    for(var i=0;i<100;i++){
        let x=eye*4.0+dist*ray;let q=yaw*x.xz;let p=vec3f(q.x,x.y,q.y);
        let d=shape(p,gap);
        if(d<0.0014){
            let e=vec2f(0.002,0.0);
            let nn=normalize(vec3f(shape(p+e.xyy,gap),shape(p+e.yxy,gap),shape(p+e.yyx,gap))-d+vec3f(0.000001));
            let nx=transpose(yaw)*nn.xz;let n=vec3f(nx.x,nn.y,nx.y);
            let f=fracture(p);let light=normalize(vec3f(-1.0,0.85,0.62));
            let rim=pow(1.0-clamp(dot(n,-ray),0.0,1.0),3.0);
            let grit=hash13(floor(p*312.0));
            c=vec3f(0.018,0.018,0.021)*(0.57+grit*0.52+2.0*max(dot(n,light),0.0))+vec3f(0.14,0.12,0.09)*rim;
            let front=(m-3.0)*1.86-0.88;
            let flow=p.y+0.12*sin(4.0*p.x+2.0*p.z)-front;
            let seam=(1.0-smoothstep(0.009,0.017,f.w))*(1.0-smoothstep(-0.05,0.02,flow));
            let spec=candle(n,-ray,light)+candle(n,-ray,normalize(vec3f(1.0,0.48,0.35)));
            c=mix(c,gold*(0.68+rim+2.7*spec+0.48*grit+3.8*exp(-abs(flow)*5.0))*flick,seam);
            c+=gold*exp(-63.0*f.w-9.0*abs(flow))*3.4;
            break;
        }
        dist+=d*0.59;if(dist>5.65){break;}
    }
    return vec4f(c*(0.96+0.08*hash21(pix.xy)),1.0);
}
