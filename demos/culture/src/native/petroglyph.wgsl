import package::panel::{triangle,s,surface,mask,relief};
import package::engine::noise::fbm;
import package::engine::hash::hash21;

@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {return triangle(i);}
@fragment fn fs(@builtin(position) pix:vec4f)->@location(0) vec4f {
    let p=surface(pix.xy);
    let phase=s.view.w+s.light.x;
    let grit=hash21(floor(p*720.0))-0.5;
    let sediment=fbm(vec3f(p*vec2f(5.2,29.0),1.7),5);
    let strata=fbm(vec3f(p*vec2f(1.2,5.0),3.5),4);
    let rock=vec3f(0.55,0.164,0.059)*(1.0+0.43*strata+0.44*sediment+0.31*grit);
    let q=p+0.004*vec2f(grit,sediment);
    let groove=mask(q).a;
    let n=relief(q,3.4);
    let light=normalize(vec3f(phase-2.5,1.0,0.72));
    let shade=0.28+max(0.0,dot(n,light));
    let dry=mix(rock,vec3f(0.97,0.56,0.25)*(0.8+0.5*grit),groove);
    // Three leaning slabs: a tapering slit between two shadows, and a
    // second, oblique shaft at the outer edge of the third.
    let x=p.x+0.13*p.y-1.55*(phase-2.5);
    let edge=0.009*sediment+0.0018*grit;
    let halfwidth=0.042+0.056*p.y;
    let slit=1.0-smoothstep(-0.004,0.004,abs(x)-halfwidth+edge);
    let glint=1.0-smoothstep(0.0,0.012,abs(x+1.1-0.31*p.y)-0.013+edge);
    let beam=(slit+0.4*glint)*smoothstep(1.75,2.12,phase)*(1.0-smoothstep(2.86,3.25,phase));
    let dusk=smoothstep(3.1,4.3,phase);
    var col=dry*shade*(0.27+0.35*abs(sin(phase*1.2))+beam*6.0);
    col+=vec3f(1.0,0.64,0.18)*beam*(0.64+s.light.y);
    // Foreground slab edges in parallax.
    let lip=abs(p.x-0.1*sin(phase))-1.32+0.23*p.y+0.1*strata+0.021*sediment;
    col=mix(col,rock*(0.11+0.21*exp(-abs(lip)*19.0)),smoothstep(0.0,0.006,lip));
    let horizon=0.92-1.44*smoothstep(3.96,4.75,phase)+0.09*strata+0.018*sediment;
    let sky=smoothstep(horizon,horizon+0.008,p.y)*smoothstep(4.0,4.25,phase);
    col=mix(col,vec3f(0.017,0.023,0.059)*shade,dusk);
    col=mix(col,vec3f(0.10,0.18,0.45)+vec3f(1.0,0.33,0.09)*exp(-max(0.0,p.y-horizon)*6.0),sky);
    return vec4f(col,1.0-0.91*sky);
}
