import bevy_pbr::render::{
    forward_io::VertexOutput,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
    mesh_view_bindings as view_bindings,
};

struct SlotUv {
    matrix: vec4<f32>,
    translation: vec2<f32>,
    uv_set: u32,
    _padding: u32,
};

struct MaskedLight {
    position_range: vec4<f32>,
    direction_kind: vec4<f32>,
    color: vec4<f32>,
    specular_cone: vec4<f32>,
    cone_inner: vec4<f32>,
};

struct MapDetailParams {
    detail_strength: f32,
    detail_uv_set: u32,
    detail_offset: f32,
    detail_gain: f32,
    detail_uv_matrix: vec4<f32>,
    detail_uv_translation: vec2<f32>,
    _padding: vec2<f32>,
    ambient_color: vec4<f32>,
    specular_color: vec4<f32>,
    emissive_color: vec4<f32>,
    texture_params: vec4<f32>,
    render_flags: u32,
    alpha_test_function: u32,
    alpha_test_reference: f32,
    texture_flags: u32,
    decal_count: u32,
    shader_count: u32,
    blend_mode: u32,
    blend_texture1: u32,
    blend_texture2: u32,
    blend_alpha: u32,
    blend_detail: u32,
    slot_uv: array<SlotUv, 13>,
    effect_params: vec4<f32>,
    effect_projection: array<vec4<f32>, 3>,
    effect_translation: vec4<f32>,
    effect_plane: vec4<f32>,
    masked_light_count: u32,
    masked_light_mask: u32,
    _padding2: vec2<f32>,
    masked_lights: array<MaskedLight, 8>,
    glass_base_color: vec4<f32>,
    glass_scales: vec4<f32>,
    glass_rainbow: vec4<f32>,
};

