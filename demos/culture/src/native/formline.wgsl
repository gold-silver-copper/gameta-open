import package::panel::{triangle,s,surface,mask,relief};
import package::engine::view::eng;
import package::engine::noise::fbm;

@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {return triangle(i);}
@fragment fn fs(@builtin(position) pix:vec4f)->@location(0) vec4f {
    let p=surface(pix.xy);
    let t=eng.clock.x;
    let grain=fbm(vec3f(p*vec2f(6.0,84.0),1.0),4);
    let curl=p.y+0.022*sin(p.x*3.1+p.y*6.0)+grain*0.003;
    let heart=0.78+0.22*cos(curl*199.0)+0.21*grain;
    let cedar=vec3f(0.59,0.212,0.075)*heart;
    let q=p+vec2f(0.0,0.001*grain);
    let pigment=mask(q);
    var paint=mix(cedar,vec3f(0.012,0.009,0.011),pigment.r);
    paint=mix(paint,vec3f(0.69,0.043,0.009),pigment.g);
    paint=mix(paint,vec3f(0.02,0.31,0.41),pigment.b);
    let fire=0.78+0.09*sin(t*9.1)+0.08*sin(t*6.2+1.3)+0.15*s.light.y;
    let flame=vec3f(1.1*sin(t*0.52),-1.18+0.17*fire,0.64)-vec3f(p,0.0);
    let n=relief(q,4.5);
    let light=vec3f(1.0,0.68,0.39)*fire*max(0.0,dot(n,normalize(flame)))*3.4;
    let sea=vec3f(0.38,0.68,1.0)*max(0.0,dot(n,normalize(vec3f(-0.2,1.0,0.62))));
    var col=paint*(0.22+light+sea)*(1.0-0.54*pigment.a)*(0.94+grain*0.15);
    let border=max(abs(p.x)-1.6,abs(p.y)-0.91);
    col*=1.0-0.95*smoothstep(-0.02,0.0,border);
    let mist=fbm(vec3f(p*vec2f(1.8,5.5)+vec2f(t*0.063,0.0),t*0.027),4);
    col+=vec3f(0.11,0.19,0.23)*smoothstep(-0.5,1.1,mist+0.4*p.y)*(0.17+0.77*step(4.0,s.view.w));
    return vec4f(col,1.0);
}
