struct Settings { shot:vec4f, cycles:vec4f }
@group(1) @binding(0) var<uniform> s:Settings;
const tau=6.283185307;
fn rot(v:vec2f,a:f32)->vec2f{return v*cos(a)+vec2f(-v.y,v.x)*sin(a);}
fn block(p:vec3f,r:vec3f)->f32{
    let q=abs(p)-r;
    return length(max(q,vec3f(0.)))+min(max(q.x,max(q.y,q.z)),0.);
}
fn line(p:vec2f,a:vec2f,b:vec2f)->f32{
    let v=b-a;
    return length(p-a-v*clamp(dot(p-a,v)/dot(v,v),0.,1.));
}
fn grain(p:vec3f)->f32{
    var q=fract(p*0.1031);
    q+=dot(q,q.yzx+33.33);
    return fract((q.x+q.y)*q.z);
}
// Five square-cut rows per letter, read from left to right.
fn letter(p:vec2f,mask:u32)->bool{
    let xy=vec2u(clamp(p*vec2f(6.,5.),vec2f(0.),vec2f(5.,4.)));
    return xy.x<5u && ((mask>>(xy.y*5u+xy.x))&1u)!=0u;
}
const g0=18859332u; // Α
const g1=16301615u; // Β
const g2=1082431u; // Γ
const g3=33073476u; // Δ
const g4=32554047u; // Ε
const g5=32575775u; // Ζ
const g6=18415153u; // Η
const g7=15269422u; // Θ
const g8=14815374u; // Ι
const g9=18128177u; // Κ
const g10=18393412u; // Λ
const g11=18405233u; // Μ
const g12=18667121u; // Ν
const g13=15255086u; // Ο
const g14=18400831u; // Π
const g15=1097263u; // Ρ
const g16=32575583u; // Σ
const g17=4329631u; // Τ
const g18=4329809u; // Υ
const g19=5232612u; // Φ
const g20=18157905u; // Χ
const g21=28657198u; // Ω
// ΚΑΛΟΣ
const kalos=array<u32,5>(g9,g0,g10,g13,g16);
// ΚΡΙ  ΤΑΥ  ΔΙΔ  ΚΑΡ  ΛΕΩ  ΠΑΡ  ΖΥΓ  ΣΚΟ  ΤΟΞ  ΑΙΓ  ΥΔΡ  ΙΧΘ
const zodiac=array<u32,36>(g9,g15,g8,g17,g0,g18,g3,g8,g3,g9,g0,g15,g10,g4,g21,g14,g0,g15,g5,g18,g2,g16,g9,g13,g17,g13,32520223u,g0,g8,g2,g18,g3,g15,g8,g20,g7);
