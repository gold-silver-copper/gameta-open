struct View {
    clip:mat4x4f, eye:vec4f, bird:vec4f, sun:vec4f, flora:vec4f, light:mat4x4f,
    // Shared breeze from range::WIND: xy in m/s, z metres travelled, w gust phase. One source
    // for cloud, water, grass and canopy drift, so they cannot disagree.
    wind:vec4f,
    // Passing storm: xy unit travel direction (xz), z signed metres of the eye ahead of the
    // lift line, w envelope 0..1. At w==0 every storm branch below is skipped.
    front:vec4f,
    vision:vec4f, // reserved, wide horizon, then gate xz or generated warmth and rainfall
    flight:vec4f, // forward xz, downstroke envelope, clearance (m)
    // Ocean swell shared with the CPU: each is (kx, kz, amplitude, phase now).
    wave0:vec4f, wave1:vec4f, wave2:vec4f,
    glacier:vec4f, // glacial::frame: lake mouth xz, phase, transverse scale
    seasons:vec4f, // spring, summer, autumn, winter; sum to one
    // Thermal caps: a 5x5 grid of 520 m tiles drifting with the cloud-level wind. cap_grid is
    // (low corner xz, tile size or zero when inactive, Economy flag).
    // Each cap is (centre xz, column strength, stable hash).
    cap_grid:vec4f, caps:array<vec4f,25>,
    plane:vec4f, // mirror stage, north and south z of shelf, strength
    survey:vec4f, // low sample xz, cell spacing, side in cells
}
@group(0) @binding(0) var<uniform> scene:View;
@group(0) @binding(1) var lattice:texture_2d<u32>;
@group(0) @binding(2) var districts:texture_2d<f32>;
@group(0) @binding(3) var bilinear:sampler;
@group(0) @binding(4) var canopy:texture_depth_2d;
@group(0) @binding(5) var compare:sampler_comparison;
@group(0) @binding(6) var reflection:texture_2d<f32>;
@group(0) @binding(7) var lobes:texture_3d<f32>;
@group(0) @binding(8) var tileCloud:sampler;
@group(0) @binding(9) var reefChart:texture_2d<f32>;
// Metres, in the same frame as provinces.rs. The transition lies in
// the zone where the bed blends back into the surrounding continent.
fn labyrinthWeight(p:vec2f)->f32{
    if scene.flora.w==5.{return 0.;}
    return scene.vision.y*(1.-smoothstep(3400.,4600.,distance(p,vec2f(-16500.,11500.))));
}
fn islandWeight(p:vec2f)->f32{
    if scene.flora.w==5.{return 0.;}
    return scene.vision.y*(1.-smoothstep(5000.,6000.,distance(p,vec2f(24000.,12500.))));
}
struct Sample {
    @builtin(position) clip:vec4f,
    @location(0) p:vec3f,
    @location(1) tone:vec3f,
    @location(2) @interpolate(flat) mat:f32,
    @location(3) vane:vec2f,
}
// Vale's view transform has the camera translation removed on the CPU.
// Keep the original relative grid offsets, even far from the origin.
// Sagitta of the local tangent plane. Only bend projected positions;
// keep heights used by snow, atmosphere and the waves in world metres.
fn dropAt(rel:vec3f)->f32{
    return scene.vision.y*dot(rel.xz,rel.xz)/12742000.;
}
fn project(p:vec3f,rel:vec3f)->vec4f{
    return scene.clip*vec4f(select(p,rel-vec3f(0.,dropAt(rel),0.),scene.vision.y>0.),1);
}
fn economy()->bool{return scene.cap_grid.w>.5;}
fn wind()->vec2f{return scene.wind.xy;}
fn wind_dir()->vec2f{return normalize(wind());}
fn scramble(seed:vec3f)->f32{
    let q=seed+dot(seed,seed.yzx+33.33);
    return fract((q.x+q.y)*q.z);
}
fn hash(p:vec2f)->f32{
    return scramble(fract(p.xyx*vec3f(.1031,.103,.0973)));
}
fn corners(a:vec2f)->vec4f{
    // Opposite corners share each axis of the hash seed. Scale and wrap
    // two triples instead of four, keeping the same per-corner dot products.
    let scale=vec3f(.1031,.103,.0973);
    let lo=fract(a.xyx*scale);
    let hi=fract((a.xyx+1.)*scale);
    return vec4f(scramble(lo),scramble(vec3f(hi.x,lo.y,hi.z)),
        scramble(vec3f(lo.x,hi.y,lo.z)),scramble(hi));
}
// One texel per unit cell, not per pixel. Store the bits so neither format
// conversion nor hardware filtering can round the hashes or the blend weights.
const latticeRadius=512.;
@vertex fn lattice_vertex(@builtin(vertex_index) i:u32)->@builtin(position) vec4f{
    return vec4f(select(-1.,3.,i==1u),select(-1.,3.,i==2u),0.,1.);
}
@fragment fn lattice_fragment(@builtin(position) p:vec4f)->@location(0) vec4u{
    return bitcast<vec4u>(corners(floor(p.xy)-vec2f(latticeRadius)));
}
fn fits(p:vec2f)->bool{return max(abs(p.x),abs(p.y))<latticeRadius;}
fn lookup(p:vec2f)->vec4f{
    let uv=vec2i(floor(p)+vec2f(latticeRadius));
    return bitcast<vec4f>(textureLoad(lattice,uv,0));
}
fn interpolateNoise(p:vec2f,h:vec4f)->f32{
    let f=fract(p);let t=f*f*(3.-2.*f);
    return mix(mix(h.x,h.y,t.x),mix(h.z,h.w,t.x),t.y);
}
fn cachedNoise(p:vec2f)->f32{return interpolateNoise(p,lookup(p));}
fn noise(p:vec2f)->f32{
    // Never wrap: distant terrain and long wind travel keep their own cells.
    if fits(p){return cachedNoise(p);}
    return interpolateNoise(p,corners(floor(p)));
}
// Rotate each octave to hide the lattice axes on large slopes. The inverse
// turn has absolute row sum < .66, so if a pair's second cell fits, both fit.
const turn=mat2x2f(1.71,1.28,-1.28,1.71);
fn terrainNoise(p:vec2f,cells:f32)->f32{
    let q=turn*p;
    var a:vec4f;var b:vec4f;
    if fits(q){a=lookup(p);b=lookup(q);}
    else{a=corners(floor(p));b=corners(floor(q));}
    let broad=interpolateNoise(p,a)*.54+interpolateNoise(q,b)*.25;
    // Keep the broad pair cached even when fine rock detail leaves the table.
    // Fade only the fine pair to its weighted mean before skipping it.
    if cells>=.14{return broad+.105;}
    let r=turn*q;
    let s=turn*r;
    var c:vec4f;var d:vec4f;
    if fits(s){c=lookup(r);d=lookup(s);}
    else{c=corners(floor(r));d=corners(floor(s));}
    let fine=interpolateNoise(r,c)*.13;
    let last=interpolateNoise(s,d)*.08;
    if cells<=.05{return broad+fine+last;}
    return broad+mix(fine+last,.105,smoothstep(.05,.14,cells));
}
fn fractal(p:vec2f)->f32{return terrainNoise(p,0.);}
fn travel()->vec2f{return wind_dir()*scene.wind.z;}
fn gust(p:vec3f)->vec2f{return p.xz-travel();}
// Same large front as range::gust, with smaller downwind eddies.
fn front(p:vec3f)->f32{return sin(scene.wind.w+.02*p.z);}
fn gust_wave(p:vec3f)->f32{
    let drift=gust(p);
    return .58*front(p)+.42*sin(dot(drift,vec2f(.21,.13)));
}
// Reserve [22,23) for deciduous sprays. All vertices in one cluster
// carry 22 + the same stable shed rank in [0,1), never the supporting wood.
fn seasonalLeaf(mat:f32)->bool{return mat>=22. && mat<23.;}
fn shed(mat:f32)->bool{
    return seasonalLeaf(mat) && fract(mat)<scene.seasons.w;
}
// copse::Cover: [23,24) evergreen, [24,25) deciduous. The fraction is the
// skin's height over its bed, -128..128 m; negative is the buried hem.
fn skin(mat:f32)->bool{return mat>=23. && mat<25.;}
// Bare crowns stand lower than the evergreens beside them.
fn coverDepth(mat:f32)->f32{
    let depth=fract(mat)*256.-128.;
    return depth-select(0.,.45*scene.seasons.w,mat>=24.)*max(depth,0.);
}
fn foliage(tone:vec3f,mat:f32)->vec3f{
    let year=scene.seasons;
    var value=tone.g;
    // Cover stays solid. Tint the deciduous skin before interpolation.
    if !seasonalLeaf(mat) && !(mat>=24. && mat<25.){
        if mat!=4.{return tone;}
        // Only cedar_tone's gold cohort (0xb37f3a times branch shade).
        // Do not infer deciduousness from the wind mask or recolour bark.
        let diff=abs(tone.gb*179.-tone.r*vec2f(127.,58.));
        if max(diff.x,diff.y)>.0001{return tone;}
        value=tone.r*.73;
    }
    return value*(year.x*vec3f(.83,1.19,.43)+year.y*vec3f(.50,.92,.48)
        +year.z*vec3f(1.76,.93,.19)+year.w*vec3f(.64,.52,.45));
}
// Seasonal sprays bend even in gold. Shared material 4 retains the green
// gate so the trunks and dark kettle silhouettes stay planted.
fn displaced(p:vec3f,tone:vec3f,mat:f32)->vec3f{
    // Settle the winter skin toward its bed; the buried hem stays put.
    if skin(mat){return p-vec3f(0.,fract(mat)*256.-128.-coverDepth(mat),0.);}
    if mat!=4. && !seasonalLeaf(mat){return p;}
    let leaf=select(smoothstep(.02,.06,tone.g-tone.r),1.,seasonalLeaf(mat));
    if leaf==0.{return p;}
    let dir=wind_dir();
    // Keep gust_wave's front and advection. Smaller eddies separate the
    // sprays in height, with the same two sines in all three passes.
    let drift=gust(p);
    let vale=scene.vision.y>0.;
    let phase=select(dot(drift,vec2f(.21,.13)),dot(drift,vec2f(.54,-.28))+.89*p.y,vale);
    let sway=select(.42,.95,vale)*sin(phase);
    return p+vec3f(dir.x,.22,dir.y)*(.028*length(wind())*leaf*(.58*front(p)+sway));
}
// Southern Ocean habitat: open swell, basalt stacks, no lake mirror.
fn ocean()->bool{return scene.flora.w==4.;}
// One contract wave: xy is the height gradient, z the height. Each wave retires as its
// length nears the pixel footprint, so a swell is never sampled coarser than it can show.
fn crest(q:vec4f,p:vec2f,foot:f32)->vec3f{
    let a=dot(q.xy,p)+q.w;
    return q.z*(1.-smoothstep(.1,.4,foot*length(q.xy)*.159))*vec3f(q.xy*cos(a),sin(a));
}
// drainage::Vale::sea_exposure term for term, with the Gate in vision.zw: zero inland,
// one offshore. Exactly one wherever there is no Vale, so the open ocean is unchanged.
fn fetch(p:vec2f)->f32{
    if scene.flora.w==5.{return 0.;}
    if scene.vision.y<=0.{return 1.;}
    let q=p-scene.vision.zw;
    return smoothstep(-165.,590.,q.x-215.*smoothstep(45.,285.,abs(q.y)));
}
// xy: surface gradient, z: live height, w: swell above the tidal mean.
fn seas(p:vec2f,foot:f32)->vec4f{
    let wave=crest(scene.wave0,p,foot)+crest(scene.wave1,p,foot)+crest(scene.wave2,p,foot);
    if scene.vision.y<=0.{return vec4f(wave,wave.z);}
    // ocean::tide, using the same frame time as the three wave phases.
    let level=.45*sin((6.283185307179586/480.)*scene.eye.w);
    let height=wave.z+level;
    let f=fetch(p);
    var grad=vec2f(0.);
    if f>0. && f<1.{
        let dx=vec2f(.5,0.);
        grad=vec2f(fetch(p+dx)-fetch(p-dx),fetch(p+dx.yx)-fetch(p-dx.yx));
    }
    return vec4f(f*wave.xy+height*grad,f*height,f*wave.z);
}
// Noise detail settles to its mean before a cell shrinks below a pixel.
fn tame(v:f32,cells:f32)->f32{return mix(v,.5,smoothstep(.2,.6,cells));}
@vertex fn vertex(@location(0) p:vec3f,@location(1) tone:vec3f,@location(2) mat:f32)->Sample{
    var pos=displaced(p,tone,mat);
    // These woodland ids need no other material decoding. Project the
    // unbent position so the pattern rides each spray through the gust.
    if mat==4. || seasonalLeaf(mat) || mat==9.875 || mat==9.75{
        let uv=vec2f(.84*p.x+.54*p.z+.38*p.y,.54*p.x-.84*p.z-.91*p.y);
        let rel=pos-scene.eye.xyz;
        let clip=select(project(pos,rel),vec4f(0,0,-1,1),shed(mat));
        return Sample(clip,rel,foliage(tone,mat),mat,uv);
    }
    // Mesh::quill stores coordinates in the unused negative material range.
    var vane=vec2f(floor(-mat)-2.,2.*fract(-mat));
    var id=max(mat,0.);
    // Interpolate the red-bed weight through the spare vane; the id itself is flat.
    if terrain(mat){
        id=1.;
        vane=vec2f(redbed(mat),select(0.,(mat-1.5)/.45,scene.flora.w==5.));
    }
    if mat>=10. && mat<11.{
        id=10.;
        vane=vec2f(0.,fract(mat)*8.);
    }
    // One flat id for the whole skin. Depth and deciduous weight interpolate,
    // so mixed stands blend across a facet instead of switching per triangle.
    if skin(mat){
        id=23.;
        vane=vec2f(coverDepth(mat),f32(mat>=24.));
    }
    // Cedar bark: decode before interpolation so grain follows each limb,
    // including the bend from the rising shoulder to the horizontal grip.
    if mat>=12. && mat<22. && scene.vision.y>0.{
        id=12.;
        vane=vec2f(floor(mat)-12.,64.*fract(mat));
    }
    if mat>=9. && mat<=9.5{
        id=9.;
        let bend=2.*(mat-9.);
        vane=vec2f(0.,bend);
        if bend>0.{
            var push=wind()*(.004+.0035*gust_wave(p));
            let span=max(scene.bird.w,.01);
            if scene.flight.z>0. && scene.flight.w<2.*span{
                let q=(p.xz-scene.bird.xz)/span;
                let side=vec2f(-scene.flight.y,scene.flight.x)*.33;
                let a=q-side;let b=q+side;
                let fall=1.-smoothstep(.25,2.,max(length(q),scene.flight.w/span));
                push+=.19*scene.flight.z*fall*(a*bump(length(a)/.72)+b*bump(length(b)/.72));
            }
            // Snow buries short grass first; the roots stay put when a
            // paused season change reuses the same patch of geometry.
            let snow=scene.vision.y*smoothstep(258.,365.,p.y+dot(scene.seasons,vec4f(32.,-95.,-5.,183.)));
            pos+=vec3f(push.x,0.,push.y)*bend*bend-vec3f(0.,.24*snow*bend,0.);
        }
    }
    if mat==8.75 && scene.vision.y>0.{
        // A parcel rolls off the impact line, expands and shears downwind.
        // Faster, finer splinters follow short ballistic paths between rolls.
        let seed=tone.z;
        let a=hash(vec2f(seed,91.));
        let b=hash(vec2f(seed,53.));
        let puff=seed<148.;
        let shed=puff && seed>=112.;
        let cycle=select(.65+1.25*b,3.6+4.7*b,puff);
        let life=select(cycle,1.4+b,shed);
        let age=fract(scene.eye.w/life+a);
        let seconds=age*life;
        let turn=sin(seed+age*5.);
        let side=cos(17.*seed);
        let roll=vec2f(2.+4.*a,side*4.)+wind()*(.25+.65*age+.19*gust_wave(p));
        let rise=select(4.9*life,5.+5.*b,puff)*seconds*(1.-age);
        let drift=roll*seconds+vec2f(side,turn)*age*3.;
        let height=select(rise,-seconds*(12.+4.9*seconds),shed);
        let center=p+vec3f(drift.x,height,drift.y);
        let view=center-scene.eye.xyz;
        let axis=vec3f(.2*roll.x,1.-age*.8,.2*roll.y);
        let lateral=cross(view,axis);
        let right=lateral/max(.001,length(lateral));
        let up=cross(right,view)/max(.001,length(view));
        let radius=select(.025+.065*b,(2.+9.*age)*(1.+.6*b),puff);
        let size=min(radius,length(view)*.54);
        pos=center+size*(right*tone.x+up*tone.y*select(3.8,1.18,puff));
        vane=vec2f(age,seed);
    }
    var rel=pos-scene.eye.xyz;
    // Ocean rings arrive flat and eye-relative. Heights come from world xz, so the swell
    // stays put as the rings slide; the far rings settle onto a level horizon. The Vale
    // draws the same rings: fetch() holds them level inland and frees them past the Gate.
    if mat==2. && (ocean() || scene.vision.y>0.){
        let full=1.-smoothstep(350.,1300.,length(p.xz));
        // Filter by continuous distance so both sides of a seam still
        // agree, even where the outer ring doubles its spacing.
        let grid=max(abs(p.x),abs(p.z))/24.;
        let sea=seas(scene.eye.xz+p.xz,grid);
        // Only swell retires with distance, never the tidal datum.
        rel=vec3f(p.x,sea.z-sea.w+sea.w*full-scene.eye.y,p.z);
        pos=scene.eye.xyz+rel;
    }
    // Interpolate eye-relative positions: near the water, adjacent pixels
    // can be closer together than one float step in world coordinates.
    let clip=select(project(pos,rel), scene.clip*vec4f(rel,1.), mat==3. && scene.vision.y>0.);
    return Sample(clip,rel,foliage(tone,mat),id,vane);
}
// Neither the sky box nor the lake may cast a shadow or reflect itself.
fn solid(mat:f32)->bool{return terrain(mat) || mat==4. || mat>=10.;}
// Rock is material 1. plumage.rs::rock adds half of drainage::Vale::gorge_strength, so
// the tributary's sandstone covers exactly the ground that the same weight carved.
fn terrain(mat:f32)->bool{return mat>=1. && mat<2.;}
fn redbed(mat:f32)->f32{return select(2.*(mat-1.),0.,scene.flora.w==5.);}
// Vale red beds: the habitat tone of the tributary's sandstone.
fn rust()->vec3f{return vec3f(.74,.44,.27);}
// drainage::Vale::gorge_stage. Every Vale's lower lake stands at 18 m.
fn gorgeStage(z:f32)->f32{return 18.+.01*clamp(z+510.,0.,1240.);}
// The mirror also carries birds and meals. Grass and the sky stay out.
fn reflected(mat:f32)->bool{return solid(mat) || mat==0. || mat==6.;}
@vertex fn shadow_vertex(@location(0) p:vec3f,@location(1) tone:vec3f,@location(2) mat:f32)->@builtin(position) vec4f{
    if !solid(mat) || shed(mat){return vec4f(0,0,-1,1);}
    return scene.light*vec4f(displaced(p,tone,mat),1);
}
fn mirrored(p:vec3f)->vec3f{return vec3f(p.x,2.*scene.plane.x-p.y,p.z);}
@vertex fn mirror_vertex(@location(0) p:vec3f,@location(1) tone:vec3f,@location(2) mat:f32)->Sample{
    let pos=displaced(p,tone,mat);
    let reflectedPos=mirrored(pos)+vec3f(0.,2.*dropAt(pos-scene.eye.xyz),0.);
    let clip=project(reflectedPos,reflectedPos-scene.eye.xyz);
    let rock=terrain(mat);
    let id=select(max(mat,0.),1.,rock);
    let show=reflected(id) && !shed(mat);
    return Sample(select(vec4f(0,0,-1,1),clip,show),pos,foliage(tone,mat),id,vec2f(select(0.,redbed(mat),rock),0.));
}
// Canyon habitat: bedded sandstone, a jade river and dusty air replace the alpine set.
fn canyon()->bool{return scene.flora.w==3.;}
fn hazy(c:vec3f)->vec3f{return mix(c,vec3f(.82,.66,.52),select(0.,.38,canyon()));}
// Formations tens of metres thick carry the value, so a wall reads as a few
// masses: iron reds through the habitat tone, with rarer cream caps. Thin beds
// share the bedding height but only grain the paler members.
fn beds(h:f32,tone:vec3f)->vec3f{
    let form=noise(vec2f(h*.033,3.));
    let t=form+.2*(noise(vec2f(h*.31,9.))-.5)*smoothstep(.3,.6,form);
    let iron=mix(vec3f(.5,.22,.14),tone,smoothstep(.2,.62,t));
    return mix(iron,vec3f(.86,.72,.55),smoothstep(.7,.88,t));
}
// Beds dip gently across the world and sag with the same slow warp everywhere.
fn bedding(p:vec3f,warp:f32)->f32{return p.y+.05*p.x+.03*p.z+22.*warp;}
// Average exponential valley mist along the sightline. A short dense
// path separates the nearer ridges; clear air above it thins more slowly.
// Rain and moonlight retain their own visibility limits.
fn clarity()->f32{return scene.vision.y*(1.-smoothstep(.88,1.48,scene.sun.w));}
fn pathDepth(h:f32,dist:f32)->f32{
    // Two exponential layers. The shallow inversion has four times the
    // falloff of the haze above it, so reuse both endpoint densities.
    let a=max(scene.eye.y,0.)/380.;
    let b=max(h,0.)/380.;
    let lo=exp(-min(a,b));let hi=exp(-max(a,b));
    let span=abs(b-a);
    var haze=.5*(lo+hi);
    if span>.01{haze=(lo-hi)/span;}
    let pool=.25*haze*(lo+hi)*(lo*lo+hi*hi);
    let cool=.55*scene.seasons.x+.45*scene.seasons.w+.65*dusk();
    return (.000012+.000060*haze)*dist
        +(.000135+.00017*haze+(.00014+.000095*cool)*pool)*min(dist,2900.);
}
// Integral of 1 - smoothstep(0,1,x). A soft, finite inversion can pool
// over the valley without painting a hard waterline on climbing ridges.
fn fogPrimitive(x:f32)->f32{
    let u=clamp(x,0.,1.);
    return min(0.,x)+u-u*u*u*(1.-.5*u);
}
fn inversion(p:vec3f,dist:f32)->f32{
    let eye=scene.eye.xyz;
    if min(eye.y,p.y)>=185. || dist<12. || canyon() || ocean(){return 0.;}
    let dawn=smoothstep(.53,1.,scene.sun.w)*(1.-dark());
    let chill=.38*scene.seasons.w+.23*scene.seasons.x+dawn;
    if chill<=0.{return 0.;}
    let delta=p.y-eye.y;
    // Anchor the roll near the part of the sightline actually in mist.
    // A far-off crag should not move the fog lying at the observer's feet.
    let mid=clamp(.5+(95.-.5*(eye.y+p.y))*delta/(delta*delta+2500.),0.,1.);
    let q=mix(eye.xz,p.xz,mid)-.57*travel();
    let roll=noise(q*.0022);
    let base=8.+69.*roll+20.*chill;
    let a=(eye.y-base)/80.;let b=(p.y-base)/80.;
    var mean=1.-smoothstep(0.,1.,.5*(a+b));
    if abs(b-a)>.01{mean=(fogPrimitive(b)-fogPrimitive(a))/(b-a);}
    let column=max(0.,mean)*dist;
    return .64*chill*column/(column+790.)*smoothstep(12.,140.,dist);
}
// Rock, moisture, sea-level warmth and western runoff weight. Anchor
// texel centres to the world. The last few kilometres fade to the mean
// before a chart edge can enter view, even during a recenter.
fn climate(p:vec2f)->vec4f{
    let plain=vec4f(.5,.5,.48,0.);
    if scene.vision.y<=0.{return plain;}
    let chart=scene.survey;
    let uv=((p-chart.xy)/chart.z+.5)/chart.w;
    let haze=smoothstep(15200.,22200.,distance(p,scene.eye.xz));
    return mix(textureSampleLevel(districts,bilinear,uv,0.),plain,haze);
}
// Equivalent altitude above the seasonal snowline. Shelves facing
// away from the noon key hold snow later than exposed slopes.
fn snowHeight(p:vec3f,n:vec3f)->f32{
    let rise=dot(scene.seasons,vec4f(72.,-14.,27.,206.));
    let region=climate(p.xz);
    if scene.flora.w==5.{
        return p.y+rise+132.-region.z*980.-(1.-region.y)*270.+56.*dot(n.xz,vec2f(-.42,.91));
    }
    return p.y+rise+scene.vision.y*(mix(202.-466.*region.z,184.-940.*region.z,region.w)+100.*scene.seasons.w+65.*(region.y-.5))+46.*dot(n.xz,vec2f(-.42,.91));
}
fn pasture(c:vec3f,h:f32)->vec3f{
    let year=scene.seasons;
    let v=dot(c,vec3f(.34,.52,.14));
    let fresh=mix(c,v*vec3f(.74,1.21,.60),.52*year.x);
    let straw=mix(fresh,v*vec3f(1.37,.91,.47),.80*year.z+.95*year.w);
    let rime=smoothstep(214.,318.,h)*(.6*year.x+year.w);
    return mix(straw,vec3f(.68,.74,.83)*(.55+v),rime);
}
@fragment fn mirror_fragment(s:Sample)->@location(0) vec4f{
    if s.p.y<scene.plane.x{discard;}
    var c=s.tone;
    if s.mat==1.{
        let h=snowHeight(s.p,s.tone);
        c=mix(vec3f(.22,.24,.28),pasture(scene.flora.rgb,h),smoothstep(.55,.92,s.tone.y));
        c=mix(c,vec3f(.82,.87,.96),smoothstep(226.,340.,h)*smoothstep(.45,.9,s.tone.y));
        // Same beds and wet waterline as the cliff above, without its fine detail.
        if canyon(){
            c=beds(bedding(s.p,fractal(s.p.xz*.008))+2.5,scene.flora.rgb)*(.58+.37*smoothstep(-.5,2.6,s.p.y));
        }
        // The tributary's beds, below the snow, on the weight the main pass uses.
        if s.vane.x>0.{
            c=mix(c,beds(bedding(s.p,fractal(s.p.xz*.008))+2.5,rust())*.9,
                smoothstep(.06,.5,s.vane.x)*(1.-smoothstep(229.,304.,h)));
        }
        if s.p.z>6500.{
            c=mix(c,beds(bedding(s.p,.5),rust()),labyrinthWeight(s.p.xz));
            c=mix(c,vec3f(.09,.24,.16),islandWeight(s.p.xz));
        }
        c*=.64+.45*max(dot(s.tone,scene.sun.xyz),0.);
    }
    let dist=distance(scene.eye.xyz,s.p);
    var depth=dist*.00061;
    if scene.vision.y>0.{depth=mix(depth,pathDepth(s.p.y,dist),clarity());}
    let mist=1.-exp(-depth-inversion(s.p,dist));
    let veil=mix(hazy(vec3f(.65,.77,.86)),vec3f(.44,.62,.81),clarity());
    var reflectedColor=mix(c,veil,mist);
    if scene.vision.y>0. && dist>103000.{
        let ray=normalize(s.p-mirrored(scene.eye.xyz));
        reflectedColor=mix(reflectedColor,air(ray),smoothstep(103000.,128000.,dist));
    }
    return vec4f(reflectedColor,1);
}
fn screen(p:vec4f)->vec2f{return p.xy/p.w*vec2f(.5,-.5)+.5;}
fn sunlit(p:vec3f)->f32{
    let ray=scene.light*vec4f(p,1);
    let uv=screen(ray);
    let edge=max(abs(ray.x),abs(ray.y));
    // Beyond the shadow fade the comparison has zero weight.
    if edge>=1.{return 1.;}
    let visible=textureSampleCompareLevel(canopy,compare,uv,ray.z-.00017);
    return mix(visible,1.,smoothstep(.78,1.,edge));
}
// The CPU's bump B and the signed distance ahead of the lift line, so rain falls where it pushes.
fn bump(x:f32)->f32{let t=max(0.,1.-x*x);return t*t*t;}
fn storm_s(p:vec2f)->f32{return scene.front.z+dot(scene.front.xy,p-scene.eye.xz);}
fn rain(p:vec2f)->f32{return scene.front.w*bump((storm_s(p)+240.)/180.);}
// Ground stays wet well behind the rain, where the sun has already returned.
fn soaked(p:vec2f)->f32{
    let s=storm_s(p);
    return scene.front.w*(1.-smoothstep(-130.,-60.,s))*smoothstep(-1100.,-420.,s);
}
// Cloud wall: leads the lift line, covers the rain and ends in a clean trailing edge. Its
// ragged rim is noise in the front's own frame, so the shape travels rigidly with the line.
fn storm(p:vec2f)->f32{
    let f=scene.front;
    if f.w<=0.{return 0.;}
    let s=storm_s(p);
    // The noise shifts the two ends of the wall by at most 75 m.
    if s<=-715. || s>=155.{return 0.;}
    let r=s+150.*(noise(vec2f(s,dot(vec2f(-f.y,f.x),p))*.0035)-.5);
    return f.w*(1.-smoothstep(-50.,80.,r))*smoothstep(-640.,-440.,r);
}
// Long humidity waves organise smaller cells into broken streets. This is
// the plan shared by the volume, shadow footprints and broad reflections.
fn humidity(q:vec2f)->f32{
    let a=q*.00155;
    let b=turn*a;
    if fits(b){return .62*cachedNoise(a)+.38*cachedNoise(b);}
    return .62*noise(a)+.38*noise(b);
}
fn bankHumidity(q:vec2f,p:vec2f)->f32{
    let region=climate(p);
    return humidity(q)+scene.vision.y*((region.y-.5)*.44+.07*scene.seasons.x-.03*scene.seasons.y);
}
fn calm(p:vec2f)->f32{return bankHumidity(p-2.8*travel(),p);}
// R is condensed mass, GBA the outward slope in volume space. Y boils
// upwards while the feeder moves horizontally. Explicit LOD: the march
// and its shadow projection can diverge even within a fragment quad.
fn cellSpace(q:vec2f,h:f32)->vec3f{
    return vec3f(q.x,h-1.45*scene.eye.w,q.y)*(1./790.);
}
fn dome(uvw:vec3f)->vec4f{return textureSampleLevel(lobes,tileCloud,uvw,0.);}
// Metres about range::CLOUD_BASE. Scud hangs below the condensation
// level; thermal heads can grow a full 250 m above it.
const cloudBase=1150.;
const cloudFloor=1060.;
const cloudTop=1400.;
fn cloudLight(p:vec3f)->f32{
    // Project through the dense part of the same advected field. Inside
    // the layer only the column still above the surface intercepts light.
    if p.y>=cloudTop{return 1.;}
    let h=max(42.,p.y-cloudBase);
    let above=p.xz+scene.sun.xz*((cloudBase+h-p.y)/scene.sun.y);
    let wall=storm(above);
    let level=above-clamp(wind()*.03,vec2f(-.4),vec2f(.4))*h;
    let q=level-2.8*travel();
    let mass=dome(cellSpace(q,h)).r;
    var cover=smoothstep(.44,.71,bankHumidity(q,level)+.24*(mass-.55)+.55*wall);
    // The grid is local to the flight. Only a nearby projected hit can
    // be under a CPU thermal cap, even at the steepest summer sun.
    let delta=level-scene.eye.xz;
    if scene.cap_grid.z>0. && dot(delta,delta)<1452000.{
        let head=cumulus(vec3f(above.x,cloudBase+h,above.y));
        cover=max(cover,head.x);
    }
    return 1.-(.64*cover+.28*wall)*(1.-smoothstep(cloudBase,cloudTop,p.y));
}
// Density and first moment along the ray, with distance measured as a
// fraction of reach. Clip to this band's actual support before sampling.
// A parallel ray sees constant density: use the whole segment, no division.
fn column(s:f32,a:f32,reach:f32,span:f32)->vec2f{
    let run=a*reach;
    var ends=vec2f(0.,1.);
    if abs(run)>.000001{
        ends=clamp((vec2f(-span,span)-s*sign(run))/abs(run),vec2f(0.),vec2f(1.));
    }
    let halfWidth=.5*(ends.y-ends.x);
    // Four-point Gauss-Legendre is exact through degree seven. B has
    // degree six inside the band, so this also integrates t*B exactly.
    let nodes=vec2f(.861136312,.339981044);
    let weights=vec2f(.347854845,.652145155);
    let t=ends.x+halfWidth*(1.+vec4f(-nodes,nodes));
    let x=(s+run*t)/span;
    let q=max(vec4f(0.),1.-x*x);
    let mass=q*q*q*vec4f(weights,weights);
    return reach*halfWidth*vec2f(dot(mass,vec4f(1.)),dot(mass,t));
}
// Rain shafts and the unlit air under the wall, laid over whatever the ray ends on. Shafts
// are streaked across the front and catch the sun wherever it reaches in under the cloud edge.
fn squall(c:vec3f,d:vec3f,dist:f32,warm:vec3f)->vec3f{
    // Clip the ray, not the viewer. Looking down from above cloud base
    // still sees the rain between the bank and the terrain.
    let lift=cloudBase-scene.eye.y;
    var start=0.;
    // The local front has a finite visible length. Integrating to the
    // 128 km sky cutoff turns a grazing view into a solid black wedge.
    var stop=min(dist,5600.);
    if d.y>0.{stop=min(stop,lift/d.y);}
    else if d.y<0.{start=max(start,lift/d.y);}
    else if lift<0.{return c;}
    if stop<=start{return c;}
    let reach=stop-start;
    let f=scene.front;
    let a=dot(f.xy,d.xz);
    let s=f.z+start*a;
    // A broadside view resolves individual shafts. Looking along the
    // rain, many shafts overlap; use their mean instead of projecting
    // a single shadow sample all the way to the vanishing point.
    let across=smoothstep(.12,.55,abs(a));
    // Use the optical centroid of both bands. A proxy narrower than
    // the outer veil flips from the near to the far end at grazing angles.
    let shaft=.0026*column(s+240.,a,reach,180.);
    let veil=.0006*column(s+270.,a,reach,340.);
    let total=shaft+veil;
    if total.x<=0.{return c;}
    let t=start+reach*total.y/total.x;
    let mid=scene.eye.xyz+d*t;
    let folds=noise(vec2f(dot(vec2f(-f.y,f.x),mid.xz)*.012+mid.y*.004,mid.y*.0015));
    let rib=dot(vec2f(-f.y,f.x),mid.xz)-.11*mid.y;
    let lace=noise(vec2f(rib*.075+folds,mid.y*.004));
    let streaks=1.+across*(1.12*(folds-.5)+.42*(lace-.5));
    let lit=.62+.22*clamp(d.y,-1.,1.);
    // Feather the last metres below cloud base. A hard cut at grazing
    // incidence would otherwise draw a ruler-straight horizon at the eye.
    let ceiling=smoothstep(0.,230.,lift-d.y*t+68.*(folds-.5));
    let haze=exp(-.00062*t)*(1.-smoothstep(3000.,5600.,t));
    let depth=haze*ceiling*f.w*(streaks*shaft.x+veil.x);
    if depth<=0.{return c;}
    let mu=dot(d,scene.sun.xyz);
    let glow=.034*phaseMie(mu,.68);
    let grey=(vec3f(.30,.36,.44)*(.62+.38*lit)+warm*lit*(.08+glow))*(1.-.8*dark());
    // The trailing curtain can be lit through the opening behind it.
    // Only a sunlit shaft, not the whole sky, returns the primary bow.
    let x=-mu;
    var bow=vec3f(0.);
    if x>.72 && x<.79 && sunlight()>0.{
        let colors=(vec3f(.740,.752,.764)-x)*76.;
        let daylight=cloudLight(mid)*sunlight();
        bow=vec3f(.49,.38,.38)*exp(-colors*colors)*daylight;
    }
    return mix(c,grey+bow,1.-exp(-depth));
}
// scene.sun.w runs 0 noon, 1 sunset, 2 full night. dusk() warms the day
// toward golden hour; dark() then carries it through blue hour to moonlight.
fn dusk()->f32{return clamp(scene.sun.w,0.,1.);}
fn dark()->f32{return smoothstep(1.,2.,scene.sun.w);}
// Day::light supplies the seasonally tilted orbit but keeps the shadow
// camera clear of the horizon. Remove that last 0.08 near sunset for the
// visible disc; continue down through twilight instead of rising as a moon.
fn solarRay()->vec3f{
    let key=scene.sun.xyz;
    let y=key.y-smoothstep(.70,1.,scene.sun.w)*.080-.54*max(scene.sun.w-1.,0.);
    return normalize(vec3f(key.x,y,key.z));
}
fn sunlight()->f32{return 1.-smoothstep(.94,1.04,scene.sun.w);}
// Henyey-Greenstein phase, normalised to unit spherical mean. Clamp
// cosine for grazing roundoff; even the narrow cloud lobe has g < 1.
fn phaseMie(mu:f32,g:f32)->f32{
    let x=1.+g*g-2.*g*clamp(mu,-1.,1.);
    return (1.-g*g)*inverseSqrt(x)/x;
}
// Slant column relative to a vertical column, with spherical curvature
// limiting the tangent path. H/R for 8 km gas, 1.2 km aerosols.
fn slant(y:f32,curve:f32)->f32{
    let up=max(0.,y);
    return 2./(up+sqrt(up*up+curve));
}
const gasDepth=vec3f(.052,.121,.294);
fn sunTint()->vec3f{
    // Relative to red, with the lower atmosphere's diffuse fill. This
    // same chromatic extinction warms lit surfaces and cloud edges.
    let mass=slant(solarRay().y,.0032);
    let light=exp(-vec3f(0.,.035,.115)*mass);
    return mix(vec3f(1.,.38,.19)+light*vec3f(0.,.62,.81),vec3f(.78,.89,1.),dark());
}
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
    // Curtains wake late in blue hour; by day and below the horizon they cost nothing.
    let show=smoothstep(.45,1.,dark())*smoothstep(.015,.15,d.y);
    if show<=0.{return vec3f(0.);}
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
    return glow*show;
}
fn air(d:vec3f)->vec3f{
    let k=dark();
    var c=vec3f(0.);
    if k<1.{
        let sun=solarRay();
        let mu=clamp(dot(d,sun),-1.,1.);
        let up=max(d.y,0.);
        let altitude=max(0.,scene.eye.y);
        let gas=gasDepth*exp(-altitude/8000.);
        let haze=select(select(.021,.043,canyon()),.012+.046*scene.vision.z*(1.-scene.vision.w),scene.flora.w==5.);
        let dust=haze*exp(-altitude/1200.);
        let ray=gas*slant(up,.0032);
        let mie=dust*slant(up,.00049);
        let tau=ray+mie;
        // Integrate view transmittance analytically, taking the source
        // at one representative height. At grazing angles that parcel is
        // close to the eye; at the zenith it sees half a gas column and
        // very little of the lower aerosol layer on its way to the sun.
        let horizon=exp(-6.*up);
        let source=gas*slant(sun.y,.0032)*(.44+.46*horizon)
            +dust*slant(sun.y,.00049)*(.17+.69*horizon);
        let direct=exp(-source);
        let twilight=1.-smoothstep(1.,1.31,scene.sun.w);
        let west=smoothstep(-.6,1.,mu);
        let gold=1.-smoothstep(.015,.19,sun.y);
        let bounce=vec3f(.074,.131,.243)*(.75+.25*horizon);
        let phaseR=.75*(1.+mu*mu);
        let phaseA=.82*phaseMie(mu,.74);
        let integral=(1.-exp(-tau))/max(tau,vec3f(.000001));
        let energy=integral*((ray*phaseR+mie*phaseA)*direct*twilight+tau*bounce);
        // Convert linear scatter into the painter's display-referred space
        // before compositing. A little multiple scattering at sunset keeps
        // the shadow side cobalt rather than going straight to black.
        c=sqrt(1.-exp(-energy*vec3f(.91,1.37,2.04)));
        let amber=gold*west*twilight;
        c+=vec3f(.53,.195,-.09)*amber*horizon;
        c+=vec3f(.14,.082,.023)*twilight*phaseMie(mu,.68)*.06;
        let belt=gold*(1.-west)*bump((up-.092-.093*k)/.095);
        c+=vec3f(.245,.078,.055)*belt;
    }
    if k>0.{
        let halo=distance(d,scene.sun.xyz);
        c=mix(c,vec3f(.028,.041,.12)+vec3f(.14,.24,.29)*exp(-6.*max(d.y,0.))
            +vec3f(.46,.65,.83)*exp(-halo*11.)*k,k);
    }
    return c;
}
// Thermal heads live in the volume too. Undo the lean before choosing
// the CPU tile; the boiling relief moves with the head, not the camera.
// Return density and the sun-facing relief of the cap.
fn cumulus(p:vec3f)->vec2f{
    let h=p.y-cloudBase;
    if scene.cap_grid.z<=0. || h<0.{return vec2f(0.);}
    let level=p.xz-clamp(wind()*.03,vec2f(-.4),vec2f(.4))*h;
    let cell=floor((level-scene.cap_grid.xy)/scene.cap_grid.z);
    if any(cell<vec2f(0.)) || any(cell>=vec2f(5.)){return vec2f(0.);}
    let cap=scene.caps[i32(cell.x)+5*i32(cell.y)];
    if cap.z<=0.{return vec2f(0.);}
    let x=vec3f(level.x-cap.x,h,level.y-cap.y);
    let radius=mix(80.,145.,cap.z);
    let q=x/vec3f(radius,max(20.,cap.z*(105.+145.*cap.w)),radius);
    let r2=dot(q,q);
    if r2>=1.{return vec2f(0.);}
    let r=sqrt(r2);
    let puff=dome((x-vec3f(0.,2.7*scene.eye.w,0.))*.0024+cap.w);
    let size=min(.58+.52*puff.r,1.);
    let density=(1.-smoothstep(size-.23,size,r))*smoothstep(0.,.68,cap.z)*smoothstep(0.,16.,h);
    let facing=dot(q+1.65*(puff.gba-.5),scene.sun.xyz);
    return vec2f(density,.33+.56*facing+.46*q.y);
}
// Wind-combed ice above the liquid layer. A very thin veil can be
// integrated as a sheet. Fold it across the wind before drawing strands.
fn cirrus(d:vec3f,c:vec3f)->vec3f{
    let reach=5850.-scene.eye.y;
    let show=smoothstep(.055,.27,d.y)*smoothstep(0.,650.,reach)*(1.-dark());
    if show<=0.{return c;}
    let p=scene.eye.xz+d.xz*(reach/d.y)-travel()*4.6;
    let axis=wind_dir();
    let q=vec2f(dot(p,axis),dot(p,vec2f(-axis.y,axis.x)))*.00029;
    let ice=noise(q);
    if ice<=.46{return c;}
    let fold=noise(q*vec2f(1.35,2.4)+7.);
    let strand=noise(vec2f(2.1*q.x,22.*q.y+4.5*fold));
    let veil=show*smoothstep(.46,.85,ice)*(.19+.26*fold)*smoothstep(.14,.83,strand);
    return mix(c,mix(vec3f(.96,.98,1.),vec3f(1.,.56,.45),dusk()*dusk()),veil);
}
fn sky(d:vec3f)->vec3f{
    let sun=scene.sun.xyz;
    let k=dark();
    var c=air(d);
    if sunlight()>0.{
        let solar=solarRay();
        let chord=distance(d,solar);
        // Limb darkening and a narrow aureole. Keep the core legible at
        // flight resolution without an oversized flat white disc.
        let disc=1.-smoothstep(.008,.011,chord);
        let limb=.69+.31*sqrt(max(0.,1.-chord*chord*10000.));
        let horizon=smoothstep(-.013,.003,d.y);
        c+=sunTint()*sunlight()*horizon*(1.75*disc*limb+.36*exp(-58.*chord));
    }
    c=cirrus(d,c);
    let deep=smoothstep(.45,1.,k);
    if deep>0. && d.y>.01{
        let moon=distance(d,sun);
        var orb=0.;
        if moon<.025 && k>.65{
            let crater=fractal((d.xy-sun.xy)*124.);
            orb=(1.-smoothstep(.023,.025,moon))*(.57+.48*crater)*smoothstep(.65,1.,k);
        }
        c+=polar(d)+stars(d)*smoothstep(.03,.17,d.y)*deep+vec3f(orb);
    }
    return c;
}
// Angular radius of each backscatter maximum scales with wavelength for
// a narrow droplet size distribution. Chord length avoids acos near -1.
// Tint only light scattered *by* the cloud, never bare sky or terrain.
fn glory(d:vec3f)->vec3f{
    if scene.eye.y<cloudBase || sunlight()<=0.{return vec3f(0.);}
    let angle=length(d+solarRay());
    if angle>.145{return vec3f(0.);}
    let r=angle*vec3f(16.5,19.8,23.1);
    let inner=r-1.;let outer=r-1.72;
    let rings=.23*exp(-inner*inner*48.)+.095*exp(-outer*outer*32.);
    return sunlight()*(rings+.14*exp(-r*r*3.));
}
// One eye-to-surface integral for every background, including the sky.
// Intersect both faces, even when diving; a horizontal ray inside the
// layer has a finite budget too. No noise reads for a clear sightline.
fn cloudPath(background:vec3f,d:vec3f,dist:f32,pixel:vec2f)->vec3f{
    let eye=scene.eye.xyz;
    var enter=0.;var exit=8800.;
    if abs(d.y)>.00001{
        let t=(vec2f(cloudFloor,cloudTop)-eye.y)/d.y;
        enter=max(0.,min(t.x,t.y));
        exit=min(exit,max(t.x,t.y));
    }else if eye.y<=cloudFloor || eye.y>=cloudTop{return background;}
    if enter>=min(dist,exit){return background;}
    let sun=scene.sun.xyz;
    let k=dark();
    let gold=1.-smoothstep(.02,.20,solarRay().y);
    let mu=dot(d,sun);
    let phase=.017*phaseMie(mu,.81)+.035*phaseMie(mu,-.28);
    let shade=mix(mix(vec3f(.36,.46,.62),vec3f(.33,.27,.45),gold),vec3f(.043,.067,.13),k);
    let pearl=mix(mix(vec3f(1.09,1.09,1.08),vec3f(1.19,.65,.37),gold),vec3f(.24,.34,.48),k);
    let halo=glory(d);
    // Do not re-evaluate the clear-sky integral inside a cloudy pixel.
    // Distant parcels converge towards the skylit aerosol colour instead.
    let skyLight=mix(mix(vec3f(.57,.71,.86),mix(vec3f(.36,.39,.63),vec3f(.91,.54,.38),smoothstep(-.3,.86,mu)),gold),vec3f(.12,.19,.29),k);
    let drift=2.8*travel();
    let lean=clamp(wind()*.03,vec2f(-.4),vec2f(.4));
    // Close to the layer, use shells centred on the eye. If we stretched
    // every step to the far boundary, tiny changes of elevation would drag
    // samples across whole billows and leave horizontal stripes in fog.
    let span=min(exit-enter,2200.);
    let nearby=1.-smoothstep(0.,650.,enter);
    let reach=mix(span,1800.,nearby);
    let cheap=economy();
    let steps=select(11,7,cheap);
    let end=min(dist,exit);
    // Stable, stratified screen-space dither. Vary the offset from one
    // shell to the next so a distant edge never has a coherent stair step.
    let jitter=fract(52.982*fract(dot(floor(pixel),vec2f(.06711,.00584))));
    let probe=sun*76.;
    let offset=vec3f(probe.x-lean.x*probe.y,probe.y,probe.z-lean.y*probe.y)*(1./790.);
    var scatter=vec3f(0.);var transmission=1.;var start=enter;
    for(var i=0;i<steps;i++){
        if start>=end || transmission<.018{break;}
        let u=f32(i+1)/f32(steps);
        let curve=u*(.055+u*(.45+.495*u*u));
        let stop=min(end,enter+reach*mix(u,curve,nearby));
        let segment=stop-start;
        let shift=fract(jitter+f32(i)*.382)-.5;
        let t=start+.5*segment+shift*min(.36*segment,38.);
        start=stop;
        let p=eye+d*t;
        let h=p.y-cloudBase;
        let height=(p.y-cloudFloor)/(cloudTop-cloudFloor);
        let cap=cumulus(p);
        let q=p.xz-lean*h-drift;
        let wall=storm(p.xz);
        let bank=bankHumidity(q,p.xz);
        // A thin broken deck in marginal air, much deeper convection in
        // the humid cores. Ragged shelf at the front of the rain wall.
        let growth=smoothstep(.47,.78,bank+.6*wall);
        let top=mix(105.,250.,growth);
        let z=h/select(73.+17.*wall,top,h>0.);
        var field=bank+.53*wall-.41*z*z;
        if scene.front.w>0.{field+=.38*scene.front.w*bump((storm_s(p.xz)-30.)/110.)*(1.-height);}
        // Conservative empty-space test including both scales of relief.
        if field<.22 && cap.x==0.{continue;}
        let coord=cellSpace(q,h);
        let puff=dome(coord);
        var mass=puff.r-.55;
        var slope=puff.gba-.5;
        if !cheap && segment<117.{
            let detail=1.-smoothstep(26.,117.,segment);
            let curl=dome(coord.zxy*3.37+vec3f(.13,.47,-.005*scene.eye.w));
            mass+=.33*detail*(curl.r-.55);
            slope+=.52*detail*(curl.bag-.5);
        }
        // A long grazing step averages away the smaller scallops. Keep
        // the same humidity even when the last sample clips a mountain.
        let blur=smoothstep(74.,265.,segment);
        let cloud=field+(.35-.17*blur)*mass;
        let envelope=smoothstep(0.,.12,height)*(1.-smoothstep(.81,1.,height));
        let body=smoothstep(.46-.025*blur,.65+.03*blur,cloud)*envelope;
        let density=max(body,cap.x);
        if density<=0.{continue;}
        // Short up-sun probe resolves lobes in front of lobes. Use the
        // packed gradient for sub-probe curvature and the bank depth for
        // the soft shadow under the anvil. Neither needs a second march.
        var shadePath=body;
        if !cheap && body>.02{
            let blocker=dome(coord+offset).r;
            let lift=(h+probe.y)/top;
            let next=field+.41*(z*z-lift*lift)+.35*(blocker-.55);
            shadePath=smoothstep(.45,.69,next);
        }
        let facing=dot(slope,sun)*(1.-.62*blur);
        let direct=.19+.64*height+.29*(1.-shadePath)+.51*facing-.12*body;
        let lit=clamp(mix(direct,cap.y,smoothstep(0.,.35,cap.x-body)),0.,1.);
        let rim=(1.-density)*(.07+phase*(1.-.65*shadePath));
        var light=mix(shade,pearl,lit)+pearl*rim+halo*lit;
        light*=1.-wall*(.66-.46*height);
        // Air between this parcel and the eye, not between the eye and
        // the background. Night clouds occult stars by the same law.
        light=mix(light,skyLight,1.-exp(-.000125*t));
        let optical=.023*segment*density*(1.-smoothstep(4900.,8800.,t));
        let alpha=1.-exp(-optical);
        scatter+=transmission*alpha*light;
        transmission*=1.-alpha;
    }
    return scatter+transmission*background;
}
// Suspended flour in the thaw, clearer dark channels in winter. No ice
// plane: the depth, current and surface contact still belong to Range.
fn freshwater(c:vec3f,shoal:f32)->vec3f{
    let melt=mix(c,vec3f(.38,.67,.62),scene.seasons.x*(.18+.23*shoal));
    return mix(melt,vec3f(.06,.20,.29),scene.seasons.w*(.52-.24*shoal));
}
// The clear colour is transparent black. Fade both coverage and shore
// radiance together, leaving sky wherever the mirrored pass saw no land.
fn shore(uv:vec2f,skyColor:vec3f,k:f32)->vec3f{
    let coast=textureSampleLevel(reflection,bilinear,uv,0.)*scene.plane.w;
    return coast.rgb*mix(vec3f(1.),vec3f(.22,.37,.53),k)+skyColor*(1.-coast.a);
}
// Reflect the broad field from the water hit, not from the camera.
// No second march: fine structure is lost in the ripple normals anyway.
fn waterSky(p:vec3f,d:vec3f)->vec3f{
    let clear=air(d)+.84*polar(d);
    let weight=smoothstep(.11,.32,d.y)*(1.-smoothstep(.12,.95,dark()));
    if weight<=0. || p.y>=cloudBase{return clear;}
    let hit=p.xz+d.xz*((cloudBase-p.y)/d.y);
    var bank=0.;
    if economy(){bank=noise((hit-travel()*2.8)*.00155);}
    else{bank=calm(hit);}
    let wall=storm(hit);
    let pearl=mix(vec3f(.80,.83,.86),vec3f(.93,.62,.47),dusk());
    let cloud=pearl*(1.-.56*wall)*(1.-.77*dark());
    return mix(clear,cloud,.64*weight*smoothstep(.43,.68,bank+.5*wall));
}
// Low-flight wake: expanding contact rings, wingbeat downwash dimples and a
// trailing Kelvin V-wake when skimming any water body. Early-outs far from the bird.
fn birdWake(p:vec3f,dist:f32)->vec3f{
    let span=max(scene.bird.w,.25);
    let gap=abs(scene.bird.y-p.y)/span;
    let rel=(p.xz-scene.bird.xz)/span;
    let r2=dot(rel,rel);
    if gap>1.65 || r2>16. || dist>220.{return vec3f(0.);}
    let radius=sqrt(r2);
    let dir=rel/max(radius,.08);
    let contact=1.-smoothstep(.04,.24,gap);
    let ring=contact*(1.-smoothstep(.12,.85,radius))*sin(36.*radius-4.2*scene.eye.w);
    var slope=dir*(.026*ring);
    var foam=.32*contact*(1.-smoothstep(.08,.68,radius))*smoothstep(.25,.85,sin(44.*radius-4.6*scene.eye.w));
    let beat=scene.flight.z*(1.-smoothstep(.2,1.65,gap));
    let fwdLen=length(scene.flight.xy);
    if fwdLen>.01{
        let fwd=scene.flight.xy/fwdLen;
        let right=vec2f(-fwd.y,fwd.x);
        let behind=-dot(rel,fwd);
        let across=dot(rel,right);
        if beat>.01{
            let l=rel-right*.38;let r=rel+right*.38;
            let dl=length(l);let dr=length(r);
            let wl=beat*(1.-smoothstep(.12,.95,dl))*sin(18.*dl-6.*scene.eye.w);
            let wr=beat*(1.-smoothstep(.12,.95,dr))*sin(18.*dr-6.*scene.eye.w);
            slope+=.018*(l/max(dl,.08)*wl+r/max(dr,.08)*wr);
        }
        if behind>.05 && behind<3.8 && gap<.65{
            let skim=(1.-smoothstep(.05,.65,gap))*(1.-smoothstep(.4,3.8,behind))*smoothstep(.05,.25,behind);
            let arm=abs(abs(across)-.34*behind);
            let crest=exp(-arm*arm*14.)*sin(22.*behind-7.*scene.eye.w);
            let side=select(-1.,1.,across>=0.);
            slope+=right*(side*.034*skim*crest);
            foam=max(foam,.42*skim*exp(-arm*arm*22.)*smoothstep(-.2,.8,crest));
        }
    }
    return vec3f(slope,foam);
}
// Footprint-filtered dual-lobe slope-space sun and moon glitter:
// crisp near-field sparkles plus a soft horizon ribbon that never crawls.
fn sunGlint(d:vec3f,slope:vec2f,rough:f32,foot:f32,light:f32,k:f32,fresnel:f32,twinkle:f32)->vec3f{
    let hv=normalize(scene.sun.xyz-d);
    let miss=hv.xz/max(hv.y,.05)+slope;
    let m2=dot(miss,miss);
    let sCore=.0026+.024*foot/(foot+1.3)+.006*rough;
    let sBroad=.032+.055*rough+.03*foot/(foot+3.);
    let core=.026/sCore*exp(-m2/sCore)*twinkle;
    let broad=.014/sBroad*exp(-m2/sBroad);
    let spark=mix(mix(vec3f(1.,.90,.68),vec3f(1.,.58,.29),dusk()),vec3f(.56,.85,1.),k);
    return spark*(light*(.32+1.65*fresnel)*mix(1.,.32,k)*(core+broad));
}
// Three dispersive wind-sea wave trains filling the spectrum between the 34 m
// contract swell and metre-scale chop. Pure ALU, filtered by pixel footprint.
fn windSea(p:vec2f,foot:f32,speed:f32)->vec4f{
    let dir=wind_dir();
    let side=vec2f(-dir.y,dir.x);
    let scale=clamp(speed/13.,.32,1.45);
    let t=scene.eye.w;
    var slope=vec2f(0.);
    var h=0.;
    var steep=0.;
    let d0=dir*.943+side*.333;
    let f0=1.-smoothstep(.08,.36,foot*.057);
    if f0>0.{
        let a0=dot(d0,p)*.359-1.877*t;
        let s0=sin(a0);let c0=cos(a0);
        let amp=.15*scale*f0;
        slope+=d0*(amp*.359*c0);
        h+=amp*s0;
        steep+=amp*.359*max(s0,0.);
    }
    let d1=dir*.887-side*.462;
    let f1=1.-smoothstep(.08,.36,foot*.109);
    if f1>0.{
        let a1=dot(d1,p)*.683-2.589*t+1.7;
        let s1=sin(a1);let c1=cos(a1);
        let amp=.078*scale*f1;
        slope+=d1*(amp*.683*c1);
        h+=amp*s1;
        steep+=amp*.683*max(s1,0.);
    }
    let d2=dir*.752+side*.659;
    let f2=1.-smoothstep(.08,.36,foot*.217);
    if f2>0.{
        let a2=dot(d2,p)*1.366-3.661*t+3.9;
        let s2=sin(a2);let c2=cos(a2);
        let amp=.036*scale*f2;
        slope+=d2*(amp*1.366*c2);
        h+=amp*s2;
        steep+=amp*1.366*max(s2,0.);
    }
    return vec4f(slope,h,steep);
}
fn stillWater(p:vec3f,d:vec3f,dist:f32,light:f32,foot:f32)->vec3f{
    let jade=canyon() || labyrinthWeight(p.xz)>.5;
    let drift=select(gust(p),p.xz+vec2f(0.,scene.eye.w*.75),jade);
    let q=vec2f(dot(drift,vec2f(.28,-.09)),dot(drift,vec2f(.06,.19)));
    // Wind-streaked cat's-paws part calm glassy mirror lanes from ruffled bands.
    let catspaw=smoothstep(.26,.78,noise((p.xz-travel()*.42)*vec2f(.011,.019)+.35*front(p)));
    let calmWave=.34+.66*catspaw;
    let swell=sin(q.x+.74*sin(q.y))+.51*sin(q.x*1.76+q.y);
    let nearMid=1.-smoothstep(.22,.95,foot);
    let nearFine=1.-smoothstep(.04,.22,foot);
    let grain=(noise(q*vec2f(4.,1.7))-.5)*nearMid;
    // Fine chop travels downwind like every other drift here (minus sign).
    let chop=(noise((p.xz-travel()*.27)*vec2f(2.3,.96))-.5)*nearFine;
    var waves=vec2f(.013*swell+.068*grain,.030*grain+.058*chop)*calmWave;
    // Rain roughens the lake, pocks it up close and turns its mirror to lead.
    let pour=rain(p.xz);
    let windSpd=length(wind());
    let rough=(.66+.068*windSpd)*(1.+.30*front(p)+1.45*pour);
    waves*=rough;
    if scene.vision.y>0.{waves*=1.-smoothstep(950.,3900.,dist);}
    if pour>0. && dist<240.{
        let pock=noise(p.xz*6.2+scene.eye.w*4.5)-.5;
        let pock2=noise(p.zx*7.4-scene.eye.w*5.1)-.5;
        waves+=vec2f(pock,pock2)*(pour*.075*(1.-smoothstep(45.,240.,dist)));
    }
    let wake=birdWake(p,dist);
    waves+=wake.xy;
    let norm=normalize(vec3f(-waves.x,1.,-waves.y));
    var mirror=reflect(d,norm);
    mirror=normalize(vec3f(mirror.x,abs(mirror.y)+.02,mirror.z));
    let k=dark();
    var skyColor=waterSky(p,mirror);
    if scene.plane.x==0.{
        let uv=screen(project(p,d*dist))+waves*vec2f(.48,.82);
        skyColor=shore(uv,skyColor,k);
    }
    if jade{
        // Warm sandstone wall bounce reflected at low grazing angles inside the gorge.
        let wallBounce=mix(vec3f(.52,.28,.18),scene.flora.rgb,.5)*(1.-smoothstep(.06,.34,mirror.y))*(1.-k);
        skyColor=mix(skyColor,wallBounce,.28*(.5+.5*light));
    }
    let reflected=mix(skyColor,vec3f(.27,.31,.37)*(1.-.8*k),.7*storm(p.xz));
    // Bathymetry and sediment optics: canyon jade silt lanes, alpine indigo/emerald
    // lakes, and a buoyant milky turquoise rock-flour plume below the hanging glacier.
    let bathy=fractal(select(p.xz*.006,vec2f(p.x*.045,(p.z+scene.eye.w*.25)*.012),jade));
    let shoalCol=select(select(vec3f(.07,.50,.52),vec3f(.18,.78,.74),scene.flora.w==0.),vec3f(.26,.51,.34),jade);
    let deepCol=select(vec3f(.016,.14,.23),vec3f(.018,.11,.09),jade);
    // Viewing angle stretches the optical path through the water column.
    let viewDepth=clamp((1.-bathy)/max(abs(d.y),.20),0.,2.4);
    var lake=freshwater(mix(shoalCol,deepCol,1.-exp(-viewDepth*1.15)),bathy);
    if scene.flora.w==5.{
        let lagoon=mix(vec3f(.05,.28,.39),vec3f(.015,.66,.62),scene.vision.z);
        lake=mix(lake,lagoon,.25+.44*bathy);
    }
    if scene.vision.y>0. && scene.glacier.w>0.{
        let gRel=p.xz-scene.glacier.xy;
        let gDist2=dot(gRel,gRel);
        if gDist2<4840000.{
            let gDist=sqrt(gDist2);
            let swirl=noise(p.xz*.0048+vec2f(0.,scene.eye.w*.006))+noise(p.xz*.015)*.45;
            let plume=(1.-smoothstep(180.,2100.,gDist+520.*(swirl-.7)))*smoothstep(.25,.95,swirl);
            let flour=mix(vec3f(.14,.52,.58),vec3f(.32,.75,.74),clamp(swirl*.75,0.,1.));
            lake=mix(lake,flour,plume*.82);
        }
    }
    let cosV=clamp(-dot(d,norm),0.,1.);
    let fresnel=.02+.95*pow(1.-cosV,5.);
    let twinkle=.38+1.35*tame(smoothstep(.42,.82,noise(q*12.+waves*16.)),foot*8.);
    var glitter=sunGlint(d,waves,clamp(.22*rough*calmWave+.55*pour,.05,1.2),foot,light,k,fresnel,twinkle);
    if jade{
        let aim=max(0.,dot(mirror,scene.sun.xyz));
        glitter+=vec3f(1.,.86,.62)*(.28*pow(aim,55.)*smoothstep(.6,.85,noise(q*11.))*light*(1.-k)*(1.-smoothstep(240.,1100.,dist)));
    }
    var c=mix(lake*mix(.56+.48*light,.16,k),reflected,clamp(fresnel+k*(.38-.42*fresnel),0.,1.))
        +glitter+vec3f(.024*grain*(1.-k));
    if wake.z>0.{
        let froth=vec3f(.82,.90,.92)*mix(.45+.55*light,.16,k);
        c=mix(c,froth,wake.z*.65);
    }
    return c;
}
// Cold open sea, shaded analytically from the wave contract: no march and no mirror pass.
// Every band of detail fades by projected footprint, so nothing subpixel is left to crawl.
fn southern(p:vec3f,d:vec3f,dist:f32,foot:f32,light:f32,sea:f32)->vec3f{
    let dir=wind_dir();
    let k=dark();
    let w=seas(p.xz,foot);
    let amp=max(scene.wave0.z+scene.wave1.z+scene.wave2.z,.01);
    let hn=w.w/amp;
    let windSpd=length(wind());
    // Coastal shoaling across the Vale Sea Gate steepens rollers and shifts water toward jade.
    let reef=islandWeight(p.xz);
    var depth=64.;
    if reef>0.{
        let uv=(p.xz-vec2f(24000.,12500.))/12000.+.5;
        depth=64.*textureSampleLevel(reefChart,bilinear,uv,0.).r;
    }
    let shoal=max(reef*(1.-smoothstep(1.,20.,depth)),select(0.,smoothstep(.03,.34,sea)*(1.-smoothstep(.58,.96,sea)),scene.vision.y>0.));
    let ws=windSea(p.xz,foot,windSpd);
    // Chop and capillary ripples ride downwind at their own speeds, so they shimmer
    // against each other. Gusts and rain roughen them in travelling cat's paws.
    let u=p.xz-travel()*.3;
    let v=p.xz-travel()*.6;
    let pour=rain(p.xz);
    let gustNow=gust_wave(p);
    let rough=(.68+.044*windSpd)*(1.+.34*gustNow+1.4*pour);
    let chop=(vec2f(noise(v*.42),noise(v.yx*.47+3.))-.5)*.19*(1.-smoothstep(.3,1.1,foot));
    let fine=(vec2f(noise(u*3.1),noise(u.yx*3.6+7.))-.5)*.16*(1.-smoothstep(.04,.16,foot));
    var pock=vec2f(0.);
    if pour>0. && dist<220.{
        pock=(vec2f(noise(p.xz*6.4+scene.eye.w*4.6),noise(p.zx*7.2-scene.eye.w*5.2))-.5)*(.11*pour*(1.-smoothstep(40.,220.,dist)));
    }
    let wake=birdWake(p,dist);
    let slope=w.xy*(1.+.32*shoal)+ws.xy*(1.+.25*shoal)+rough*(chop+fine)+pock+wake.xy;
    let n=normalize(vec3f(-slope.x,1.,-slope.y));
    var m=reflect(d,n);
    m=normalize(vec3f(m.x,abs(m.y)+.03,m.z));
    var mirror=waterSky(p,m);
    mirror=mix(mirror,vec3f(.27,.31,.37)*(1.-.8*k),.7*storm(p.xz));
    // Subsurface jade glow through thin backlit and grazing wave crests.
    let toward=max(dot(d.xz,scene.sun.xz)/max(length(scene.sun.xz),.05),0.);
    let forward=pow(max(dot(d,scene.sun.xyz),0.),3.);
    let crestH=hn+.42*ws.z;
    let cosV=clamp(-dot(d,n),0.,1.);
    let thru=smoothstep(-.18,.82,crestH)*(.20+.60*toward*toward+.45*forward+.25*(1.-cosV))*light*(1.-k);
    let abyss=mix(vec3f(.006,.038,.068),vec3f(.016,.12,.15),shoal);
    let sss=mix(vec3f(.04,.44,.39),vec3f(.12,.58,.52),shoal);
    var c=mix(abyss,sss,clamp(.08+.62*thru,0.,1.))*mix(.48+.54*light,.18,k);
    // Whitecaps break on the crest and its downwind face. Submerged aerated bubbles
    // glow turquoise beneath the spilling lace; passed crests trail Langmuir windrows.
    let x=vec2f(dot(u,dir),dot(u,vec2f(-dir.y,dir.x)));
    let gale=clamp((windSpd-13.)*.024,0.,.22);
    let lace=tame(noise(x*vec2f(.9,2.1)),foot*2.1);
    let cells=tame(noise(u*4.2+vec2f(lace*1.8,-lace*1.4)),foot*4.2);
    // A breaking crest needs a patch of steep sea, not just the maximum
    // of three long sine waves (which left regular rows of white dots).
    let group=noise(x*vec2f(.022,.043)+.29*lace);
    let steepness=hn-2.7*dot(w.xy,dir)+1.35*ws.w+gale+.30*shoal+.74*(group-.65);
    let clusters=smoothstep(.19,.77,noise(x*vec2f(.008,.014)+group*.35));
    let cap=smoothstep(.72,1.08,steepness+.52*(lace-.5))*(.44+.56*cells)*clusters;
    let wakeWave=hn+4.8*dot(w.xy,dir);
    let torn=tame(noise(x*vec2f(.042,.58)+vec2f(0.,2.1*lace)),foot*.58)*tame(noise(x*vec2f(.28,1.75)),foot*1.75);
    let streak=.40*smoothstep(.24,.56,torn)*smoothstep(.10,.82,max(hn,wakeWave)+gale+.24*shoal);
    // Submerged aerated bubble cloud under and just behind active breakers.
    let veil=smoothstep(.24,.88,steepness+.22*wakeWave)*(1.-cap)*.45*(.5+.5*lace);
    let foam=clamp(cap+streak*(1.-cap)+wake.z,0.,1.);
    if reef>0.{
        // The chart comes from the collision surface, so the transparent
        // channels and the dark cuts through the reef stay in registration.
        let sand=mix(vec3f(.09,.56,.52),vec3f(.68,.91,.72),smoothstep(.27,.78,group+.22*lace));
        let column=depth/max(.35,cosV);
        let coral=sand*exp(-vec3f(.31,.052,.078)*column);
        let lagoon=vec3f(.018,.37,.46)*exp(-.038*column);
        c+=reef*(coral*.8+lagoon*.7)*mix(.48+.54*light,.09,k);
    }
    let fresnel=(.02+.94*pow(1.-cosV,5.))*(1.-.85*foam);
    c=mix(c,vec3f(.22,.56,.60)*mix(.5+.52*light,.16,k),veil*(1.-.5*k));
    c=mix(c,mirror,clamp(fresnel+k*(.32-.36*fresnel),0.,1.));
    let twinkle=.32+1.45*tame(smoothstep(.4,.8,noise(u*9.+fine*20.)),foot*9.);
    c+=sunGlint(d,slope,clamp(.42*rough,.1,1.6),foot,light,k,fresnel,twinkle)*(1.-.88*foam);
    let froth=mix(vec3f(.74,.84,.88),vec3f(.93,.96,.98),cap)*mix(.44+.58*light,.16,k);
    return mix(c,froth,foam);
}
// The lip is x=-448; the last white combs meet the pool at x=-432.
// Travel time, not height, spaces the pulses. The falling sheet stretches
// as both its slope and downstream speed increase.
fn cascade(p:vec3f,d:vec3f,depth:f32,foot:f32,light:f32,warm:vec3f)->vec3f{
    let t=clamp((p.x+448.)/16.,0.,1.);
    let age=3.7*sqrt(.04+t)+1.65*t-scene.eye.w;
    let twist=noise(vec2f(.124*p.z,t*2.1))-.5;
    let z=p.z+twist*(1.6+3.*t)+t*gust_wave(p)*.54;
    let rush=noise(vec2f(z*.14,age*1.12));
    let folds=noise(vec2f(z*.061,t*2.4+.43*rush));
    let filament=tame(noise(vec2f(z*.59+1.4*rush,age*3.1)),foot*.59);
    let lace=tame(noise(vec2f(z*2.4+3.*filament,age*6.4)),foot*2.4);
    let torn=.40*rush+.25*folds+.23*filament+.12*lace;
    let seam=1.-smoothstep(.2,5.8,depth);
    let froth=smoothstep(.26,.74,torn+.16*t-.18*seam+.09*scene.seasons.x-.07*scene.seasons.w);
    // Glassy curved brink accelerates into translucent emerald veils and backlit silk.
    let k=dark();
    let backlit=pow(max(dot(d,scene.sun.xyz),0.),3.)*light*(1.-k);
    let green=mix(vec3f(.042,.16,.20),vec3f(.14,.52,.55),clamp(folds+.35*backlit,0.,1.));
    let silk=mix(vec3f(.62,.82,.87),vec3f(.99,1.,.98),.45*filament+.55*rush);
    let pool=smoothstep(.64,1.,t)*(.42+.38*folds);
    var spray=mix(mix(green,silk,froth),vec3f(.78,.88,.91),pool);
    // Specular sheen across the rounded brink and fast falling water ribbons.
    let sheetN=normalize(vec3f(.68+.28*t,.72-.38*t+(rush-.5)*.28,(filament-.5)*.32));
    let spec=pow(max(dot(reflect(d,sheetN),scene.sun.xyz),0.),42.)*(1.-.65*froth)*light*(1.-k);
    let key=mix(vec3f(1.),warm,.64*dusk());
    spray=spray*mix(vec3f(.60,.68,.75)+.42*light*key,vec3f(.13,.23,.34),k);
    return spray+warm*(.34*spec+.16*backlit*(.3+.7*froth));
}
fn stream(p:vec3f,d:vec3f,face:vec3f,tone:vec3f,dist:f32,light:f32,warm:vec3f,foot:f32)->vec3f{
    let vale=scene.vision.y>0.;
    // Both Vale and surveyed reaches carry physical flow velocity (m/s) in tone.xy
    // and positive depth (m) in tone.z. Ease ripple normals to rest in slack water.
    // Keep cached stream geometry static: the same runoff factor drives
    // ripple advection and the water a bird paddles against.
    let west=climate(p.xz);
    let velocity=tone.xy*(1.+west.w*(.38*scene.seasons.x-.52*scene.seasons.w));
    let speed=length(velocity);
    let depth=max(tone.z,0.);
    let flow=select(vec2f(1.,0.),velocity/speed,speed>.001);
    // Let the lagoon take over as discharge dies. The last 142 m of
    // this mesh use the identical mirror as the adjoining sea grid.
    var lagoon=0.;
    if vale && (p.x>1960. || (p.z< -2650. && p.y<1.)){
        let level=select(smoothstep(1960.,2010.,p.x),1.-smoothstep(0.,1.,p.y),p.z< -2650.);
        lagoon=level*(1.-.78*smoothstep(.01,.38,speed));
        if lagoon>=1.{return stillWater(p,d,dist,light,foot);}
    }
    let bank=vec2f(-flow.y,flow.x);
    let up=select(-face,face,face.y>=0.);
    let grade=max(dot(up.xz,flow),0.)/max(up.y,.05);
    let rapid=smoothstep(.012,.14,grade);
    let chute=smoothstep(.16,.42,grade)*smoothstep(.22,.85,speed);
    let stair=vale && abs(p.z+642.)<220.;
    if stair && p.x>=-448. && p.x<=-432.{
        return cascade(p,d,depth,foot,light,warm);
    }
    // Crossfade two short backtraces in orthogonal world projections weighted by
    // (flow.x^2, flow.y^2): zero spatial shear across bends and zero seam jumps.
    let phase=fract(scene.eye.w*.25);
    let dt0=4.*phase-2.;
    let dt1=4.*fract(phase+.5)-2.;
    let blend=smoothstep(0.,.5,abs(phase-.5));
    let wx=flow.x*flow.x;
    let wz=flow.y*flow.y;
    let p0=p.xz-velocity*dt0;
    let p1=p.xz-velocity*dt1;
    let detail=(1.-smoothstep(55.,260.,dist))*(1.-smoothstep(.06,.24,foot));
    let resolved=1.-smoothstep(.24,.88,foot);
    var lanes=.5;
    var curl=0.;
    var grain=0.;
    if speed>.005{
        var l0=0.;var c0=0.;var g0=0.;
        var l1=0.;var c1=0.;var g1=0.;
        if wx>.02{
            let lx0=noise(p0*vec2f(.22,.82));
            let lx1=noise(p1*vec2f(.22,.82));
            l0+=wx*lx0;l1+=wx*lx1;
            c0+=wx*sin(2.6*p0.x+4.8*lx0+.85*sin(p0.y));
            c1+=wx*sin(2.6*p1.x+4.8*lx1+.85*sin(p1.y));
            if detail>0.{
                g0+=wx*(noise(p0*vec2f(1.2,2.6))-.5);
                g1+=wx*(noise(p1*vec2f(1.2,2.6))-.5);
            }
        }
        if wz>.02{
            let q0=vec2f(-p0.y,p0.x);
            let q1=vec2f(-p1.y,p1.x);
            let lz0=noise(q0*vec2f(.22,.82));
            let lz1=noise(q1*vec2f(.22,.82));
            l0+=wz*lz0;l1+=wz*lz1;
            c0+=wz*sin(2.6*q0.x+4.8*lz0+.85*sin(q0.y));
            c1+=wz*sin(2.6*q1.x+4.8*lz1+.85*sin(q1.y));
            if detail>0.{
                g0+=wz*(noise(q0*vec2f(1.2,2.6))-.5);
                g1+=wz*(noise(q1*vec2f(1.2,2.6))-.5);
            }
        }
        lanes=mix(l0,l1,blend);
        curl=mix(c0,c1,blend);
        grain=mix(g0,g1,blend);
    }
    let motion=resolved*smoothstep(.01,.26,speed);
    curl*=motion;
    lanes=mix(.5,lanes,motion);
    // Standing chevron riffles amplify over fast shallow gravel bars and steep risers.
    let shoal=1.-smoothstep(.45,2.4,depth);
    let riffle=motion*(rapid+shoal*smoothstep(.28,.95,speed)*.55);
    var ripple=flow*((.042+.058*riffle)*curl+(.052+.045*riffle)*grain*detail)+bank*(.095*(lanes-.5));
    // Still storage shelves and Mirror Lakes keep delicate wind cat's-paws instead of frozen glass.
    let slack=(1.-smoothstep(.01,.22,speed))*resolved;
    if slack>.01{
        let drift=gust(p);
        let catspaw=.35+.65*smoothstep(.25,.78,noise((p.xz-travel()*.4)*vec2f(.013,.021)));
        let breeze=vec2f(noise(drift*vec2f(.38,.19))-.5,noise(drift*vec2f(.18,.41)+4.)-.5);
        ripple+=breeze*(slack*catspaw*(.032+.004*length(wind()))*(1.+1.2*rain(p.xz)));
    }
    let wake=birdWake(p,dist);
    ripple+=wake.xy;
    let n=normalize(up+vec3f(ripple.x,0.,ripple.y));
    var ray=reflect(d,n);
    ray=normalize(vec3f(ray.x,abs(ray.y)+.02,ray.z));
    // Region-aware geological water chemistry & sediment load (zero extra uniforms).
    let glacialFlow=select(0.,1.-smoothstep(-15100.,-14400.,p.z),vale && scene.glacier.w>0.);
    let gorgeFlow=select(0.,(1.-smoothstep(65.,115.,abs(p.x-1442.)))*smoothstep(-540.,-440.,p.z)*(1.-smoothstep(860.,960.,p.z)),vale);
    let deltaFlow=select(0.,smoothstep(1820.,2280.,p.x)*smoothstep(-2200.,-1750.,p.z),vale);
    let tarnFlow=select(0.,(1.-smoothstep(-3100.,-2650.,p.z))*(1.-glacialFlow),vale);
    var shallowBed=mix(vec3f(.30,.43,.33),vec3f(.42,.56,.44),lanes);
    var deepTint=vec3f(.022,.19,.24);
    var turbidity=.18+.22*scene.seasons.x+.16*smoothstep(.5,1.4,speed);
    if glacialFlow>.01{
        shallowBed=mix(shallowBed,vec3f(.34,.74,.76),glacialFlow);
        deepTint=mix(deepTint,vec3f(.11,.44,.51),glacialFlow);
        turbidity=mix(turbidity,.82,glacialFlow);
    }
    if gorgeFlow>.01{
        shallowBed=mix(shallowBed,vec3f(.40,.45,.28),gorgeFlow);
        deepTint=mix(deepTint,vec3f(.026,.17,.14),gorgeFlow);
        turbidity=mix(turbidity,.46,gorgeFlow);
    }
    if deltaFlow>.01{
        shallowBed=mix(shallowBed,vec3f(.47,.48,.36),deltaFlow);
        deepTint=mix(deepTint,vec3f(.038,.22,.25),deltaFlow);
        turbidity=mix(turbidity,.52,deltaFlow);
    }
    if tarnFlow>.01{
        shallowBed=mix(shallowBed,vec3f(.34,.55,.52),tarnFlow);
        deepTint=mix(deepTint,vec3f(.016,.15,.24),tarnFlow);
        turbidity=mix(turbidity,.08,tarnFlow);
    }
    // Beer-Lambert optical path depth: steep downward flight sees cobbles & caustics;
    // grazing flight turns into deep channel colour and crisp sky reflection.
    let k=dark();
    let optDepth=depth/max(abs(d.y),.18);
    let absorb=exp(-optDepth*vec3f(.90,.40,.32)*(1.+1.3*turbidity));
    var bedCol=shallowBed;
    if detail>0. && shoal>.02{
        let cobble=noise(p.xz*1.65+vec2f(lanes*2.2,-lanes*1.7));
        bedCol*=mix(1.,.74+.52*cobble,detail*shoal*(1.-.65*turbidity));
        // Sunlit shallow caustic shimmer over clear gravel bars.
        let caust=pow(clamp(1.-abs(curl+.55*grain),0.,1.),3.)*smoothstep(.45,.88,lanes+.3*grain);
        bedCol+=warm*(.42*caust*detail*shoal*light*(1.-k)*(1.-.8*turbidity));
    }
    let scatterCol=mix(deepTint,shallowBed,.22+.35*turbidity);
    let body=freshwater(mix(scatterCol,bedCol,absorb),shoal)*(.90+.15*lanes+.04*curl);
    let cosV=clamp(-dot(d,n),0.,1.);
    let fresnel=.02+.95*pow(1.-cosV,5.);
    // Flow-connected foam: shallow riffle lace, bubble trains, rapid combs and steep chutes.
    let wet=smoothstep(.18,.82,depth)*smoothstep(.08,.40,speed);
    let bubbles=smoothstep(.64,.88,lanes+.28*grain*detail);
    var spume=.58*rapid*smoothstep(.40,.76,lanes)*smoothstep(.48,.94,curl+.50*grain*detail);
    spume=wet*resolved*min(1.,spume+(.08+.34*shoal*smoothstep(.35,1.1,speed)+.34*rapid)*bubbles);
    // Steep chutes (Mirror Lake risers, glacial icefall, steep rapids) aerate into whitewater curtains.
    if chute>.01{
        let veil=smoothstep(.26,.78,.55*lanes+.30*(.5+.5*curl)+.25*chute);
        spume=max(spume,chute*resolved*(.35+.65*veil));
    }
    var churn=0.;
    var aerate=0.;
    // Plunge-pool radial surge boil and luminous turquoise upwelling below the Stair falls.
    if stair && p.x> -463. && p.x< -356.{
        let runout=p.x+432.;
        let boils=fractal(vec2f(.073*p.x-.42*scene.eye.w,.12*p.z)+.43*lanes);
        let lace=tame(noise(p0*vec2f(.56,1.3)+boils*4.),foot*1.3);
        let pulse=smoothstep(.24,.78,.58*boils+.42*lace);
        let rim=smoothstep(-31.,-16.,runout)*.70;
        let wash=1.-smoothstep(3.,22.+52.*boils,runout);
        churn=select(rim,wash,runout>=0.);
        let shade=smoothstep(.1,5.5,depth);
        spume=max(spume,churn*(.28+.72*pulse)*(.30+.70*shade));
        aerate=select(0.,wash*(1.-.45*spume)*shade,runout>=0.);
    }
    spume=clamp(spume*(1.+.34*scene.seasons.x-.31*scene.seasons.w)+wake.z*.65,0.,1.);
    var skyColor=waterSky(p,ray);
    if gorgeFlow>.01{
        let wallTint=mix(vec3f(.46,.24,.15),rust(),.5)*(1.-smoothstep(.08,.38,ray.y))*(1.-k);
        skyColor=mix(skyColor,wallTint,.32*gorgeFlow*(.45+.55*light));
    }
    // Only the selected slack shelf lies on the reflected plane. Reject
    // sloping triangles at its margins even when they cross that height.
    let plane=scene.plane;
    if plane.x>0. && p.z>=plane.y && p.z<=plane.z && abs(p.y-plane.x)<.002
        && speed==0. && up.y>.99999{
        skyColor=shore(screen(project(p,d*dist))+ripple*vec2f(.45,.78),skyColor,k);
    }
    let aeratedBody=mix(body,vec3f(.16,.58,.60),clamp(aerate*.65+chute*.35,0.,.78));
    let foamCol=mix(vec3f(.80,.88,.89),vec3f(.95,.98,.99),clamp(churn+chute,0.,1.));
    let litBody=mix(aeratedBody,foamCol,spume)*(.58+.46*light);
    let cover=max(churn,spume);
    let twinkle=.45+1.2*tame(smoothstep(.42,.82,lanes+.35*grain),foot*4.);
    let slopeN=-n.xz/max(n.y,.05);
    let glare=sunGlint(d,slopeN,clamp(.18+.48*riffle+.35*rain(p.xz),.08,1.2),foot,light,k,fresnel,twinkle)
        *(1.-.85*cover);
    let moonlit=mix(mix(aeratedBody*.18,skyColor,.36+.58*fresnel),vec3f(.32,.44,.52),spume);
    let surface=mix(mix(litBody,skyColor,fresnel*(1.-.86*cover)),moonlit,k)+glare;
    if lagoon>0.{return mix(surface,stillWater(p,d,dist,light,foot),lagoon);}
    return surface;
}
// tone is the habitat's middle bed and datum its water level. ledge (the Vale's worn
// tributary only) cuts the softer thin beds back into shade under each harder course.
fn sandstone(p:vec3f,n:vec3f,dist:f32,tone:vec3f,datum:f32,ledge:f32)->vec3f{
    let warp=fractal(p.xz*.008);
    let rock=p*.057+vec3f(warp,warp*2.,0.);
    let stone=dot(n*n,vec3f(fractal(rock.yz),fractal(rock.xz),fractal(rock.xy)));
    let h=bedding(p,warp)+5.*stone;
    // Each detail scale fades in world distance before it reaches pixel size.
    let near=1.-smoothstep(25.,110.,dist);
    let mid=1.-smoothstep(140.,460.,dist);
    let steep=1.-smoothstep(.38,.8,n.y);
    var c=beds(h,tone);
    c*=1.+mid*(.14*(noise(vec2f(h*.85,5.))-.5)+near*.16*(noise(vec2f(h*4.3,7.))-.5));
    if ledge>0.{
        let soft=abs(noise(vec2f(h*.31,9.))-.42);
        c*=1.-ledge*steep*mid*(.36*(1.-smoothstep(.02,.15,soft))-.1*smoothstep(.2,.34,soft));
    }
    // Diagonal joints: the mid-level contour of a noise stretched along the
    // dip. The line widens as it fades, so it never thins to a sparkle.
    let s=p.z+.4*p.x;
    let joint=abs(noise(vec2f((.6*s+p.y)*.8+3.*stone,(s-.6*p.y)*.11))-.5);
    c*=1.-.42*steep*near*(1.-smoothstep(0.,.02+.0011*dist,joint));
    // Blown sand and talus settle on ledges and the rim.
    let sand=mix(vec3f(.74,.50,.31),vec3f(.83,.66,.46),fractal(p.xz*.021));
    c=mix(c,sand,.8*smoothstep(.7,.96,n.y+.3*(stone-.5)));
    // Desert varnish hangs below seeps in a few broad blue-black curtains,
    // wide enough that they never cross the beds as a plaid.
    let streak=noise(vec2f(s*.13+4.*warp,p.y*.02))*noise(vec2f(s*.03,p.y*.02));
    let varnish=steep*smoothstep(.26,.6,streak)*(1.-.6*smoothstep(250.,800.,dist));
    c=mix(c,c*vec3f(.36,.30,.33),.55*varnish);
    // High-water mark: rock stays dark and wet just above the datum, with
    // a thin broken line of moss where the damp band dries out.
    let mark=p.y-datum-1.6*stone;
    let moss=smoothstep(.6,2.,mark)*(1.-smoothstep(2.4,5.5,mark))*smoothstep(.3,.62,noise(p.xz*.23+p.y*.4));
    c=mix(c*(.58+.42*smoothstep(.3,3.4,mark)),vec3f(.20,.27,.13),.38*moss);
    return c*(.78+.36*stone+.1*near*(noise(p.xz*6.+p.y*5.)-.5));
}
// Sea stacks: bare columnar basalt, guano run down from the roosts, tussock on the crowns.
fn basalt(p:vec3f,n:vec3f,dist:f32)->vec3f{
    let warp=fractal(p.xz*.008);
    let rock=p*.057+vec3f(warp,warp*2.,0.);
    let stone=dot(n*n,vec3f(fractal(rock.yz),fractal(rock.xz),fractal(rock.xy)));
    let steep=1.-smoothstep(.38,.8,n.y);
    let near=1.-smoothstep(60.,320.,dist);
    // Columns are noise in plan only, so each one runs the full height of a face.
    let s=vec2f(p.x+.6*p.z,p.z-.6*p.x);
    let joint=noise(s*.55+3.*warp);
    var c=mix(vec3f(.045,.05,.06),vec3f(.16,.16,.17),stone)*(1.+.5*steep*near*(joint-.5));
    c*=.86+.2*noise(vec2f(p.y*.22+4.*warp,2.));
    let roost=smoothstep(.5,.78,noise(p.xz*.03+5.))*smoothstep(6.,20.,p.y);
    let run=noise(vec2f(s.x*.4,p.y*.03));
    c=mix(c,vec3f(.80,.78,.70),.7*roost*smoothstep(.35,.7,run+.4*(stone-.5))*(.35+.65*steep));
    let crown=smoothstep(.72,.93,n.y+.3*(stone-.5))*smoothstep(9.,22.,p.y+8.*stone);
    let green=scene.flora.rgb;
    let tussock=mix(green*.55,mix(green,vec3f(.62,.56,.28),.5),fractal(p.xz*.19))*(.9+.14*gust_wave(p));
    c=mix(c,tussock,crown);
    // The splash zone stays wet and dark; the passing swell washes a broken line of spume.
    c*=.4+.6*smoothstep(1.5,7.,p.y-2.*stone);
    let surge=p.y-seas(p.xz,0.).z;
    return mix(c,vec3f(.62,.68,.70),.8*(1.-smoothstep(.2,1.6,surge))*smoothstep(.3,.6,noise(p.xz*.8+surge)));
}
// Vale gneiss: reuse the stone and fine grain already projected on all three faces.
// Opposite ends of one exposure field leave plain rock between beds and fractures.
fn ravine(p:vec3f,base:vec3f,px:f32,stone:f32,lichen:f32)->vec3f{
    let a=dot(p,vec3f(.8,0.,.6));
    let b=dot(p,vec3f(-.6,0.,.8));
    let exposure=noise(vec2f(a+.52*p.y,b-.81*p.y)*.038)+.62*(stone-.5);
    let bedsVisible=smoothstep(.39,.71,exposure);
    if bedsVisible>0.{
        // Vary along the strike as well as across it so individual beds pinch out.
        let h=p.y+.09*b+1.8*(stone-.5)+.23*(lichen-1.);
        let bed=tame(noise(vec2f(.051*a,.34*h)),px*.34);
        let pale=smoothstep(.55,.76,bed);
        let slate=1.-smoothstep(.24,.44,bed);
        return base*(1.+bedsVisible*(vec3f(.19,.16,.12)*pale-vec3f(.15,.14,.11)*slate));
    }
    if exposure<.32 && px<.48{
        // Short oblique breaks taper out in the surrounding unbroken stone.
        let q=vec2f(.13*b+.054*p.y,.082*p.y-.036*a);
        let split=abs(noise(q+.35*stone)-.5+.025*(lichen-1.));
        let joint=(1.-smoothstep(.09,.32,exposure))*(1.-smoothstep(.10,.48,px));
        return base*(1.-.18*joint*(1.-smoothstep(0.,.022+.12*px,split)));
    }
    return base;
}
// Vale tributary: the canyon's own stone in iron red and buff. Past a couple of
// kilometres the beds are subpixel and settle to the wall's mean and its sanded treads.
fn redwall(p:vec3f,n:vec3f,dist:f32)->vec3f{
    let far=smoothstep(1500.,4200.,dist);
    let mean=mix(vec3f(.60,.34,.22),vec3f(.78,.58,.38),smoothstep(.7,.96,n.y));
    if far>=1.{return mean;}
    return mix(sandstone(p,n,dist,rust(),gorgeStage(p.z),1.),mean,far);
}
// Only the exposed tongue. The fork's rock keel, talus and the lake
// below the icefall keep their own ground. No mesh or LOD coordinates.
fn glacier(base:vec3f,p:vec3f,n:vec3f,px:f32)->vec3f{
    let g=scene.glacier;
    let t=g.y-p.z;
    if g.w<=0. || t<850. || t>5050. || p.y<245. || abs(p.x-g.x)>1900.{return base;}
    let s=137.*sin(t*.0021+g.z)+37.*sin(t*.0053-g.z);
    let axis=s*smoothstep(0.,940.,t)-.17*t;
    let x=(p.x-g.x-axis)/g.w;
    let w=abs(x);
    if w>740.{return base;}
    let split=smoothstep(1830.,2390.,t)*(1.-smoothstep(3260.,3900.,t));
    let keel=max(0.,split-w/103.);
    let edge=noise(vec2f(x*.007,t*.004))-.5;
    let reach=smoothstep(850.,1350.,t)*(1.-smoothstep(4560.,5050.,t));
    let margin=min(719.,150.+610.*smoothstep(0.,1300.,t));
    let tongue=reach*(1.-smoothstep(margin-93.,margin,w+39.*edge))*smoothstep(245.,275.,p.y);
    let mantle=tongue*(1.-smoothstep(.03,.27,keel));
    if mantle<=0.{return base;}
    // Lateral debris rides raised seams; the medial streak trails the
    // rock keel downstream where the two halves of the flow reunite.
    let ribbon=441.+26.*sin(t*.003+g.z)+22.*edge;
    let lateral=min(abs(w-ribbon),abs(w-659.)*.68);
    let medial=abs(x+31.*edge)+130.*smoothstep(2100.,2380.,t);
    let rubble=1.-smoothstep(12.,54.,min(lateral,medial*1.6)+12.*edge);
    let grit=tame(noise(p.xz*.21+p.y*.17),px*.28);
    let till=mix(vec3f(.058,.068,.090),vec3f(.40,.34,.30),grit);
    // Translucent glacier blue on cut faces, ogives bowing downstream across the
    // tongue, deep transverse crevasse shadows, and bleached firn on flat shoulders.
    let h=p.y-.112*t+6.*edge+.00015*x*x;
    let layer=tame(noise(vec2f(.017*x,.29*h)),px*.31);
    let ogiveArch=t-.00052*x*x+48.*edge;
    let ogive=.5+.5*sin(ogiveArch*.028+g.z);
    // Fractures open in discontinuous trains across the flow. They
    // splay apart on the outer bend, then heal in the compression zone.
    let fracture=noise(vec2f(x*.008,ogiveArch*.024));
    let crevWave=abs(sin(ogiveArch*.085+3.1*fracture+1.4*layer));
    let crevasse=(1.-smoothstep(.04,.20+.012*px,crevWave))*smoothstep(.29,.76,fracture)*(1.-smoothstep(1.5,6.,px));
    let steep=1.-smoothstep(.44,.92,n.y);
    let crust=smoothstep(.58,.97,n.y+.18*edge+.12*(layer-.5)-.22*crevasse);
    var blue=mix(vec3f(.020,.26,.54),vec3f(.16,.74,.88),clamp(layer*.7+.45*steep,0.,1.));
    blue=mix(blue,vec3f(.012,.11,.30),crevasse*(.55+.35*steep));
    let firn=mix(vec3f(.66,.84,.93),vec3f(.86,.93,.97),ogive*.55+.45*layer)+.12*edge;
    blue=mix(blue,firn,crust);
    // Spring/summer surface melt polishes the lower ablation tongue darker blue.
    let wetIce=(scene.seasons.x+.7*scene.seasons.y)*(1.-smoothstep(1550.,2550.,t))*(1.-crust*.7);
    blue=mix(blue,blue*vec3f(.62,.84,.96),wetIce*.42);
    if px<.22{
        let fold=noise(vec2f(x*.47,t*.16)+.18*p.y);
        let line=abs(noise(vec2f(.25*x+.17*t,1.4*h)+.21*fold)-.5);
        let seam=(1.-smoothstep(.012,.052,line))*(1.-smoothstep(.04,.22,px));
        blue*=1.+.16*(fold-.5)-.34*seam;
    }
    return mix(base,mix(blue,till,rubble),mantle);
}
fn ground(p:vec3f,n:vec3f,dist:f32,foot:f32)->vec3f{
    let desert=labyrinthWeight(p.xz);
    if desert>=1.{return sandstone(p,n,dist,vec3f(.78,.32,.155),0.,1.);}
    var base=substrate(p,n,dist,foot);
    if desert>0.{base=mix(base,sandstone(p,n,dist,vec3f(.78,.32,.155),0.,1.),desert);}
    let island=islandWeight(p.xz);
    if island>0.{
        let cover=noise(p.xz*.014+.17*noise(p.xz*.056));
        let beach=vec3f(.89,.78,.54)*(.82+.23*cover);
        let rim=mix(vec3f(.137,.123,.145),vec3f(.326,.302,.268),cover);
        let jungle=mix(vec3f(.035,.177,.132),vec3f(.29,.51,.178),cover);
        let flank=mix(rim,jungle,smoothstep(.49,.88,n.y+.22*(cover-.5)));
        let green=mix(beach,flank,smoothstep(1.,7.,p.y+2.*cover));
        base=mix(base,green,island);
    }
    let region=climate(p.xz);
    if scene.vision.y>0.{
        let wet=region.y;
        let soil=noise(p.xz*.004)+.33*noise(p.xz*.017);
        // Share metre-scale grain between the back of a ledge and its
        // face. Fade whole octaves by the projected footprint in a dive.
        let stoneUV=vec2f(dot(p,vec3f(.74,.11,.65)),dot(p,vec3f(-.46,.71,.48)));
        let grainScale=smoothstep(.56,.93,n.y);
        let field=smoothstep(.25,.87,wet+.29*(soil-.7));
        let warmth=region.z;
        let prairie=mix(vec3f(.67,.39,.16),vec3f(.30,.30,.16),soil*.68);
        let moss=mix(vec3f(.048,.166,.155),vec3f(.28,.49,.16),soil*.73);
        let turf=mix(prairie,moss,field);
        let grain=bedding(p,soil);
        // Different beds erode at different rates. Broken, inclined ledges
        // carry a narrow shadow, not a sine painted over every mountain.
        let tilt=.37*p.x-.24*p.z;
        let stratum=grain+.23*tilt+13.*fractal(vec2f(tilt,p.y)*.009);
        let ledge=noise(vec2f(.0081*p.x-.0162*p.z,.036*stratum));
        let strata=.82+.26*ledge-.10*(1.-smoothstep(.01,.085,abs(ledge-.48)));
        let iron=mix(vec3f(.64,.32,.165),vec3f(.235,.26,.32),field);
        let limestone=mix(vec3f(.76,.565,.352),vec3f(.49,.472,.425),field);
        let slate=mix(iron,limestone,region.x)*strata;
        let flat=smoothstep(.54,.92,n.y+.16*(soil-.7));
        let bare=smoothstep(240.+290.*warmth,540.+430.*warmth,p.y);
        let rock=mix(slate,pasture(turf,snowHeight(p,n)),flat*(1.-bare));
        let sand=mix(vec3f(.69,.55,.33),vec3f(.31,.32,.35),1.-warmth);
        let groundColor=mix(sand,rock,smoothstep(1.,7.,p.y+2.*soil));
        let ice=smoothstep(232.,350.,snowHeight(p,n)+84.*(soil-.7))*smoothstep(.46,.91,n.y);
        var local=mix(groundColor,vec3f(.79,.87,.94),ice);
        if scene.flora.w==5.{
            let granite=mix(vec3f(.20,.215,.30),vec3f(.46,.51,.53),soil*.7);
            let clay=mix(vec3f(.52,.165,.086),vec3f(.82,.49,.21),soil*.65);
            let rockFace=mix(granite,clay,smoothstep(.18,.78,warmth+.2*region.x-.53*wet));
            let fault=vec2f(.026*p.x+.034*p.z-.0083*p.y,.011*stratum-.004*p.x);
            let shard=fractal(fault+.35*ledge+.22*soil+.51*noise(stoneUV*.042));
            let cut=smoothstep(.24,.74,shard+.36*(ledge-.5));
            let talus=mix(rockFace*vec3f(.69,.77,.88),rockFace*vec3f(1.17,1.13,1.08),cut);
            let highland=mix(talus*strata,pasture(turf,snowHeight(p,n)),flat*(1.-bare));
            let coast=mix(vec3f(.31,.36,.385),vec3f(.92,.79,.56),warmth);
            let mantle=mix(coast,highland,smoothstep(1.,6.,p.y+soil));
            local=mix(mantle,vec3f(.77,.87,.965),ice);
        }
        let weight=select(mix(.14,.68,smoothstep(60.,2700.,dist)),mix(.42,.77,smoothstep(100.,2100.,dist)),scene.flora.w==5.);
        base=mix(base,local,(1.-island)*mix(weight,.84,region.w));
        if dist<210. && foot<.7{
            let detail=(1.-smoothstep(115.,210.,dist))*(1.-smoothstep(.24,.7,foot));
            let scree=terrainNoise(stoneUV*.66+.63*soil,foot*.66);
            let fracture=abs(noise(vec2f(stoneUV.x*.83,stoneUV.y*1.65)+scree)-.43);
            let joint=1.-smoothstep(.012,.068+.09*foot,fracture);
            let moss=terrainNoise(p.xz*.73+.34*soil,foot*.73);
            let cover=mix(.63*(scree-.5)-.29*joint,.52*(moss-.5),grainScale);
            base*=1.+detail*cover;
        }
    }
    if scene.vision.y>0.{return glacier(base,p,n,max(foot,dist*.0008));}
    return base;
}
fn substrate(p:vec3f,n:vec3f,dist:f32,foot:f32)->vec3f{
    if canyon(){return sandstone(p,n,dist,scene.flora.rgb,0.,0.);}
    if ocean(){return basalt(p,n,dist);}
    // Retire subpixel needles and crust, not the light on the actual slope.
    let h=snowHeight(p,n);
    var massif=vec3f(0.);
    if scene.vision.y>0. && dist>2500.{
        // One kilometre-scale field parts the far pasture into light and
        // deep country, and drifts the snowfields along the same masses.
        let field=noise(p.xz*.00073);
        let turf=mix(vec3f(.20,.24,.30),pasture(scene.flora.rgb,h)*(.56+.36*field),smoothstep(.56,.95,n.y));
        let stone=mix(turf,vec3f(.33,.31,.32),smoothstep(160.,310.,p.y));
        // Broad snowfields break up repeated white bands without subpixel detail.
        let drift=95.*(field-.5);
        let cap=smoothstep(235.,357.,h+drift)*smoothstep(.57,.94,n.y);
        massif=mix(stone,vec3f(.67,.75,.86),cap);
        if dist>=4600.{return massif;}
    }
    // Warp contours to form ledges, then project detail along three axes.
    var pixel=0.;
    if economy(){pixel=max(foot,.0008*dist)*smoothstep(100.,240.,dist);}
    let warp=fractal(p.xz*.008);
    let rock=p*.057+vec3f(warp,warp*2.,0.);
    let cells=pixel*.057;
    let stone=dot(n*n,vec3f(terrainNoise(rock.yz,cells),terrainNoise(rock.xz,cells),terrainNoise(rock.xy,cells)));
    let seams=warp-.5;
    var lichen=1.;
    if foot*.31<.6{
        lichen=2.*tame(dot(n*n,vec3f(noise(p.yz*.24),noise(p.xz*.3),noise(p.xy*.31))),foot*.31);
    }
    let fertile=smoothstep(.53,.98,n.y+.34*(stone-.5))*(1.-smoothstep(170.,320.,mix(p.y,h,scene.vision.y*.66)));
    // On bare walls meadow only affects snow. Its maximum lift is 74 m.
    let snowBase=h+32.*stone-138.*(1.-n.y);
    var meadow=0.;
    if fertile>0. || snowBase>237.{meadow=fractal(p.xz*.021);}
    // Habitat masses from fields already in hand: damp, low, lee hollows (where the
    // groves also stand) grow deep; high exposed shoulders cure pale.
    let damp=smoothstep(.5,.95,warp+.35*n.y-.0016*p.y+.2*dot(n.xz,vec2f(-.42,.91)));
    let grass=pasture(mix(scene.flora.xyz,vec3f(.85,.68,.29),smoothstep(.21,.8,meadow))
        *mix(vec3f(1.14,1.05,.80),vec3f(.66,.84,.70),damp),h);
    let scree=mix(vec3f(.16,.18,.24),vec3f(.68,.6,.5),stone+.13*seams);
    var c=mix(scree,grass,fertile);
    // Folds follow a common dipped bedding plane, cut by steep cooling
    // joints. Read broad layers on the skyline, finer ledges in a flyby.
    if scene.vision.y>0. && fertile<1.{
        let wall=(1.-smoothstep(.53,.91,n.y))*(1.-fertile);
        let px=max(foot,.0008*dist);
        if wall>.004{
            let across=dot(p.xz,vec2f(.83,.56));
            let bed=p.y+.14*p.x-.19*p.z+12.*seams+18.*(noise(p.xz*.011)-.5);
            let fold=noise(vec2f(across*.012,bed*.032));
            let joint=noise(vec2f(.044*across+.009*p.y,.014*bed)+.39*seams);
            let vein=abs(fold-.48+.1*seams);
            let quartz=1.-smoothstep(.02,.09+.016*px,vein);
            let cleft=1.-smoothstep(.0,.10+.019*px,abs(joint-.5));
            let slate=mix(vec3f(.267,.275,.307),vec3f(.50,.435,.376),smoothstep(.18,.84,fold));
            let face=slate*(.82+.35*stone)+vec3f(.13,.122,.097)*quartz-.088*cleft;
            c=mix(c,face,wall*.62);
            if px<1.8{c=mix(c,ravine(p,c,px,stone,lichen),wall*(1.-smoothstep(.8,1.8,px)));}
        }
    }
    // Continue the actual pine groves as a mottled canopy beyond the
    // mesh radius, fading in a coloured understory beneath nearby trees.
    let understory=dist<64. && fertile>.01 && p.y>3.;
    var pine=0.;
    var cover=0.;
    var wave=0.;
    if understory || (fertile>0. && p.y>5. && p.y<245.){
        var grove=cos(p.x*.032+sin(p.z*.07));
        if scene.vision.y>0.{grove=2.1*(warp-.52)+.45*(meadow-.5);}
        pine=terrainNoise(p.xz*.17,pixel*.17);
        cover=smoothstep(-.42,.78,grove+.6*(pine-.5))*smoothstep(5.,16.,p.y)
            *(1.-smoothstep(188.,245.,p.y))*smoothstep(50.,77.,length(p.xz));
        wave=gust_wave(p);
        let needles=mix(vec3f(.055,.15,.15),vec3f(.32,.46,.27),pine)*(.9+.18*wave);
        c=mix(c,needles,cover*fertile*(.38+.48*smoothstep(280.,420.,dist)));
    }
    if understory{
        let moist=.49+.22*cos(p.x*.17+sin(p.z*.083))-.22*length(n.xz)/max(n.y,.1)-.0007*p.y;
        var turf=smoothstep(.24,.64,moist+.53*(pine-.5))*(1.-.76*cover);
        let mottle=noise(p.xz*1.7+vec2f(pine,stone)*3.);
        let moss=select(select(vec3f(.39,.43,.21),vec3f(.29,.49,.32),scene.flora.w==0.),vec3f(.47,.36,.29),scene.flora.w==1.);
        let duff=mix(vec3f(.235,.173,.126),vec3f(.48,.335,.206),mottle)*(.83+.31*pine);
        // Moss accumulates on the cool side of a slope. In the Vale don't
        // strip off the moss where the existing grove field is strongest.
        var growth=pasture(moss,h);
        if scene.vision.y>0.{
            let lee=dot(n.xz,vec2f(-.417,.909));
            let shelter=smoothstep(.13,.70,cover+.55*lee+.31*(lichen-1.)+.29*(moist-.3));
            turf=mix(turf,.79+.32*(pine-.5),shelter);
            let cushion=mix(vec3f(.105,.235,.158),vec3f(.46,.56,.20),
                smoothstep(.23,.83,.59*mottle+.41*pine+.14*(lichen-1.)));
            growth=mix(growth,cushion,shelter*(1.-.78*scene.seasons.w));
        }
        let nap=mix(growth*.74,mix(growth,grass,.32),smoothstep(.18,.8,mottle+.24*pine));
        var bed=mix(duff,nap*(1.+.064*wave),smoothstep(.22,.83,turf+.55*(mottle-.5)));
        // A broken contour through the clods, with pale grit on their shoulders.
        // Retire each scale by projected footprint, especially at grazing angles.
        if dist<14. && foot<.06{
            let uv=vec2f(p.x+.47*p.z,p.z-.47*p.x);
            let clod=noise(uv*vec2f(5.,9.)+mottle*2.);
            let detail=(1.-smoothstep(6.,14.,dist))*(1.-smoothstep(.012,.06,foot));
            let seam=smoothstep(.54,.8,clod)*smoothstep(.26,.65,mottle);
            bed*=1.+detail*(.28*(clod-.5)-.26*seam)*(1.-.45*turf);
            if foot<.012{
                let grit=noise(uv*67.+clod);
                let fleck=smoothstep(.73,.96,grit)*smoothstep(.42,.73,clod);
                // Millimetre litter in the gaps between shoots, fading
                // before its footprint can flicker in a moving glance.
                let chaff=noise(vec2f(uv.x*133.+uv.y*89.,uv.y*42.)+grit);
                let close=1.-smoothstep(.001,.006,foot);
                bed*=1.+close*(.44*(chaff-.5)+.15*(grit-.5));
                bed+=detail*(1.-smoothstep(.003,.012,foot))*(vec3f(.115,.11,.07)*fleck+bed*.30*(grit-.5));
            }
        }
        c=mix(c,bed,fertile*smoothstep(3.,5.,p.y)*(1.-smoothstep(35.,64.,dist)));
    }
    let shore=p.y+.15*sin(dot(gust(p),vec2f(.6,.43)));
    // Sand accumulates on gentle beaches, not as a bright line all
    // around the deep vertical rock walls of a fjord.
    let dampStone=c*vec3f(.46,.54,.64);
    let beach=mix(dampStone,vec3f(.93,.82,.62),smoothstep(.54,.94,n.y));
    c=mix(beach,c,smoothstep(.35,3.,shore));
    // Exposed coast: rock stays dark above the travelling swell, which washes a broken
    // line of spume along it. Far off the swell retires and the line holds still.
    if scene.vision.y>0. && p.y<12.{
        let sea=fetch(p.xz);
        if sea>0.{
            let surge=p.y-seas(p.xz,foot).z;
            c*=1.-.5*sea*(1.-smoothstep(.4,5.,surge));
            c=mix(c,vec3f(.62,.68,.70),.8*smoothstep(0.,.3,sea)*(1.-smoothstep(.2,1.4,surge))
                *smoothstep(.3,.6,tame(noise(p.xz*.8+surge),foot*.8)));
        }
    }
    var grit=0.;
    if dist<65.{grit=.12*(noise(p.xz*6.)-.5)*(1.-smoothstep(10.,65.,dist));}
    c*=.76+.32*stone+.09*lichen+grit;
    let snow=snowBase+74.*meadow;
    // Wind scours steep faces down to bedrock. On sheltered ledges
    // a fine wind-aligned crust breaks up the near snow surface.
    let snowline=smoothstep(300.,352.,snow);
    let coverSnow=smoothstep(.46,.90,n.y+.38*(stone-.5)+.18*seams);
    var powder=vec3f(.69,.77,.90)+.12*stone;
    if dist<70. && snowline>0.{
        let dir=wind_dir();
        let uv=vec2f(dot(p.xz,dir),dot(p.xz,vec2f(-dir.y,dir.x)));
        let drift=noise(uv*vec2f(1.3,8.)+stone*6.);
        var detail=.15*(drift-.5);
        if dist<9.{
            let crust=tame(noise(p.xz*48.),foot*48.);
            detail+=.24*(crust-.5)*(1.-smoothstep(2.,9.,dist));
        }
        powder*=1.+detail*(1.-smoothstep(16.,70.,dist));
    }
    let thaw=scene.seasons.x*smoothstep(263.,312.,snow)*(1.-snowline)*coverSnow;
    // Below the line a thin frost greys the ground through before the pack
    // closes over it. The spring thaw keeps that margin wet and dark instead.
    let frost=.3*smoothstep(250.,318.,snow)*(1.-scene.seasons.x);
    c=mix(c*(1.-.23*thaw),powder,coverSnow*mix(frost,1.,snowline));
    return mix(c,massif,scene.vision.y*smoothstep(2500.,4600.,dist));
}
fn cedarBark(uv:vec2f,px:vec2f)->vec3f{
    // Stagger old branch scars. Bend the surrounding fibres around each
    // eye; the warp reaches zero before crossing the cell boundary.
    let cell=uv*vec2f(.64,.52);
    let seed=hash(floor(cell));
    let shift=vec2f(seed,fract(seed*17.))*.46+.27;
    let eye=(fract(cell)-shift)*vec2f(5.,8.);
    let radius=length(eye);
    let scar=smoothstep(.54,.72,seed)*(1.-smoothstep(.62,1.28,radius));
    let knot=scar*(.51*smoothstep(.43,.63,radius)-.43-.26*smoothstep(.75,.89,radius));
    let drift=noise(uv*vec2f(1.8,1.1));
    let grain=vec2f(uv.x+eye.x*scar*.18+drift*.24,uv.y);
    let wide=noise(grain*vec2f(5.3,1.3));
    let foot=max(px.x,px.y*.5);
    let channel=(1.-smoothstep(.16,.38,wide))*(1.-smoothstep(.023,.09,foot));
    var scale=vec3f(.96+.24*(drift-.5)+knot-.32*channel);
    if foot<.041{
        // Short lifting plates on long fissures. Retire the narrowest
        // edges first, especially looking down the length of the arm.
        let plate=noise(grain*vec2f(13.,5.4)+wide);
        let seam=smoothstep(.29,.48,plate)-smoothstep(.48,.67,plate);
        let ridge=noise(grain*vec2f(26.,4.)+plate);
        let fibre=(ridge-.5)*(1.-smoothstep(.004,.019,foot));
        scale+=vec3f(1.,.89,.74)*(.35*(plate-.4)-.14*seam+.34*fibre)
            *(1.-smoothstep(.009,.041,foot));
    }
    let moss=smoothstep(.65,.92,drift+.22*(wide-.5));
    return scale+vec3f(-.14,.19,.08)*moss;
}
fn twistBark(p:vec3f,ring:f32)->vec3f{
    let warp=noise(p.xz*3.7+ring);
    let split=noise(vec2f(dot(p.xz,vec2f(9.1,5.8)),ring*17.+warp*2.));
    let dust=noise(p.xz*42.+ring*16.);
    let lichen=smoothstep(.63,.88,warp+.28*(dust-.5))*(1.-smoothstep(1.,2.5,min(ring,6.-ring)));
    return vec3f(.58+.63*split+.26*dust)+vec3f(.33,.95,.46)*lichen;
}
// Only the leaf grain repeats. Fold inside the cached corner table so even
// a close branch far up the valley costs one fetch per resolved scale.
fn leafGrain(uv:vec2f)->f32{
    let q=abs(fract(uv/2040.)-.5)*2040.-510.;
    return interpolateNoise(q,lookup(q));
}
@fragment fn fragment(s:Sample)->@location(0) vec4f{
    let delta=s.p;
    let p=scene.eye.xyz+delta;
    let d=normalize(delta);
    let dist=length(delta);
    let dx=dpdx(delta);let dy=dpdy(delta);
    let raw=normalize(cross(dx,dy));
    let face=select(raw,-raw,dot(raw,d)>0.);
    // Near ground keeps its cut facets. Far slopes take the smooth normal,
    // where a facet is only a triangle of the coarser mesh.
    var n=select(face,normalize(mix(face,s.tone,.52+.22*(1.-smoothstep(15.,70.,dist))+.38*smoothstep(500.,4200.,dist))),s.mat==1.);
    // Root light belongs to the bed, not to a rotating paper-thin face.
    if s.mat==9.{n=normalize(vec3f(0.,1.,0.)+face*(.48*s.vane.y));}
    let sun=scene.sun.xyz;
    let k=dark();
    // Direct light dips through blue hour while the key swings from sun to
    // moon, so its shadows and glints never visibly change owner.
    let beam=1.-3.4*k*(1.-k);
    let warm=sunTint();
    var c=s.tone;
    // Fine barbs point back from the shaft. Fade them before they become
    // subpixel, using the projected spacing instead of camera distance.
    let across=abs(s.vane.x);
    let along=s.vane.y-.16*across*(1.-.35*s.vane.y);
    let barb=along*46.;
    let footprint=fwidth(barb);
    let vaneFoot=fwidth(s.vane);
    let width=vaneFoot.x;
    if s.mat==0. && across<=1. && width<.25{
        let detail=1.-smoothstep(.18,.55,footprint);
        let stripe=noise(vec2f(barb*1.65,across*1.6))-.5;
        // Barbs zip into ridges that run out and back from the rachis: each
        // casts a hairline of shade on the next, until it is under a pixel.
        let ridge=(smoothstep(.1,.9,abs(fract(barb)-.5)*2.)-.5)*(1.-smoothstep(.12,.4,footprint));
        // The rachis is a horn rod, thick at the quill and hair-fine at the tip.
        let rod=mix(.03,.008,s.vane.y);
        let shaft=1.-smoothstep(.3*rod,rod+width,across);
        // The leading vane is narrow and dense, the trailing one broad and
        // thin; old barbs part into notches toward the worn tip and hem.
        let lead=.5-.5*s.vane.x;
        let fray=smoothstep(.5,1.,across)*smoothstep(.35,1.,s.vane.y)
            *smoothstep(.52,.74,noise(vec2f(barb*.6,s.vane.x*2.+11.)))*detail;
        // Seen edge-on a vane goes pale and matte: light scatters in the nap.
        let nap=pow(1.-abs(dot(face,d)),3.);
        c*=1.+.32*stripe*detail+.15*ridge-.13*across*across-.06*lead*across-.3*fray
            +.3*shaft*(1.-smoothstep(.025,.12,width))+.16*nap;
    }
    if s.mat==3.{c=sky(d);}
    else{
        // Resolve screen-door coverage after derivatives but before shadows
        // and cloud light. Even the densest wisp multiplies density by <= .39.
        let spray=s.mat==8.75 && scene.vision.y>0.;
        if spray{
            let age=s.vane.x;
            let puff=s.vane.y<147.5;
            let life=smoothstep(0.,.14,age)*(1.-smoothstep(.47,1.,age));
            var density=1.-smoothstep(.08,1.,dot(s.tone.xy,s.tone.xy));
            let rank=fract(52.982*fract(dot(floor(s.clip.xy),vec2f(.06711,.00584))+.193*s.vane.y));
            let fade=smoothstep(1.,select(3.,12.,puff),dist);
            if puff{
                if rank>=density*life*fade*.40{discard;}
                let path=gust(p)*.18+vec2f(.12,-.26)*p.y;
                let wisp=noise(path+.7*noise(path*2.6));
                density*=.07+.32*wisp*wisp;
            }
            if rank>=density*life*fade{discard;}
        }
        // Reject buried skin before paying for clouds, shadows or foliage.
        if s.mat==23. && s.vane.x<.5{discard;}
        var sea=0.;
        if s.mat==2.{
            if ocean(){sea=1.;}
            else if scene.vision.y>0.{
                sea=fetch(p.xz);
                // Mesh::grids owns this reach even where the mirror has faded out.
                if scene.flora.w!=5. && sea<1. && p.x>=2010. && p.x<3072. && p.z>= -1536. && p.z< -256.{discard;}
            }
        }
        // Seasonal sprays have an explicit id. Other crowns share 4 with
        // wood: exclude the brown limbs and the olive bark of rain trees.
        let leaf=seasonalLeaf(s.mat) || s.mat==9.875 || (s.mat==4. && c.g-c.r>.056);
        var flush=.5;
        if scene.vision.y>0. && (leaf || s.mat==9.75){
            let px=max(vaneFoot.x,vaneFoot.y);
            if px<.24 && dist<165.{
                let uv=s.vane;
                let clump=leafGrain(uv*vec2f(2.7,1.85));
                let resolved=(1.-smoothstep(.05,.24,px))*(1.-smoothstep(85.,165.,dist));
                flush=mix(.5,clump,resolved);
                if px<.056 && dist<44.{
                    let blades=leafGrain(vec2f(uv.x*9.+uv.y*4.,uv.y*5.)+1.7*clump);
                    let detail=(1.-smoothstep(.013,.056,px))*(1.-smoothstep(24.,44.,dist));
                    // A few notches in the close fringe; leave the depth
                    // map's coarser spray envelope and the moss intact.
                    let lace=.43*clump+.57*blades;
                    if leaf && lace<.29*detail{discard;}
                    flush+=detail*(.55*(blades-.5)-.16*(1.-smoothstep(.29,.38,lace)));
                }
                c*=1.+vec3f(.87,.62,.34)*(flush-.5);
                c*=.88-.24*smoothstep(180.,700.,dist);
            }
        }
        let foot=max(max(abs(dx.x),abs(dx.z)),max(abs(dy.x),abs(dy.z)));
        var grove=0.;var tips=0.;
        if s.mat==23.{
            // Fray the hem before sampling shadows and cloud light. Keep
            // the original face for shadow bias until after the lookup.
            grove=tame(noise(p.xz*.012),foot*.012);
            tips=tame(noise(p.xz*.085),foot*.085);
            if s.vane.x<5.*grove+3.*tips-1.5{discard;}
        }
        let visibility=sunlit(p+n*.72);
        let light=beam*cloudLight(p)*mix(visibility,1.,smoothstep(230.,540.,dist)*.67);
        if s.mat==2.{
            // Past the end of the blend only the analytic swell contributes.
            if sea<.4{c=stillWater(p,d,dist,light,foot);}
            if sea>0.{c=mix(c,southern(p,d,dist,foot,light,sea),smoothstep(0.,.4,sea));}
        }
        else if s.mat==7.{c=stream(p,d,face,s.tone,dist,light,warm,foot);}
        else if spray{
            let puff=s.vane.y<147.5;
            let mu=max(0.,dot(d,sun));
            let silver=pow(mu,4.)*.42+pow(mu,16.)*.52;
            let dropSpark=select(pow(mu,28.)*.85,0.,puff);
            let cool=mix(vec3f(.48,.62,.73),vec3f(.12,.21,.32),k);
            c=cool+warm*light*(.34+silver+dropSpark)*(1.-.75*k);
            // Primary bow (42 deg) and fainter reversed secondary bow (51 deg)
            // wherever daytime sunlight reaches the plunge-pool mist.
            let anti=-dot(d,sun);
            let t1=(anti-.737)/.03;
            if t1>0. && t1<1.{
                let hue=vec3f(1.-smoothstep(.15,.6,t1)+.35*smoothstep(.75,1.,t1),bump((t1-.42)/.45),smoothstep(.4,.85,t1));
                c=mix(c,c*(.5+.78*hue),.65*smoothstep(0.,.2,t1)*(1.-smoothstep(.8,1.,t1))*light*sunlight());
            }
            let t2=(.645-anti)/.042;
            if t2>0. && t2<1.{
                let hue2=vec3f(1.-smoothstep(.15,.6,t2)+.35*smoothstep(.75,1.,t2),bump((t2-.42)/.45),smoothstep(.4,.85,t2));
                c=mix(c,c*(.6+.55*hue2),.26*smoothstep(0.,.22,t2)*(1.-smoothstep(.78,1.,t2))*light*sunlight());
            }
        }
        else{
            if s.mat==9.{c=pasture(c,snowHeight(p,vec3f(0.,1.,0.)));}
            if s.mat==12. && scene.vision.y>0. && dist<55.{
                let detail=(1.-smoothstep(25.,55.,dist))*(1.-smoothstep(.04,.14,max(vaneFoot.x,vaneFoot.y*.5)));
                if detail>0.{c*=mix(vec3f(1.),cedarBark(s.vane,vaneFoot),detail);}
            }
            if s.mat==10. && dist<22.{
                let ring=s.vane.y;
                let scale=twistBark(p,ring);
                c=mix(c,scale*c,1.-smoothstep(10.,22.,dist));
            }
            // copse::Cover is an independent skin, not raised ground. Break
            // up the big facets at crown and grove scales in world space.
            if s.mat==23.{
                // Resolve small crowns even when the ground mesh is coarse.
                let canopy=noise(p.xz*.17+1.3*grove);
                let clusters=.26*grove+.26*tips+.48*canopy;
                let fringe=1.-smoothstep(.05,.45,abs(clusters-.35));
                if s.vane.x<2.+4.*fringe+4.*(1.-canopy){discard;}
                c*=.19+.64*clusters+.15*smoothstep(.53,.83,canopy);
                // Lean the light with the same two fields, so a wide facet
                // reads as lit and shaded crowns and not one flat pane.
                // A grazing view crossing the facet plane must not flip
                // the whole stand from sun to shade.
                let up=select(face,-face,face.y<0.);
                n=normalize(up+.9*vec3f(tips-.5,0.,grove-.5));
                // Snow lodges on evergreen tips and shows through bare crowns.
                if scene.seasons.w>0.{
                    let snowed=scene.seasons.w*smoothstep(250.,330.,snowHeight(p,vec3f(0.,1.,0.)));
                    c=mix(c,vec3f(.69,.77,.90),snowed*mix(.3*tips,.3+.3*tips,s.vane.y));
                }
            }
            // Small talus catches blown snow on the upper facets. The
            // stone mottling is anchored in world space, not to the eye.
            if s.mat==11.{
                let q=select(select(p.xy,p.yz,abs(n.x)>abs(n.z)),p.xz,abs(n.y)>.65);
                let seam=noise(q*7.);
                let fleck=tame(noise(q*65.),max(length(dx),length(dy))*65.);
                let mantle=smoothstep(236.,326.,snowHeight(p,n))*smoothstep(.56,.96,n.y+.32*(seam-.5));
                c=mix(c*(.55+.62*seam+.38*fleck),vec3f(.69,.76,.89)*(.86+.25*fleck),mantle);
            }
            // The CPU's gorge weight, frayed by one noise so the beds pinch out along the
            // host shoulder. Snow and the high crags keep the Vale's own rock. Zero
            // everywhere else: no other ground pays for the tributary.
            var red=0.;
            if s.mat==1.{
                if s.vane.x>0.{
                    red=smoothstep(.06,.5,s.vane.x*(.55+.9*noise(p.xz*.03+p.y*.05)))
                        *(1.-smoothstep(229.,304.,snowHeight(p,n)));
                }
                if red<1.{c=ground(p,n,dist,foot);}
                if red>0.{c=mix(c,redwall(p,n,dist),red);}
            }
            let rim=pow(1.-abs(dot(d,n)),3.);
            let direct=max(dot(n,sun),0.);
            if s.mat==0. || s.mat==6.{
                c*=vec3f(.67,.71,.81)+warm*(.22+.66*direct)*light;
                // Shadow-gated sheen, tight enough that each quill facet
                // answers as the wing rolls. No pattern is painted on.
                let sheen=max(dot(reflect(d,n),sun),0.);
                c+=rim*vec3f(.32,.23,.14)+warm*light*(.07*pow(sheen,9.)+.15*pow(sheen,28.));
            }else{
                var ambient=mix(vec3f(.34,.41,.56),vec3f(.55,.64,.76),.5+.5*n.y);
                if scene.vision.y>0.{
                    // Only actual shadow-map occlusion cools the floor. The
                    // gold along broken openings needs direct cloud-filtered sun.
                    let bed=s.mat==1. || s.mat==9. || s.mat==9.75;
                    if bed || leaf || s.mat==23.{
                        let shade=1.-visibility;
                        let key=light*sunlight();
                        if bed{
                            let green=smoothstep(.0,.095,c.g-c.r+.025)*max(n.y,0.);
                            ambient*=1.-vec3f(.38,.29,.12)*shade*green;
                            ambient+=warm*green*key*shade*.68;
                        }else{
                            let back=max(dot(d,sun),0.);
                            let thin=.22+.78*smoothstep(.21,.84,flush+.29*rim);
                            ambient*=1.-vec3f(.27,.17,.06)*shade;
                            ambient+=vec3f(1.,.68,.21)*key*thin*(.39+.72*back*back+.4*rim)*select(1.,.24,s.mat==23.);
                        }
                    }
                }
                // Below the rim the walls hide part of the sky, and the sunlit
                // wall opposite throws rock-coloured light back into the shade.
                if s.mat==1. && canyon(){
                    let deep=1.-smoothstep(40.,150.,p.y);
                    let wrap=.5+.5*dot(n,normalize(vec3f(-sun.x,.3,-sun.z)));
                    ambient=ambient*(1.-.3*deep)
                        +warm*(scene.flora.rgb+.12)*(.6*deep*wrap*wrap*beam*(1.-.75*light*direct));
                }
                // The same wall bounce in the tributary's red, and a breath of jade thrown
                // up off the silted pool onto the lowest shaded beds and soffits.
                if red>0.{
                    let rise=p.y-gorgeStage(p.z);
                    let wrap=.5+.5*dot(n,normalize(vec3f(-sun.x,.3,-sun.z)));
                    ambient+=red*beam*(1.-.75*light*direct)
                        *(warm*(rust()+.12)*(.4*wrap*wrap*(1.-smoothstep(40.,170.,rise)))
                        +vec3f(.10,.36,.25)*(.55*(1.-n.y)*(1.-smoothstep(1.,48.,rise))));
                }
                // Under the wall the sky dome itself is dark. Soaked ground drinks light and
                // answers the returning sun with a broad sheen.
                ambient*=1.-.45*storm(p.xz);
                var wet=0.;
                if scene.front.w>0. && s.mat==1.{wet=soaked(p.xz);}
                if s.mat==1. && scene.flora.w!=5. && scene.vision.y>0. && abs(p.x+440.)<29. && abs(p.z+642.)<168.{
                    // Spray-blackened ribs with broken silver runnels.
                    let ribs=noise(vec2f(p.z*.28+p.x*.16,p.y*.036));
                    let apron=1.-smoothstep(10.,25.,abs(p.x+440.));
                    let reach=1.-smoothstep(103.,168.,abs(p.z+642.));
                    let splash=apron*reach*(.66+.34*ribs);
                    c=mix(c,c*vec3f(.39,.5,.63)+vec3f(.012,.024,.031)*ribs,splash);
                    wet=max(wet,splash);
                }
                if s.mat==1.{
                    let hollow=max(-s.vane.y,0.);
                    let blade=max(s.vane.y,0.);
                    ambient*=vec3f(.78,.84,.98)*(1.-.48*hollow);
                    let sunward=smoothstep(-.1,.72,dot(n,sun));
                    c*=(ambient+warm*(.10+1.12*sunward)*light)*(1.-.32*wet)*(1.+.17*blade-.19*hollow);
                }else{c*=(ambient+warm*(.23+.94*direct)*light)*(1.-.3*wet);}
                if wet>0.{c+=wet*(.2*rim*ambient+warm*light*.18*pow(max(dot(reflect(d,n),sun),0.),30.));}
                if s.mat==9.{c+=s.tone*warm*(.12*s.vane.y*s.vane.y*max(dot(d,sun),0.)*light);}
            }
        }
        if k>0. && s.mat!=2. && s.mat!=7.{
            let silver=pow(1.-abs(dot(d,n)),2.);
            if s.mat==0. || s.mat==6.{
                c=mix(c,c*vec3f(.62,.68,.89)+vec3f(.23,.79,.87)*silver*.54,k);
                if s.mat==6.{c+=vec3f(.22,.74,.65)*.8*k;}
            }else{
                c=mix(c,c*vec3f(.20,.34,.54)+vec3f(.012,.041,.089)*max(n.y,0.),k);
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
        let alignment=dot(d,sun);
        let forward=beam*smoothstep(.06,.84,alignment)*min(1.,.125*phaseMie(alignment,.59));
        let ridge=select(smoothstep(260.,460.,p.y),0.,canyon() || ocean());
        var depth=dist*(1.-.21*ridge)*(.00022+.00049*exp(-max(p.y,0.)*.004));
        let clear=clarity()*smoothstep(520.,1850.,dist);
        if clear>0.{depth=mix(depth,pathDepth(p.y,dist),clear);}
        let cold=inversion(p,dist);
        depth+=cold;
        // Clear upper ridges keep a cooler veil than the damp valley
        // floor. The sunward path turns amber; shadows retain skylight.
        let blue=mix(vec3f(.45,.64,.83),vec3f(.32,.51,.74),clear*ridge);
        let low=1.-smoothstep(25.,320.,.5*(scene.eye.y+p.y));
        let gold=1.-smoothstep(.015,.19,solarRay().y);
        let veil=mix(blue,vec3f(.53,.43,.63),gold);
        let valley=mix(vec3f(.65,.76,.83),vec3f(.84,.58,.47),gold);
        let pool=hazy(mix(veil,valley,min(.85,.36*low+cold)));
        let mist=mix(pool,mix(vec3f(.94,.84,.69),vec3f(1.,.66,.37),gold),forward);
        var shaft=0.;
        let nearMist=1.-smoothstep(cloudFloor-220.,cloudFloor,scene.eye.y);
        if dist>32. && forward>.03 && nearMist>0.{
            let jitter=hash(floor(s.clip.xy))-.5;
            let taps=select(8,4,economy());
            for(var i=0;i<taps;i++){
                let q=scene.eye.xyz+d*(f32(i)+.5+jitter)*min(dist,490.)/f32(taps);
                shaft+=sunlit(q)/f32(taps);
            }
        }
        // A shadowed column should not put a bright shaft on the ground
        // beneath it. Only sample the projected bank for visible shafts.
        if shaft>0. && !economy(){shaft*=cloudLight(scene.eye.xyz+d*min(.5*dist,245.));}
        // Blue light scatters out first in clear air. Dense droplets
        // extinguish nearly neutrally, so lose the split inside the pool.
        let spectral=vec3f(1.)+vec3f(-.12,0.,.21)*(1.-k)*(1.-low);
        let opacity=1.-exp(-depth*spectral);
        c=mix(c,mix(mist,vec3f(.092,.17,.29),k),opacity)
            +mix(warm*.105*smoothstep(32.,420.,dist),vec3f(.14,.26,.36)*opacity.g,k)*shaft*forward*nearMist;
        if dist>2900.{
            let far=.20*smoothstep(8000.,103000.,dist);
            let skyline=mix(far,1.,smoothstep(103000.,128000.,dist));
            c=mix(c,air(d),mix(smoothstep(2900.,8000.,dist),skyline,clear));
        }
    }
    // From above the bank the rain lies behind it. From the valley it
    // must veil the underside, not disappear behind an opaque wall.
    let raining=scene.front.w>0.;
    let below=scene.eye.y<cloudBase;
    let reach=select(dist,select(9000.,128000.,scene.vision.y>0.),s.mat==3.);
    if raining && !below{c=squall(c,d,reach,warm);}
    c=cloudPath(c,d,select(dist,8800.,s.mat==3.),s.clip.xy);
    if raining && below{c=squall(c,d,reach,warm);}
    let uv=screen(project(p,delta))-.5;
    c*=1.-.33*dot(uv,uv);
    // Soft shoulder preserves golds in highlights instead of clipping to white.
    let over=max(c-.84,vec3f(0));
    c=min(c,vec3f(.84))+.16*(1.-exp(-over*6.25));
    return vec4f(pow(max(c,vec3f(0)),vec3f(2.2)),1);
}
