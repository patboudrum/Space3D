// Depth-only pass of the cascaded shadow maps: the scene's meshes seen from the key light. Group 0
// is the cascade's matrix (camera-relative position -> clip space of the map); group 1 is the
// object block of the main pass, of which only the model matrix (its first 64 bytes) is used.

struct Cascade {
    view_proj: mat4x4<f32>,
}

struct Object {
    model: mat4x4<f32>,
}

@group(0) @binding(0) var<uniform> cascade: Cascade;
@group(1) @binding(0) var<uniform> obj: Object;

@vertex
fn vs_shadow(@location(0) pos: vec3<f32>) -> @builtin(position) vec4<f32> {
    return cascade.view_proj * (obj.model * vec4<f32>(pos, 1.0));
}

// Instanced draw: the model matrix comes per instance (three rows, camera-relative).
struct InstIn {
    @location(5) row0: vec4<f32>,
    @location(6) row1: vec4<f32>,
    @location(7) row2: vec4<f32>,
}

@vertex
fn vs_shadow_instanced(@location(0) pos: vec3<f32>, inst: InstIn) -> @builtin(position) vec4<f32> {
    let p = vec4<f32>(pos, 1.0);
    let rel = vec3<f32>(dot(inst.row0, p), dot(inst.row1, p), dot(inst.row2, p));
    return cascade.view_proj * vec4<f32>(rel, 1.0);
}
