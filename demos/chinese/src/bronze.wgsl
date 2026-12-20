fn paint(p:vec2f,t:f32,phase:f32,pulse:f32)->vec3f{
    let flame=noise(vec2f(p.x*0.027,p.y*0.012+t*1.2));
    let fire=vec3f(1.,0.22,0.028)*(0.45+flame+pulse*0.4);
    var c=plate(p,0).rgb+fire*pow(max(0.,p.y)/401.,6.);
    let q=p+vec2f(8.*sin(0.16*t),1.5*cos(0.21*t));
    c=over(c,plate(q,1));
    let crack=plate(q,2);
    c+=fire*crack.a*smoothstep(0.,0.8,phase)*2.;
    let glyph=plate(q,5);
    c=mix(c,fire*2.8,glyph.a*smoothstep(0.,0.15,phase-q.y*0.002));
    let r=p+vec2f(-5.*sin(t*0.16),3.*cos(t*0.17));
    let vessel=plate(r,3);
    let relief=plate(r,4);
    let glint=pow(max(0.,cos(0.023*r.x+0.006*r.y+0.52*t)),11.);
    let rim=fire*smoothstep(195.,405.,r.y);
    c=mix(c,vessel.rgb*(0.9+glint+rim*3.),vessel.a);
    c=mix(c,relief.rgb*(0.68+glint*2.7+rim),relief.a);
    let ash=(p+vec2f(9.*sin(t+p.y*0.03),t*24.))/29.;
    let seed=hash(floor(ash));
    return c+fire*step(0.82,seed)*(1.-smoothstep(0.,0.051,length(fract(ash)-vec2f(seed,0.5))));
}
