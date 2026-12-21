struct Out {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
}
@group(0) @binding(0) var mask: texture_2d<f32>;
@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) rect: vec4f,
              @location(1) tex: vec4f, @location(2) color: vec4f) -> Out {
    let corners = array(vec2f(0,0),vec2f(1,0),vec2f(0,1),vec2f(0,1),vec2f(1,0),vec2f(1,1));
    let p = corners[i];
    return Out(vec4f(rect.xy + p*rect.zw,0,1), tex.xy + p*tex.zw,color);
}
@fragment fn fs(in: Out) -> @location(0) vec4f {
    let coverage = textureLoad(mask,vec2i(in.uv),0).r;
    return vec4f(in.color.rgb, coverage * in.color.a);
}
