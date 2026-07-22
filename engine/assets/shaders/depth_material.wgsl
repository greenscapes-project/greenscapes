
#import bevy_pbr::mesh_view_bindings::view
#import bevy_pbr::mesh_bindings::mesh
#import bevy_pbr::mesh_functions::get_world_from_local
#import bevy_pbr::mesh_functions::mesh_position_local_to_clip
#import bevy_pbr::forward_io::VertexOutput

struct DepthParams {
    max_depth: f32,
    _pad: vec3<f32>,
};

@group(2) @binding(0) var<uniform> material: DepthParams;

@fragment
fn fragment(vertex_output: VertexOutput) -> @location(0) vec4<f32> {

    // View space position
    let view_pos = view.view_from_world * vec4<f32>(vertex_output.world_position);

    // Camera looks down -Z in view space, so "distance in front" is -z
    let linear = max(0.0, -view_pos.z);

    // Normalize to 0..1 for display
    let t = -clamp(linear / material.max_depth, 0.0, 1.0) + 1.0;

    return vec4<f32>(t, t, t, 1.0);
}
