// NPLine / NPAniLine / PgLine / PgAniLine semantics: expand the mesh along
// its authored normals in object space and render the back faces with the
// line colour. The runtime mesh is already CPU-skinned, so the same shader
// covers static and animated characters without a second skin path.

import bevy_pbr::render::forward_io::Vertex;
import bevy_pbr::render::mesh_functions::{get_world_from_local, mesh_position_local_to_clip};

struct OutlineParams {
    color: vec4<f32>,
    width: f32,
    _padding: vec3<f32>,
};

@group(3) @binding(0) var<uniform> params: OutlineParams;

@vertex
fn vertex(in: Vertex) -> @builtin(position) vec4<f32> {
    let world = get_world_from_local(in.instance_index);
    // NIF normals are not guaranteed to be unit length; the authored line
    // size is an object-space distance, so normalize before expanding. A
    // zero normal keeps the vertex in place instead of producing NaN.
    var normal = vec3<f32>(0.0);
    if (length(in.normal) > 0.0001) {
        normal = normalize(in.normal);
    }
    let expanded = in.position + normal * params.width;
    return mesh_position_local_to_clip(world, vec4<f32>(expanded, 1.0));
}

@fragment
fn fragment(@builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    if front {
        discard;
    }
    return params.color;
}
