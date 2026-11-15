//! Headless GPU tests of the scene lamps in the volumes of haze (viewport): in a world whose own
//! light is cut, sun / point / area lamps light the haze as a CPU quadrature of the same integral
//! says, an area lamp only on its front side, and with the shadows on the haze cuts the light of
//! the first lamps.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_render::{Camera, DrawLight, DrawVolume, ViewportRenderer};
use space3d_spacekit::{
    LightKind, LightParams, ShadowParams, VolumeParams, VolumeShape, WorldParams, glow_anisotropy,
    lighting,
};

const EYE: DVec3 = DVec3::new(0.0, 2.0, 7.0);
const CENTRE: DVec3 = DVec3::new(0.0, 2.0, 1.0);
const RADIUS: f64 = 2.5;
const DENSITY: f64 = 0.6;
const ALBEDO: f64 = 0.8;

/// A world with no light of its own: only the lamps (and the ambient light) shine.
fn dark_world() -> WorldParams {
    WorldParams {
        light_intensity: 0.0,
        ..empty_world()
    }
}

struct Rig {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: ViewportRenderer,
}

impl Rig {
    fn new(world: &WorldParams) -> Option<Self> {
        let Some((device, queue)) = device() else {
            eprintln!("no GPU adapter available; skipping");
            return None;
        };
        let mut renderer = renderer_with_cube(&device, &queue);
        renderer.set_world(world);
        renderer.set_volumes(&[DrawVolume {
            params: VolumeParams {
                density: DENSITY as f32,
                color: [ALBEDO as f32; 3],
                glow: 0.0,
                shape: VolumeShape::Sphere,
                ..VolumeParams::default()
            },
            world: DMat4::from_scale_rotation_translation(
                DVec3::splat(RADIUS),
                DQuat::IDENTITY,
                CENTRE,
            ),
        }]);
        Some(Self {
            device,
            queue,
            renderer,
        })
    }

    /// The centre pixel, linear, with `lamps` and the shadows on or off.
    fn shoot(&mut self, lamps: &[DrawLight], shadows: bool) -> [f64; 3] {
        let camera = Camera {
            target: DVec3::new(0.0, 2.0, 0.0),
            yaw: 0.0,
            pitch: 0.0,
            ..Camera::default()
        };
        self.renderer.set_lights(lamps);
        self.renderer.set_shadows(&ShadowParams {
            enabled: shadows,
            ..ShadowParams::default()
        });
        self.renderer.render(&camera, &[]);
        let img = read_rgba(
            &self.device,
            &self.queue,
            self.renderer.color_texture().unwrap(),
        );
        let p = pixel(&img, W / 2, H / 2);
        [0, 1, 2].map(|c| to_linear(p[c]))
    }
}

