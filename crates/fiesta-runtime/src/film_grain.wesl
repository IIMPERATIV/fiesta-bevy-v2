// Film Grain (SHADER-008): a real fullscreen pass, because Bevy 0.20 has no
// FilmGrain component. It composes with Bloom and the effect stack.

struct FilmGrain {
    intensity: f32,
    size: f32,
    time: f32,
    speed: f32,
};

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;
@group(0) @binding(2) var<uniform> params: FilmGrain;

struct FullscreenVertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn hash2(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(12.9898, 78.233))) * 43758.5453);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(source, source_sampler, in.uv);
    let cell = floor(in.uv * vec2<f32>(textureDimensions(source)) / max(params.size, 0.5));
    let noise = hash2(cell + vec2<f32>(params.time, params.time * 0.37));
    let grain = (noise - 0.5) * params.intensity;
    return vec4<f32>(clamp(color.rgb + grain, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}

