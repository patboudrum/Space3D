// Uniform block shared by the viewport shaders. Everything is camera-relative (the eye is the
// origin), so f32 stays precise even when the scene is far from the world origin.
// Prepended to each viewport shader at pipeline-creation time.
struct Globals {
    view_proj: mat4x4<f32>, // rotation-only view * infinite-far reversed-Z projection
    right: vec4<f32>,       // xyz = camera right, w = tan(fov_y / 2) * aspect
    up: vec4<f32>,          // xyz = camera up, w = tan(fov_y / 2)
    forward: vec4<f32>,     // xyz = camera forward, w = near plane
    grid: vec4<f32>,        // x = spacing, yz = eye xz modulo 100 * spacing, w = LOD blend
    plane: vec4<f32>,       // x = grid plane height rel. to eye, yz = world axes xz rel. to eye, w = fade distance
    screen: vec4<f32>,      // xy = NDC units per pixel (2 / size), z = outline width in pixels
    light: vec4<f32>,       // xyz = direction towards the light
    spare: vec4<f32>,
}

@group(0) @binding(0) var<uniform> g: Globals;
