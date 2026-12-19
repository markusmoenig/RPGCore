fn grade_pixels(base: vec3f, first: u32) -> vec3f {
    var index = first;
    var rgb = base;
    for (var layer = 0u; layer < 16u && index != 0u; layer++) {
        let row = i32(index) - 1;
        let head = fx_param(row, 0);
        let previous = rgb;
        let adj = fx_param(row, 1);
        let tone = fx_param(row, 2);
        let special = fx_param(row, 3);
        let axis = vec3f(0.577350269);
        rgb = rgb * adj.x + cross(axis, rgb) * adj.y + axis * dot(axis,rgb) * (1.0-adj.x);
        let luma = vec3f(0.299, 0.587, 0.114);
        rgb = mix(vec3f(dot(rgb,luma)), rgb, adj.z);
        rgb = saturate((rgb - 0.5)*tone.x + 0.5 + adj.w);
        if tone.y != 1.0 { rgb = pow(rgb, vec3f(tone.y)); }
        rgb = mix(vec3f(tone.z),rgb,1.0-tone.z);
        // Fit to the coast header's greens, waves, earth and stone. Continuous
        // channel mixing keeps custom art and alternate palettes usable too.
        if special.z > 0.0 {
            let vintage = vec3f(0.1111, 0.1440, 0.1194)
                + rgb.r * vec3f(0.7106, -0.0106, -0.0657)
                + rgb.g * vec3f(0.2556, 0.6430, 0.1774)
                + rgb.b * vec3f(0.0091, 0.1294, 0.4853)
                + rgb.r * rgb.g * vec3f(-0.1229, 0.0594, 0.0655)
                + rgb.g * rgb.b * vec3f(-0.0931, -0.0142, 0.1217)
                + rgb.b * rgb.r * vec3f(-0.0005, -0.1722, -0.1804);
            rgb = mix(rgb, saturate(vintage), special.z);
        }
        let tint = fx_param(row,4);
        rgb = mix(rgb,tint.rgb,tint.a);
        let lum = saturate(dot(rgb,luma));
        let shadow = fx_param(row,5);
        let mid = fx_param(row,6);
        let high = fx_param(row,7);
        rgb = mix(rgb,shadow.rgb,shadow.a * pow(1.0-lum, 3.0));
        rgb = mix(rgb,mid.rgb,mid.a * 4.0*lum*(1.0-lum));
        rgb = mix(rgb,high.rgb,high.a * lum*lum);
        rgb = mix(rgb,vec3f(dot(rgb,luma)),tone.w);
        let sepia = vec3f(dot(rgb,vec3f(0.393,0.769,0.189)),dot(rgb,vec3f(0.349,0.686,0.168)),dot(rgb,vec3f(0.272,0.534,0.131)));
        rgb = mix(rgb,saturate(sepia),special.x);
        rgb = mix(rgb,1.0-rgb,special.y);
        if head.w >= 2.0 {rgb = round(rgb*(head.w-1.0))/(head.w-1.0);}
        rgb = mix(previous, saturate(rgb), head.y);
        index = u32(head.x);
    }
    return rgb;
}
