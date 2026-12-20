fn brick(p:vec2f)->f32{
    let row=p.y*36.0;
    let cell=vec2f(p.x*13.0+floor(row)*0.5,row);
    let seam=abs(fract(cell)-0.5);
    return (0.78+0.38*hash21(floor(cell)))*(1.0-0.43*smoothstep(0.43,0.5,max(seam.x,seam.y)));
}
fn flame(q:vec2f,id:f32)->vec3f{
    let size=1.0+0.2*sin(s.light.z*9.0+id)+0.13*s.light.x;
    let r=length(vec2f(q.x+0.007*sin(75.0*q.y+id+s.light.z*5.0),q.y*0.51/size));
    return FIRE*(5.0*ink(r-0.016)+0.94*exp(-r*30.0))+GOLD*3.0*ink(r-0.009);
}
@fragment fn fs(@builtin(position) pix:vec4f)->@location(0) vec4f{
    let b=s.lens.w;
    let ascent=smoothstep(10.0,16.0,b)-smoothstep(21.0,26.0,b);
    let gate=smoothstep(23.0,31.0,b)-smoothstep(34.0,42.0,b);
    let p=uv(pix)/(1.03+0.35*ascent+0.58*gate)+vec2f(0.08*sin(b*0.21),0.29*gate-0.18*ascent);
    let moon=p-vec2f(-0.94+0.009*b,0.47+0.004*b);
    let crescent=ink(length(moon)-0.144)*(1.0-ink(length(moon-vec2f(0.051,0.042))-0.144));
    let dusk=0.38+0.62*(1.0-smoothstep(24.0,40.0,b));
    var c=vec3f(0.012,0.021,0.077)+vec3f(0.56,0.12,0.035)*exp(-3.1*abs(p.y+0.31))*dusk;
    c+=vec3f(1.0,0.79,0.47)*(crescent*3.5+0.18*exp(-length(moon)*5.0));
    var alpha=0.14+0.86*crescent;
    if p.y< -0.34+0.1*fbm(vec3f(p.x*2.0,1.0,0.0),3){
        c=vec3f(0.095,0.042,0.036)*grit(p*vec2f(1.0,5.0));alpha=1.0;
    }
    let x=abs(p.x);
    for(var i=0u;i<3u;i++){
        let tier=shapes[i];
        let y=p.y-tier.x;
        let h=tier.y*smoothstep(tier.w,tier.w+12.0,b);
        let width=tier.z-0.34*y;
        if y>=0.0 && y<h && x<width {
            let pier=fract((x/width)*6.0);
            let relief=select(0.63,1.0,pier<0.66)+0.25*ink(abs(pier-0.67)-0.019);
            let sun=0.47+0.31*dusk-0.22*p.x;
            c=vec3f(0.64,0.31,0.13)*relief*sun*brick(p);
            if h-y<0.048 {c=vec3f(0.023,0.117,0.48)*brick(p)+GOLD*ink(abs(h-y-0.009)-0.004);}
            if i==2u && x<0.108 {c=vec3f(0.015,0.009,0.021)+FIRE*exp(-20.0*(x+y));}
            alpha=1.0;
        }
    }
    // Three flights meet at the first terrace, guarded by pairs of fire bowls.
    let stairs=smoothstep(8.0,15.0,b);
    let v=(-0.07-p.y)/0.46;
    let side=(x-0.157)/0.95;
    let central=(-0.07-p.y)/0.8;
    let front=x<0.158+central*0.12 && central>=0.0 && central<=1.0;
    let wing=side>0.0 && side<1.0 && v>=side && v<side+0.21;
    if (front || wing) && central>=(1.0-stairs) {
        let riser=select(side,central,front);
        let rail=select(v-side>0.15,x>0.121+central*0.115,front);
        c=vec3f(0.61,0.31,0.14)*select(0.32+0.51*fract(24.0*riser),0.83,rail)*grit(p);alpha=1.0;
    }
    for(var j=0;j<5;j++){
        let u=f32(j)/4.0;
        let q=vec2f(x,p.y)-vec2f(0.146+0.12*u,0.009-0.79*u);
        if u<1.0-stairs {continue;}
        if abs(q.x)<0.044 && abs(q.y+0.053)<0.015 {c=GOLD*0.4;alpha=1.0;}
        c+=stairs*flame(q,u*13.0);
        if j>0 && j<4 {
            let wing_q=vec2f(x,p.y)-vec2f(0.157+0.95*u,-0.04-0.46*u);
            if abs(wing_q.x)<0.035 && abs(wing_q.y+0.035)<0.013 {c=GOLD*0.36;}
            c+=stairs*flame(1.4*wing_q,u*17.0);
        }
    }
    return vec4f(c,alpha);
}
