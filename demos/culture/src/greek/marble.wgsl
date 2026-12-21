import package::geometry::{apex,width};
import package::tools::{s,block,grain};

// Idealised golden facade, eight by seventeen columns at unit pitch.
fn field(p:vec3f)->f32{
    let a=abs(p);
    let bound=block(p-vec3f(0.,2.34,0.),vec3f(4.5,2.8,9.));
    if(bound>0.2){return bound;}
    let cell=vec2f(clamp(round(a.x-0.5),0.,3.)+0.5,min(8.,round(a.z)));
    // Choose the nearest perimeter column even behind the first rank.
    let side=a.xz-vec2f(3.5,cell.y);
    let end=a.xz-vec2f(cell.x,8.);
    let q=select(side,end,dot(side,side)>dot(end,end));
    let t=clamp(p.y/3.04,0.,1.);
    let radius=0.265-0.055*t+0.058*t*(1.-t);
    let flute=0.009*(1.+cos(20.*atan2(q.x,q.y)));
    let column=max(length(q)-radius+flute,abs(p.y-1.52)-1.52);
    let echinus=max(length(q)-0.24-0.42*(p.y-3.),abs(p.y-3.08)-0.12);
    let abacus=block(vec3f(q,p.y-3.23),vec3f(0.347,0.347,0.059));
    var d=min(min(column,echinus),abacus);
    // Inner sanctuary and deep shadow under the cornice.
    d=min(d,block(p-vec3f(0.,1.7,0.),vec3f(2.21,1.7,6.41)));
    let inset=max(a.x-width*0.5,a.z-8.5);
    d=min(d,max(inset+0.105,abs(p.y-3.59)-0.31));
    d=min(d,max(inset,abs(p.y-3.96)-0.072));
    let roof=max(inset,max(4.-p.y,p.y-apex+(apex-4.)*a.x*2./width));
    d=min(d,roof);
    for(var k=0;k<3;k++){
        let h=f32(k)*0.144;
        d=min(d,max(inset-1.35*h,abs(p.y+0.072+h)-0.072));
    }
    return d;
}
fn sun()->vec3f{
    let x=(s.shot.x+s.shot.y)*0.785;
    return normalize(vec3f(-0.16*cos(x)-0.5*sin(x),0.04+sin(x),-cos(x)+0.68*sin(x)));
}
fn shade(p:vec3f,n:vec3f,rd:vec3f)->vec3f{
    let l=sun();
    let grainy=grain(floor(p*245.));
    let vein=sin(p.y*15.+p.x*4.+sin(p.z*9.+p.y*4.)+grainy*0.45);
    var stone=vec3f(0.92,0.82,0.65)*(0.91+0.1*grainy-0.14*pow(abs(vein),18.));
    let front=abs(p.z)-abs(p.x)>4.48;
    let along=select(p.z,p.x,front);
    if(abs(p.y-3.708)<0.155){
        let x=abs(fract(along*2.+0.5)-0.5);
        if(x<0.198){
            stone=vec3f(0.05,0.144,0.25)*select(1.,0.23,x<0.037 || abs(x-0.15)<0.033);
        }else{
            let v=vec2f((x-0.5)*0.5,p.y-3.71);
            let petal=length(v)-0.081-0.024*cos(8.*atan2(v.y,v.x));
            stone*=select(vec3f(0.77,0.22,0.12),vec3f(1.17,0.95,0.54),petal<0.);
        }
    }
    if(p.y>4.04 && abs(p.z)>8.47){
        let edge=apex-(apex-4.)*abs(p.x)*2./width-p.y;
        if(edge>0.092 && p.y>4.14){stone*=vec3f(0.29,0.38,0.53);}
    }
    let day=smoothstep(-0.2,0.48,l.y);
    let warm=mix(vec3f(2.5,0.83,0.32),vec3f(1.62,1.47,1.22),day);
    let direct=warm*max(0.,dot(l,n))*smoothstep(-0.16,0.1,l.y);
    let moon=vec3f(0.24,0.33,0.62)*max(0.,dot(n,normalize(vec3f(0.66,0.4,0.8))));
    var shadow=1.;
    for(var i=1;i<=8;i++){
        let t=0.025*f32(i*i);
        shadow=min(shadow,clamp(field(p+n*0.01+l*t)*6./t,0.,1.));
    }
    let ambient=mix(moon+vec3f(0.04,0.055,0.11),vec3f(0.26,0.32,0.46),day);
    return stone*(ambient+direct*shadow)*(0.69+0.31*smoothstep(0.,0.31,p.y));
}
fn sky(rd:vec3f)->vec4f{
    let l=sun();
    let day=smoothstep(-0.28,0.39,l.y);
    let haze=exp(-abs(rd.y)*6.);
    let blue=mix(vec3f(0.008,0.015,0.079),vec3f(0.11,0.42,1.),day);
    let horizon=mix(vec3f(0.056,0.067,0.23),vec3f(1.75,0.59,0.22),smoothstep(-0.37,0.,l.y));
    let disk=pow(max(0.,dot(l,rd)),880.)*4.;
    let sea=vec3f(0.011,0.12,0.21)*(0.32+day);
    let clouds=mix(blue,horizon,haze)+vec3f(1.,0.74,0.26)*disk;
    let water=1.-smoothstep(-0.16,-0.12,rd.y);
    return vec4f(mix(clouds,sea,water),max(water,0.47+0.53*day));
}
