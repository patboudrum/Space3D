//! Planets scaled unevenly are ellipsoids: silhouette, shading, ring and atmosphere follow the
//! stretch (closed forms and the CPU surface of `space3d-spacekit`).

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_pathtracer::{PtCamera, PtPlanet, PtScene};
use space3d_spacekit::{LightKind, PlanetKind, PlanetParams, planet_surface};

const W: u32 = 64;
const H: u32 = 64;

fn camera(distance: f64) -> PtCamera {
    PtCamera::look_at(
        DVec3::new(0.0, 0.0, distance),
        DVec3::ZERO,
        DVec3::Y,
        30f64.to_radians(),
    )
}

fn sun(dir: DVec3) -> space3d_pathtracer::PtLight {
    light(LightKind::Sun, DVec3::ZERO, dir, |l| {
        l.intensity = 1.0;
        l.size = 0.0;
    })
}

fn plain(kind: PlanetKind, seed: u64) -> PlanetParams {
    PlanetParams {
        clouds: 0.0,
        city_lights: 0.0,
        relief: 0.0,
        atmosphere: 0.0,
        ..PlanetParams::new(kind, seed)
    }
}

/// The ray through the point `(x, y)` of a `size` x `size` image (pixel centres at `+ 0.5`).
fn ray_at(c: &PtCamera, size: u32, x: f64, y: f64) -> DVec3 {
    let tan = (c.fov_y * 0.5).tan();
    let nx = x / f64::from(size) * 2.0 - 1.0;
    let ny = 1.0 - y / f64::from(size) * 2.0;
    (c.forward + c.right * nx * tan + c.up * ny * tan).normalize()
}

fn ray(c: &PtCamera, x: u32, y: u32) -> DVec3 {
    ray_at(c, W, f64::from(x) + 0.5, f64::from(y) + 0.5)
}

/// Where the ray meets the ellipsoid `turn * scale * unit sphere` at the origin, in its own
/// space: `(local point, world outward normal)`.
fn hit(o: DVec3, d: DVec3, turn: DQuat, semi: DVec3) -> Option<(DVec3, DVec3)> {
    let (ol, dl) = (turn.inverse() * o / semi, turn.inverse() * d / semi);
    let a = dl.length_squared();
    let b = ol.dot(dl);
    let disc = b * b - a * (ol.length_squared() - 1.0);
    (disc > 0.0).then(|| {
        let p = (ol + dl * ((-b - disc.sqrt()) / a)) * semi;
        (p, turn * (p / (semi * semi)).normalize())
    })
}

#[test]
fn the_silhouette_of_an_ellipsoid_has_the_closed_form_size() {
    let Some(gpu) = device() else { return };
    let distance = 10.0;
    let cam = camera(distance);
    let tan = 15f64.to_radians().tan();
    let semi = DVec3::new(1.6, 0.8, 1.2);
    let quarter = std::f64::consts::FRAC_PI_2;
    // Each turn with the half-extents it puts along the world axes.
    for (turn, along) in [
        (DQuat::IDENTITY, semi),
        (DQuat::from_rotation_z(quarter), DVec3::new(0.8, 1.6, 1.2)),
        (DQuat::from_rotation_y(quarter), DVec3::new(1.2, 0.8, 1.6)),
    ] {
        let scene = PtScene {
            planets: vec![PtPlanet {
                planet: PlanetParams {
                    palette: [[0.0; 3]; 3],
                    ..plain(PlanetKind::Moon, 2)
                },
                world: DMat4::from_quat(turn) * DMat4::from_scale(semi),
                id: 0,
            }],
            sky: [1.0; 3],
            ..PtScene::default()
        };
        let image = render(&gpu, &scene, &cam, &options(W, H, 8));
        // A black planet against the sky: a pixel is the planet's when it is half dark.
        let covered = |x: u32, y: u32| image[(y * W + x) as usize][0] < 0.5;
        let area = (0..H)
            .flat_map(|y| (0..W).map(move |x| (x, y)))
            .filter(|&(x, y)| covered(x, y))
            .count() as f64;
        // The tangent cone from the eye: half-extent tan = a / sqrt(d^2 - c^2), c along the view.
        let depth = (distance * distance - along.z * along.z).sqrt();
        let px = f64::from(H) / 2.0 / tan;
        let (hx, hy) = (along.x / depth * px, along.y / depth * px);
        let expected = std::f64::consts::PI * hx * hy;
        assert!(
            (area - expected).abs() < 0.04 * expected,
            "{along:?}: {area} vs {expected}"
        );
        let row = (0..W).filter(|&x| covered(x, H / 2)).count() as f64;
        let column = (0..H).filter(|&y| covered(W / 2, y)).count() as f64;
        assert!(
            (row - 2.0 * hx).abs() < 1.6,
            "{along:?}: width {row} vs {}",
            2.0 * hx
        );
        assert!(
            (column - 2.0 * hy).abs() < 1.6,
            "{along:?}: height {column} vs {}",
            2.0 * hy
        );
    }
}