fn to_linear(byte: u8) -> f64 {
    let c = f64::from(byte) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// A lamp of `kind` at `position` shining along `dir`.
fn lamp(
    kind: LightKind,
    position: DVec3,
    dir: DVec3,
    edit: impl Fn(&mut LightParams),
) -> DrawLight {
    let mut light = LightParams::new(kind);
    edit(&mut light);
    DrawLight {
        light,
        world: DMat4::from_rotation_translation(
            DQuat::from_rotation_arc(DVec3::NEG_Z, dir.normalize()),
            position,
        ),
    }
}

/// The centre pixel as a CPU quadrature of the same integral: the ray from the eye straight
/// down -Z through the sphere, scattering at each step the ambient light plus the lamps.
/// `shadowed`: the first two lamps are dimmed by the haze between the step and them.
fn expected(world: &WorldParams, lamps: &[DrawLight], shadowed: bool) -> [f64; 3] {
    let light = lighting(world);
    let g = f64::from(glow_anisotropy(0.0));
    let phase = |cos: f64| (1.0 - g * g) / (1.0 + g * g - 2.0 * g * cos).powf(1.5);
    let dir = DVec3::NEG_Z;
    let (t_in, t_out) = (6.0 - RADIUS, 6.0 + RADIUS);
    let steps = 4000;
    let dt = (t_out - t_in) / f64::from(steps);
    let mut out = [0.0; 3];
    let mut trans = 1.0;
    for i in 0..steps {
        let x = EYE + dir * (t_in + (f64::from(i) + 0.5) * dt);
        let absorbed = 1.0 - (-DENSITY * dt).exp();
        let mut lit =
            [0, 1, 2].map(|c| 0.5 * f64::from(light.ambient_down[c] + light.ambient_up[c]));
        for (j, l) in lamps.iter().enumerate() {
            let shine = (-l.world.z_axis.truncate()).normalize();
            let (to_lamp, dist, mut falloff) = match l.light.kind {
                LightKind::Sun => (-shine, 1e18, 1.0),
                kind => {
                    let to = l.world.w_axis.truncate() - x;
                    let dist = to.length();
                    let dir = to / dist;
                    let mut radius = f64::from(l.light.size);
                    let mut one_sided = 1.0;
                    if kind == LightKind::Area {
                        radius = 0.5 * f64::from(l.light.size * l.light.height).sqrt();
                        one_sided = shine.dot(-dir).max(0.0);
                    }
                    (
                        dir,
                        dist,
                        one_sided / (dist * dist).max(radius * radius + 0.01),
                    )
                }
            };
            if shadowed && j < 2 {
                let local = (x - CENTRE) / RADIUS;
                let h = local.dot(to_lamp);
                let exit = (-h + (h * h - (local.length_squared() - 1.0)).max(0.0).sqrt()) * RADIUS;
                falloff *= (-DENSITY * exit.min(dist)).exp();
            }
            let scatter = falloff * phase(dir.dot(to_lamp));
            for (value, radiance) in lit.iter_mut().zip(l.light.radiance()) {
                *value += f64::from(radiance) * scatter;
            }
        }
        for (total, value) in out.iter_mut().zip(lit) {
            *total += ALBEDO * trans * absorbed * value;
        }
        trans *= 1.0 - absorbed;
    }
    out
}

fn assert_close(got: [f64; 3], want: [f64; 3], tolerance: f64, what: &str) {
    for c in 0..3 {
        assert!(want[c] < 0.95, "{what}: the test needs an unclipped value");
        assert!(
            (got[c] - want[c]).abs() < tolerance,
            "{what}, channel {c}: {:.3} vs {:.3}",
            got[c],
            want[c]
        );
    }
}

#[test]
fn a_point_lamp_lights_the_haze_with_the_inverse_square_law() {
    let world = dark_world();
    let Some(mut rig) = Rig::new(&world) else {
        return;
    };
    let dark = rig.shoot(&[], false);
    let near = lamp(
        LightKind::Point,
        CENTRE + DVec3::new(0.0, 4.0, 0.0),
        DVec3::NEG_Y,
        |l| {
            l.intensity = 6.0;
            l.size = 0.2;
        },
    );
    let lit = rig.shoot(&[near], false);
    assert_close(lit, expected(&world, &[near], false), 0.04, "point lamp");
    assert!(lit[1] - dark[1] > 0.08, "the lamp must matter here");
    // Twice as far, a quarter of the light (the ambient part stays).
    let far = lamp(
        LightKind::Point,
        CENTRE + DVec3::new(0.0, 8.0, 0.0),
        DVec3::NEG_Y,
        |l| {
            l.intensity = 6.0;
            l.size = 0.2;
        },
    );
    let dimmer = rig.shoot(&[far], false);
    assert_close(dimmer, expected(&world, &[far], false), 0.04, "far lamp");
    assert!(dimmer[1] < lit[1]);
}

#[test]
fn a_sun_lamp_lights_the_haze_without_falloff() {
    let world = dark_world();
    let Some(mut rig) = Rig::new(&world) else {
        return;
    };
    let sun = lamp(
        LightKind::Sun,
        DVec3::ZERO,
        DVec3::new(0.3, -1.0, -0.4),
        |l| l.intensity = 0.6,
    );
    let lit = rig.shoot(&[sun], false);
    assert_close(lit, expected(&world, &[sun], false), 0.04, "sun lamp");
}

#[test]
fn an_area_lamp_only_lights_the_haze_on_its_front_side() {
    let world = dark_world();
    let Some(mut rig) = Rig::new(&world) else {
        return;
    };
    let above = CENTRE + DVec3::new(0.0, 4.0, 0.0);
    let facing = lamp(LightKind::Area, above, DVec3::NEG_Y, |l| {
        l.intensity = 8.0;
        l.size = 1.0;
        l.height = 1.0;
    });
    let away = lamp(LightKind::Area, above, DVec3::Y, |l| {
        l.intensity = 8.0;
        l.size = 1.0;
        l.height = 1.0;
    });
    let dark = rig.shoot(&[], false);
    let front = rig.shoot(&[facing], false);
    let back = rig.shoot(&[away], false);
    assert_close(front, expected(&world, &[facing], false), 0.04, "front");
    for c in 0..3 {
        assert!(
            (back[c] - dark[c]).abs() < 0.01,
            "the back of the lamp is dark: {} vs {}",
            back[c],
            dark[c]
        );
    }
}

#[test]
fn with_the_shadows_on_the_haze_cuts_the_light_of_a_lamp() {
    let world = dark_world();
    let Some(mut rig) = Rig::new(&world) else {
        return;
    };
    // Below the sphere, looking up through the haze: the far lamps' light crosses the sphere.
    let below = lamp(
        LightKind::Point,
        CENTRE + DVec3::new(0.0, -4.0, -3.0),
        DVec3::Y,
        |l| {
            l.intensity = 10.0;
            l.size = 0.2;
        },
    );
    let on = rig.shoot(&[below], true);
    let off = rig.shoot(&[below], false);
    assert_close(on, expected(&world, &[below], true), 0.04, "shadows on");
    assert_close(off, expected(&world, &[below], false), 0.04, "shadows off");
    assert!(off[1] - on[1] > 0.03, "the haze's shadow must matter here");
}
