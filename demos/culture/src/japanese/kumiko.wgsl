import package::engine::view::eng;
import package::engine::hash::hash21;
import package::paper::{s,rot,segment};

// Fold both halves of a rhombus onto the same equilateral triangle.
fn splints(p:vec2f,kind:i32)->f32 {
    let a=s.basis.xy;let b=s.basis.zw;
    let y=p.y/b.y;let q=fract(vec2f(p.x-b.x*y,y));
    let u=select(q,1.0-q,q.x+q.y>1.0);
    let v=u.x*a+u.y*b;let center=(a+b)/3.0;
    let grid=min(min(u.x,u.y),1.0-u.x-u.y)*b.y;
    var d=grid-0.011;
    if(kind==0){
        // Hemp leaves: three long mitres and the short infill at each joint.
        for(var i=0;i<3;i++){
            let z=rot(2.0943951*f32(i))*(v-center)+center;
            d=min(d,segment(z,vec2f(0.0),center));
            d=min(d,segment(z,vec2f(0.5,0.0),mix(center,vec2f(0.0),0.38)));
        }
    }else if(kind==1){
        for(var i=0;i<3;i++){
            let z=rot(2.0943951*f32(i))*(v-center)+center;
            let tip=vec2f(0.5,0.105);
            d=min(d,segment(z,vec2f(0.0),tip));
            d=min(d,segment(z,a,tip));d=min(d,segment(z,tip,center));
        }
    }else{
        // Staggered scallops. Occlude lower arcs with the next row.
        let row=floor(p.y*2.0);var wave=1.0;
        for(var i=0;i<2;i++){
            let k=row-f32(i);let h=vec2f(fract(p.x*0.5+0.5*k)*2.0-1.0,p.y-0.5*k);
            let r=length(h);
            if(r<=1.0){wave=abs(fract(r*6.0+0.5)-0.5)/6.0;break;}
        }
        d=wave;
    }
    return d;
}
fn maple(p:vec2f)->f32 {
    var d=segment(p,vec2f(0.0),vec2f(0.08,-0.78))-0.02;
    for(var j=-3;j<=3;j++){
        let q=rot(f32(j)*0.68)*p;let k=1.0-0.18*abs(f32(j));
        d=min(d,max(abs(q.x)+0.28*abs(q.y-0.41*k)-0.16*k,-q.y));
    }
    return 1.0-smoothstep(-0.045,0.095,d);
}
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {
    return vec4f(f32((i<<1u)&2u)*2.0-1.0,f32(i&2u)*2.0-1.0,0.0,1.0);
}
@fragment fn fs(@builtin(position) pix:vec4f)->@location(0) vec4f {
    let t=eng.clock.x;let m=s.view.w;
    let uv=(pix.xy-eng.viewport.xy*0.5)*vec2f(2.0,-2.0)*eng.viewport.w/s.view.z;
    let p=uv+s.view.xy;
    let sun=p-vec2f(0.98*sin(0.041*t),0.74-0.23*m);
    let fibers=hash21(pix.xy)+0.4*hash21(floor(p*vec2f(110.0,490.0)));
    var c=(vec3f(0.86,0.44,0.16)+vec3f(2.8,1.75,0.72)*exp(-dot(sun,sun)*2.5))*(0.8+0.24*fibers);
    let drift=p*1.12+vec2f(t*0.033,0.18*sin(t*0.19));
    let id=floor(drift);let a=hash21(id);
    let leaf=rot(a*6.28+0.34*sin(t*0.37+a*10.0))*(fract(drift)-0.5)*2.35;
    c*=1.0-vec3f(0.41,0.71,0.82)*maple(leaf);
    let slide=smoothstep(0.78,1.24,m)+smoothstep(1.78,2.24,m)-smoothstep(3.6,4.5,m);
    for(var i=2;i>=0;i--){
        let depth=f32(i);
        let v=(uv+s.view.xy*(1.0-0.14*depth))*(1.0+0.08*depth+0.08*uv.x*sin(t*0.047));
        let x=v.x+2.2*(slide-depth)+0.18*sin(t*0.15+depth);
        let edge=1.14-abs(x);
        if(edge<0.0){continue;}
        let cell=vec2f(x,v.y+0.08*cos(t*0.22+depth))*(2.0+0.54*cos(t*0.067));
        let d=min(splints(cell,i),edge-0.064);
        let grain=0.76+0.14*sin(475.0*x+1.8*sin(26.0*v.y))+0.16*fibers;
        let wood=(vec3f(0.082,0.023,0.005)+vec3f(0.33,0.12,0.02)*smoothstep(0.007,0.021,d))*grain;
        c=mix(c*(1.0-0.48*exp(-max(d,0.0)*23.0)),wood,1.0-smoothstep(0.016,0.025,d));
    }
    return vec4f(c*(1.0-0.52*smoothstep(3.0,4.9,m)),1.0);
}