#[test]
fn an_ellipsoid_is_shaded_with_its_own_normal_and_map() {
    let Some(gpu) = device() else { return };
    let cam = camera(8.0);
    let to_sun = DVec3::new(0.8, 0.3, 0.52).normalize();
    let semi = DVec3::new(1.5, 0.9, 1.1);
    let turn = DQuat::from_euler(glam::EulerRot::XYZ, 0.4, -0.3, 0.5);
    for kind in [PlanetKind::Terrestrial, PlanetKind::Gas] {
        let planet = plain(kind, 11);
        let scene = PtScene {
            planets: vec![PtPlanet {
                planet,
                world: DMat4::from_quat(turn) * DMat4::from_scale(semi),
                id: 0,
            }],
            lights: vec![sun(-to_sun)],
            ..PtScene::default()
        };
        let image = render(&gpu, &scene, &cam, &options(W, H, 64));
        let (mut got, mut want, mut n) = ([0.0f64; 3], [0.0f64; 3], 0.0);
        for y in 0..H {
            for x in 0..W {
                let Some((local, normal)) = hit(cam.eye, ray(&cam, x, y), turn, semi)
                    .filter(|(_, n)| n.z > 0.93 && n.dot(to_sun) > 0.0)
                else {
                    continue;
                };
                let albedo =
                    planet_surface(&planet, (local / semi).normalize().as_vec3().to_array()).albedo;
                let p = image[(y * W + x) as usize];
                for k in 0..3 {
                    got[k] += f64::from(p[k]);
                    want[k] += f64::from(albedo[k]) * normal.dot(to_sun);
                }
                n += 1.0;
            }
        }
        assert!(n > 100.0, "{kind:?}: only {n} pixels");
        for k in 0..3 {
            let (g, w) = (got[k] / n, want[k] / n);
            assert!(
                (g - w).abs() < 0.10 * w.max(1e-3),
                "{kind:?} channel {k}: {g} vs {w}"
            );
        }
    }
}

#[test]
fn a_ring_follows_the_equator_of_the_stretched_planet() {
    let Some(gpu) = device() else { return };
    // Seen from above with the sun overhead, a planet stretched along `z` and the same one
    // turned a quarter turn about its axis (stretched along `x` before) are one picture: the
    // ring, 1.5 to 2.5 radii wide, is the same ellipse (3 to 5 units along `z`, 1.5 to 2.5
    // along `x`), not a circle sized by the first axis.
    let planet = PlanetParams {
        ring: 0.9,
        ring_inner: 1.5,
        ring_outer: 2.5,
        ..plain(PlanetKind::Gas, 8)
    };
    let cam = top_camera(14.0, 50.0);
    let picture = |world: DMat4| {
        let scene = PtScene {
            planets: vec![PtPlanet {
                planet,
                world,
                id: 0,
            }],
            lights: vec![sun(DVec3::NEG_Y)],
            ..PtScene::default()
        };
        render(&gpu, &scene, &cam, &options(W, H, 64))
    };
    let along_z = picture(DMat4::from_scale(DVec3::new(1.0, 1.0, 2.0)));
    let turned = picture(
        DMat4::from_rotation_y(std::f64::consts::FRAC_PI_2)
            * DMat4::from_scale(DVec3::new(2.0, 1.0, 1.0)),
    );
    // World units per pixel at the ring's plane; the planet's own footprint is left out.
    let unit = 14.0 * 25f64.to_radians().tan() / 32.0;
    let (mut diff, mut level, mut n) = (0.0f64, 0.0f64, 0.0);
    for y in 0..H {
        for x in 0..W {
            let wx = (f64::from(x) + 0.5 - 32.0) * unit;
            let wz = (f64::from(y) + 0.5 - 32.0) * unit;
            if wx * wx + wz * wz / 4.0 < 1.2 * 1.2 {
                continue;
            }
            let (a, b) = (
                along_z[(y * W + x) as usize][0],
                turned[(y * W + x) as usize][0],
            );
            diff += f64::from((a - b).abs());
            level += f64::from(a);
            n += 1.0;
        }
    }
    assert!(level / n > 0.02, "the ring should show: {}", level / n);
    assert!(diff < 0.03 * level, "{} vs {}", diff / n, level / n);
    // And it is that ellipse: on the ring at 2 along `x` and 4 along `z`, empty at 4 along `x`
    // (a circle of 3 to 5 units would be the other way round).
    let at = |wx: f64, wz: f64| {
        let (x, y) = ((wx / unit + 32.0) as u32, (wz / unit + 32.0) as u32);
        mean(&along_z, W, x - 1, y - 1, x + 2, y + 2)[0]
    };
    assert!(at(2.0, 0.0) > 0.02 && at(0.0, 4.0) > 0.02);
    assert!(at(4.0, 0.0) < 1e-3, "{}", at(4.0, 0.0));
}

