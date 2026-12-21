import package::engine::view::{eng,ray};
import package::engine::noise::{fbm,gnoise};
import package::motifs::{s,triangle};

// Each stone carries one aicme: BLFSN, HDTCQ, MG-NG-Z-R, AOUEI.
// Distance on the two unfolded faces meeting at the reader's edge.
fn inscription(q:vec2f,group_id:i32)->f32 {
    let row=clamp(round((q.y-s.rows.x)/s.rows.y),0.0,s.rows.w-1.0);
    let line=s.strokes[group_id];
    let v=line.zw-line.xy;
    var d=1.0;
    for(var i=0;i<=i32(row);i++){
        let y=s.rows.x+row*s.rows.y+(f32(i)-0.5*row)*s.rows.z;
        let a=q-vec2f(0.0,y)-line.xy;
        d=min(d,length(a-v*clamp(dot(a,v)/dot(v,v),0.0,1.0)));
    }
    return d;
}
fn stone(p:vec3f)->vec3f {
    let index=clamp(round(p.x/2.2+1.5),0.0,3.0);
    let x=p.x-2.2*(index-1.5);
    let cap=p.y-3.49+0.23*x+0.08*sin(index*6.7+x*7.0);
    let width=0.79-0.048*p.y+0.025*sin(p.y*4.0+index);
    let flank=(abs(x)+abs(p.z)-width)*0.707;
    let d=max(cap,flank)+0.042*gnoise(p*4.0);
    return vec3f(d,x,index);
}
fn moor(p:vec3f)->f32 {
    let rock=stone(p);
    let floor_d=p.y+0.08*gnoise(p*2.0);
    if rock.x>0.05 || p.z<0.0 {return min(floor_d,rock.x);}
    let cuts=inscription(vec2f(rock.y*1.414,p.y),i32(rock.z));
    let depth=0.022*(1.0-smoothstep(0.0,0.019,cuts));
    return min(floor_d,rock.x+depth);
}
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f{return triangle(i);}
@fragment fn fs(@builtin(position) px:vec4f)->@location(0) vec4f {
    let rd=ray(px.xy*eng.viewport.zw*vec2f(2.0,-2.0)+vec2f(-1.0,1.0));
    let ro=eng.eye.xyz;
    let wind=eng.clock.x*0.13;
    let haze=vec3f(0.28,0.33,0.41);
    let cloud=fbm(rd*vec3f(4.0,18.0,5.0)+vec3f(wind,0.0,0.0),4);
    let dusk=exp(-abs(rd.y)*5.3);
    let sky=vec3f(0.009,0.019,0.072)+dusk*(vec3f(0.41,0.17,0.14)+cloud*0.11);
    var t=0.0;
    for(var i=0;i<104;i++){
        let p=ro+t*rd;
        let d=moor(p);
        if d<0.0015 {
            let e=vec3f(0.002,0.0,0.0);
            let n=normalize(vec3f(moor(p+e.xyy)-moor(p-e.xyy),moor(p+e.yxy)-moor(p-e.yxy),moor(p+e.yyx)-moor(p-e.yyx)));
            let rock=stone(p);
            let grit=fbm(p*22.0,4);
            let moss=fbm(p*4.0,3)+grit*0.38+n.y*0.33;
            let granite=vec3f(0.19,0.22,0.26)*(1.0+grit);
            var c=mix(granite,vec3f(0.092,0.135,0.038)*(1.0+grit),smoothstep(0.03,0.29,moss));
            c*=0.21+max(0.0,dot(n,normalize(vec3f(-0.75,0.6,0.31))));
            if p.z>0.0 && p.y>0.18 && rock.x<0.01 {
                let cut=inscription(vec2f(rock.y*1.414,p.y),i32(rock.z));
                let glow=mix(vec3f(0.026,1.0,0.55),vec3f(1.0,0.63,0.075),0.5+0.5*sin(p.y*2.1-wind*4.0));
                let focus=select(0.65,2.9,rock.z==s.cue.x);
                c+=glow*(focus+s.cue.z+0.24*s.cue.w)*(1.0-smoothstep(0.009,0.023,cut)+0.25*exp(-26.0*cut));
            }
            let mist=exp(-max(p.y,0.0)*1.36)*(0.6+fbm(vec3f(p.xz*0.75,wind),3));
            return vec4f(mix(c,haze,1.0-exp(-t*(0.029+0.21*mist))),1.0);
        }
        t+=0.56*d;
        if t>32.0 {break;}
    }
    // Premultiplied twilight attenuates the star layer near the horizon.
    return vec4f(mix(haze,sky,smoothstep(-0.08,0.05,rd.y)),1.0-smoothstep(0.03,0.38,rd.y));
}
