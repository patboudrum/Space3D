//! The data passes (depth, normal, emission): exact where the answer is closed-form, sharp
//! (one ray per pixel, never an average of two surfaces) and independent of the tiling.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_mesh::primitives;
use space3d_pathtracer::{
    DEFAULT_SMOOTH_ANGLE, Passes, PathTracer, PtCamera, PtEmissionMap, PtHull, PtMaterial,
    PtObject, PtPlanet, PtScene, PtStar, RenderOptions,
};
use space3d_spacekit::{PlanetKind, PlanetParams, StarKind, StarParams};

const W: u32 = 64;
const H: u32 = 48;

fn passes(scene: &PtScene, camera: &PtCamera, tile: u32) -> Option<Passes> {
    let gpu = device()?;
    let tracer = PathTracer::new(&gpu.0, &gpu.1);
    let options = RenderOptions {
        tile,
        ..options(W, H, 1)
    };
    Some(tracer.passes(scene, camera, &options).expect("passes"))
}

fn at(p: &Passes, x: u32, y: u32) -> usize {
    (y * p.size[0] + x) as usize
}

fn near(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() <= tolerance
}

fn unit(v: [f32; 3]) -> DVec3 {
    DVec3::new(f64::from(v[0]), f64::from(v[1]), f64::from(v[2]))
}

fn front_camera(distance: f64) -> PtCamera {
    PtCamera::look_at(
        DVec3::new(0.0, 0.0, distance),
        DVec3::ZERO,
        DVec3::Y,
        40f64.to_radians(),
    )
}

#[test]
fn depth_is_along_the_axis_and_misses_are_empty() {
    // A wall facing the camera, narrower than the view: its depth is the same at the centre and
    // near the corner of the picture (the distance along the axis, not along the ray).
    let wall = flat(primitives::plane(12.0, 12.0, 1, 1));
    let scene = PtScene {
        objects: vec![PtObject::new(
            wall,
            DMat4::from_translation(DVec3::new(0.0, 0.0, -5.0))
                * DMat4::from_rotation_x(std::f64::consts::FRAC_PI_2),
            0,
        )],
        ..PtScene::default()
    };
    let Some(p) = passes(&scene, &front_camera(5.0), 256) else {
        return;
    };
    for (x, y) in [(W / 2, H / 2), (3, 3), (W - 4, H - 4)] {
        let i = at(&p, x, y);
        assert!(
            near(p.depth[i], 10.0, 1e-3),
            "depth {} at {x},{y}",
            p.depth[i]
        );
        let n = unit(p.normal[i]);
        assert!(near(n.z as f32, 1.0, 1e-4), "normal {n:?}");
        assert_eq!(p.emission[i], [0.0; 3]);
    }
    // Past the wall's edge (it is 12 wide, the view at 10 is 7.3 wide: shrink the wall instead).
    let small = flat(primitives::plane(2.0, 2.0, 1, 1));
    let scene = PtScene {
        objects: vec![PtObject::new(
            small,
            DMat4::from_rotation_x(std::f64::consts::FRAC_PI_2),
            0,
        )],
        ..PtScene::default()
    };
    let p = passes(&scene, &front_camera(5.0), 256).expect("gpu");
    let corner = at(&p, 1, 1);
    assert!(p.depth[corner].is_infinite());
    assert_eq!(p.normal[corner], [0.0; 3]);
    assert_eq!(p.emission[corner], [0.0; 3]);
    assert!(near(p.depth[at(&p, W / 2, H / 2)], 5.0, 1e-3));
}

#[test]
fn an_edge_is_sharp_and_the_tiling_changes_nothing() {
    // Two walls, one half the view in front of another: every depth is one of the two values.
    let near_wall = flat(primitives::plane(2.0, 12.0, 1, 1));
    let far_wall = flat(primitives::plane(40.0, 40.0, 1, 1));
    let face = DMat4::from_rotation_x(std::f64::consts::FRAC_PI_2);
    let scene = PtScene {
        objects: vec![
            PtObject::new(
                near_wall,
                DMat4::from_translation(DVec3::new(0.0, 0.0, 2.0)) * face,
                0,
            ),
            PtObject::new(
                far_wall,
                DMat4::from_translation(DVec3::new(0.0, 0.0, -3.0)) * face,
                0,
            ),
        ],
        ..PtScene::default()
    };
    let camera = front_camera(5.0);
    let Some(whole) = passes(&scene, &camera, 256) else {
        return;
    };
    let tiled = passes(&scene, &camera, 13).expect("gpu");
    assert_eq!(whole, tiled, "tile size changed a pixel");
    let (mut front, mut back) = (0, 0);
    for d in &whole.depth {
        if near(*d, 3.0, 1e-3) {
            front += 1;
        } else if near(*d, 8.0, 1e-3) {
            back += 1;
        } else {
            panic!("a depth between the two walls: {d}");
        }
    }
    assert!(front > 200 && back > 200, "{front} / {back}");
}

