// Supply fn output_swatch(index: u32) -> vec4f backed by output::Table.
// Call with display-space RGB before transfer to the render target.
fn output_lab(c: vec3f) -> vec3f {
    let rgb = select(c/12.92, pow((c+0.055)/1.055,vec3f(2.4)), c>vec3f(0.04045));
    let lms = pow(vec3f(
        dot(rgb,vec3f(0.41222146,0.53633255,0.051445995)),
        dot(rgb,vec3f(0.2119035,0.6806995,0.10739696)),
        dot(rgb,vec3f(0.08830246,0.28171885,0.6299787))),vec3f(1./3.));
    return vec3f(
        dot(lms,vec3f(0.21045426,0.7936178,-0.004072047)),
        dot(lms,vec3f(1.9779985,-2.4285922,0.4505937)),
        dot(lms,vec3f(0.025904037,0.78277177,-0.80867577)));
}

fn output_threshold(pixel: vec2u, side: u32) -> f32 {
    var p = pixel;
    var rank = 0u;
    for (var n=side; n>1u; n=n>>1u) {
        rank = rank*4u + ((p.x^p.y)&1u)*2u + (p.y&1u);
        p = p >> vec2u(1u);
    }
    return (f32(rank)+0.5)/f32(side*side);
}

fn output_pixels(base: vec3f, pixel: vec2u, params: vec4u, side: u32) -> vec3f {
    if params.x == 0u || params.y == 0u { return base; }
    let color = saturate(base);
    let lab = output_lab(color);
    var first = vec4f(0.);
    var second = vec4f(0.);
    var best = 1e10;
    var next = 1e10;
    for (var i=0u; i<params.x; i++) {
        let row = output_swatch(i);
        let delta = lab-row.xyz;
        let distance2 = dot(delta,delta);
        if distance2 < best {
            second = first;
            next = best;
            first = row;
            best = distance2;
        } else if distance2 < next && row.w != first.w {
            second = row;
            next = distance2;
        }
    }
    var ink = first.w;
    if side>0u && params.z>0u && next<1e10 {
        let d = second.xyz-first.xyz;
        let t = dot(lab-first.xyz,d)/max(dot(d,d),1e-12);
        let coverage = clamp(t,0.,0.5)*f32(params.z)/100.;
        let threshold = output_threshold(pixel/params.w,side);
        if select(1.-threshold,threshold,first.w<second.w) < coverage { ink = second.w; }
    }
    let packed_rgb = u32(ink);
    let rgb = vec3f(vec3u(packed_rgb>>16u, (packed_rgb>>8u)&255u, packed_rgb&255u))/255.;
    if params.y==100u { return rgb; }
    return mix(color,rgb,f32(params.y)/100.);
}
