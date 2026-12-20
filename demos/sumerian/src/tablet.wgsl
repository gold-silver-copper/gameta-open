// Local barycentric planes of the three faces of a reed impression.
fn wedge(p:vec2f,w:vec4f)->vec2f{
    let axis=w.zw;
    let q=p-w.xy;
    let x=dot(axis,q)/dot(axis,axis);
    let y=dot(vec2f(-axis.y,axis.x),q)/(length(axis)*min(0.072,0.22*length(axis)));
    let back=x*3.6;
    let side=1.0-x-abs(y);
    let face=select(select(0.12,1.45,y<0.0),0.34,back<side);
    return vec2f(min(back,side),face);
}
@fragment fn fs(@builtin(position) pix:vec4f)->@location(0) vec4f{
    let b=s.lens.w;
    let firing=smoothstep(36.0,46.0,b);
    let n=arrayLength(&shapes);
    let progress=s.light.w;
    let k=min(u32(progress),n-1u);
    let w=shapes[k];
    let next=shapes[min(k+1u,n-1u)];
    let reed=mix(w.xy,next.xy,smoothstep(0.65,1.0,fract(progress)));
    let focus=(1.0-smoothstep(28.0,37.0,b))*smoothstep(0.0,4.0,b);
    let p=turn(-0.05+0.04*sin(b*0.21))*uv(pix)/(1.0+focus*0.38)+0.29*focus*reed;
    let q=abs(p)-vec2f(1.09,0.49);
    let grain=grit(p);
    let rim=length(max(q,vec2f(0.0)))+min(max(q.x,q.y),0.0)-0.236+0.029*(grain-1.0);
    var c=vec3f(0.022,0.014,0.012)+FIRE*exp(-abs(rim)*9.0)*(0.05+firing*0.72);
    if rim<0.0 {
        let wet=vec3f(0.43,0.24,0.137)+vec3f(0.28)*pow(max(0.0,cos(p.x*2.0+p.y+b*0.37+grain)),24.0);
        let clay=mix(wet,vec3f(1.5,0.27,0.064),firing)*grain;
        c=clay*(1.0-0.62*smoothstep(-0.11,0.0,rim))*(1.0+0.22*p.y-0.13*p.x);
        c*=1.0-0.42*ink(abs(p.y-0.015)-0.005);
        for(var i=0u;i<=k;i++){
            let cut=wedge(p,shapes[i]);
            let depth=smoothstep(0.18,0.56,progress-f32(i));
            c=mix(c,clay*cut.y*exp(-1.7*max(cut.x,0.0))+FIRE*firing*2.3*max(cut.x,0.0),depth*smoothstep(-0.055,0.025,cut.x));
        }
    }
    if progress<f32(n){
        let lift=0.1*(1.0-sin(3.141593*fract(progress)));
        let r=turn(-0.95)*(p-reed-vec2f(0.0,lift));
        let side=r.y/0.056;
        let bevel=r.x-0.075*abs(side);
        c*=1.0-0.48*exp(-60.0*abs(r.y+0.07+lift))*smoothstep(-0.1,0.03,r.x);
        if bevel>0.0 && abs(side)<1.0 {
            c=GOLD*(0.62+0.4*side+0.07*sin(31.0*side))*mix(0.22,1.0,smoothstep(0.0,0.086,bevel));
        }
    }
    return vec4f(c,1.0);
}