#[test]
fn the_halo_of_a_flattened_planet_is_flattened_too() {
    let Some(gpu) = device() else { return };
    let cam = camera(12.0);
    let extents = |semi: DVec3| {
        let planet = PlanetParams {
            atmosphere: 1.0,
            ..plain(PlanetKind::Terrestrial, 5)
        };
        let scene = PtScene {
            planets: vec![PtPlanet {
                planet,
                world: DMat4::from_scale(semi),
                id: 0,
            }],
            // The sun behind it: the limb glows all around.
            lights: vec![sun(DVec3::Z)],
            ..PtScene::default()
        };
        let image = render(&gpu, &scene, &cam, &options(W, H, 32));
        let lit = |x: u32, y: u32| image[(y * W + x) as usize][0] > 1e-3;
        // How far the glow reaches along the middle row and column (it is a thin ring: the
        // outer edges are what the stretch moves).
        let reach = |n: u32, at: &dyn Fn(u32) -> bool| {
            let lit: Vec<u32> = (0..n).filter(|&i| at(i)).collect();
            f64::from(lit.last().unwrap_or(&0) - lit.first().unwrap_or(&0))
        };
        (reach(W, &|x| lit(x, H / 2)), reach(H, &|y| lit(W / 2, y)))
    };
    let (wide, tall) = extents(DVec3::new(1.4, 0.7, 1.4));
    assert!(wide > 20.0, "the halo should show: {wide}");
    assert!((tall / wide - 0.5).abs() < 0.08, "{tall} / {wide}");
    // A ball keeps a round halo (the check can tell the two apart).
    let (wide, tall) = extents(DVec3::splat(1.4));
    assert!((tall / wide - 1.0).abs() < 0.05, "{tall} / {wide}");
}

/// Optical depth of the halo along the ray (unit `d` from `o`) of an ellipsoid with the given
/// semi-axes and shell, integrated finely in the planet's unit space: the density falls with
/// the height in shell thicknesses, and a thickness is the shell's share of the planet's radius
/// towards that point (same model and constants as `pathtrace_atmo.wgsl`).
fn optical_depth(o: DVec3, d: DVec3, semi: DVec3, shell: f64) -> f64 {
    let (ou, du) = (o / semi, d / semi);
    let a = du.length_squared();
    let b = ou.dot(du);
    let disc = b * b - a * (ou.length_squared() - shell * shell);
    if disc <= 0.0 {
        return 0.0;
    }
    let (t0, t1) = (((-b - disc.sqrt()) / a).max(0.0), (-b + disc.sqrt()) / a);
    let steps = 4000;
    let ds = (t1 - t0) / f64::from(steps);
    (0..steps)
        .map(|i| {
            let pos = ou + du * (t0 + (f64::from(i) + 0.5) * ds);
            let r = pos.length();
            let alt = ((r - 1.0) / (shell - 1.0)).clamp(0.0, 1.0);
            let thickness = (shell - 1.0) * (semi * pos).length() / r;
            let air = (1.0 - alt) * ds * 2.5 / thickness;
            (-alt * 5.0).exp() * air + (-alt * 15.0).exp() * air * 0.3
        })
        .sum()
}