fn f_ab(perceptual_roughness: f32, NdotV: f32) -> vec2<f32> {
    let c0 = vec4<f32>(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let r = perceptual_roughness * c0 + c1;
    let a004 = min(r.x * r.x, exp2(-9.28 * NdotV)) * r.x + r.y;
    let f_ab_epsilon = 0.00005;
    return max(vec2<f32>(-1.04, 1.04) * a004 + r.zw, vec2<f32>(f_ab_epsilon));
}

fn env_brdf_approx(F0: vec3<f32>, ab: vec2<f32>) -> vec3<f32> {
    return F0 * ab.x + ab.y;
}

const SPOT_LIGHT_Y_NEGATIVE_BIT: u32 = 1u << 1u;
const CLUSTER_COUNT_SIZE: u32 = 9u;
/// `scene_light::LIGHT_LUX_PER_DIMMER` (U3 fallback). Authored dimmers are
/// 0..1; Bevy light colors carry this physical scale.
const LUX_PER_DIMMER: f32 = 1000.0;
const INV_PI: f32 = 0.318309886;
/// The authored specular colour and gloss still have no original-client
/// frame that fixes the global intensity. 0.0 is the user's 2026-12-11
/// decision to switch the Shine off entirely while calibrating the rest
/// of the look (previously 0.25, before that 0.5). The Rust mirror
/// `material::AUTHORED_SPECULAR_SCALE` carries the same value with the
/// stable `VISUAL_SIGNOFF_OPEN` reason; the test keeps both in sync.
/// This is a global calibration, never a per-asset value.
const AUTHORED_SPECULAR_SCALE: f32 = 0.0;

struct ClusterRanges {
    first_point: u32,
    first_spot: u32,
    first_rect: u32,
}

fn view_z_to_z_slice(
    cluster_factors: vec2<f32>,
    z_slices: u32,
    view_z: f32,
    is_orthographic: bool,
) -> u32 {
    var z_slice: u32 = 0u;
    if is_orthographic {
        z_slice = u32(floor((view_z - cluster_factors.x) * cluster_factors.y));
    } else {
        z_slice = u32(log(-view_z) * cluster_factors.x - cluster_factors.y + 1.0);
    }
    return min(z_slice, z_slices - 1u);
}

fn fragment_cluster_index(p: vec3<u32>, cluster_dimensions: vec4<u32>) -> u32 {
    return min(
        (p.y * cluster_dimensions.x + p.x) * cluster_dimensions.z + p.z,
        cluster_dimensions.w - 1u,
    );
}

fn view_fragment_cluster_index(frag_coord: vec2<f32>, view_z: f32, is_orthographic: bool) -> u32 {
    let xy = vec2<u32>(
        floor((frag_coord - view_bindings::view.viewport.xy) * view_bindings::lights.cluster_factors.xy),
    );
    let z_slice = view_z_to_z_slice(
        view_bindings::lights.cluster_factors.zw,
        view_bindings::lights.cluster_dimensions.z,
        view_z,
        is_orthographic,
    );
    return fragment_cluster_index(vec3<u32>(xy, z_slice), view_bindings::lights.cluster_dimensions);
}

fn unpack_cluster_ranges(cluster_index: u32) -> ClusterRanges {
@if(AVAILABLE_STORAGE_BUFFER_BINDINGS__GE_3) {
    let a = view_bindings::cluster_offsets_and_counts.data[cluster_index][0];
    let b = view_bindings::cluster_offsets_and_counts.data[cluster_index][1];
    let first_point = a.x;
    let first_spot = first_point + a.y;
    let first_rect = first_spot + a.z;
    return ClusterRanges(first_point, first_spot, first_rect);
} @else {
    let raw = view_bindings::cluster_offsets_and_counts.data[cluster_index >> 2u][cluster_index & 3u];
    let first_point = (raw >> (CLUSTER_COUNT_SIZE * 2u)) &
        ((1u << (32u - CLUSTER_COUNT_SIZE * 2u)) - 1u);
    let point_count = (raw >> CLUSTER_COUNT_SIZE) & ((1u << CLUSTER_COUNT_SIZE) - 1u);
    let spot_count = raw & ((1u << CLUSTER_COUNT_SIZE) - 1u);
    let first_spot = first_point + point_count;
    let first_rect = first_spot + spot_count;
    return ClusterRanges(first_point, first_spot, first_rect);
}
}

fn clusterable_object_id(index: u32) -> u32 {
@if(AVAILABLE_STORAGE_BUFFER_BINDINGS__GE_3) {
    return view_bindings::clusterable_object_index_lists.data[index];
} @else {
    let indices = view_bindings::clusterable_object_index_lists.data[index >> 4u][(index >> 2u) & 3u];
    return (indices >> (8u * (index & 3u))) & 0xFFu;
}
}

fn range_falloff(distance_sq: f32, inverse_range_sq: f32) -> f32 {
    let factor = distance_sq * inverse_range_sq;
    let falloff = saturate(1.0 - factor * factor);
    return falloff * falloff;
}

/// Energy-normalized Blinn-Phong: `NdotL * pow(NdotH, power) / PI`.
/// The `NdotL` and `1/PI` factors keep the authored specular in the same
/// 0..1 range as the authored diffuse/ambient terms.
fn blinn_phong_term(N: vec3<f32>, V: vec3<f32>, L: vec3<f32>, power: f32) -> f32 {
    let NdotL = dot(N, L);
    if NdotL <= 0.0 {
        return 0.0;
    }
    let H = normalize(L + V);
    return NdotL * pow(max(dot(N, H), 0.0), power) * INV_PI;
}

fn point_specular(
    light_id: u32,
    P: vec3<f32>,
    N: vec3<f32>,
    V: vec3<f32>,
    specular_color: vec3<f32>,
    power: f32,
) -> vec3<f32> {
    let light = &view_bindings::clustered_lights.data[light_id];
    let to_light = (*light).position_radius.xyz - P;
    let distance_sq = dot(to_light, to_light);
    let spec = blinn_phong_term(N, V, normalize(to_light), power);
    if spec <= 0.0 {
        return vec3<f32>(0.0);
    }
    let attenuation =
        range_falloff(distance_sq, (*light).color_inverse_square_range.w) /
        max(distance_sq, 0.0001);
    return spec * attenuation *
        ((*light).color_inverse_square_range.rgb / LUX_PER_DIMMER) * specular_color *
        AUTHORED_SPECULAR_SCALE;
}

fn spot_specular(
    light_id: u32,
    P: vec3<f32>,
    N: vec3<f32>,
    V: vec3<f32>,
    specular_color: vec3<f32>,
    power: f32,
) -> vec3<f32> {
    let light = &view_bindings::clustered_lights.data[light_id];
    let to_light = (*light).position_radius.xyz - P;
    let distance_sq = dot(to_light, to_light);
    let L = normalize(to_light);
    let spec = blinn_phong_term(N, V, L, power);
    if spec <= 0.0 {
        return vec3<f32>(0.0);
    }
    var spot_dir = vec3<f32>((*light).light_custom_data.x, 0.0, (*light).light_custom_data.y);
    spot_dir.y = sqrt(max(0.0, 1.0 - spot_dir.x * spot_dir.x - spot_dir.z * spot_dir.z));
    if ((*light).flags & SPOT_LIGHT_Y_NEGATIVE_BIT) != 0u {
        spot_dir.y = -spot_dir.y;
    }
    let cone = saturate(dot(-spot_dir, L) * (*light).light_custom_data.z + (*light).light_custom_data.w);
    let spot_attenuation = cone * cone;
    let attenuation =
        range_falloff(distance_sq, (*light).color_inverse_square_range.w) /
        max(distance_sq, 0.0001);
    return spec * attenuation * spot_attenuation *
        ((*light).color_inverse_square_range.rgb / LUX_PER_DIMMER) * specular_color *
        AUTHORED_SPECULAR_SCALE;
}

/// Coloured specular for directional, point and spot lights. Bevy's
/// dielectric `reflectance` path is disabled for authored materials because
/// its F0 ceiling cannot represent the authored specular colour.
fn authored_specular(
    P: vec3<f32>,
    N: vec3<f32>,
    V: vec3<f32>,
    specular_color: vec3<f32>,
    power: f32,
    frag_coord: vec2<f32>,
    is_orthographic: bool,
) -> vec3<f32> {
    var result = vec3<f32>(0.0);
    let p = max(power, 1.0);
    for (var i: u32 = 0u; i < view_bindings::lights.n_directional_lights; i = i + 1u) {
        let light = &view_bindings::lights.directional_lights[i];
        let spec = blinn_phong_term(N, V, light.direction_to_light, p);
        if spec > 0.0 {
            result += spec * (light.color.rgb / LUX_PER_DIMMER) * specular_color *
                AUTHORED_SPECULAR_SCALE;
        }
    }

    let view_z = dot(
        vec4<f32>(
            view_bindings::view.view_from_world[0].z,
            view_bindings::view.view_from_world[1].z,
            view_bindings::view.view_from_world[2].z,
            view_bindings::view.view_from_world[3].z,
        ),
        vec4<f32>(P, 1.0),
    );
    let cluster_index = view_fragment_cluster_index(frag_coord, view_z, is_orthographic);
    let ranges = unpack_cluster_ranges(cluster_index);
    for (var i: u32 = ranges.first_point; i < ranges.first_spot; i = i + 1u) {
        result += point_specular(clusterable_object_id(i), P, N, V, specular_color, p);
    }
    for (var i: u32 = ranges.first_spot; i < ranges.first_rect; i = i + 1u) {
        result += spot_specular(clusterable_object_id(i), P, N, V, specular_color, p);
    }
    return result;
}

@group(3) @binding(102) var<uniform> detail_params: MapDetailParams;

/// Lights with an authored `DynamicEffect.affected_nodes` list. Bevy's
/// clustered lights are assigned per view, so these are kept out of the Bevy
/// light list and evaluated only for the parts whose node mask selects them.
fn masked_lighting(
    P: vec3<f32>,
    N: vec3<f32>,
    V: vec3<f32>,
    base_color: vec3<f32>,
    specular_color: vec3<f32>,
    power: f32,
) -> vec3<f32> {
    var result = vec3<f32>(0.0);
    let p = max(power, 1.0);
    let count = min(detail_params.masked_light_count, 8u);
    for (var i: u32 = 0u; i < count; i = i + 1u) {
        if ((detail_params.masked_light_mask & (1u << i)) == 0u) {
            continue;
        }
        let light = detail_params.masked_lights[i];
        let kind = u32(light.direction_kind.w);
        if (kind == 0u) {
            result += light.color.rgb * base_color;
            continue;
        }
        var L = normalize(-light.direction_kind.xyz);
        var attenuation = 1.0;
        var cone = 1.0;
        if (kind == 2u || kind == 3u) {
            let to_light = light.position_range.xyz - P;
            let distance_sq = dot(to_light, to_light);
            if (distance_sq <= 0.0) {
                continue;
            }
            L = normalize(to_light);
            let range = max(light.position_range.w, 0.01);
            attenuation =
                range_falloff(distance_sq, 1.0 / (range * range)) /
                max(distance_sq, 0.0001);
            if (kind == 3u) {
                let cos_angle = dot(-normalize(light.direction_kind.xyz), L);
                let outer = light.specular_cone.w;
                let inner = light.cone_inner.x;
                let denom = max(inner - outer, 0.0001);
                let edge = saturate((cos_angle - outer) / denom);
                cone = edge * edge;
            }
        }
        let NdotL = max(dot(N, L), 0.0);
        let spec = blinn_phong_term(N, V, L, p);
        result += (light.color.rgb * base_color * NdotL * INV_PI +
            light.specular_cone.rgb * specular_color * spec *
                AUTHORED_SPECULAR_SCALE) * attenuation * cone;
    }
    return result;
}

@group(3) @binding(127) var env_cube_texture: texture_cube<f32>;
@group(3) @binding(128) var env_cube_sampler: sampler;
@group(3) @binding(129) var rainbow_texture: texture_2d<f32>;
@group(3) @binding(130) var rainbow_sampler: sampler;
@group(3) @binding(131) var toon_ramp_texture: texture_2d<f32>;
@group(3) @binding(132) var toon_ramp_sampler: sampler;

@group(3) @binding(100) var detail_texture: texture_2d<f32>;
@group(3) @binding(101) var detail_sampler: sampler;
@group(3) @binding(103) var dark_texture: texture_2d<f32>;
@group(3) @binding(104) var dark_sampler: sampler;
@group(3) @binding(105) var gloss_texture: texture_2d<f32>;
@group(3) @binding(106) var gloss_sampler: sampler;
@group(3) @binding(107) var glow_texture: texture_2d<f32>;
@group(3) @binding(108) var glow_sampler: sampler;
@group(3) @binding(109) var bump_texture: texture_2d<f32>;
@group(3) @binding(110) var bump_sampler: sampler;
@group(3) @binding(111) var decal0_texture: texture_2d<f32>;
@group(3) @binding(112) var decal0_sampler: sampler;
@group(3) @binding(113) var decal1_texture: texture_2d<f32>;
@group(3) @binding(114) var decal1_sampler: sampler;
@group(3) @binding(115) var decal2_texture: texture_2d<f32>;
@group(3) @binding(116) var decal2_sampler: sampler;
@group(3) @binding(117) var decal3_texture: texture_2d<f32>;
@group(3) @binding(118) var decal3_sampler: sampler;
@group(3) @binding(119) var shader0_texture: texture_2d<f32>;
@group(3) @binding(120) var shader0_sampler: sampler;
@group(3) @binding(121) var shader1_texture: texture_2d<f32>;
@group(3) @binding(122) var shader1_sampler: sampler;
@group(3) @binding(123) var shader2_texture: texture_2d<f32>;
@group(3) @binding(124) var shader2_sampler: sampler;
@group(3) @binding(125) var effect_texture: texture_2d<f32>;
@group(3) @binding(126) var effect_sampler: sampler;

fn slot_uv(in: VertexOutput, slot: u32) -> vec2<f32> {
    var uv = in.uv;
    @if(DETAIL_UV_B) {
        if detail_params.slot_uv[slot].uv_set == 1u {
            uv = in.uv_b;
        }
    }
    let transform = detail_params.slot_uv[slot];
    return mat2x2<f32>(
        transform.matrix.x,
        transform.matrix.y,
        transform.matrix.z,
        transform.matrix.w,
    ) * uv + transform.translation;
}

/// Fixed-function texture-stage combine. `REPLACE` overwrites, `DECAL`
/// alpha-blends and the default `MODULATE` multiplies.
fn apply_stage(base: vec3<f32>, sample: vec4<f32>, mode: u32) -> vec3<f32> {
    if mode == 0u {
        return sample.rgb;
    }
    if mode == 1u {
        return mix(base, sample.rgb, sample.a);
    }
    return base * sample.rgb;
}

/// Sample one of the three authored shader maps with its own UV transform.
/// The indices mirror `NiTexturingProperty.shader_textures` 0..2.
fn sample_shader_map(index: u32, in: VertexOutput) -> vec4<f32> {
    switch index {
        case 0u: {
            return textureSample(shader0_texture, shader0_sampler, slot_uv(in, 10u));
        }
        case 1u: {
            return textureSample(shader1_texture, shader1_sampler, slot_uv(in, 11u));
        }
        default: {
            return textureSample(shader2_texture, shader2_sampler, slot_uv(in, 12u));
        }
    }
}

/// `NiTextureEffect` coordinate generation. Sphere mapping uses the view
/// reflection vector; world parallel/perspective use the authored matrix.
fn effect_uv(P: vec3<f32>, N: vec3<f32>, V: vec3<f32>) -> vec2<f32> {
    let coord_gen = u32(detail_params.effect_params.x);
    if (coord_gen == 2u) {
        let reflected = reflect(-V, N);
        let denom = 2.0 * sqrt(
            max(
                dot(reflected.xy, reflected.xy) + (reflected.z + 1.0) * (reflected.z + 1.0),
                0.0,
            ),
        );
        return reflected.xy / max(denom, 0.0001) + vec2<f32>(0.5);
    }
    let projected = vec3<f32>(
        dot(detail_params.effect_projection[0].xyz, P) + detail_params.effect_translation.x,
        dot(detail_params.effect_projection[1].xyz, P) + detail_params.effect_translation.y,
        dot(detail_params.effect_projection[2].xyz, P) + detail_params.effect_translation.z,
    );
    if (coord_gen == 0u) {
        return projected.xy;
    }
    if (coord_gen == 1u) {
        return projected.xy / max(projected.z, 0.0001);
    }
    return vec2<f32>(0.5);
}

fn alpha_test_pass(function: u32, reference: f32, alpha: f32) -> bool {
    switch function {
        case 0u: {
            return true;
        }
        case 1u: {
            return alpha < reference;
        }
        case 2u: {
            return abs(alpha - reference) <= (0.5 / 255.0);
        }
        case 3u: {
            return alpha <= reference;
        }
        case 4u: {
            return alpha > reference;
        }
        case 5u: {
            return abs(alpha - reference) > (0.5 / 255.0);
        }
        case 6u: {
            return alpha >= reference;
        }
        case 7u: {
            return false;
        }
        default: {
            return true;
        }
    }
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> @location(0) vec4<f32> {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    // Authored two-texture alpha blend and the PgTerrain family. The shader
    // maps are selected by the geometry's Texture1Index/Texture2Index/
    // AlphaBlendMapIndex/DetailIndex integer extras; the Rust material plan
    // puts those indices into blend_texture1/texture2/alpha/detail.
    if (detail_params.blend_mode != 0u) {
        var vertex = vec4<f32>(1.0);
        @if(VERTEX_COLORS) {
            vertex = in.color;
        }
        if (detail_params.blend_mode == 3u || detail_params.blend_mode == 4u) {
            // PgTerrain / PgTerrain_NL: stage 0 is `Texture1 * diffuse`
            // (vertex colour); PgTerrain multiplies the alpha by the authored
            // `AlphaBlendMap`, PgTerrain_NL omits that stage. Lighting stays
            // the authored NiVertexColorProperty state for both.
            let texture1 = sample_shader_map(detail_params.blend_texture1, in);
            var alpha = texture1.a * vertex.a;
            if (detail_params.blend_mode == 3u) {
                alpha = alpha * sample_shader_map(detail_params.blend_alpha, in).a;
            }
            pbr_input.material.base_color = vec4<f32>(
                texture1.rgb * vertex.rgb,
                alpha,
            );
        } else {
            let texture1 = sample_shader_map(detail_params.blend_texture1, in);
            let texture2 = sample_shader_map(detail_params.blend_texture2, in);
            var blend = vertex.a;
            var alpha = texture1.a * vertex.a;
            if (detail_params.blend_mode == 1u) {
                blend = sample_shader_map(detail_params.blend_alpha, in).a;
                alpha = blend;
            }
            var blended = mix(texture1.rgb, texture2.rgb, blend) * vertex.rgb;
            if (detail_params.blend_mode == 2u) {
                let detail = sample_shader_map(detail_params.blend_detail, in).rgb;
                let factor = vec3<f32>(detail_params.detail_offset) +
                    detail * detail_params.detail_gain;
                blended = blended * factor;
            }
            pbr_input.material.base_color = vec4<f32>(blended, alpha);
        }
    }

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
    // Neutral 1.0 where no detail layer is authored (strength 0); the
    // offset+gain term only applies where a detail texture is bound.
    // (The previous form added the offset twice at strength 0, which
    // happened to stay neutral only while offset was 0.5.)
    // With `_padding.x` set, the gain applies in the authored sRGB space
    // (APPLY_MODULATE multiplies the raw texel, neutral at 0.5): the
    // sampled linear value is re-encoded before the gain so the atlas
    // contrast survives instead of being compressed by the decode.
    let detail_raw = pow(clamp(detail, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(0.4545));
    let detail_effective = mix(detail, detail_raw, step(0.5, detail_params._padding.x));
    let detail_term = vec3(detail_params.detail_offset) + detail_effective * detail_params.detail_gain;
    let factor = mix(vec3<f32>(1.0), detail_term, detail_params.detail_strength);
    let base = pbr_input.material.base_color;
    pbr_input.material.base_color = vec4(
        base.rgb * factor,
        base.a,
    );

    // Dark map: multiplies the base, the Gamebryo false-lighting slot.
    if (detail_params.texture_flags & 1u) != 0u {
        let dark = textureSample(dark_texture, dark_sampler, slot_uv(in, 1u)).rgb;
        pbr_input.material.base_color = vec4(
            pbr_input.material.base_color.rgb * dark,
            pbr_input.material.base_color.a,
        );
    }

    // Decal slots. Slot 6 is decal 0, 7..9 are decals 1..3. The authored
    // NiTexturingProperty apply mode selects replace, alpha decal or modulate.
    let apply_mode = (detail_params.texture_flags >> 16u) & 0xFu;
    if (detail_params.texture_flags & 16u) != 0u {
        let decal = textureSample(decal0_texture, decal0_sampler, slot_uv(in, 6u));
        pbr_input.material.base_color = vec4(
            apply_stage(pbr_input.material.base_color.rgb, decal, apply_mode),
            pbr_input.material.base_color.a,
        );
    }
    if (detail_params.texture_flags & 32u) != 0u {
        let decal = textureSample(decal1_texture, decal1_sampler, slot_uv(in, 7u));
        pbr_input.material.base_color = vec4(
            apply_stage(pbr_input.material.base_color.rgb, decal, apply_mode),
            pbr_input.material.base_color.a,
        );
    }
    if (detail_params.texture_flags & 64u) != 0u {
        let decal = textureSample(decal2_texture, decal2_sampler, slot_uv(in, 8u));
        pbr_input.material.base_color = vec4(
            apply_stage(pbr_input.material.base_color.rgb, decal, apply_mode),
            pbr_input.material.base_color.a,
        );
    }
    if (detail_params.texture_flags & 128u) != 0u {
        let decal = textureSample(decal3_texture, decal3_sampler, slot_uv(in, 9u));
        pbr_input.material.base_color = vec4(
            apply_stage(pbr_input.material.base_color.rgb, decal, apply_mode),
            pbr_input.material.base_color.a,
        );
    }

    // Toon ramp for `NsPgToon*`/`NPToon` marks. The authored
    // `ressystem/CarToonShade.bmp` ramp is sampled by the first directional
    // light's NdotL; the marker and ramp come from the shape, not a scene
    // branch.
    if (detail_params.blend_mode == 0u && detail_params.texture_params.w > 0.5) {
        var ndotl = 1.0;
        if (view_bindings::lights.n_directional_lights > 0u) {
            ndotl = clamp(
                dot(
                    pbr_input.N,
                    view_bindings::lights.directional_lights[0].direction_to_light,
                ),
                0.0,
                1.0,
            );
        }
        let ramp = textureSample(
            toon_ramp_texture,
            toon_ramp_sampler,
            vec2<f32>(ndotl, 0.5),
        ).rgb;
        pbr_input.material.base_color = vec4(
            pbr_input.material.base_color.rgb * ramp,
            pbr_input.material.base_color.a,
        );
    } else if (detail_params.blend_mode == 0u && (detail_params.texture_flags & 256u) != 0u) {
        // Shader-map slot 0. When there is no base map this channel is the
        // colour source; otherwise it goes through the authored apply mode.
        let shader_map = textureSample(shader0_texture, shader0_sampler, slot_uv(in, 10u));
        pbr_input.material.base_color = vec4(
            apply_stage(pbr_input.material.base_color.rgb, shader_map, apply_mode),
            pbr_input.material.base_color.a,
        );
    }

    if (detail_params.blend_mode == 0u && (detail_params.texture_flags & 512u) != 0u) {
        let shader_map = textureSample(shader1_texture, shader1_sampler, slot_uv(in, 11u));
        pbr_input.material.base_color = vec4(
            apply_stage(pbr_input.material.base_color.rgb, shader_map, apply_mode),
            pbr_input.material.base_color.a,
        );
    }
    if (detail_params.blend_mode == 0u && (detail_params.texture_flags & 1024u) != 0u) {
        let shader_map = textureSample(shader2_texture, shader2_sampler, slot_uv(in, 12u));
        pbr_input.material.base_color = vec4(
            apply_stage(pbr_input.material.base_color.rgb, shader_map, apply_mode),
            pbr_input.material.base_color.a,
        );
    }

    // NiTextureEffect. Environment maps are added after lighting; projected
    // light/shadow/fog types are applied to the base before lighting. The
    // optional plane discards the negative half-space.
    var effect_sample = vec4<f32>(0.0);
    let has_effect = (detail_params.texture_flags & 4096u) != 0u;
    if (has_effect) {
        if (detail_params.effect_params.z > 0.5) {
            let plane_distance = dot(
                detail_params.effect_plane.xyz,
                pbr_input.world_position.xyz,
            ) + detail_params.effect_plane.w;
            if (plane_distance < 0.0) {
                discard;
            }
        }
        effect_sample = textureSample(
            effect_texture,
            effect_sampler,
            effect_uv(pbr_input.world_position.xyz, pbr_input.N, pbr_input.V),
        );
        let effect_type = u32(detail_params.effect_params.y);
        if (effect_type == 1u) {
            pbr_input.material.base_color = vec4(
                pbr_input.material.base_color.rgb * effect_sample.rgb,
                pbr_input.material.base_color.a,
            );
        } else if (effect_type == 0u) {
            pbr_input.material.base_color = vec4(
                pbr_input.material.base_color.rgb + effect_sample.rgb,
                pbr_input.material.base_color.a,
            );
        } else if (effect_type == 3u) {
            pbr_input.material.base_color = vec4(
                mix(
                    pbr_input.material.base_color.rgb,
                    effect_sample.rgb,
                    effect_sample.a,
                ),
                pbr_input.material.base_color.a,
            );
        }
    }

    var gloss_value = 1.0;
    if (detail_params.texture_flags & 2u) != 0u {
        gloss_value = textureSample(gloss_texture, gloss_sampler, slot_uv(in, 3u)).r;
    }

    // Bump map: screen-space derivative of the authored height. This is an
    // approximation of the fixed-function bump stage; the luma scale/offset
    // and strength come from NiTexturingProperty.
    if (detail_params.texture_flags & 8u) != 0u {
        let height = textureSample(bump_texture, bump_sampler, slot_uv(in, 5u)).r
            * detail_params.texture_params.x + detail_params.texture_params.y;
        let dp = pbr_input.world_position.xyz;
        let perturbation = dpdx(dp) * dpdx(height) + dpdy(dp) * dpdy(height);
        pbr_input.N = normalize(
            pbr_input.N - perturbation * detail_params.texture_params.z,
        );
    }

    let legacy = detail_params.ambient_color.w != 0.0;
    if (!legacy && (detail_params.texture_flags & 2u) != 0u) {
        pbr_input.material.perceptual_roughness = mix(
            1.0,
            pbr_input.material.perceptual_roughness,
            gloss_value,
        );
    }
    if legacy {
        pbr_input.material.reflectance = vec3<f32>(0.0);
        pbr_input.diffuse_occlusion = vec3<f32>(0.0);
        pbr_input.specular_occlusion = 0.0;
        pbr_input.material.emissive = vec4<f32>(0.0);
    }

    if !alpha_test_pass(
        detail_params.alpha_test_function,
        detail_params.alpha_test_reference,
        pbr_input.material.base_color.a,
    ) {
        discard;
    }

    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );

    // NiShadeProperty bit 0 clear = hard/flat shading. Derive the face normal
    // from the world-position derivatives instead of using vertex normals.
    if (detail_params.render_flags & 2u) != 0u {
        // Framebuffer Y grows downward, so cross(dpdy, dpdx) points toward
        // the camera for a front face. Back faces need the opposite outward
        // normal.
        let dpdx = dpdx(pbr_input.world_position.xyz);
        let dpdy = dpdy(pbr_input.world_position.xyz);
        var face_normal = normalize(cross(dpdy, dpdx));
        if (!is_front) {
            face_normal = -face_normal;
        }
        pbr_input.N = face_normal;
    }

    var color = pbr_input.material.base_color;
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        color = apply_pbr_lighting(pbr_input);
        if legacy {
            let NdotV = max(dot(pbr_input.N, pbr_input.V), 0.0001);
            let diffuse_ambient = env_brdf_approx(
                detail_params.ambient_color.rgb * pbr_input.material.base_color.rgb,
                f_ab(1.0, NdotV),
            );
            let ambient_term =
                diffuse_ambient * (view_bindings::lights.ambient_color.rgb / LUX_PER_DIMMER);
            let emissive_term = detail_params.emissive_color.rgb * pbr_input.material.base_color.rgb;
            var specular_color = detail_params.specular_color.rgb * gloss_value;
            if (detail_params.render_flags & 1u) == 0u {
                specular_color = vec3<f32>(0.0);
            }
            let specular = authored_specular(
                pbr_input.world_position.xyz,
                pbr_input.N,
                pbr_input.V,
                specular_color,
                detail_params.specular_color.w,
                pbr_input.frag_coord.xy,
                pbr_input.is_orthographic,
            );
            let masked = masked_lighting(
                pbr_input.world_position.xyz,
                pbr_input.N,
                pbr_input.V,
                pbr_input.material.base_color.rgb,
                specular_color,
                detail_params.specular_color.w,
            );
            color = vec4<f32>(
                color.rgb + ambient_term + emissive_term + specular + masked,
                color.a,
            );
        }
    }
    if (has_effect && u32(detail_params.effect_params.y) == 2u) {
        color = vec4(color.rgb + effect_sample.rgb, color.a);
    }
    // Glow map: incandescence added after the lighting result.
    if (detail_params.texture_flags & 4u) != 0u {
        let glow = textureSample(glow_texture, glow_sampler, slot_uv(in, 4u)).rgb;
        color = vec4(color.rgb + glow, color.a);
    }
    // `Glass` / `ComplexGlassT`: reflection and refraction from the authored
    // cube map, a rainbow strip sampled by the view cosine and the authored
    // ambient term. The Rust plan only enables this for the authored Glass
    // shader name; it is not a per-asset branch.
    if (detail_params.glass_base_color.w > 0.5) {
        let N = normalize(pbr_input.N);
        let V = normalize(pbr_input.V);
        let cosine = clamp(dot(V, N), -1.0, 1.0);
        let sine = sqrt(max(0.0, 1.0 - cosine * cosine));
        let reflected = reflect(-V, N);
        let reflection = textureSample(
            env_cube_texture,
            env_cube_sampler,
            reflected,
        ).rgb;
        let sine2 = saturate(detail_params.glass_scales.z * sine);
        let cosine2 = sqrt(max(0.0, 1.0 - sine2 * sine2));
        let cross_vn = cross(V, N);
        var tangent = vec3<f32>(1.0, 0.0, 0.0);
        if (length(cross_vn) > 0.0001) {
            tangent = normalize(cross(cross_vn, N));
        }
        let refracted = -N * cosine2 + tangent * sine2;
        let refraction = textureSample(
            env_cube_texture,
            env_cube_sampler,
            refracted,
        ).rgb;
        let rainbow = textureSample(
            rainbow_texture,
            rainbow_sampler,
            vec2<f32>(
                pow(saturate(cosine), max(detail_params.glass_rainbow.x, 0.0001)),
                0.5,
            ),
        ).rgb;
        let base_color = detail_params.glass_base_color.rgb;
        let rain = detail_params.glass_rainbow.y * rainbow * base_color;
        let refl = detail_params.glass_scales.y * reflection;
        let refr = detail_params.glass_scales.x * refraction * base_color;
        let glass = sine * refl + (1.0 - sine2) * refr + sine2 * rain +
            vec3<f32>(detail_params.glass_scales.w);
        color = vec4<f32>(glass, color.a);
    }
    var result = main_pass_post_lighting_processing(pbr_input, color);
    // NiDitherProperty bit 0. Ordered 4x4 Bayer dither in the final 8-bit
    // range; this is a shader consumer, not a Bevy pipeline state.
    if (detail_params.render_flags & 4u) != 0u {
        var bayer: array<f32, 16> = array<f32, 16>(
            0.0, 8.0, 2.0, 10.0,
            12.0, 4.0, 14.0, 6.0,
            3.0, 11.0, 1.0, 9.0,
            15.0, 7.0, 13.0, 5.0,
        );
        let index = (u32(pbr_input.frag_coord.x) & 3u) * 4u +
            (u32(pbr_input.frag_coord.y) & 3u);
        let threshold = (bayer[index] / 16.0 - 0.5) / 255.0;
        result = vec4<f32>(
            clamp(
                result.rgb + vec3<f32>(threshold),
                vec3<f32>(0.0),
                vec3<f32>(1.0),
            ),
            result.a,
        );
    }
    return result;
}
