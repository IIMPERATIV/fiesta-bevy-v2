import bevy_pbr::render::{
    forward_io::VertexOutput,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

struct MapDetailParams {
    detail_strength: f32,
    detail_uv_set: u32,
    _pad0: u32,
    _pad1: u32,
};

@group(3) @binding(100) var detail_texture: texture_2d<f32>;
@group(3) @binding(101) var detail_sampler: sampler;
@group(3) @binding(102) var<uniform> detail_params: MapDetailParams;

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> @location(0) vec4<f32> {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    var detail_uv = in.uv;
    if detail_params.detail_uv_set == 1u {
        detail_uv = in.uv_b;
    }
    let detail = textureSample(detail_texture, detail_sampler, detail_uv).rgb;
    let detail_factor = mix(vec3(0.5), detail, detail_params.detail_strength);
    let base = pbr_input.material.base_color;
    pbr_input.material.base_color = vec4(
        base.rgb * (0.5 + detail_factor),
        base.a,
    );

    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );

    var color = pbr_input.material.base_color;
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        color = apply_pbr_lighting(pbr_input);
    }
    return main_pass_post_lighting_processing(pbr_input, color);
}
