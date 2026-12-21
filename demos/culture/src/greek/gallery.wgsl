import package::engine::view::{eng,ray};
import package::artifact::{field,shade,sky};
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {
    return vec4f(f32((i<<1u)&2u)*2.-1.,f32(i&2u)*2.-1.,0.,1.);
}
@fragment fn fs(@builtin(position) pos:vec4f)->@location(0) vec4f {
    let rd=ray((pos.xy*eng.viewport.zw-0.5)*vec2f(2.,-2.));
    var t=0.01;
    for(var j=0;j<135;j++){
        let p=eng.eye.xyz+t*rd;
        let d=field(p);
        let eps=max(0.00045,0.00015*t);
        if(d<eps){
            let k=vec2f(eps,-eps);
            let n=normalize(k.xyy*field(p+k.xyy)+k.yyx*field(p+k.yyx)+k.yxy*field(p+k.yxy)+k.xxx*field(p+k.xxx));
            return vec4f(shade(p,n,rd),1.);
        }
        t+=0.79*d;
        if(t>55.){break;}
    }
    return sky(rd);
}
