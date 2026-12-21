// Components are coverage sealed before saffron, madder, pine and walnut.
import package::engine::math::{PI, TAU, sat};

fn fold(a:f32,n:f32)->f32 {
    return abs(fract(a*n/TAU+0.5)-0.5)*TAU/n;
}
fn ink(x:f32,w:f32,aa:f32)->f32 {return 1.0-smoothstep(w-aa,w+aa,abs(x));}

// A pin deposits a round head and draws it to a hairline.
fn drop_pull(p:vec2f,tip:f32,head:f32,r:f32,aa:f32)->f32 {
    let u=sat((p.x-tip)/(head-tip));
    return ink(length(p-vec2f(mix(tip,head,u),0.0)),r*u*u,aa);
}

// Five spherical triangles per hemisphere. Joining the midpoints with
// great circles divides each into four. In the local frame the two
// planes are z = y cos(pi/5) and |x| = y sin(pi/5).
fn grid(lon:f32,lat:f32,phase:f32,aa:f32)->f32 {
    let a=fold(lon,5.0);
    let xy=vec2f(sin(a),cos(a))*cos(lat);
    let y=sin(lat);
    let progress=fract(-lon/TAU);
    let equator=ink(lat,0.018,aa)*step(progress,phase);
    let rib=ink((PI/5.0-a)*cos(lat),0.015,aa)*step(1.0+lat*2.0/PI,phase);
    let arc=ink(xy.y-y*cos(PI/5.0),0.014,aa)*step(2.0+progress,phase);
    let chevron=ink(xy.x-y*sin(PI/5.0),0.012,aa)*step(3.0+progress,phase);
    return max(max(equator,rib),max(arc,chevron));
}

fn ornament(q:vec3f,style:f32,write:f32,aa:f32,rays:f32)->vec4f {
    let lon=atan2(q.x,q.z);
    let lat=asin(min(abs(q.y),1.0));
    let x=fold(lon,5.0);
    let p=vec2f(x*0.9,(lat-0.51)*1.27);
    let r=length(p);
    let angle=atan2(p.y,p.x);
    let a=fold(angle,rays);
    let petal=r*vec2f(cos(a),sin(a));
    let between=r*vec2f(cos(PI/rays-a),sin(PI/rays-a));
    let lattice=grid(lon,lat,write*4.0,aa);
    let grow=write-1.0;
    let stroke=step(0.025+r*0.6+0.21*abs(angle)/PI,grow);
    var lines=vec4f(0.0);

    // Lemko pin-drawn rosettes: a second, reversed pull in the gaps.
    let star=petal.y+0.34*petal.x;
    let eye=length(petal-vec2f(0.345,0.0));
    lines.x=max(drop_pull(petal,0.066,0.31,0.059,aa),drop_pull(between,0.426,0.245,0.033,aa));
    lines.x=max(lines.x,ink(r-0.079,0.01,aa));
    lines.y=max(ink(r,0.057,aa),max(ink(star-0.143,0.011,aa),ink(eye-0.056,0.01,aa)));
    lines.z=ink(star,0.141,aa);
    lines.w=ink(r-0.375,0.051,aa);
    if(style==1.0){
        let d=p.x+abs(p.y);
        let loom=abs(fract(d*13.0)-0.5);
        lines=vec4f(ink(loom,0.09,aa*13.0),ink(d-0.32,0.045,aa),ink(d,0.44,aa),ink(d-0.5,0.07,aa));
    }else if(style==2.0){
        let sun=length(vec2f(p.x,p.y-0.11));
        lines=vec4f(max(lattice,ink(sun-0.15,0.014,aa)),max(ink(sun,0.118,aa),ink(petal.y,0.012,aa)),step(0.27,r),ink(r,0.25,aa));
    }else if(style==3.0){
        let cross_d=min(max(abs(p.y),p.x-0.27),max(p.x,abs(p.y)-0.27));
        lines=vec4f(ink(cross_d-0.08,0.014,aa),max(ink(r,0.08,aa),ink(r-0.38,0.018,aa)),ink(cross_d,0.08,aa),ink(r,0.4,aa));
    }
    lines*=stroke;
    // Twin pine boughs between flowers, with slanted needles.
    let stem=PI/5.0-x;
    let leaf=ink(fract(14.0*(lat-0.55*stem))-0.5,0.09,aa*14.0);
    if(stem<0.146 && lat<grow && lat<0.88){
        lines=max(lines,vec4f(ink(stem,0.012,aa),leaf,0.0,1.0));
    }
    // Continuous, interlaced wave girdle; a dotted row inside each loop.
    if(lat<0.185){
        let wave=0.086*sin(lon*15.0);
        let bead=length(vec2f(fold(lon,30.0),lat));
        lines=vec4f(max(ink(lat-0.168,0.009,aa),ink(lat-abs(wave),0.012,aa)),
            max(ink(lat-0.136,0.012,aa),ink(bead-0.071,0.009,aa)),ink(lat,abs(wave),aa),ink(lat,0.12,aa));
        lines*=step(0.65+0.3*fract(lon/TAU),grow);
    }
    // Crown: ten alternating ears of wheat, tipped with a ring of seed.
    if(lat>0.875){
        let h=PI*0.5-lat;
        let u=fold(lon,10.0)*h;
        let grain=ink(fract(h*12.0+u*8.0)-0.5,0.145,aa*12.0);
        lines=vec4f(max(ink(u,0.008,aa),ink(h-0.65,0.012,aa)),max(grain,ink(h-0.60,0.018,aa)),step(0.16*h,u),1.0);
        lines*=step(0.45+0.4*h,grow);
    }
    lines.x=max(lines.x,lattice*select(0.0,1.0,style==0.0 || style==2.0));
    return lines;
}
