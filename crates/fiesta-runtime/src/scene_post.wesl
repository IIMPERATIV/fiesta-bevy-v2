// Scene post stack (SHADER-008): bloom, authored screen effect, vignette,
// chromatic aberration and film grain in ONE fullscreen pass.
//
// Bevy fullscreen-material passes each ping-pong the view target; stacking
// several of them (plus the effect stack) made the effective stage set
// frame-dependent on the animated menu camera. One pass applies the stages
// in a fixed order on the sampled source instead: chromatic aberration,
// bloom add, authored screen effect, vignette, grain. Output stays HDR;
// tonemapping and color grading downstream own the final conversion.
struct ScenePost {
    bloom_intensity: f32,
    bloom_threshold: f32,
    bloom_soft_knee: f32,
    bloom_radius: f32,
    grain_intensity: f32,
    grain_size: f32,
    grain_time: f32,
    screen_mode: u32,
    screen_amount: f32,
    screen_threshold: f32,
    screen_intensity: f32,
    screen_time: f32,
    vignette_intensity: f32,
    vignette_radius: f32,
    vignette_smoothness: f32,
    vignette_roundness: f32,
    ca_intensity: f32,
    vignette_center_x: f32,
    vignette_center_y: f32,
    edge_compensation: f32,
    flags: u32,
    grain_speed: f32,
    screen_speed: f32,
    _pad: f32,
    tint: vec4<f32>,
};

const FLAG_BLOOM: u32 = 1u;
const FLAG_GRAIN: u32 = 2u;
const FLAG_VIGNETTE: u32 = 4u;
const FLAG_CA: u32 = 8u;
const FLAG_SCREEN: u32 = 16u;

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;
@group(0) @binding(2) var<uniform> params: ScenePost;

struct FullscreenVertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

const LUMA: vec3<f32> = vec3<f32>(0.299, 0.587, 0.114);

fn bright_pass(color: vec3<f32>) -> vec3<f32> {
    let knee = max(params.bloom_soft_knee, 0.0001);
    let contribution = clamp(
        (max(color.r, max(color.g, color.b)) - params.bloom_threshold + knee) / (2.0 * knee),
        0.0,
        1.0,
    );
    return max(color - vec3<f32>(params.bloom_threshold), vec3<f32>(0.0)) * contribution;
}

