@group(1) @binding(2) var image:texture_2d<f32>;
@vertex fn vs(@builtin(vertex_index)i:u32)->@builtin(position) vec4f{
 return vec4f(f32((i<<1u)&2u)*2.-1.,f32(i&2u)*2.-1.,0.,1.);
}
// Depth-gated neighbourhood. Keep silhouettes and coherent highlights;
// cut only isolated impulses, then apply a bilateral reconstruction.
@fragment fn fs(@builtin(position) pos:vec4f)->@location(0) vec4f{
 let p=vec2i(pos.xy);let c=textureLoad(image,p,0);
 var high=vec3f(0.);var sum=vec3f(0.);var w=0.;var count=0;
 for(var y=-2;y<=2;y++){for(var x=-2;x<=2;x++){
  if(x==0 && y==0){continue;}
  let v=textureLoad(image,clamp(p+vec2i(x,y),vec2i(0),vec2i(textureDimensions(image))-1),0);
  if(abs(v.w-c.w)>0.022*c.w){continue;}
  count++;high=max(high,v.rgb);
  let d=length(v.rgb-c.rgb)/(0.19+length(c.rgb));
  let k=exp(-3.*d*d-0.32*f32(x*x+y*y));sum+=k*v.rgb;w+=k;
 }}
 let center=select(c.rgb,min(c.rgb,high*1.8+0.1),count>=6);
 return vec4f((sum+center*2.)/(w+2.),1.);
}
