//! The data passes of the tracer against the viewport's (P7.5): the same scene seen by the same
//! camera gives the same depth, normals, identifiers, emission and (about) the same occlusion,
//! so a compositor can take either. The two never agree on silhouettes to the pixel (the
//! rasteriser and the ray have different rules at an edge): every test counts the pixels that
//! disagree and bounds the share of them.

mod common;

use std::sync::Arc;

use common::device;
use glam::{DMat4, DQuat, DVec3};
use space3d_mesh::{FlatMesh, primitives};
use space3d_pathtracer::{
    AoOptions, DEFAULT_SMOOTH_ANGLE, Passes, PathTracer, PtCamera, PtMaterial, PtObject, PtScene,
    RenderOptions, srgb8,
};
use space3d_render::{
    Camera, DrawObject, ExportOptions, ExportStatus, Pass, ViewportRenderer, decode_depth,
    decode_id,
};
use space3d_spacekit::{AoParams, WorldParams};

const SIZE: [u32; 2] = [160, 100];
const CUBE: u64 = 1;
const SPHERE: u64 = 2;
const SLAB_ID: u32 = 3;
const BLOCK_ID: u32 = 7;
const BALL_ID: u32 = 9;
/// What the block emits: mid-range, so the 8-bit comparison is not two saturated values.
const GLOW: [f32; 3] = [0.5, 0.3, 0.1];
const AO_RADIUS: f32 = 1.0;

struct Setup {
    device: wgpu::Device,
    queue: wgpu::Queue,
    viewport: ViewportRenderer,
    cube: Arc<FlatMesh>,
    ball: Arc<FlatMesh>,
}

fn setup() -> Option<Setup> {
    let (device, queue) = device()?;
    let cube = Arc::new(primitives::cube(2.0).unwrap().flat_mesh());
    let ball = Arc::new(primitives::uv_sphere(1.0, 16, 8).unwrap().flat_mesh());
    let mut viewport = ViewportRenderer::new(&device, &queue);
    viewport.set_world(&WorldParams {
        star_density: 0.0,
        nebula_amount: 0.0,
        ..WorldParams::default()
    });
    viewport.resize(SIZE);
    viewport.upload_mesh(CUBE, &cube);
    viewport.upload_mesh(SPHERE, &ball);
    viewport.set_materials(&[space3d_render::MaterialParams {
        base_color: [0.0; 3],
        emission: GLOW,
        emission_strength: 1.0,
        ..space3d_render::MaterialParams::DEFAULT
    }]);
    viewport.set_ao(&AoParams {
        enabled: false,
        radius: AO_RADIUS,
        ..AoParams::default()
    });
    Some(Setup {
        device,
        queue,
        viewport,
        cube,
        ball,
    })
}

/// A slab, a glowing block standing on it and a ball beside it: the transforms of the three.
fn placements() -> [(DMat4, u32); 3] {
    let at = |scale: DVec3, turn: f64, at: DVec3| {
        DMat4::from_scale_rotation_translation(scale, DQuat::from_rotation_y(turn), at)
    };
    [
        (
            at(DVec3::new(3.0, 0.05, 3.0), 0.0, DVec3::new(0.0, -0.05, 0.0)),
            SLAB_ID,
        ),
        (
            at(DVec3::splat(0.5), 0.4, DVec3::new(-0.8, 0.5, 0.0)),
            BLOCK_ID,
        ),
        (
            at(DVec3::splat(0.6), 0.0, DVec3::new(0.9, 0.6, 0.3)),
            BALL_ID,
        ),
    ]
}

fn camera() -> Camera {
    Camera {
        target: DVec3::new(0.0, 0.6, 0.0),
        distance: 6.0,
        pitch: 0.5,
        ..Camera::default()
    }
}

fn pt_camera(c: &Camera) -> PtCamera {
    let (right, up, forward) = c.basis_f64();
    PtCamera {
        eye: c.eye(),
        right,
        up,
        forward,
        fov_y: c.fov_y,
    }
}

fn viewport_objects() -> Vec<DrawObject> {
    placements()
        .into_iter()
        .map(|(world, id)| {
            let mesh = if id == BALL_ID { SPHERE } else { CUBE };
            let mut o = DrawObject::new(mesh, world);
            o.id = id;
            o.material = u32::from(id == BLOCK_ID);
            o
        })
        .collect()
}

