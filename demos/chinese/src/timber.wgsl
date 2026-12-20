fn paint(p:vec2f,t:f32,phase:f32,pulse:f32)->vec3f{
    let dusk=0.7+0.34*cos(phase*0.97);
    var c=plate(p,0).rgb*dusk;
    // Lift each fork into its mortise before lowering the next course.
    for(var i=1;i<=4;i++){
        let u=s.joint[i-1];
        let gap=(1.-u)*(35.+f32(i)*9.);
        let side=select(-1.,1.,p.x>320.);
        let spread=select(0.,side*gap*0.43,i==2 || i==3);
        let v=plate(p+vec2f(-spread,gap),i);
        c=mix(c,v.rgb,v.a*smoothstep(0.,0.29,phase-0.4*f32(i-1)));
    }
    let sway=sin(1.7*t)*0.06+sin(0.84*t)*0.045;
    let q=p+vec2f((p.y-164.)*sway,0.);
    let lamp=plate(q,5);
    let glow=smoothstep(2.1,2.6,phase)*(1.5+pulse*0.29);
    let d=vec2f(abs(q.x-320.)-225.,q.y-228.);
    c+=vec3f(0.98,0.23,0.027)*glow*exp(-length(d)*0.035);
    return mix(c,lamp.rgb*glow*2.,lamp.a*min(glow,1.));
}
