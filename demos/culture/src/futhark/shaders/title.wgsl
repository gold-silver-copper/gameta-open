import package::engine::logo_u::O;
import package::engine::logo_ray::{VOut, logo_vertex, logo_march};
@vertex fn vs_logo(@builtin(vertex_index) i:u32)->VOut{return logo_vertex(i);}
@fragment fn fs_logo(in:VOut)->@location(0) vec4f{
 let h=logo_march(in.ndc,vec3f(0.44,0.44,0.6),0.12);
 if(!h.hit){discard;}
 let rim=pow(1.-abs(dot(h.n,h.rd)),2.);
 let brass=vec3f(1.,0.42,0.09)*(0.45+h.n.y*0.32+rim*2.+O.a.y);
 return vec4f(brass*O.a.x,1.);
}
