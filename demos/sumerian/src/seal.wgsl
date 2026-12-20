fn segment(p:vec2f,a:vec2f,b:vec2f)->f32{
    let v=b-a;
    return length(p-a-v*clamp(dot(p-a,v)/dot(v,v),0.0,1.0));
}
// Repeat a single carving in developed cylinder coordinates, also used on the bed.
fn motif(p:vec2f)->f32 {
    let u=3.0*p.x/s.roll.y+0.5;
    let id=i32(floor(u)-3.0*floor(u/3.0));
    let q=vec2f((fract(u)-0.5)*s.roll.y/3.0,p.y);
    let r=length(q);
    let a=atan2(q.y,select(q.x,1.0,r<0.00001));
    var d=abs(abs(q.y)-0.405)-0.013;
    d=min(d,abs(abs(q.y)-0.475)-0.009);
    d=min(d,length(vec2f((fract(p.x*24.0/s.roll.y)-0.5)*s.roll.y/24.0,abs(q.y)-0.44))-0.017);
    if id==0 {
        let ray=0.29-0.175*abs(sin(4.0*a));
        d=min(d,max(r-ray,0.081-r));
        d=min(d,abs(r-0.052)-0.014);
    }else if id==1 {
        d=min(d,abs(r-0.286)-0.016);
        d=min(d,max(r-0.26,r*(0.33+abs(sin(2.0*a)))-0.092));
        d=min(d,max(r-0.253,abs(cos(2.0*a+0.18*sin(55.0*r)))*r-0.014));
    }else{
        let x=abs(q.x);
        d=min(d,max(x-0.023,abs(q.y)-0.319));
        for(var i=0;i<5;i++){
            let k=f32(i);
            let y=0.195-k*0.108;
            d=min(d,segment(vec2f(x,q.y),vec2f(0.0,y),vec2f(0.115+0.032*k,y+0.099))-0.026);
        }
    }
    return d;
}
fn relief(p:vec2f)->f32{
    let d=motif(p);
    return 0.32*ink(d)+1.13*(ink(motif(p+vec2f(0.008,-0.009)))-ink(d));
}
@fragment fn fs(@builtin(position) pix:vec4f)->@location(0) vec4f{
    let b=s.lens.w;
    let detail=smoothstep(9.0,15.0,b)-smoothstep(20.0,24.0,b);
    let wide=smoothstep(25.0,31.0,b)-smoothstep(35.0,43.0,b);
    let p=turn(0.09*sin(0.18*b)-0.08)*uv(pix)/(1.0+detail*0.49+wide*0.25);
    let center=0.63+0.31*sin(b*0.29)-0.51*detail+0.36*wide;
    let x=p.x-center;
    let y=abs(p.y);
    let r=s.roll.x;
    let bed=vec2f(x+s.roll.z,p.y);
    let clay=vec3f(0.61,0.285,0.118)*grit(bed);
    var c=clay*(0.97-0.24*y);
    if x<0.0 && y<0.55 {c*=max(0.14,0.79+relief(bed));}
    c*=1.0-0.75*exp(-6.0*abs(x-0.15)-16.0*max(0.0,y-0.55));
    if y>0.69 {c*=0.25;}
    if abs(x)<r && y<0.67 {
        // Top surface is half a turn away from contact, with reversed handedness.
        let angle=asin(x/r);
        let theta=s.roll.w+3.141593-angle;
        let stone=vec2f(fract(theta*r/s.roll.y)*s.roll.y,p.y);
        let vein=fbm(vec3f(2.6*cos(theta),2.6*sin(theta),17.0*p.y),4);
        let fleck=hash21(floor(stone*122.0));
        let rim=y>0.545;
        let lapis=vec3f(0.014,0.091,0.56)*(1.0+vein);
        let gem=select(lapis,vec3f(0.72,0.064,0.012)*(1.0+vein),rim);
        let gold=abs(y-0.546)<0.021 || abs(y-0.641)<0.013 || fleck>0.984;
        let light=max(0.07,0.25+0.73*cos(angle+0.48));
        c=select(gem,GOLD,gold)*light;
        if !rim && !gold {c*=max(0.09,1.0-relief(stone));}
        c+=vec3f(0.38,0.41,0.49)*pow(max(0.0,cos(angle+0.43)),56.0)*(1.0+0.27*s.light.y);
    }
    return vec4f(c,1.0);
}
