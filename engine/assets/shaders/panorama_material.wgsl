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
    // Match Bevy Transform::look_to basis:
    // right = forward × up_hint, up = right × forward
    let f = normalize(forward);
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
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    // 360° panorama of the upper hemisphere (zenith -> horizon).
    // u: azimuth (yaw) in [-pi, pi]
    // v: polar angle theta in [0, pi/2], where theta=0 is zenith (+Y) and theta=pi/2 is horizon.
    let uv = mesh.uv;

    let pi = 3.14159265359;
    let phi = uv.x * (2.0 * pi) - pi;
    let theta = uv.y * (0.5 * pi);

    let sin_t = sin(theta);
    let cos_t = cos(theta);

    // World: +Y up, -Z forward. phi=0 => forward (-Z).
    let dir = vec3<f32>(
        sin_t * sin(phi),
        cos_t,
        -sin_t * cos(phi)
    );

    let absX = abs(dir.x);
    let absY = abs(dir.y);
    let absZ = abs(dir.z);

    var color = vec4<f32>(0.0, 0.0, 0.0, 1.0);

    if (absY >= absX && absY >= absZ) {
        // Up face (+Y) uses up vector -Z, same as in `src/main.rs`
        let uv_face = project_face_uv(dir, vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, -1.0));
        color = textureSample(texture_up, sampler_up, vec2<f32>(uv_face.x, 1.0 - uv_face.y));
    } else if (absX >= absY && absX >= absZ) {
        if (dir.x > 0.0) {
            let uv_face = project_face_uv(dir, vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0));
            color = textureSample(texture_right, sampler_right, vec2<f32>(uv_face.x, 1.0 - uv_face.y));
        } else {
            let uv_face = project_face_uv(dir, vec3<f32>(-1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0));
            color = textureSample(texture_left, sampler_left, vec2<f32>(uv_face.x, 1.0 - uv_face.y));
        }
    } else {
        if (dir.z > 0.0) {
            let uv_face = project_face_uv(dir, vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(0.0, 1.0, 0.0));
            color = textureSample(texture_back, sampler_back, vec2<f32>(uv_face.x, 1.0 - uv_face.y));
        } else {
            let uv_face = project_face_uv(dir, vec3<f32>(0.0, 0.0, -1.0), vec3<f32>(0.0, 1.0, 0.0));
            color = textureSample(texture_front, sampler_front, vec2<f32>(uv_face.x, 1.0 - uv_face.y));
        }
    }

    return color;
}