#[test]
fn the_normal_is_smooth_where_the_mesh_is_and_blind_to_the_hull() {
    let ball = flat(primitives::uv_sphere(1.0, 12, 6));
    let grooved = PtMaterial {
        hull: PtHull {
            plates: 1.0,
            plate_size: 0.3,
            line_width: 0.2,
            wear: 0.5,
            dirt: 0.5,
            ..PtHull::OFF
        },
        ..PtMaterial::DEFAULT
    };
    let build = |smooth: f32, materials: Vec<PtMaterial>, material: u32| PtScene {
        objects: vec![PtObject::new(ball.clone(), DMat4::IDENTITY, material)],
        materials,
        smooth_angle: smooth,
        ..PtScene::default()
    };
    let camera = front_camera(4.0);
    let Some(flat_normals) = passes(&build(0.0, vec![], 0), &camera, 256) else {
        return;
    };
    let smooth = passes(&build(DEFAULT_SMOOTH_ANGLE, vec![], 0), &camera, 256).expect("gpu");
    let hull = passes(&build(DEFAULT_SMOOTH_ANGLE, vec![grooved], 1), &camera, 256).expect("gpu");
    assert_eq!(
        smooth.normal, hull.normal,
        "the hull's grooves reached the normal pass"
    );
    // Against the true sphere: the smooth normal is close everywhere inside the disc, the
    // faceted one visibly off.
    let (mut smooth_err, mut flat_err, mut count) = (0.0f64, 0.0f64, 0);
    let c = &camera;
    let tan = (c.fov_y * 0.5).tan();
    for y in 0..H {
        for x in 0..W {
            let i = at(&smooth, x, y);
            if smooth.depth[i].is_infinite() {
                continue;
            }
            let nx = (f64::from(x) + 0.5) / f64::from(W) * 2.0 - 1.0;
            let ny = 1.0 - (f64::from(y) + 0.5) / f64::from(H) * 2.0;
            let d = (c.forward
                + c.right * (nx * tan * f64::from(W) / f64::from(H))
                + c.up * (ny * tan))
                .normalize();
            let b = c.eye.dot(d);
            let disc = b * b - (c.eye.length_squared() - 1.0);
            if disc <= 0.09 {
                continue; // near the silhouette the coarse mesh is not the sphere
            }
            let truth = (c.eye + d * (-b - disc.sqrt())).normalize();
            smooth_err += (1.0 - unit(smooth.normal[i]).dot(truth)).max(0.0);
            flat_err += (1.0 - unit(flat_normals.normal[i]).dot(truth)).max(0.0);
            count += 1;
            assert!(near(unit(smooth.normal[i]).length() as f32, 1.0, 1e-3));
        }
    }
    assert!(count > 300, "{count}");
    let (smooth_err, flat_err) = (smooth_err / f64::from(count), flat_err / f64::from(count));
    assert!(
        smooth_err < 0.004 && flat_err > 3.0 * smooth_err,
        "{smooth_err} vs {flat_err}"
    );
}

#[test]
fn emission_is_the_materials_own_light_sampled_sharp() {
    // A window wall: each pixel is either dark or the full emission, never in between.
    let wall = flat(primitives::plane(3.0, 3.0, 1, 1));
    let glow = PtMaterial {
        base_color: [0.0; 3],
        emission: [2.0, 1.0, 0.5],
        emission_map: PtEmissionMap {
            pattern: 2,
            cell_size: 0.3,
            aspect: 1.0,
            fill: 0.6,
            lit: 0.7,
            variation: 0.0,
            seed: 5,
        },
        ..PtMaterial::DEFAULT
    };
    let scene = PtScene {
        objects: vec![PtObject::new(
            wall,
            DMat4::from_rotation_x(std::f64::consts::FRAC_PI_2),
            1,
        )],
        materials: vec![glow],
        ..PtScene::default()
    };
    let Some(p) = passes(&scene, &front_camera(3.0), 256) else {
        return;
    };
    let (mut on, mut off) = (0, 0);
    for (e, d) in p.emission.iter().zip(&p.depth) {
        if d.is_infinite() {
            assert_eq!(*e, [0.0; 3]);
        } else if *e == [0.0; 3] {
            off += 1;
        } else {
            assert!(
                near(e[0], 2.0, 1e-4) && near(e[1], 1.0, 1e-4) && near(e[2], 0.5, 1e-4),
                "{e:?}"
            );
            on += 1;
        }
    }
    assert!(on > 100 && off > 100, "{on} lit / {off} dark");
}

