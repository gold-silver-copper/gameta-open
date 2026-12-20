import package::panel::{triangle,s,surface,design};
import package::engine::view::eng;
import package::engine::hash::hash21;

@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {return triangle(i);}
@fragment fn fs(@builtin(position) pix:vec4f)->@location(0) vec4f {
    let p=surface(pix.xy);
    let t=eng.clock.x;
    let bend=0.054*sin(p.x*2.6+t*0.23);
    let grid=(p+vec2f(0.0,bend))/vec2f(0.046,0.085);
    let cell=floor(grid+0.5);
    let seed=hash21(cell);
    let uv=grid-cell+vec2f(0.052,0.031)*(seed-0.5);
    let draft=textureLoad(design,vec2i(cell)+vec2i(32,7),0).rgb;
    let scene=s.view.w;
    let white=select(select(draft.g,draft.b,scene==3.0),draft.r,scene<2.0);
    let width=0.42+0.039*seed;
    let d=length(max(abs(uv)-vec2f(width-0.105,0.349),vec2f(0.0)))-0.105;
    let warp=1.0-smoothstep(0.032,0.066,abs(abs(uv.x)-0.5));
    let sinew=vec3f(0.36,0.19,0.093)*(0.65+0.22*sin(grid.y*38.0));
    var col=vec3f(0.014,0.007,0.025)+sinew*warp;
    let nx=clamp(uv.x/width,-1.0,1.0);
    let nz=sqrt(max(0.0,1.0-nx*nx));
    let n=normalize(vec3f(nx,sign(uv.y)*smoothstep(0.33,0.46,abs(uv.y)),nz));
    let key=normalize(vec3f(0.66*sin(t*0.31+p.x),0.32,1.0));
    let pearl=vec3f(0.92,0.81,0.67);
    let plum=vec3f(0.068,0.017,0.126);
    let bands=0.93+0.09*cos(18.0*uv.y+2.0*nx+seed*22.0);
    let nacre=0.61+0.37*cos(vec3f(0.0,2.1,4.2)+6.0*nz+t*0.52+seed*4.0);
    let shine=pow(max(0.0,dot(n,normalize(key+vec3f(0.0,0.0,1.0)))),50.0);
    let shell=mix(plum,pearl,white)*bands*(0.73+0.38*seed)*(0.19+max(0.0,dot(n,key)))
        +(nacre+0.38)*shine*(0.62+s.light.y)*exp(-9.0*uv.y*uv.y);
    let edge=clamp(fwidth(uv.x)*0.43,0.01,0.12);
    col=mix(col,shell,1.0-smoothstep(-edge,edge,d));
    if abs(cell.x)>32.0 || abs(cell.y)>7.0 {
        col=vec3f(0.017,0.009,0.028)+vec3f(0.16,0.084,0.036)*exp(-abs(grid.x-32.5)*0.65)*warp;
    }
    return vec4f(col*(1.0+0.21*sin(3.8*p.x+t*0.41)),1.0);
}
