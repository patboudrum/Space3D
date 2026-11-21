//! The "Image" row of the material editor: pick from the library, load from a file, delete.

use space3d_core::{AddImage, ImageId, MaterialId, MaterialTarget, SceneImage};

use super::*;

fn picture(name: &str) -> SceneImage {
    SceneImage::new(name, 2, 1, vec![9; 8]).unwrap()
}

fn add_image(h: &mut Harness, name: &str) -> ImageId {
    let id = h.scene.allocate_image_id();
    h.history
        .execute(&mut h.scene, AddImage::new(id, picture(name)))
        .unwrap();
    id
}

fn add_material(h: &mut Harness, map: Option<ImageId>) -> MaterialId {
    let id = h.scene.allocate_material_id();
    let mut material = Material::new("Hull");
    material.base_map = map;
    let add = AddMaterial::new(id, material).assigned_to(MaterialTarget::object(h.node));
    h.history.execute(&mut h.scene, add).unwrap();
    id
}

fn has(h: &Harness, name: &str) -> bool {
    h.panel.marks.iter().any(|(n, _)| n == name)
}

#[test]
fn add_asks_for_a_picture_for_this_material() {
    let mut h = Harness::cube(vec![]);
    let id = add_material(&mut h, None);
    let at = h.centre("material-add-image");
    assert_eq!(h.click(at), vec![EditRequest::PickImage(id)]);
    assert!(
        !has(&h, "material-remove-image"),
        "no image, nothing to delete"
    );
}

#[test]
fn picking_an_image_of_the_library_is_one_material_edit() {
    let mut h = Harness::cube(vec![]);
    let (first, second) = (
        add_image(&mut h, "plates.png"),
        add_image(&mut h, "rust.png"),
    );
    let id = add_material(&mut h, Some(first));
    let at = h.centre("material-base-map");
    h.click(at);
    h.frame(vec![]);
    h.frame(vec![]);
    let item = h.rect(&format!("base-map-{}", second.raw())).center();
    let requests = h.click(item);
    let [EditRequest::SetMaterial { id: sent, material }] = &requests[..] else {
        panic!("expected one SetMaterial, got {requests:?}");
    };
    assert_eq!((*sent, material.base_map), (id, Some(second)));

    // "No image" clears it.
    let mut h = Harness::cube(vec![]);
    let image = add_image(&mut h, "plates.png");
    add_material(&mut h, Some(image));
    let at = h.centre("material-base-map");
    h.click(at);
    h.frame(vec![]);
    h.frame(vec![]);
    let none = h.rect("base-map-none").center();
    let requests = h.click(none);
    let [EditRequest::SetMaterial { material, .. }] = &requests[..] else {
        panic!("expected one SetMaterial, got {requests:?}");
    };
    assert_eq!(material.base_map, None);
}

#[test]
fn delete_removes_the_image_of_the_library() {
    let mut h = Harness::cube(vec![]);
    let image = add_image(&mut h, "plates.png");
    add_material(&mut h, Some(image));
    let at = h.centre("material-remove-image");
    assert_eq!(h.click(at), vec![EditRequest::RemoveImage(image)]);
}

#[test]
fn texts_exist_in_both_languages() {
    use crate::strings::{self, MatText};
    let texts = [
        MatText::BaseMap,
        MatText::BaseMapHint,
        MatText::NoImage,
        MatText::AddImage,
        MatText::AddImageHint,
        MatText::RemoveImage,
        MatText::RemoveImageHint,
    ];
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        for text in texts {
            let shown = strings::material(text);
            assert!(
                !shown.is_empty() && !shown.starts_with("mat-"),
                "{language:?} {shown}"
            );
        }
        assert!(strings::image_size(512, 256).contains("512"));
        assert!(!strings::add_image_title().starts_with("image-"));
    }
}