#[test]
fn a_planet_is_a_sphere_a_ring_its_plane_and_a_star_glows() {
    let ringed = PlanetParams {
        ring: 1.0,
        ring_inner: 1.5,
        ring_outer: 2.5,
        city_lights: 0.0,
        ..PlanetParams::new(PlanetKind::Gas, 4)
    };
    let tilt = DMat4::from_rotation_x(-0.5);
    let scene = PtScene {
        planets: vec![PtPlanet {
            planet: ringed,
            world: tilt,
            id: 0,
        }],
        stars: vec![PtStar {
            star: StarParams {
                granulation: 0.0,
                ..StarParams::new(StarKind::Sun, 3)
            },
            world: DMat4::from_translation(DVec3::new(0.0, 6.0, -10.0))
                * DMat4::from_scale(DVec3::splat(0.8)),
            id: 0,
        }],
        ..PtScene::default()
    };
    let camera = front_camera(8.0);
    let Some(p) = passes(&scene, &camera, 256) else {
        return;
    };
    // Centre: the planet's near pole of the view, 7 from the eye, normal toward the camera.
    let c = at(&p, W / 2, H / 2);
    assert!(near(p.depth[c], 7.0, 5e-3), "{}", p.depth[c]);
    let n = unit(p.normal[c]);
    assert!(n.z > 0.99, "{n:?}");
    assert_eq!(p.emission[c], [0.0; 3]);
    // Somewhere on the ring: the normal is the plane's, whichever side the camera is on.
    let axis = tilt.transform_vector3(DVec3::Y);
    let ring = (0..H)
        .flat_map(|y| (0..W).map(move |x| (x, y)))
        .map(|(x, y)| at(&p, x, y))
        .filter(|&i| p.depth[i].is_finite() && unit(p.normal[i]).dot(axis).abs() > 0.9999)
        .count();
    assert!(ring > 100, "{ring} ring pixels");
    // The star: outward normal, positive emission, far behind.
    let star: Vec<usize> = (0..p.depth.len())
        .filter(|&i| p.emission[i][0] > 0.0)
        .collect();
    assert!(star.len() > 20, "{} star pixels", star.len());
    for &i in &star {
        assert!(p.depth[i] > 17.0 && p.depth[i] < 19.5, "{}", p.depth[i]);
        assert!((unit(p.normal[i]).length() - 1.0).abs() < 1e-3);
    }
}

#[test]
fn a_ring_counts_exactly_where_it_is_denser_than_a_half() {
    let planet = PlanetParams {
        ring: 1.0,
        ring_inner: 1.5,
        ring_outer: 2.5,
        ..PlanetParams::new(PlanetKind::Gas, 4)
    };
    let scene = PtScene {
        planets: vec![PtPlanet {
            planet,
            world: DMat4::IDENTITY,
            id: 0,
        }],
        ..PtScene::default()
    };
    // Straight down onto the ring's plane: pixel `(x, y)` meets it at a known radius.
    let camera = top_camera(8.0, 40.0);
    let Some(p) = passes(&scene, &camera, 256) else {
        return;
    };
    let tan = (camera.fov_y * 0.5).tan();
    let (mut solid, mut open) = (0, 0);
    for y in 0..H {
        for x in 0..W {
            let nx = (f64::from(x) + 0.5) / f64::from(W) * 2.0 - 1.0;
            let ny = 1.0 - (f64::from(y) + 0.5) / f64::from(H) * 2.0;
            let d = (camera.forward
                + camera.right * (nx * tan * f64::from(W) / f64::from(H))
                + camera.up * (ny * tan))
                .normalize();
            let hit = camera.eye - d * (camera.eye.y / d.y);
            let r = hit.length() as f32;
            let density = space3d_spacekit::ring_density(&planet, r);
            if !(1.55..2.45).contains(&r) || (density - 0.5).abs() < 0.03 {
                continue;
            }
            let i = at(&p, x, y);
            // Pixels on the planet's own disc are not the ring's business (r > 1.5 clears it).
            if density > 0.5 {
                assert!(
                    p.depth[i].is_finite() && near(p.depth[i], 8.0, 0.01),
                    "r {r}: {}",
                    p.depth[i]
                );
                assert!(unit(p.normal[i]).y.abs() > 0.9999);
                solid += 1;
            } else {
                assert!(
                    p.depth[i].is_infinite(),
                    "r {r}: density {density} but depth {}",
                    p.depth[i]
                );
                open += 1;
            }
        }
    }
    assert!(solid > 100 && open > 20, "{solid} solid / {open} open");
}
