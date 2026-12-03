import bevy_pbr::render::{
    forward_io::VertexOutput,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

struct MapDetailParams {
    detail_strength: f32,
    detail_uv_set: u32,
    detail_offset: f32,
    detail_gain: f32,
    detail_uv_matrix: vec4<f32>,
    detail_uv_translation: vec2<f32>,
    _padding: vec2<f32>,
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

    // `uv_b` only exists on meshes that carry UV1. Maps author their detail
    // layer there; hair NIFs ship UV0 only, so the Rust side sets DETAIL_UV_B
    // only when the vertex layout has that attribute.
    var detail_uv = in.uv;
    @if(DETAIL_UV_B) {
        if detail_params.detail_uv_set == 1u {
            detail_uv = in.uv_b;
        }
    }
    let detail_matrix = mat2x2<f32>(
        detail_params.detail_uv_matrix.x,
        detail_params.detail_uv_matrix.y,
        detail_params.detail_uv_matrix.z,
        detail_params.detail_uv_matrix.w,
    );
    detail_uv = detail_matrix * detail_uv + detail_params.detail_uv_translation;
    let detail = textureSample(detail_texture, detail_sampler, detail_uv).rgb;
    // Maps: offset 0.5, gain 1 -> 0.5 + detail (neutral at 0.5).
    // Hair dye: offset 0, gain 2 -> detail * 2 (neutral at 0.5).
    let detail_value = mix(
        vec3(detail_params.detail_offset),
        detail * detail_params.detail_gain,
        detail_params.detail_strength,
    );
    let factor = vec3(detail_params.detail_offset) + detail_value;
    let base = pbr_input.material.base_color;
    pbr_input.material.base_color = vec4(
        base.rgb * factor,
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
