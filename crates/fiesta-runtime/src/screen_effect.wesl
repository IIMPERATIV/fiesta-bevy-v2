// Grayscale, FxGlowScreenEffect and SpactralGlow as one generic fullscreen
// pass. The scene selects the mode and parameters; the shader has no map or
// screen-name branch.

struct ScreenEffect {
    mode: u32,
    amount: f32,
    threshold: f32,
    intensity: f32,
    time: f32,
    speed: f32,
    _padding: vec2<f32>,
    tint: vec4<f32>,
};

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;
@group(0) @binding(2) var<uniform> params: ScreenEffect;

struct FullscreenVertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

const LUMA: vec3<f32> = vec3<f32>(0.299, 0.587, 0.114);

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(source, source_sampler, in.uv);

    // Grayscale.fx: full-screen luma with an authored or fallback amount.
    if params.mode == 0u {
        let luma = dot(color.rgb, LUMA);
        let result = mix(color.rgb, vec3<f32>(luma), params.amount);
        return vec4<f32>(result, color.a);
    }

    // FxGlowScreenEffect: bright-pass plus a 9-tap blur, added to the source.
    // The downsample/blur chain is collapsed into one pass; the sample radius
    // and glowness are the authored/fallback parameters.
    if params.mode == 1u {
        let texel = 1.0 / vec2<f32>(textureDimensions(source));
        let radius = max(params.intensity, 0.01);
        var blur = color.rgb;
        blur += textureSample(source, source_sampler, in.uv + vec2<f32>(texel.x, 0.0) * radius).rgb;
        blur += textureSample(source, source_sampler, in.uv - vec2<f32>(texel.x, 0.0) * radius).rgb;
        blur += textureSample(source, source_sampler, in.uv + vec2<f32>(0.0, texel.y) * radius).rgb;
        blur += textureSample(source, source_sampler, in.uv - vec2<f32>(0.0, texel.y) * radius).rgb;
        blur += textureSample(source, source_sampler, in.uv + texel * radius).rgb;
        blur += textureSample(source, source_sampler, in.uv - texel * radius).rgb;
        blur += textureSample(source, source_sampler, in.uv + vec2<f32>(texel.x, -texel.y) * radius).rgb;
        blur += textureSample(source, source_sampler, in.uv + vec2<f32>(-texel.x, texel.y) * radius).rgb;
        blur = blur / 9.0;
        let bright = max(blur - vec3<f32>(params.threshold), vec3<f32>(0.0));
        return vec4<f32>(color.rgb + bright * params.amount, color.a);
    }

    // SpactralGlow.fx: a time-driven spectral tint over the bright pass. The
    // authored dark/gloss masks have no scene data yet; the marked tint and
    // threshold fallbacks keep the pass generic.
    let luma = dot(color.rgb, LUMA);
    let pulse = 0.5 + 0.5 * sin(params.time);
    let tint = mix(params.tint.rgb, vec3<f32>(1.0) - params.tint.rgb, pulse);
    let bright = pow(max(luma - params.threshold, 0.0), 2.0) * params.intensity;
    return vec4<f32>(color.rgb + tint * bright, color.a);
}