fn tracer_scene(s: &Setup, smooth_angle: f32) -> PtScene {
    let mut glow = PtMaterial::DEFAULT;
    glow.base_color = [0.0; 3];
    glow.emission = GLOW;
    PtScene {
        objects: placements()
            .into_iter()
            .map(|(world, id)| {
                let mesh = if id == BALL_ID { &s.ball } else { &s.cube };
                PtObject::new(mesh.clone(), world, u32::from(id == BLOCK_ID)).with_id(id)
            })
            .collect(),
        materials: vec![glow],
        smooth_angle,
        ..PtScene::default()
    }
}

/// The viewport's export of one pass, RGBA8 or 16-bit depth.
fn viewport_pass(s: &mut Setup, pass: Pass) -> Vec<u8> {
    let options = ExportOptions {
        samples: 1,
        pass,
        ..ExportOptions::new(SIZE)
    };
    let scene = (camera(), viewport_objects(), Vec::new());
    let mut job = s
        .viewport
        .begin_export(&options, scene, Vec::new())
        .expect("begin");
    while let ExportStatus::Running(_) = s.viewport.step_export(&mut job).expect("step") {}
    job.finish()
}

fn tracer_passes(s: &Setup, smooth_angle: f32) -> Passes {
    let tracer = PathTracer::new(&s.device, &s.queue);
    let options = RenderOptions {
        size: SIZE,
        samples: 1,
        ..RenderOptions::default()
    };
    tracer
        .passes(
            &tracer_scene(s, smooth_angle),
            &pt_camera(&camera()),
            &options,
        )
        .expect("passes")
}

fn count() -> usize {
    (SIZE[0] * SIZE[1]) as usize
}

fn viewport_ids(img: &[u8]) -> Vec<u32> {
    img.as_chunks::<4>()
        .0
        .iter()
        .map(|p| decode_id([p[0], p[1], p[2]]))
        .collect()
}

#[test]
fn the_ids_name_the_same_objects() {
    let Some(mut s) = setup() else { return };
    let ids = viewport_ids(&viewport_pass(&mut s, Pass::Id));
    let traced = tracer_passes(&s, 0.0).id;
    let differ = (0..count()).filter(|&i| ids[i] != traced[i]).count();
    // Only pixels on a silhouette may differ.
    eprintln!("ids: {differ} of {} differ", count());
    assert!(differ * 200 < count(), "{differ} of {} differ", count());
    for id in [SLAB_ID, BLOCK_ID, BALL_ID] {
        assert!(ids.contains(&id) && traced.contains(&id), "id {id}");
    }
}

#[test]
fn the_depths_agree_along_the_view_axis() {
    let Some(mut s) = setup() else { return };
    let ids = viewport_ids(&viewport_pass(&mut s, Pass::Id));
    let img = viewport_pass(&mut s, Pass::Depth);
    let traced = tracer_passes(&s, 0.0);
    let (mut worst, mut compared) = (0.0f32, 0);
    for i in 0..count() {
        // Where both see the same object, away from its edge.
        if ids[i] == 0 || ids[i] != traced.id[i] {
            continue;
        }
        let code = u16::from_be_bytes([img[i * 2], img[i * 2 + 1]]);
        let (a, b) = (decode_depth(code), traced.depth[i]);
        worst = worst.max((a - b).abs() / b);
        compared += 1;
    }
    assert!(compared > count() / 4, "compared {compared}");
    // 16 bits over 40 octaves: a code is a 0.04 % step.
    eprintln!("depth: worst {worst} over {compared}");
    assert!(worst < 0.001, "worst relative gap {worst}");
}

/// Cosine between the viewport's normal and the tracer's at each pixel where both see the same
/// object, with the id of that object.
fn normal_cosines(s: &mut Setup, smooth_angle: f32) -> Vec<(u32, f64)> {
    let ids = viewport_ids(&viewport_pass(s, Pass::Id));
    let img = viewport_pass(s, Pass::Normal);
    let traced = tracer_passes(s, smooth_angle);
    let mut out = Vec::new();
    for i in 0..count() {
        if ids[i] == 0 || ids[i] != traced.id[i] {
            continue;
        }
        let code = |c: usize| f64::from(img[i * 4 + c]) / 255.0 * 2.0 - 1.0;
        let v = DVec3::new(code(0), code(1), code(2)).normalize();
        let t = traced.normal[i].map(f64::from);
        out.push((ids[i], v.dot(DVec3::from_array(t))));
    }
    out
}

