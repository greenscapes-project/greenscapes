#import bevy_pbr::mesh_view_bindings
#import bevy_pbr::mesh_bindings
#import bevy_pbr::forward_io::VertexOutput

@group(2) @binding(0) var texture_front: texture_2d<f32>;
@group(2) @binding(1) var sampler_front: sampler;
@group(2) @binding(2) var texture_back: texture_2d<f32>;
@group(2) @binding(3) var sampler_back: sampler;
@group(2) @binding(4) var texture_left: texture_2d<f32>;
@group(2) @binding(5) var sampler_left: sampler;
@group(2) @binding(6) var texture_right: texture_2d<f32>;
@group(2) @binding(7) var sampler_right: sampler;
@group(2) @binding(8) var texture_up: texture_2d<f32>;
@group(2) @binding(9) var sampler_up: sampler;

fn project_face_uv(dir: vec3<f32>, forward: vec3<f32>, up_hint: vec3<f32>) -> vec2<f32> {
    // Match Bevy's look_at() conventions: build an orthonormal basis from (forward, up_hint).
    let f = normalize(forward);
    // Bevy's Transform::look_to uses:
    // back = -direction, right = up × back = direction × up, up = back × right = right × direction
    // So here, with `forward` == `direction`, we want:
    // right = forward × up, up = right × forward
    let r = normalize(cross(f, up_hint));
    let u = normalize(cross(r, f));

    // Perspective projection with 90° FOV: ndc = (x/z, y/z)
    let z = max(0.000001, dot(dir, f));
    let x = dot(dir, r) / z;
    let y = dot(dir, u) / z;

    let uu = clamp(x * 0.5 + 0.5, 0.0, 1.0);
    let vv = clamp(y * 0.5 + 0.5, 0.0, 1.0);
    return vec2<f32>(uu, vv);
}

@fragment
fn fragment(
    mesh: VertexOutput,
) -> @location(0) vec4<f32> {
    // The fullscreen quad UVs come from VertexOutput (which standard Material uses)
    // Bevy's default vertex shader for MeshMaterial3d passes uv at location 0?
    // Let's check VertexOutput definition in Bevy source or assume standard PBR.
    // Actually, for a standard Mesh2d or Mesh3d, VertexOutput contains `uv`.
    
    let uv = mesh.uv;

    // uv is 0..1. Map to -1..1
    // Invert Y because UV origin is usually top-left or bottom-left, but we want mathematical coords
    let c = vec2<f32>(uv.x * 2.0 - 1.0, (1.0 - uv.y) * 2.0 - 1.0);
    let r = length(c);

    if (r > 1.0) {
        // Outside the circle -> Black (Sky/Void)
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }

    // Fisheye projection (Equidistant): theta = r * PI/2
    let theta = r * 1.57079632679; 
    // let phi = atan2(c.y, c.x); 

    let sin_t = sin(theta);
    let cos_t = cos(theta);
    
    // Avoid divide by zero
    var dir = vec3<f32>(0.0, 1.0, 0.0);
    if (r > 0.001) {
        dir = vec3<f32>(
            sin_t * (c.x / r),
            cos_t,
            sin_t * (-c.y / r)
        );
    }

    let absX = abs(dir.x);
    let absY = abs(dir.y);
    let absZ = abs(dir.z);

    var color = vec4<f32>(0.0, 0.0, 0.0, 1.0);

    if (absY >= absX && absY >= absZ) {
        // Up face (camera looks +Y, with up vector -Z as in `src/main.rs`)
        let uv_face = project_face_uv(dir, vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, -1.0));
        color = textureSample(texture_up, sampler_up, vec2<f32>(uv_face.x, 1.0 - uv_face.y));
    } else if (absX >= absY && absX >= absZ) {
        if (dir.x > 0.0) {
            // Right face (+X), camera looks +X, up +Y
            let uv_face = project_face_uv(dir, vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0));
            color = textureSample(texture_right, sampler_right, vec2<f32>(uv_face.x, 1.0 - uv_face.y));
        } else {
            // Left face (-X), camera looks -X, up +Y
            let uv_face = project_face_uv(dir, vec3<f32>(-1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0));
            color = textureSample(texture_left, sampler_left, vec2<f32>(uv_face.x, 1.0 - uv_face.y));
        }
    } else {
        if (dir.z > 0.0) {
            // Back face (+Z), camera looks +Z, up +Y
            let uv_face = project_face_uv(dir, vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(0.0, 1.0, 0.0));
            color = textureSample(texture_back, sampler_back, vec2<f32>(uv_face.x, 1.0 - uv_face.y));
        } else {
            // Front face (-Z), camera looks -Z, up +Y
            let uv_face = project_face_uv(dir, vec3<f32>(0.0, 0.0, -1.0), vec3<f32>(0.0, 1.0, 0.0));
            color = textureSample(texture_front, sampler_front, vec2<f32>(uv_face.x, 1.0 - uv_face.y));
        }
    }

    return color;
}
