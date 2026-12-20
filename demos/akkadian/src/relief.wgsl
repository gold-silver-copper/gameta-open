import package::engine::view::eng;
import package::engine::hash::hash21;
import package::engine::noise::fbm;

struct Lighting {
    lens:vec4f, // design centre, magnification, panel
    cue:vec4f,  // spectrum, chapter, chapter phase, obliquity
    paths:array<vec4f,36>,
}
@group(1) @binding(0) var<uniform> light:Lighting;
@group(1) @binding(1) var pigment:texture_2d<f32>;
@group(1) @binding(2) var filt:sampler;
const AMBER=vec3f(1.0,0.41,0.085);
const SIZE=vec2f(800.0,500.0);

fn relief(p:vec2f)->vec4f {
    return textureSampleLevel(pigment,filt,p/SIZE,0.0);
}
fn halo(v:vec2f,k:f32)->f32 {return exp(-dot(v,v)*k);}
fn dunes(uv:vec2f)->f32 {
    return smoothstep(0.61,0.62,uv.y+0.046*sin(uv.x*5.0)+0.03*sin(uv.x*9.0));
}
fn pavement(uv:vec2f)->vec3f {
    let d=max(0.01,uv.y-0.32);
    let floor_uv=vec2f(uv.x*2.5,3.0)/d;
    let seam=abs(fract(floor_uv)-0.5);
    return vec3f(0.49,0.25,0.095)*(0.7+0.45*hash21(floor(floor_uv)))
          *(1.0-0.63*smoothstep(0.45,0.49,max(seam.x,seam.y)));
}
@vertex fn vs_panel(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {
    return vec4f(f32((i<<1u)&2u)*2.0-1.0,f32(i&2u)*2.0-1.0,0.0,1.0);
}
@fragment fn fs_panel(@builtin(position) pixel:vec4f)->@location(0) vec4f {
    let t=eng.clock.x;
    let uv=(pixel.xy-eng.viewport.xy*0.5)*2.0*eng.viewport.w;
    let law=light.lens.w<0.5;
    let sky=light.lens.w>1.5;
    let beat=0.22*eng.clock.w+light.cue.x;
    let flick=0.90+0.07*sin(5.3*t)+0.045*sin(17.0*t)+0.13*beat;
    let fire=vec2f(1.07*cos(t*0.19),-0.24+0.32*sin(0.36*t));
    var p=light.lens.xy+uv*250.0/light.lens.z/max(0.1,1.0+light.cue.w*uv.x);
    let cloud=fbm(vec3f(uv*3.7,t*0.051),4);
    var bg=vec3f(0.009,0.013,0.028);
    var alpha=1.0;
    if(law){
        bg+=AMBER*(0.17+cloud*0.12)*halo(uv-fire,1.38)*flick;
        let soot=uv*18.0+vec2f(sin(t*0.5),t*2.4);
        let ember=hash21(floor(soot));
        bg+=AMBER*halo(fract(soot)-0.5,198.0)*smoothstep(0.96,1.0,ember)*2.2;
    }else if(sky){
        alpha=dunes(uv);
        bg=mix(bg+vec3f(0.26,0.08,0.03)*exp(-5.0*abs(uv.y-0.63)),vec3f(0.047,0.018,0.022)*(1.0+cloud),alpha);
    }else{
        let sun=vec2f(0.62*sin(t*0.1),-0.5);
        bg=mix(vec3f(0.055,0.26,0.58),vec3f(1.4,0.73,0.27),smoothstep(-1.0,0.57,uv.y+0.1*cloud));
        bg+=AMBER*4.0*halo(uv-sun,25.0);
        if(p.y>370.0){bg=pavement((p-0.5*SIZE)/250.0);}
    }
    let tile=relief(p);
    var c=bg;
    if(tile.a>0.025 && all(p>=vec2f(0.0)) && all(p<SIZE)){
        let e=vec2f(0.63,0.0);
        let grad=vec2f(relief(p-e).a-relief(p+e).a,relief(p-e.yx).a-relief(p+e.yx).a);
        let grain=hash21(floor(p*2.8))-0.5;
        var bend=vec2f(0.0);
        if(law){bend.x=pow(abs(p.x-400.0)/122.0,3.0)*sign(p.x-400.0);}
        if(sky){bend=(p-SIZE*0.5)/640.0;}
        let normal=normalize(vec3f(grad*3.2+bend+grain*0.065,1.0));
        let lamp=normalize(vec3f(fire-uv,select(1.4,0.68,law)));
        let diffuse=max(dot(normal,lamp),0.0);
        let spec=pow(max(dot(normal,normalize(lamp+vec3f(0.0,0.0,1.0))),0.0),select(44.0,85.0,law));
        let glaze=tile.rgb*tile.rgb*(0.88+0.15*grain+0.24*cloud);
        c=glaze*(0.39+diffuse*1.15)+spec*vec3f(0.42,0.61,0.86);
        if(law){
            c=glaze*(vec3f(0.42,0.55,0.76)+AMBER*diffuse*1.4);
            c+=AMBER*flick*(spec*2.8+smoothstep(0.63,0.95,tile.r)*(0.32+beat));
            c+=vec3f(0.19,0.38,0.58)*pow(1.0-normal.z,2.0);
        }else if(sky){
            let radius=length(p-SIZE*0.5);
            let ring=50.0+50.0*(light.cue.y-1.0);
            c=glaze*(0.42+diffuse*1.03)+AMBER*0.13*spec;
            c+=AMBER*exp(-0.004*pow(abs(radius-ring),2.0))*(0.19+0.23*beat);
        }
        let cover=smoothstep(0.025,0.12,tile.a);
        c=mix(bg,c,cover);
        alpha=mix(alpha,1.0,cover);
    }
    return vec4f(c/(1.0+0.22*dot(uv,uv)),alpha);
}

struct Rising {
    @builtin(position) pos:vec4f,
    @location(0) q:vec2f,
    @location(1) energy:f32,
}
@vertex fn vs_star(@builtin(vertex_index) i:u32,@builtin(instance_index) j:u32)->Rising {
    let q=array<vec2f,6>(vec2f(-1,-1),vec2f(1,-1),vec2f(1,1),vec2f(-1,-1),vec2f(1,1),vec2f(-1,1))[i];
    let path=light.paths[j];
    let xy=(path.xy-light.lens.xy)*light.lens.z/250.0;
    let uv=xy/max(0.1,1.0-light.cue.w*xy.x)+q*0.071;
    return Rising(vec4f(uv*vec2f(eng.viewport.y*eng.viewport.z,-1.0),0.0,1.0),q,path.z);
}
@fragment fn fs_star(input:Rising)->@location(0) vec4f {
    let q=input.q;
    let arm=min(abs(q.x),abs(q.y));
    let wedge=1.0-smoothstep(0.0,0.043,arm-0.13*length(q));
    let power=halo(q,9.0)+wedge*(1.0-smoothstep(0.41,0.61,length(q)));
    return vec4f(vec3f(2.2,1.41,0.54)*input.energy*power,0.0);
}