fn hash2(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(12.9898, 78.233))) * 43758.5453);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let dims = vec2<f32>(textureDimensions(source));
    let texel = 1.0 / dims;
    let center = textureSample(source, source_sampler, in.uv).rgb;

    // Chromatic aberration: radial per-channel offsets from screen center.
    var color = center;
    if ((params.flags & FLAG_CA) != 0u) {
        let dir = in.uv - vec2<f32>(0.5, 0.5);
        let off = dir * params.ca_intensity * 2.0;
        let r = textureSample(source, source_sampler, in.uv + off).r;
        let b = textureSample(source, source_sampler, in.uv - off).b;
        color = vec3<f32>(r, color.g, b);
    }

    // Bloom: 9-tap bright pass added to the sampled color.
    if ((params.flags & FLAG_BLOOM) != 0u) {
        let radius = max(params.bloom_radius, 0.01);
        var bloom = bright_pass(center);
        bloom += bright_pass(textureSample(source, source_sampler, in.uv + vec2<f32>(texel.x, 0.0) * radius).rgb);
        bloom += bright_pass(textureSample(source, source_sampler, in.uv - vec2<f32>(texel.x, 0.0) * radius).rgb);
        bloom += bright_pass(textureSample(source, source_sampler, in.uv + vec2<f32>(0.0, texel.y) * radius).rgb);
        bloom += bright_pass(textureSample(source, source_sampler, in.uv - vec2<f32>(0.0, texel.y) * radius).rgb);
        bloom += bright_pass(textureSample(source, source_sampler, in.uv + texel * radius).rgb);
        bloom += bright_pass(textureSample(source, source_sampler, in.uv - texel * radius).rgb);
        bloom += bright_pass(textureSample(source, source_sampler, in.uv + vec2<f32>(texel.x, -texel.y) * radius).rgb);
        bloom += bright_pass(textureSample(source, source_sampler, in.uv + vec2<f32>(-texel.x, texel.y) * radius).rgb);
        color += (bloom / 9.0) * params.bloom_intensity;
    }

    // Authored screen effect (Grayscale / FxGlowScreenEffect / SpactralGlow),
    // ported from screen_effect.wesl without a second pass.
    if ((params.flags & FLAG_SCREEN) != 0u) {
        if (params.screen_mode == 0u) {
            let luma = dot(color, LUMA);
            color = mix(color, vec3<f32>(luma), params.screen_amount);
        } else if (params.screen_mode == 1u) {
            let radius = max(params.screen_intensity, 0.01);
            var blur = center;
            blur += textureSample(source, source_sampler, in.uv + vec2<f32>(texel.x, 0.0) * radius).rgb;
            blur += textureSample(source, source_sampler, in.uv - vec2<f32>(texel.x, 0.0) * radius).rgb;
            blur += textureSample(source, source_sampler, in.uv + vec2<f32>(0.0, texel.y) * radius).rgb;
            blur += textureSample(source, source_sampler, in.uv - vec2<f32>(0.0, texel.y) * radius).rgb;
            blur += textureSample(source, source_sampler, in.uv + texel * radius).rgb;
            blur += textureSample(source, source_sampler, in.uv - texel * radius).rgb;
            blur += textureSample(source, source_sampler, in.uv + vec2<f32>(texel.x, -texel.y) * radius).rgb;
            blur += textureSample(source, source_sampler, in.uv + vec2<f32>(-texel.x, texel.y) * radius).rgb;
            blur = blur / 9.0;
            let bright = max(blur - vec3<f32>(params.screen_threshold), vec3<f32>(0.0));
            color += bright * params.screen_amount;
        } else {
            let luma = dot(color, LUMA);
            let pulse = 0.5 + 0.5 * sin(params.screen_time);
            let tint = mix(params.tint.rgb, vec3<f32>(1.0) - params.tint.rgb, pulse);
            let bright = pow(max(luma - params.screen_threshold, 0.0), 2.0) * params.screen_intensity;
            color += tint * bright;
        }
    }

    // Vignette: Bevy effect-stack formula, folded into this pass.
    if ((params.flags & FLAG_VIGNETTE) != 0u && params.vignette_intensity > 0.0001) {
        let aspect_ratio = dims / min(dims.x, dims.y);
        let offset = (vec2<f32>(params.vignette_center_x, params.vignette_center_y) - 0.5)
            * vec2<f32>(1.0, dims.y / dims.x);
        let uv_from_center = (in.uv - 0.5) - offset;
        var scale_vec = aspect_ratio * vec2<f32>(1.0, 1.0 / max(params.vignette_roundness, 0.0001));
        let screen_aspect = dims.x / dims.y;
        if (screen_aspect >= 1.0) {
            scale_vec.x *= mix(1.0, 1.0 / screen_aspect, params.edge_compensation);
        } else {
            scale_vec.y *= mix(1.0, screen_aspect, params.edge_compensation);
        }
        let dist = length(uv_from_center * scale_vec) * (1.0 / max(params.vignette_radius, 0.0001));
        let base_curve = 1.0 - (dist * dist);
        let factor = pow(clamp(base_curve, 0.0, 1.0), params.vignette_smoothness);
        color = mix(color, vec3<f32>(0.0), (1.0 - factor) * params.vignette_intensity);
    }

    // Film grain.
    if ((params.flags & FLAG_GRAIN) != 0u) {
        let cell = floor(in.uv * dims / max(params.grain_size, 0.5));
        let noise = hash2(cell + vec2<f32>(params.grain_time, params.grain_time * 0.37));
        color += vec3<f32>((noise - 0.5) * params.grain_intensity);
    }

    return vec4<f32>(color, 1.0);
}
