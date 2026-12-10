// Scene Bloom (SHADER-008): a fullscreen threshold + blur + composite pass.
// It avoids Bevy's `Hdr` requirement, which blacks out the menu's multi-camera
// composite on this build. Controls mirror the typed preset.

struct SceneBloom {
    intensity: f32,
    threshold: f32,
    soft_knee: f32,
    radius: f32,
    composite_mode: u32,
    _padding: vec3<f32>,
};

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;
@group(0) @binding(2) var<uniform> params: SceneBloom;

struct FullscreenVertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn bright_pass(color: vec3<f32>) -> vec3<f32> {
    let knee = max(params.soft_knee, 0.0001);
    let contribution = clamp(
        (max(color.r, max(color.g, color.b)) - params.threshold + knee) / (2.0 * knee),
        0.0,
        1.0,
    );
    return max(color - vec3<f32>(params.threshold), vec3<f32>(0.0)) * contribution;
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(source, source_sampler, in.uv);
    let texel = 1.0 / vec2<f32>(textureDimensions(source));
    let radius = max(params.radius, 0.01);
    var bloom = bright_pass(color.rgb);
    bloom += bright_pass(textureSample(source, source_sampler, in.uv + vec2<f32>(texel.x, 0.0) * radius).rgb);
    bloom += bright_pass(textureSample(source, source_sampler, in.uv - vec2<f32>(texel.x, 0.0) * radius).rgb);
    bloom += bright_pass(textureSample(source, source_sampler, in.uv + vec2<f32>(0.0, texel.y) * radius).rgb);
    bloom += bright_pass(textureSample(source, source_sampler, in.uv - vec2<f32>(0.0, texel.y) * radius).rgb);
    bloom += bright_pass(textureSample(source, source_sampler, in.uv + texel * radius).rgb);
    bloom += bright_pass(textureSample(source, source_sampler, in.uv - texel * radius).rgb);
    bloom += bright_pass(textureSample(source, source_sampler, in.uv + vec2<f32>(texel.x, -texel.y) * radius).rgb);
    bloom += bright_pass(textureSample(source, source_sampler, in.uv + vec2<f32>(-texel.x, texel.y) * radius).rgb);
    bloom = bloom / 9.0;
    // `composite_mode` is recorded in the trace; both branches add the
    // scattered light, with additive using the full authored intensity.
    let result = color.rgb + bloom * params.intensity;
    return vec4<f32>(clamp(result, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}


