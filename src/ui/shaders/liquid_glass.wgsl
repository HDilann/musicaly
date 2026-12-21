// Liquid Glass surface shader:
// Dual-pass Kawase blur sampling, adaptive tint, Fresnel specular rim,
// subtle film grain, and pointer-reactive specular gleam.

struct GlassUniforms {
    rect_size_radius_intensity: vec4<f32>,
    pointer_local_time: vec4<f32>,
    tint_color: vec4<f32>,
};

@group(0) @binding(0) var<uniform> g: GlassUniforms;
@group(0) @binding(1) var backdrop_tex: texture_2d<f32>;
@group(0) @binding(2) var backdrop_sampler: sampler;

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn kawase_blur(uv: vec2<f32>, texel: vec2<f32>, offset: f32) -> vec3<f32> {
    let o = texel * (offset + 0.5);
    var acc = textureSample(backdrop_tex, backdrop_sampler, uv + vec2<f32>(-o.x, -o.y)).rgb;
    acc += textureSample(backdrop_tex, backdrop_sampler, uv + vec2<f32>(o.x, -o.y)).rgb;
    acc += textureSample(backdrop_tex, backdrop_sampler, uv + vec2<f32>(-o.x, o.y)).rgb;
    acc += textureSample(backdrop_tex, backdrop_sampler, uv + vec2<f32>(o.x, o.y)).rgb;
    return acc * 0.25;
}

fn rounded_box_sdf(p: vec2<f32>, half_size: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - half_size + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn grain(p: vec2<f32>) -> f32 {
    return (fract(sin(dot(p, vec2<f32>(12.9898, 78.233))) * 43758.5453) - 0.5) * 0.015;
}

@fragment
fn fs_glass(vs_in: VsOut) -> @location(0) vec4<f32> {
    let size = g.rect_size_radius_intensity.xy;
    let radius = g.rect_size_radius_intensity.z;
    let intensity = g.rect_size_radius_intensity.w;
    let local_p = (vs_in.uv - 0.5) * size;
    let sdf = rounded_box_sdf(local_p, size * 0.5, radius);
    let aa = 1.0 - smoothstep(-1.0, 1.0, sdf);

    // Sample in uniform control flow before discarding outside the rounded rect.
    let texel = 1.0 / max(size, vec2<f32>(1.0));
    let blur = (kawase_blur(vs_in.uv, texel, 1.5) + kawase_blur(vs_in.uv, texel, 3.0)) * 0.5;
    if aa <= 0.001 {
        discard;
    }

    // Adaptive dark glass tint absorbing ambient hue.
    var col = mix(blur, g.tint_color.rgb, 0.36 + 0.25 * intensity);

    // Directional Fresnel specular rim (brighter top-left, soft bottom-right).
    let edge = smoothstep(-2.2, -0.4, sdf);
    let dir = normalize(vec2<f32>(-0.7, -0.7));
    let rim_bias = clamp(dot(normalize(local_p + vec2<f32>(0.001)), dir) * 0.5 + 0.5, 0.0, 1.0);
    col += vec3<f32>(edge * (0.08 + 0.18 * rim_bias));

    // Pointer-reactive specular gleam.
    let dist_cursor = length(local_p - g.pointer_local_time.xy);
    col += vec3<f32>(exp(-dist_cursor * dist_cursor * 0.00018) * 0.09 * intensity);

    col += vec3<f32>(grain(vs_in.position.xy));
    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), aa);
}
