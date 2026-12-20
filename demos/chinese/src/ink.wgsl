fn paint(p:vec2f,t:f32,phase:f32,pulse:f32)->vec3f{
    let depth=max(0.,p.y-287.);
    let ripple=noise(vec2f(p.x*0.035,p.y*0.57+t*0.7))-0.5;
    let q=p+vec2f(ripple*depth*0.12,depth*(-2.+ripple*0.035));
    let paper=plate(q,0).rgb;
    var c=paper;
    for(var i=1;i<=3;i++){
        let f=f32(i);
        let a=q+vec2f((f-2.)*8.*sin(t*0.09),0.);
        c=over(c,plate(a,i));
        let veil=noise((q+vec2f(t*f*3.,f*31.))*vec2f(0.009,0.052));
        let fog=smoothstep(0.26,0.9,veil)*smoothstep(65.,230.,q.y);
        c=mix(c,paper,fog*(0.86-0.24*f));
    }
    c=mix(c,paper,smoothstep(0.,3.,depth)*(0.36+depth*0.003+ripple*0.1));
    c=over(c,plate(p+vec2f(55.*sin(t*0.044),sin(t)*0.7),4));
    let mark=plate(p,5);
    return mix(c,mark.rgb*(1.65+pulse*0.38),mark.a*smoothstep(0.08,0.25,phase));
}
