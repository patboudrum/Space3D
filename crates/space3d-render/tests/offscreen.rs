//! Headless GPU test: renders the viewport offscreen and inspects pixels.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_mesh::primitives;
use space3d_render::{Camera, DrawObject, ViewportRenderer};

#[test]
fn renders_lit_cube_and_grid_axes() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter available; skipping");
        return;
    };
    let mut renderer = ViewportRenderer::new(&device, &queue);
    renderer.set_world(&empty_world()); // a plain background: the corner test below needs it
    assert!(renderer.resize([W, H]), "first resize allocates");
    assert!(!renderer.resize([W, H]), "same size is a no-op");
    renderer.upload_mesh(CUBE, &primitives::cube(2.0).unwrap().flat_mesh());
    assert!(renderer.has_mesh(CUBE));
    renderer.render(&Camera::default(), &[cube_at(1.0, false, None)]);
    let img = read_rgba(&device, &queue, renderer.color_texture().expect("target"));

    // The cube sits at the centre of the default view and is clearly lit.
    let centre = pixel(&img, W / 2, H / 2);
    assert!(luma(centre) > 150, "cube not lit: {centre:?}");
    assert_eq!(centre[3], 255);

    // Far corner is (almost) background: much darker than the cube.
    let corner = pixel(&img, 1, 1);
    assert!(
        luma(corner) < luma(centre) / 2,
        "corner {corner:?} vs centre {centre:?}"
    );

    // The X axis is drawn in red somewhere on the ground plane.
    let has_red = (0..W * H).any(|i| {
        let p = pixel(&img, i % W, i / W);
        p[0] > p[1].saturating_add(40) && p[0] > p[2].saturating_add(40)
    });
    assert!(has_red, "no red X-axis pixels found");
}

#[test]
fn survives_extreme_camera_positions() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    for (target_x, distance) in [(1.0e9, 5.0), (0.0, 1e-3), (0.0, 1e11)] {
        let camera = Camera {
            target: glam::DVec3::new(target_x, 0.0, target_x),
            distance,
            ..Camera::default()
        };
        renderer.render(&camera, &[cube_at(0.0, true, Some(0))]);
    }
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
}

#[test]
fn objects_appear_move_away_and_unknown_meshes_are_skipped() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let empty = shot(&device, &queue, &mut renderer, &[]);
    let with_cube = shot(&device, &queue, &mut renderer, &[cube_at(1.0, false, None)]);
    assert!(
        changed_pixels(&empty, &with_cube) > 800,
        "the cube should cover a large part of the view"
    );

    // Same cube 300 units to the side (far outside the view), plus an object whose mesh was
    // never uploaded: nothing changes compared to the empty scene.
    let ghost = DrawObject {
        mesh: 99,
        ..cube_at(1.0, true, None)
    };
    let far = DrawObject {
        world: DMat4::from_translation(DVec3::new(300.0, 1.0, 0.0)),
        ..cube_at(1.0, false, None)
    };
    let img = shot(&device, &queue, &mut renderer, &[ghost, far]);
    assert_eq!(changed_pixels(&empty, &img), 0);
}

#[test]
fn selection_draws_an_outline_and_a_highlighted_face() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let read = |renderer: &ViewportRenderer| {
        read_rgba(&device, &queue, renderer.color_texture().expect("target"))
    };
    renderer.render(&Camera::default(), &[cube_at(1.0, false, None)]);
    assert_eq!(count_orange(&read(&renderer)), 0, "nothing selected");

    renderer.render(&Camera::default(), &[cube_at(1.0, true, None)]);
    let outlined = count_orange(&read(&renderer));
    assert!(outlined > 40, "selection outline missing ({outlined} px)");

    // Highlighting a face adds a large orange area on top of the outline.
    renderer.render(&Camera::default(), &[cube_at(1.0, true, Some(2))]);
    let highlighted = count_orange(&read(&renderer));
    assert!(
        highlighted > outlined + 100,
        "face highlight missing ({highlighted} vs {outlined})"
    );
}

#[test]
fn several_faces_can_be_highlighted_at_once() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let orange = |renderer: &mut ViewportRenderer, faces: &[u32]| {
        let object = DrawObject {
            faces: faces.iter().copied().collect(),
            ..cube_at(1.0, true, None)
        };
        renderer.render(&Camera::default(), &[object]);
        count_orange(&read_rgba(
            &device,
            &queue,
            renderer.color_texture().expect("target"),
        ))
    };
    let outline = orange(&mut renderer, &[]);
    let one = orange(&mut renderer, &[2]);
    let all = orange(&mut renderer, &[0, 1, 2, 3, 4, 5]);
    assert!(one > outline + 100, "one face: {one} vs {outline}");
    assert!(all > one + 100, "every face: {all} vs {one}");
    // Faces that do not exist (past the end of the bit set, or of the mesh) change nothing.
    assert_eq!(orange(&mut renderer, &[2, 6, 31, 5000]), one);
}