#[test]
fn the_normals_agree_when_both_shade_flat() {
    let Some(mut s) = setup() else { return };
    let cosines = normal_cosines(&mut s, 0.0);
    let mean = cosines.iter().map(|c| c.1).sum::<f64>() / cosines.len() as f64;
    let worst = cosines.iter().map(|c| c.1).fold(1.0, f64::min);
    eprintln!("normal: mean {mean}, worst {worst} over {}", cosines.len());
    assert!(cosines.len() > count() / 4, "{}", cosines.len());
    // The viewport stores them in 8 bits.
    assert!(mean > 0.9999, "mean cosine {mean}");
    assert!(worst > 0.999, "worst cosine {worst}");
}

#[test]
fn smoothing_only_moves_the_normals_of_curved_meshes() {
    // The viewport shades every mesh flat (`FlatMesh::normals` are the faces'); the tracer smooths
    // across edges flatter than the crease angle (ADR-0052), as the application asks. The passes
    // then differ on a coarse ball (its 16 x 8 facets are up to ~25 degrees off the smooth
    // normal) and nowhere else: flat faces and the cube's hard edges stay the viewport's.
    let Some(mut s) = setup() else { return };
    let cosines = normal_cosines(&mut s, DEFAULT_SMOOTH_ANGLE);
    let worst_of = |id: u32| {
        cosines
            .iter()
            .filter(|c| c.0 == id)
            .map(|c| c.1)
            .fold(1.0, f64::min)
    };
    for id in [SLAB_ID, BLOCK_ID] {
        assert!(worst_of(id) > 0.999, "id {id}: {}", worst_of(id));
    }
    let ball = worst_of(BALL_ID);
    eprintln!("smoothed ball: worst cosine {ball}");
    assert!((0.9..0.99).contains(&ball), "ball: {ball}");
}

#[test]
fn the_emission_agrees_in_eight_bits() {
    let Some(mut s) = setup() else { return };
    let ids = viewport_ids(&viewport_pass(&mut s, Pass::Id));
    let img = viewport_pass(&mut s, Pass::Emission);
    let traced = tracer_passes(&s, 0.0);
    let linear: Vec<[f32; 4]> = traced
        .emission
        .iter()
        .map(|e| [e[0], e[1], e[2], 1.0])
        .collect();
    let encoded = srgb8(&linear);
    let (mut compared, mut lit) = (0, 0);
    for i in 0..count() {
        if ids[i] != traced.id[i] {
            continue;
        }
        compared += 1;
        lit += usize::from(ids[i] == BLOCK_ID);
        for c in 0..3 {
            let (a, b) = (img[i * 4 + c], encoded[i * 4 + c]);
            assert!(a.abs_diff(b) <= 2, "pixel {i} channel {c}: {a} against {b}");
        }
    }
    assert!(compared > count() / 2 && lit > 100, "{compared}, {lit}");
}

#[test]
fn the_occlusion_darkens_the_same_places() {
    let Some(mut s) = setup() else { return };
    s.viewport.set_ao(&AoParams {
        enabled: true,
        radius: AO_RADIUS,
        quality: 3,
        ..AoParams::default()
    });
    let ids = viewport_ids(&viewport_pass(&mut s, Pass::Id));
    let img = viewport_pass(&mut s, Pass::Ao);
    let tracer = PathTracer::new(&s.device, &s.queue);
    let options = RenderOptions {
        size: SIZE,
        samples: 256,
        ..RenderOptions::default()
    };
    let traced = tracer
        .ambient_occlusion(
            &tracer_scene(&s, 0.0),
            &pt_camera(&camera()),
            &options,
            &AoOptions {
                radius: AO_RADIUS,
                intensity: 1.0,
            },
        )
        .expect("ao");
    // The viewport's is an sRGB-encoded grey: back to a visibility.
    let decode = |v: u8| {
        let c = f32::from(v) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let (mut gap, mut n) = (0.0f64, 0);
    let (mut sv, mut st, mut svv, mut stt, mut svt) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for i in 0..count() {
        if ids[i] == 0 {
            continue;
        }
        let (v, t) = (f64::from(decode(img[i * 4])), f64::from(traced[i]));
        gap += (v - t).abs();
        (sv, st, svv, stt, svt) = (sv + v, st + t, svv + v * v, stt + t * t, svt + v * t);
        n += 1;
    }
    let n = f64::from(n);
    let corr = (svt - sv * st / n) / ((svv - sv * sv / n) * (stt - st * st / n)).sqrt();
    eprintln!("ao: mean gap {:.4}, correlation {corr:.4}", gap / n);
    assert!(corr > 0.75, "correlation {corr}");
    assert!(gap / n < 0.08, "mean gap {}", gap / n);
}
