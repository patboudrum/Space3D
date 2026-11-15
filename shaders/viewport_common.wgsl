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
    light: vec4<f32>,       // xyz = direction towards the key light
    key_color: vec4<f32>,   // rgb = key light colour (already scaled by the world's light intensity)
    ambient_down: vec4<f32>, // rgb = ambient light for surfaces facing down
    ambient_up: vec4<f32>,  // rgb = ambient light for surfaces facing up
    sky0: vec4<f32>,        // xyz = seed offset of the noise, w = star density
    sky1: vec4<f32>,        // x = star brightness, y = nebula amount, z = nebula scale, w = nebula glow
    pal0: vec4<f32>,        // rgb = nebula palette
    pal1: vec4<f32>,
    pal2: vec4<f32>,
    lens: vec4<f32>,        // x = focus distance, y = blur radius at infinity (px), z = largest blur (px), w = depth of field on
    fog0: vec4<f32>,        // rgb = fog colour, w = glow towards the key light
    fog1: vec4<f32>,        // x = density at the eye, y = 1 / scale height, z = share over the sky, w = fog on
    fog2: vec4<f32>,        // x = share of the glow that shadows block (light shafts), y = noise amount (0 = none), z = 1 / noise cell size, w = noise octaves
    fog3: vec4<f32>,        // xyz = noise coordinates of the camera, w = largest noise factor
    light_count: vec4<f32>, // x = number of scene lights
    lights: array<SceneLight, 8>,
    shadow0: vec4<f32>,     // x = shadows on, y = strength, z = filter radius (texels), w = bias (texels)
    shadow_splits: vec4<f32>, // far edge of each cascade, along the view axis
    shadow_texel: vec4<f32>,  // side of a texel of each cascade, in world units
    shadow_range: vec4<f32>,  // depth range of each cascade, in world units
    shadow1: vec4<f32>,     // x = number of cascades, y = 1 / map size, z = where the fade-out starts (share of the last split)
    cascades: array<mat4x4<f32>, 4>, // camera-relative position -> clip space of each map
    ao0: vec4<f32>,         // x = ambient occlusion on, y = radius (scene units), z = intensity, w = quality (1..3)
    post0: vec4<f32>,       // xy = TAA jitter in NDC units, z = frame counter for the noise (0 without TAA)
    post1: vec4<f32>,       // x = bloom threshold, y = intensity, z = spread, w = bloom on
    win0: vec4<f32>,        // export tile: ndc of the whole image = ndc * xy + zw (1, 1, 0, 0 when the target is the image)
    win1: vec4<f32>,        // xy = pixel of the whole image under the target's top-left corner
    pass0: vec4<f32>,       // x = what a data pass writes: 0 normal, 1 object ID, 2 emission (see aov.wgsl)
    casters: array<Caster, 8>, // the bodies that may shade another planet's halo (see casters.rs)
    lamp_shadow: array<vec4<f32>, 2>, // per lamp slot: x = nearest distance (a sun: number of cascades), y = map side, z = first layer, w = 1 with a cube of maps, 2 with a sun's cascades (lamp_shadow.rs)
    sun_shadow: array<SunShadow, 2>,  // per lamp slot: the cascades of a sun (sun_shadow.rs)
}

// The cascades of a sun lamp, as `shadow_splits` .. `cascades` are those of the key light.
struct SunShadow {
    splits: vec4<f32>,
    texel: vec4<f32>,
    range: vec4<f32>,
    cascades: array<mat4x4<f32>, 4>,
}

// A body that can shade the halo of another planet: an ellipsoid (the node's axes and centre,
// camera-relative) and the ring it may carry.
struct Caster {
    axis0: vec4<f32>,  // xyz = first axis of the body (its length is the semi-axis)
    axis1: vec4<f32>,  // the second axis; the ring's plane is perpendicular to it
    axis2: vec4<f32>,
    centre: vec4<f32>, // xyz = centre relative to the eye
    ring: vec4<f32>,   // as `ring0` of the object block: x = opacity (0 = no ring), y = inner radius, z = outer radius (body radii)
    seed: vec4<f32>,   // as `planet0` of the object block: yzw = seed offset of the ring's bands
}

// NDC of the pixel in the whole image, from its NDC in the target (the same except in an export tile).
fn full_ndc(ndc: vec2<f32>) -> vec2<f32> {
    return ndc * g.win0.xy + g.win0.zw;
}

// A scene light (see `lights.rs`).
struct SceneLight {
    place: vec4<f32>,  // sun: xyz = direction towards the light; else position relative to the eye; w = kind (0 sun, 1 point, 2 area)
    color: vec4<f32>,  // rgb = colour * intensity, w = size (sun: diameter in degrees, point: radius, area: width)
    shine: vec4<f32>,  // xyz = direction the light shines along, w = area height
    width: vec4<f32>,  // xyz = area width axis
}

@group(0) @binding(0) var<uniform> g: Globals;