#[test]
fn mirror_faces_get_their_own_tint() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let mut shoot = |faces: &[u32], mirror: &[u32]| {
        let object = DrawObject {
            faces: faces.iter().copied().collect(),
            mirror_faces: mirror.iter().copied().collect(),
            ..cube_at(1.0, true, None)
        };
        shot(&device, &queue, &mut renderer, &[object])
    };
    let outline = shoot(&[], &[]);
    // Two faces the default camera sees.
    let seen: Vec<u32> = (0..6)
        .filter(|&f| changed_pixels(&outline, &shoot(&[f], &[])) > 100)
        .collect();
    let [a, b, ..] = seen[..] else {
        panic!("the camera should see two faces: {seen:?}");
    };
    // A mirror face is tinted, with no selected face at all (the first set is then empty)...
    let only = shoot(&[], &[a]);
    assert!(
        changed_pixels(&outline, &only) > 100,
        "mirror face not tinted"
    );
    // ... in another tint than a selected face, which the orange test sees.
    let base = count_orange(&outline); // the selection outline is orange too
    let added = |img: &[u8]| count_orange(img).saturating_sub(base);
    assert!(added(&only) < 20, "the mirror tint reads as orange");
    assert!(added(&shoot(&[a], &[])) > 100);
    assert_ne!(only, shoot(&[a], &[]));
    // Both sets at once tint different faces: swapping them swaps the tints.
    let ab = shoot(&[a], &[b]);
    assert_ne!(ab, shoot(&[b], &[a]));
    assert!(added(&ab) > 100 && added(&ab) < 3 * added(&shoot(&[a], &[])));
    assert!(
        changed_pixels(&ab, &shoot(&[a], &[])) > 100,
        "face b not tinted"
    );
    // A face in both sets shows the selected tint.
    assert_eq!(shoot(&[a], &[a]), shoot(&[a], &[]));
}

#[test]
fn highlighted_faces_are_told_apart_across_the_words_of_the_bit_set() {
    let Some((device, queue)) = device() else {
        return;
    };
    // A sphere of 16 segments: faces come 16 per ring, so blocks of 16 are rings, spread over
    // several 32-bit words of the bit set.
    let mut renderer = renderer_with_cube(&device, &queue);
    let sphere = space3d_mesh::primitives::uv_sphere(1.0, 16, 12).unwrap();
    let count = sphere.face_count() as u32;
    assert!(count > 128);
    renderer.upload_mesh(7, &sphere.flat_mesh());
    let mut shoot = |object: Option<(bool, Vec<u32>)>| {
        let objects: Vec<DrawObject> = object
            .map(|(selected, faces)| DrawObject {
                selected,
                faces: faces.into(),
                ..DrawObject::new(7, DMat4::from_translation(DVec3::new(0.0, 1.0, 0.0)))
            })
            .into_iter()
            .collect();
        renderer.render(&Camera::default(), &objects);
        read_rgba(&device, &queue, renderer.color_texture().expect("target"))
    };
    let coverage = changed_pixels(&shoot(Some((false, vec![]))), &shoot(None));
    let outline = shoot(Some((true, vec![])));
    let (even, odd): (Vec<u32>, Vec<u32>) = (0..count).partition(|f| (f / 16) % 2 == 0);
    let a = changed_pixels(&outline, &shoot(Some((true, even))));
    let b = changed_pixels(&outline, &shoot(Some((true, odd))));
    // Each pixel belongs to one face: the two halves tint disjoint pixels that together cover
    // the whole object, and neither is empty.
    let (coverage, total) = (coverage as f64, (a + b) as f64);
    assert!(
        a as f64 > 0.15 * coverage && b as f64 > 0.15 * coverage,
        "{a} {b} of {coverage}"
    );
    assert!(
        (total - coverage).abs() < 0.04 * coverage,
        "{a} + {b} vs {coverage}"
    );
}

#[test]
fn many_objects_grow_the_per_object_buffer() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let objects: Vec<DrawObject> = (0..100)
        .map(|i| DrawObject {
            world: DMat4::from_translation(DVec3::new(f64::from(i) * 3.0 - 150.0, 1.0, -20.0)),
            ..cube_at(1.0, i % 2 == 0, None)
        })
        .collect();
    renderer.render(&Camera::default(), &objects);
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
}

#[test]
fn open_surfaces_get_an_outline_too() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    renderer.upload_mesh(7, &primitives::plane(4.0, 4.0, 2, 2).unwrap().flat_mesh());
    let plane = DrawObject {
        selected: true,
        ..DrawObject::new(7, DMat4::IDENTITY)
    };
    renderer.render(&Camera::default(), &[plane]);
    let img = read_rgba(&device, &queue, renderer.color_texture().expect("target"));
    assert!(count_orange(&img) > 40, "plane outline missing");
}

#[test]
fn edited_meshes_render_and_unused_meshes_are_freed() {
    use space3d_mesh::{RegionMode, extrude_faces};

    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let cube = primitives::cube(2.0).unwrap();
    let top = cube
        .faces()
        .find(|&f| cube.face_normal(f).dot(DVec3::Y) > 0.99)
        .unwrap();
    let tall = extrude_faces(&cube, &[top], 2.0, RegionMode::Region).unwrap();
    const TALL: u64 = 1_001;
    renderer.upload_mesh(TALL, &tall.mesh.flat_mesh());

    let empty = shot(&device, &queue, &mut renderer, &[]);
    let plain = shot(&device, &queue, &mut renderer, &[cube_at(1.0, false, None)]);
    let edited = DrawObject {
        mesh: TALL,
        ..cube_at(1.0, false, None)
    };
    let stretched = shot(&device, &queue, &mut renderer, &[edited]);
    assert!(
        changed_pixels(&empty, &stretched) > changed_pixels(&empty, &plain) + 200,
        "the extruded block must cover clearly more of the view than the cube"
    );

    renderer.retain_meshes(|key| key == TALL);
    assert!(renderer.has_mesh(TALL));
    assert!(!renderer.has_mesh(CUBE), "unused buffers are released");
    let after = shot(&device, &queue, &mut renderer, &[cube_at(1.0, false, None)]);
    assert_eq!(
        changed_pixels(&empty, &after),
        0,
        "a freed mesh is skipped, not a crash"
    );
}
