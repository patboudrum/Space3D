//! Volumes of haze through the shell: adding, editing as one undo step, nesting.

use space3d_core::{LightKind, NodeKind, VolumeParams, VolumeShape};

use super::*;

fn shell() -> Shell {
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    Shell::new(Layouts::default(), gpu)
}

fn volume(shell: &Shell) -> VolumeParams {
    let id = shell.selection().expect("the new volume is selected");
    shell.scene().node(id).unwrap().volume.unwrap()
}

#[test]
fn adding_a_volume_selects_a_group_of_the_shape_above_the_ground() {
    for shape in VolumeShape::ALL {
        let mut shell = shell();
        shell.apply(EditRequest::AddVolume {
            shape,
            parent: None,
        });
        let id = shell.selection().unwrap();
        let node = shell.scene().node(id).unwrap();
        assert_eq!(node.kind, NodeKind::Group);
        assert!(node.light.is_none(), "a volume is never a light");
        assert_eq!(
            volume(&shell),
            VolumeParams {
                shape,
                ..VolumeParams::default()
            }
        );
        assert!(node.transform.translation.y > 1.0, "above the ground");
        assert!(
            node.transform.scale.min_element() > 1.0,
            "big enough to see"
        );
        assert_eq!(shell.scene().volumes().len(), 1);
        assert!(shell.edit_error.is_none() && shell.has_unsaved_changes());
    }
}

#[test]
fn editing_the_medium_is_one_undo_step_and_a_bad_value_is_reported() {
    let mut shell = shell();
    shell.apply(EditRequest::AddVolume {
        shape: VolumeShape::Sphere,
        parent: None,
    });
    let id = shell.selection().unwrap();
    let before = volume(&shell);
    let thick = VolumeParams {
        density: 3.0,
        color: [0.2, 0.2, 0.2],
        ..before
    };
    shell.apply(EditRequest::SetVolume(id, thick));
    assert_eq!(volume(&shell), thick);
    shell.undo();
    assert_eq!(volume(&shell), before, "colour and density in one step");
    shell.redo();
    assert_eq!(volume(&shell), thick);
    shell.apply(EditRequest::SetVolume(
        id,
        VolumeParams {
            density: f32::NAN,
            ..thick
        },
    ));
    assert!(shell.edit_error.is_some(), "refused and said so");
    assert_eq!(volume(&shell), thick, "the scene is untouched");
}

#[test]
fn a_volume_can_be_nested_and_a_light_is_not_a_volume() {
    let mut shell = shell();
    shell.apply(EditRequest::Add {
        kind: NodeKind::Group,
        parent: None,
    });
    let parent = shell.selection().unwrap();
    shell.apply(EditRequest::AddVolume {
        shape: VolumeShape::Box,
        parent: Some(parent),
    });
    let child = shell.selection().unwrap();
    assert_eq!(shell.scene().node(child).unwrap().parent, Some(parent));
    shell.apply(EditRequest::AddLight {
        kind: LightKind::Point,
        parent: None,
    });
    let lamp = shell.selection().unwrap();
    shell.apply(EditRequest::SetVolume(lamp, VolumeParams::default()));
    assert!(shell.edit_error.is_some(), "a light has no medium to set");
    assert_eq!(shell.scene().volumes().len(), 1);
}
