struct View {
    clip:mat4x4f, eye:vec4f, bird:vec4f, sun:vec4f, flora:vec4f, light:mat4x4f,
}
@group(0) @binding(0) var<uniform> scene:View;
@group(0) @binding(1) var canopy:texture_depth_2d;
@group(0) @binding(2) var compare:sampler_comparison;
@group(0) @binding(3) var reflection:texture_2d<f32>;
@group(0) @binding(4) var bilinear:sampler;
struct Sample {
    @builtin(position) clip:vec4f,
    @location(0) p:vec3f,
    @location(1) tone:vec3f,
    @location(2) @interpolate(flat) mat:f32,
}
const WIND=vec2f(3.7,-1.2);
fn hash(p:vec2f)->f32{
    var q=fract(vec3f(p.xyx)*vec3f(.1031,.103,.0973));
    q+=dot(q,q.yzx+33.33);
    return fract((q.x+q.y)*q.z);
}
fn noise(p:vec2f)->f32{
    let a=floor(p);let f=fract(p);let t=f*f*(3.-2.*f);
    return mix(mix(hash(a),hash(a+vec2f(1,0)),t.x),mix(hash(a+vec2f(0,1)),hash(a+1.),t.x),t.y);
}
// Rotate each octave to hide the lattice axes on large slopes.
fn fractal(p:vec2f)->f32{
    let turn=mat2x2f(1.71,1.28,-1.28,1.71);
    let q=turn*p;
    let r=turn*q;
    return noise(p)*.54+noise(q)*.25+noise(r)*.13+noise(turn*r)*.08;
}
fn gust(p:vec3f)->vec2f{return p.xz-WIND*scene.eye.w;}
@vertex fn vertex(@builtin(vertex_index) index:u32,@location(0) p:vec3f,@location(1) tone:vec3f,@location(2) mat:f32)->Sample{
    var pos=p;
    // Grass triangles are emitted root, root, tip. Keep both roots planted.
    if mat==5. && index%3u==2u{
        let sway=sin(dot(gust(p),vec2f(1.5,.7)))+.6*sin(dot(gust(p),vec2f(.3,2.1)));
        pos+=vec3f(WIND.x,0.,WIND.y)*(.004*sway);
    }
    return Sample(scene.clip*vec4f(pos,1),pos,tone,mat);
}
// Neither the sky box nor the lake may cast a shadow or reflect itself.
fn solid(mat:f32)->bool{return mat==1. || mat==4.;}
@vertex fn shadow_vertex(@location(0) p:vec3f,@location(2) mat:f32)->@builtin(position) vec4f{
    if !solid(mat){return vec4f(0,0,-1,1);}
    return scene.light*vec4f(p,1);
}
@vertex fn mirror_vertex(@location(0) p:vec3f,@location(1) tone:vec3f,@location(2) mat:f32)->Sample{
    let clip=scene.clip*vec4f(p.x,-p.y,p.z,1);
    return Sample(select(vec4f(0,0,-1,1),clip,solid(mat)),p,tone,mat);
}
@fragment fn mirror_fragment(s:Sample)->@location(0) vec4f{
    if s.p.y<0.{discard;}
    var c=s.tone;
    if s.mat==1.{
        c=mix(vec3f(.22,.24,.28),scene.flora.rgb,smoothstep(.55,.92,s.tone.y));
        c=mix(c,vec3f(.96,.97,1.),smoothstep(260.,360.,s.p.y));
        c*=.64+.45*max(dot(s.tone,scene.sun.xyz),0.);
    }
    let mist=1.-exp(-distance(scene.eye.xyz,s.p)*.00061);
    return vec4f(mix(c,vec3f(.65,.77,.86),mist),1);
}
fn screen(p:vec4f)->vec2f{return p.xy/p.w*vec2f(.5,-.5)+.5;}
fn sunlit(p:vec3f)->f32{
    let ray=scene.light*vec4f(p,1);
    let uv=screen(ray);
    let edge=max(abs(ray.x),abs(ray.y));
    let visible=textureSampleCompareLevel(canopy,compare,uv,ray.z-.00017);
    return mix(visible,1.,smoothstep(.78,1.,edge));
}
fn weather(p:vec2f)->f32{
    let q=(p-WIND*scene.eye.w*2.8)*.00155;
    return fractal(q+.46*vec2f(noise(q.yx*.74),noise(q*.81)));
}
fn cloudLight(p:vec3f)->f32{
    let above=p.xz+scene.sun.xz*(1150.-p.y)/scene.sun.y;
    return 1.-.53*smoothstep(.44,.65,weather(above));
}
fn night()->bool{return scene.sun.w<0.;}
// Project the celestial hemisphere onto a disk. A star stays fixed in the
// sky through rolls, and the pole needs no special longitude seam.
fn stars(d:vec3f)->vec3f{
    let uv=d.xz/(1.+d.y)*310.;
    let tile=floor(uv);
    let seed=hash(tile);
    let offset=fract(uv)-(.23+.54*vec2f(hash(tile+5.),hash(tile-13.)));
    let pin=exp(-dot(offset,offset)*52.)*smoothstep(.95,1.,seed);
    return mix(vec3f(.58,.76,1.),vec3f(1.,.85,.59),hash(tile+2.))*pin;
}
// Fold two luminous curtains around the horizon. The same direction
// function is cheap enough to evaluate again on reflected lake rays.
fn polar(d:vec3f)->vec3f{
    let t=scene.eye.w*.19;
    let axis=d.xz/max(.01,length(d.xz));
    let x=axis.x*4.+axis.y*1.4;
    var glow=vec3f(0.);
    for(var i=0;i<2;i++){
        let k=f32(i);
        let u=x+1.7*k+.34*sin(x*3.+t)+.13*sin(x*6.-t*.78);
        let base=.19+.21*k+.088*sin(u*1.7+t)+.031*cos(u*5.-t);
        let h=d.y-base;
        let threads=noise(vec2f(u*72.+t*4.,t*.83));
        let veil=.34+.66*noise(vec2f(u*6.,t));
        let emission=smoothstep(-.025,.016,h)*exp(-max(h,0.)*10.);
        let color=mix(vec3f(.08,.95,.65),vec3f(.6,.20,1.),smoothstep(.0,.19,h));
        glow+=color*emission*veil*(.48+.68*threads);
    }
    return glow*smoothstep(.015,.15,d.y);
}
fn air(d:vec3f)->vec3f{
    if night(){
        let halo=distance(d,scene.sun.xyz);
        return vec3f(.028,.041,.12)+vec3f(.14,.24,.29)*exp(-6.*max(d.y,0.))
            +vec3f(.46,.65,.83)*exp(-halo*11.);
    }
    let light=max(dot(d,scene.sun.xyz),0.);
    let horizon=mix(vec3f(.81,.89,.95),vec3f(1,.64,.43),scene.sun.w);
    let zenith=mix(vec3f(.055,.30,.57),vec3f(.15,.14,.39),scene.sun.w);
    let blue=mix(horizon,zenith,1.-exp(-3.8*max(0.,d.y)));
    return blue+vec3f(1,.69,.36)*(.21*pow(light,6.)+.34*pow(light,130.));
}
fn sky(d:vec3f,jitter:f32)->vec3f{
    let sun=scene.sun.xyz;
    let alignment=max(0.,dot(d,sun));
    let base=air(d);
    if night(){
        if d.y<=.01{return base;}
        let moon=distance(d,sun);
        let crater=fractal((d.xy-sun.xy)*124.);
        let disk=(1.-smoothstep(.023,.025,moon))*(.57+.48*crater);
        let cirrus=smoothstep(.48,.8,weather(scene.eye.xz+d.xz*1150./max(d.y,.06)));
        return base+(polar(d)+stars(d)*smoothstep(.03,.17,d.y)+vec3f(disk))*(1.-.71*cirrus);
    }
    let disk=vec3f(1.,.94,.7)*smoothstep(.99976,.99985,alignment);
    if d.y<.025{return base+disk;}
    // Integrate a thin bank from the bottom up. A second density sample
    // toward the sun gives the lobes a bright rim without a 3D texture.
    var transmission=1.;
    var scatter=vec3f(0.);
    for(var i=0;i<7;i++){
        let f=(f32(i)+.5+jitter*.64)/7.;
        // Shorten the layer toward the horizon: a constant vertical
        // step would skip hundreds of metres between neighbouring samples.
        let reach=(1150.-scene.eye.y)/d.y+(f-.5)*315.;
        let p=scene.eye.xz+d.xz*reach;
        let wisps=fractal((p-WIND*scene.eye.w*3.)*.012+vec2f(f*.9,-f));
        let field=weather(p)+.22*(wisps-.5);
        let density=smoothstep(.44,.69,field-.58*(f-.40)*(f-.40));
        let towards=weather(p+sun.xz*73.);
        let edge=clamp(.38+f*.62+(field-towards)*2.7,0.,1.);
        let pearl=mix(vec3f(1.,.985,.94),vec3f(1.,.72,.52),scene.sun.w);
        let cloud=mix(vec3f(.46,.53,.64),pearl,edge)+pearl*.39*pow(alignment,12.);
        let alpha=density*.45;
        scatter+=transmission*cloud*alpha;
        transmission*=1.-alpha;
    }
    return mix(base+disk,scatter+(base+disk)*transmission,smoothstep(.035,.28,d.y));
}
fn water(p:vec3f,d:vec3f,dist:f32,light:f32)->vec3f{
    let drift=gust(p);
    let q=vec2f(dot(drift,vec2f(.28,-.09)),dot(drift,vec2f(.06,.19)));
    let swell=sin(q.x+.74*sin(q.y))+.51*sin(q.x*1.76+q.y);
    let grain=noise(q*vec2f(4.,1.7))-.5;
    let chop=noise((p.xz+WIND*scene.eye.w*.27)*vec2f(2.3,.96))-.5;
    let waves=vec2f(.014*swell+.073*grain,.032*grain+.062*chop*(1.-.65*smoothstep(220.,1200.,dist)));
    let norm=normalize(vec3f(waves.x,1,waves.y));
    let mirror=reflect(d,norm);
    let uv=screen(scene.clip*vec4f(p,1))+waves*vec2f(.57,.97);
    let coast=textureSampleLevel(reflection,bilinear,uv,0.);
    var reflected=coast.rgb+air(mirror)*(1.-coast.a);
    if night(){
        reflected=coast.rgb*vec3f(.22,.37,.53)+(air(mirror)+polar(mirror)*.84)*(1.-coast.a);
    }
    let shoal=select(vec3f(.08,.53,.53),vec3f(.24,.9,.82),scene.flora.w==0.);
    let lake=mix(vec3f(.025,.20,.28),shoal,fractal(p.xz*.006));
    let fresnel=.18+.77*pow(1.-abs(dot(d,norm)),3.);
    let glare=pow(max(0.,dot(mirror,scene.sun.xyz)),780.);
    let glitter=glare*(.5+1.8*noise(q*14.))*light;
    if night(){return mix(lake*.18,reflected,.4+.55*fresnel)+vec3f(.54,.84,1.)*glitter;}
    return mix(lake*(.62+.42*light),reflected,fresnel)+vec3f(1.,.88,.65)*glitter+vec3f(.034*grain);
}
fn ground(p:vec3f,n:vec3f,dist:f32)->vec3f{
    let meadow=fractal(p.xz*.021);
    // Warp contours to form ledges, then project detail along three axes.
    let warp=fractal(p.xz*.008);
    let rock=p*.057+vec3f(warp,warp*2.,0.);
    let stone=dot(n*n,vec3f(fractal(rock.yz),fractal(rock.xz),fractal(rock.xy)));
    let strata=sin(p.y*.41+p.x*.033+warp*8.+stone*5.);
    let lichen=noise(p.xy*.31)+noise(p.yz*.24);
    let grass=mix(scene.flora.xyz,vec3f(.85,.68,.29),smoothstep(.21,.8,meadow));
    let scree=mix(vec3f(.16,.18,.24),vec3f(.68,.6,.5),stone+.08*strata);
    let fertile=smoothstep(.53,.98,n.y+.34*(stone-.5))*(1.-smoothstep(170.,320.,p.y));
    var c=mix(scree,grass,fertile);
    // Continue the actual pine groves as a mottled canopy beyond the
    // mesh radius, fading in a coloured understory beneath nearby trees.
    let grove=cos(p.x*.032+sin(p.z*.07));
    let pine=fractal(p.xz*.17);
    let cover=smoothstep(-.42,.78,grove+.6*(pine-.5))*smoothstep(5.,16.,p.y)
        *(1.-smoothstep(188.,245.,p.y))*smoothstep(50.,77.,length(p.xz));
    let needles=mix(vec3f(.055,.15,.15),vec3f(.32,.46,.27),pine);
    c=mix(c,needles,cover*fertile*(.38+.48*smoothstep(280.,420.,dist)));
    let shore=p.y+.15*sin(dot(gust(p),vec2f(.6,.43)));
    c=mix(vec3f(.93,.82,.62),c,smoothstep(.35,3.,shore));
    c*=.76+.32*stone+.09*lichen+.12*(noise(p.xz*6.)-.5)*(1.-smoothstep(10.,65.,dist));
    let snow=p.y+74.*meadow+32.*stone-138.*(1.-n.y);
    return mix(c,vec3f(.82,.875,.95)+.17*stone,smoothstep(312.,344.,snow));
}
@fragment fn fragment(s:Sample)->@location(0) vec4f{
    let p=s.p;
    let delta=p-scene.eye.xyz;
    let d=normalize(delta);
    let dist=length(delta);
    let raw=normalize(cross(dpdx(p),dpdy(p)));
    let face=select(raw,-raw,dot(raw,d)>0.);
    let n=select(face,normalize(mix(face,s.tone,.86)),s.mat==1.);
    let sun=scene.sun.xyz;
    let warm=mix(vec3f(1,.91,.73),vec3f(1,.57,.32),max(0.,scene.sun.w));
    var c=s.tone;
    let jitter=hash(floor(s.clip.xy))-.5;
    if s.mat==3.{c=sky(d,jitter);}
    else{
        let visibility=sunlit(p+n*.72);
        let light=cloudLight(p)*mix(visibility,1.,smoothstep(230.,540.,dist)*.67);
        if s.mat==2.{c=water(p,d,dist,light);}
        else{
            if s.mat==1.{c=ground(p,n,dist);}
            let rim=pow(1.-abs(dot(d,n)),3.);
            let direct=max(dot(n,sun),0.);
            if s.mat==0. || s.mat==6.{
                c*=vec3f(.67,.71,.81)+warm*(.22+.66*direct)*light;
                c+=rim*vec3f(.32,.23,.14)+warm*.16*pow(max(dot(reflect(d,n),sun),0.),9.);
            }else{
                let ambient=mix(vec3f(.34,.41,.56),vec3f(.55,.64,.76),.5+.5*n.y);
                c*=ambient+warm*(.23+.94*direct)*light;
                if s.mat==5.{c+=warm*light*.2;}
            }
        }
        if night() && s.mat!=2.{
            let silver=pow(1.-abs(dot(d,n)),2.);
            if s.mat==0. || s.mat==6.{
                c=c*vec3f(.62,.68,.89)+vec3f(.23,.79,.87)*silver*.54;
                if s.mat==6.{c+=vec3f(.22,.74,.65)*(.6+.4*sin(p.x*.8+scene.eye.w*3.));}
            }else{
                c=c*vec3f(.20,.34,.54)+vec3f(.012,.041,.089)*max(n.y,0.);
            }
        }
        if s.mat!=0.{
            let gap=scene.bird.y-p.y;
            let offset=p.xz-scene.bird.xz+sun.xz*gap/sun.y;
            let feet=p.xz-scene.bird.xz;
            c*=1.-.62*exp(-dot(feet,feet)/(.024*scene.bird.w)-abs(gap)*4.);
            c*=1.-.56*exp(-dot(offset,offset)/(scene.bird.w*.135+.002*abs(gap)))*exp(-abs(gap)*.088);
        }
        // Integrate lit mist along the view ray using the same shadow map
        // as the surface. Short rays and the distant skyline need no march.
        let forward=pow(max(dot(d,sun),0.),5.);
        let haze=1.-exp(-dist*(.00022+.00049*exp(-max(p.y,0.)*.004)));
        let mist=mix(vec3f(.45,.64,.83),vec3f(1,.74,.53),forward);
        var shaft=0.;
        if dist>32. && forward>.03{
            for(var i=0;i<8;i++){
                let q=scene.eye.xyz+d*(f32(i)+.5+jitter)*min(dist,490.)/8.;
                shaft+=sunlit(q)*.125;
            }
        }
        if night(){
            c=mix(c,vec3f(.092,.17,.29),haze)+vec3f(.14,.26,.36)*shaft*forward*haze;
        }else{
            c=mix(c,mist,haze)+warm*.105*shaft*forward*smoothstep(32.,420.,dist);
        }
        c=mix(c,air(d),smoothstep(2900.,8000.,dist));
    }
    let uv=screen(scene.clip*vec4f(p,1))-.5;
    c*=1.-.33*dot(uv,uv);
    // Soft shoulder preserves golds in highlights instead of clipping to white.
    let over=max(c-.84,vec3f(0));
    c=min(c,vec3f(.84))+.16*(1.-exp(-over*6.25));
    return vec4f(pow(max(c,vec3f(0)),vec3f(2.2)),1);
}
