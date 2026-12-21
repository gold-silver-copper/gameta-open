import package::stone::{s,vertex,plane,rot};
import package::engine::hash::hash21;
import package::engine::math::TAU;
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {return vertex(i);}
const INK=vec3f(0.039,0.031,0.028);
const LAPIS=vec3f(0.035,0.13,0.31);
const IVORY=vec3f(0.94,0.81,0.57);
const RED=vec3f(0.47,0.061,0.039);
const YELLOW=vec3f(0.95,0.46,0.075);
// A crossing swaps the overpass; a dark selvage separates both ribbons.
fn weave(a:f32,b:f32,over:bool,w:f32)->vec3f {
    let d=select(vec2f(b,a),vec2f(a,b),over);
    let first=abs(d.x)<1.37*w;
    let h=abs(select(d.y,d.x,first))/w;
    if(h>1.37){return IVORY;}
    if(h>0.94){return INK;}
    if(h<0.29){return YELLOW;}
    return select(LAPIS,RED,first==over);
}
fn stone_at(p:vec2f)->vec3f {
    let q=abs(p);
    let m=max(q.x,q.y);
    if(m>1.0){return select(RED,INK,fract(m*10.0)<0.5);}
    if(m>0.96 || abs(m-0.77)<0.018){return INK;}
    if(m>0.78){
        // Parameterise each side of the *same* concentric square.
        // Each corner joins phase 1 to phase 0, at every ribbon radius.
        let along=select(-sign(p.y)*p.x,sign(p.x)*p.y,q.x>q.y)/m;
        let a=TAU*s.design.y*0.5*(along+1.0);
        let v=0.048*sin(a);
        return weave(m-0.87-v,m-0.87+v,cos(a)>0.0,0.026);
    }
    let k=abs(q-0.54);
    if(max(k.x,k.y)<0.209){
        let loops=length(max(k-vec2f(0.092,0.0),vec2f(0.0)))-0.071;
        let crossbar=length(max(k.yx-vec2f(0.092,0.0),vec2f(0.0)))-0.071;
        return weave(loops,crossbar,(q.x>0.54)==(q.y>0.54),0.033);
    }
    let r=length(p);
    let a=atan2(p.y,p.x)/TAU;
    if(r>0.67){return IVORY;}
    if(r>0.54){return select(INK,select(YELLOW,RED,fract(a*32.0)<0.5),abs(r-0.605)<0.041);}
    if(r<0.106){return select(YELLOW,RED,r<0.071);}
    let f=fract(16.0*a+0.5)-0.5;
    let tip=select(0.38,0.535,cos(TAU*8.0*a)>0.0);
    if(r<mix(tip,0.112,2.0*abs(f))){return select(IVORY,YELLOW,f>0.0);}
    return LAPIS;
}
@fragment fn fs(@builtin(position) pos:vec4f)->@location(0) vec4f {
    let uv=plane(pos);
    let act=s.time.x;
    let u=s.time.y;
    var aim=vec2f(0.0);
    var span=0.42;
    switch i32(act) {
        case 0:{aim=vec2f(0.64-1.28*u,0.83);span=0.21;}
        case 1:{aim=vec2f(0.54,0.54);span=0.19+0.18*u;}
        case 2:{aim=0.33*vec2f(cos(4.0*u),sin(4.0*u));span=0.3;}
        case 3:{span=0.41+u*0.38;}
        default:{span=0.7+u*0.49;}
    }
    let angle=select(0.17*sin(s.time.z*0.12),1.6*u,act==3.0);
    let p=rot(angle)*uv*span*s.lens.z/(1.0-0.19*uv.y)+aim+s.lens.xy;
    let pitch=s.design.x*0.5;
    let tile=floor(p*pitch);
    let centre=(tile+0.5)/pitch;
    let seed=hash21(tile);
    let local=rot(0.094*(seed-0.5))*(fract(p*pitch)-0.5);
    let edge=max(abs(local.x),abs(local.y));
    let assembled=select(0.0,1.8,act==4.0);
    let delay=select(0.16-0.57*(centre.x-aim.x),0.6*length(centre-aim)/span,act>0.0);
    let laid=smoothstep(0.0,0.08,1.09*u+0.18-delay*0.66-seed*0.24+assembled);
    let bevel=smoothstep(0.33,0.45,edge);
    let grout=vec3f(0.23,0.17,0.105)*(0.68+0.32*hash21(floor(p*740.0)));
    let color=stone_at(centre)*(0.74+0.42*seed)*(1.0+bevel*(local.y-local.x));
    let shine=exp(-14.0*pow(abs(uv.x+uv.y*0.58-0.8*sin(s.time.z*0.19)),2.0));
    let mask=1.0-smoothstep(0.41*laid,0.46*laid+0.001,edge);
    let spec=shine*(0.12+0.17*s.time.w)*(1.3-mask*0.88+seed*bevel);
    return vec4f(mix(grout,color,mask*laid)*(1.05-0.21*uv.x)+spec,1.0);
}
