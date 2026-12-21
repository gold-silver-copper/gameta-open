import package::stone::{s,vertex,plane,marble,rot};
import package::engine::noise::fbm;

@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {return vertex(i);}
// Pen widths are half widths in cap heights. Hairlines, stems and serifs
// are cut by the same triangular tool, so narrow strokes are shallower.
fn line(p:vec2f,a:vec2f,b:vec2f,w:f32)->f32 {
    let v=b-a;
    return w-length(p-a-v*clamp(dot(p-a,v)/dot(v,v),0.0,1.0));
}
fn stem(p:vec2f,x:f32,w:f32)->f32 {
    let q=abs(p-vec2f(x,0.0));
    let flare=0.09*smoothstep(0.39,0.5,q.y);
    return min(w+flare-q.x,0.51-q.y);
}
fn letter(p:vec2f,c:u32)->f32 {
    let l=vec2f(-0.32,-0.49);let h=vec2f(-0.32,0.49);
    let r=vec2f(0.32,-0.49);let k=vec2f(0.32,0.49);
    let a=vec2f(0.0,0.49);
    let left=stem(p,-0.32,0.061);
    switch c {
        case 65u,86u:{ // A, V
            let q=select(-p,p,c==65u);
            var d=max(line(q,l,a,0.023),line(q,a,r,0.058));
            d=max(d,line(vec2f(abs(q.x),q.y),vec2f(0.20,-0.49),vec2f(0.45,-0.49),0.019));
            if(c==65u){d=max(d,line(q,vec2f(-0.21,-0.13),vec2f(0.21,-0.13),0.021));}
            return d;
        }
        case 69u:{
            let q=vec2f(p.x,abs(p.y));
            return max(max(left,line(q,h,k,0.023)),max(line(p,vec2f(-0.32,0.0),vec2f(0.21,0.0),0.025),line(q,k,vec2f(0.36,0.36),0.028)));
        }
        case 73u:{return stem(p,0.0,0.065);}
        case 77u:{return max(max(stem(p,-0.36,0.025),stem(p,0.36,0.06)),max(line(p,vec2f(-0.36,0.48),-a,0.049),line(p,-a,vec2f(0.36,0.48),0.022)));}
        case 78u:{return max(max(stem(p,-0.32,0.025),stem(p,0.32,0.025)),line(p,h,r,0.054));}
        case 79u:{return 0.026+abs(p.x)*0.1-abs(length(p*vec2f(1.23,1.0))-0.49);}
        case 80u,82u:{
            let q=(p-vec2f(-0.07,0.24))*vec2f(0.71,1.0);
            var d=max(left,min(0.027+0.09*abs(q.x)-abs(length(q)-0.25),p.x+0.32));
            if(c==82u){d=max(d,line(p,vec2f(-0.05,0.0),vec2f(0.36,-0.49),0.058));}
            return d;
        }
        case 84u:{return max(stem(p,0.0,0.061),max(line(p,h,k,0.024),line(vec2f(abs(p.x),p.y),k,vec2f(0.36,0.35),0.026)));}
        default:{return max(line(p,h,r,0.06),line(p,l,k,0.025));}
    }
}
fn cut(p:vec2f)->f32 {
    let x=p.x+s.design.x*0.5;
    let y=abs(p.y);
    if(x>=0.0 && x<s.design.x && y<0.6){
        let i=u32(x);
        let c=s.letters[i/4u][i%4u];
        let front=(s.time.y*1.4+0.03)*s.design.x;
        return max(0.0,min(letter(vec2f(fract(x)-0.5,p.y),c),front-x))*s.design.y;
    }
    let leaf=vec2f(fract(p.x*3.0)-0.5,abs(y-0.98)*3.0-0.20);
    let q=rot(-0.66)*leaf;
    let blade=0.135-abs(q.y)-q.x*q.x*0.86;
    return max(0.0,max(0.022-abs(abs(y-0.98)-0.26),max(0.018-abs(y-0.98),blade*0.34)));
}
@fragment fn fs(@builtin(position) pos:vec4f)->@location(0) vec4f {
    let uv=plane(pos);
    let u=s.time.y;
    let act=s.time.x;
    let skew=0.23*sin(act*2.4+u*2.0);
    let scale=mix(0.72,s.design.x*0.34+0.31,smoothstep(0.04,0.91,u));
    let shift=(u*1.4-0.47)*s.design.x*(1.0-smoothstep(0.26,0.75,u));
    let base=rot(skew*0.33)*uv*scale*s.lens.z/(1.0+skew*uv.y)+s.lens.xy+vec2f(shift,0.0);
    let rd=normalize(vec3f(uv*0.21+vec2f(skew,0.14),-1.0));
    var hit=vec3f(base,0.0);
    for(var i=0;i<20;i++){
        let d=hit.z+cut(hit.xy);
        if(d<0.00025){break;}
        hit+=rd*d*0.51;
    }
    let p=hit.xy;
    let d=cut(p);
    let e=vec2f(0.001,0.0);
    let n=normalize(vec3f(cut(p+e)-cut(p-e),cut(p+e.yx)-cut(p-e.yx),0.002));
    let sun=normalize(vec3f(-1.0,0.49+0.3*sin(s.time.z*0.15),0.33));
    let gold=smoothstep(0.35,0.86,u)*smoothstep(0.002,0.009,d);
    let pores=fbm(vec3f(p*vec2f(3.0,27.0),0.32),3);
    let stone=mix(marble(p),vec3f(0.74,0.51,0.31)*(1.0+pores*0.42),fract(act*0.5)*1.7);
    let albedo=mix(stone,vec3f(1.0,0.53,0.094),gold);
    let shade=0.18+0.82*smoothstep(-0.9,0.1,0.85+uv.x*0.6+uv.y*0.45+skew);
    let glint=pow(max(0.0,dot(n,normalize(sun-rd))),18.0)*gold*(4.0+s.time.w);
    let seam=smoothstep(0.0,0.043,abs(abs(p.y)-1.52));
    let light=0.2+1.9*max(0.0,dot(n,sun))+glint;
    return vec4f(albedo*light*shade*seam*exp(-d*14.0),1.0);
}
