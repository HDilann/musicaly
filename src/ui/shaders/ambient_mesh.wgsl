struct Uniforms {
    resolution_time_intensity: vec4<f32>,
    pointer_xy: vec4<f32>,
    color_a: vec4<f32>,
    color_b: vec4<f32>,
    color_c: vec4<f32>,
    color_deep: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    // Fullscreen triangle covering clip space.
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(-1.0, 1.0),
        vec2<f32>(3.0, 1.0),
    );
    var vs_out: VsOut;
    let p = pos[idx];
    vs_out.position = vec4<f32>(p, 0.0, 1.0);
    vs_out.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return vs_out;
}

fn orb_weight(uv: vec2<f32>, center: vec2<f32>, radius: f32) -> f32 {
    let d = length(uv - center) / max(radius, 0.001);
    return exp(-d * d * 2.2);
}

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

@fragment
fn fs_main(vs_in: VsOut) -> @location(0) vec4<f32> {
    let uv = vs_in.uv;
    let t = u.resolution_time_intensity.z * 0.14;
    let aspect = u.resolution_time_intensity.x / max(u.resolution_time_intensity.y, 1.0);
    let p = vec2<f32>((uv.x - 0.5) * aspect + 0.5, uv.y);

    // Three slowly drifting organic gradient orbs inspired by the warm-to-dark reference.
    let c1 = vec2<f32>(0.24 + 0.12 * sin(t * 0.9), 0.26 + 0.10 * cos(t * 0.7));
    let c2 = vec2<f32>(0.80 + 0.11 * cos(t * 0.8), 0.72 + 0.12 * sin(t * 0.6));
    let c3 = vec2<f32>(0.52 + 0.14 * sin(t * 0.5 + 1.4), 0.50 + 0.10 * cos(t * 0.9 + 0.6));

    let w1 = orb_weight(p, c1, 0.72);
    let w2 = orb_weight(p, c2, 0.82);
    let w3 = orb_weight(p, c3, 0.68);

    var col = u.color_deep.rgb;
    col = mix(col, u.color_c.rgb, clamp(w3 * 0.85, 0.0, 1.0));
    col = mix(col, u.color_b.rgb, clamp(w2 * 0.95, 0.0, 1.0));
    col = mix(col, u.color_a.rgb, clamp(w1 * 0.95, 0.0, 1.0));

    // Soft pointer-reactive ambient gleam.
    let pointer_pos = vec2<f32>((u.pointer_xy.x - 0.5) * aspect + 0.5, u.pointer_xy.y);
    let gleam = orb_weight(p, pointer_pos, 0.38) * 0.055 * u.resolution_time_intensity.w;
    col += vec3<f32>(gleam);

    // Soft cinematic vignette for crisp white text legibility.
    let vign_d = length((uv - vec2<f32>(0.5, 0.48)) * vec2<f32>(1.15, 1.25));
    let vignette = 1.0 - smoothstep(0.38, 1.15, vign_d) * 0.42;
    col *= vignette;

    // Subtle micro-dithering to eliminate 8-bit gradient banding.
    let dither = (hash12(vs_in.position.xy + fract(t) * 100.0) - 0.5) / 255.0;
    col = clamp(col + vec3<f32>(dither), vec3<f32>(0.0), vec3<f32>(1.0));

    return vec4<f32>(col, 1.0);
}