#[test]
fn the_halo_of_an_ellipsoid_dims_the_sky_by_its_own_thickness() {
    let Some(gpu) = device() else { return };
    // Without a light the halo only dims what is behind it: against a sky of 1 a pixel reads
    // `exp(-optical depth)`. The shell is thinner towards the poles of a flattened planet.
    const SIZE: u32 = 128;
    let semi = DVec3::new(1.0, 0.5, 1.0);
    // A white air extinguishes all colours alike (a tinted one dims the red channel less).
    let planet = PlanetParams {
        atmosphere: 1.0,
        atmosphere_color: [1.0; 3],
        ..plain(PlanetKind::Terrestrial, 5)
    };
    let shell = f64::from(space3d_spacekit::atmosphere_shell(planet.atmosphere));
    let scene = PtScene {
        planets: vec![PtPlanet {
            planet,
            world: DMat4::from_scale(semi),
            id: 0,
        }],
        sky: [1.0; 3],
        ..PtScene::default()
    };
    let cam = camera(6.0);
    let image = render(&gpu, &scene, &cam, &options(SIZE, SIZE, 16));
    // The middle column (the poles) and the middle row (the equator), outside the planet.
    let (mut got, mut want, mut used) = ([0.0f64; 2], [0.0f64; 2], [0; 2]);
    for (axis, line) in [(0, 0..SIZE), (1, 0..SIZE)] {
        for i in line {
            let (px, py) = if axis == 0 {
                (SIZE / 2, i)
            } else {
                (i, SIZE / 2)
            };
            let mut dim = 0.0;
            let mut blocked = false;
            for sy in 0..6 {
                for sx in 0..6 {
                    let (fx, fy) = (
                        f64::from(px) + (f64::from(sx) + 0.5) / 6.0,
                        f64::from(py) + (f64::from(sy) + 0.5) / 6.0,
                    );
                    let d = ray_at(&cam, SIZE, fx, fy);
                    blocked |= hit(cam.eye, d, DQuat::IDENTITY, semi).is_some();
                    dim += 1.0 - (-optical_depth(cam.eye, d, semi, shell)).exp();
                }
            }
            if blocked {
                continue;
            }
            let seen = f64::from(image[(py * SIZE + px) as usize][0]);
            got[axis] += 1.0 - seen;
            want[axis] += dim / 36.0;
            used[axis] += 1;
        }
    }
    for axis in 0..2 {
        assert!(
            used[axis] > 4 && want[axis] > 0.1,
            "axis {axis}: {used:?} {want:?}"
        );
        let (g, w) = (got[axis], want[axis]);
        assert!((g - w).abs() < 0.07 * w, "axis {axis}: {g} vs {w}");
    }
}

/// The picture of the docs: `SPACE3D_PT_DUMP=dir cargo test -p space3d-pathtracer --test
/// ellipsoids demo_ellipsoids -- --ignored` writes `p7.1d-ellipsoids.png` (the folder must
/// exist).
#[test]
#[ignore = "writes an image"]
fn demo_ellipsoids() {
    let Some(gpu) = device() else { return };
    let tilt = DMat4::from_quat(DQuat::from_euler(glam::EulerRot::XYZ, 0.3, 0.0, -0.2));
    let scene = PtScene {
        planets: vec![
            PtPlanet {
                planet: PlanetParams {
                    ring: 0.9,
                    ring_inner: 1.3,
                    ring_outer: 2.2,
                    ..PlanetParams::new(PlanetKind::Gas, 8)
                },
                world: DMat4::from_translation(DVec3::new(2.8, 0.2, -2.0))
                    * tilt
                    * DMat4::from_scale(DVec3::new(2.2, 1.9, 2.2)),
                id: 0,
            },
            PtPlanet {
                planet: PlanetParams::new(PlanetKind::Terrestrial, 21),
                world: DMat4::from_translation(DVec3::new(-3.0, -0.4, 2.5))
                    * DMat4::from_scale(DVec3::new(1.5, 0.75, 1.1)),
                id: 0,
            },
        ],
        lights: vec![sun(DVec3::new(0.7, -0.15, -0.45))],
        ..PtScene::default()
    };
    let cam = PtCamera::look_at(
        DVec3::new(1.0, 2.5, 13.0),
        DVec3::new(0.0, 0.0, 0.0),
        DVec3::Y,
        38f64.to_radians(),
    );
    let image = render(&gpu, &scene, &cam, &options(960, 540, 192));
    dump("p7.1d-ellipsoids", &image, 960);
}
