import package::engine::logo_u::O;
import package::engine::logo_ray::{VOut, logo_vertex, logo_march};
@vertex fn vs_logo(@builtin(vertex_index) vi:u32)->VOut{return logo_vertex(vi);}
@fragment fn fs_logo(v:VOut)->@location(0) vec4f {
 let h=logo_march(v.ndc,vec3f(0.35,0.35,0.45),0.14);
 if(!h.hit){return vec4f(0.006,0.002,0.0,0.97*O.a.x);}
 let gleam=pow(max(dot(h.n,normalize(vec3f(0.2,0.3,1.0))),0.0),16.0);
 return vec4f((vec3f(1.5,0.54,0.07)*(0.6+h.n.y)+gleam*vec3f(2.0,1.3,0.6)),O.a.x);
}
