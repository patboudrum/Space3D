//! The import message names what came with the file.

use std::path::Path;

use space3d_i18n::{Language, set_language};
use space3d_io::ImportSummary;

use super::import_done;

fn summary() -> ImportSummary {
    ImportSummary {
        nodes: 2,
        meshes: 2,
        faces: 12,
        ..ImportSummary::default()
    }
}

#[test]
fn a_plain_import_has_no_note() {
    set_language(Language::En);
    assert_eq!(
        import_done(&summary(), Path::new("/x/ship.obj")),
        "Imported ship.obj: 2 objects, 12 faces."
    );
}

#[test]
fn materials_and_unresolved_materials_are_counted_in_both_languages() {
    let summary = ImportSummary {
        materials: 3,
        unresolved_materials: 2,
        ..summary()
    };
    set_language(Language::En);
    assert_eq!(
        import_done(&summary, Path::new("ship.obj")),
        "Imported ship.obj: 2 objects, 12 faces. 3 material(s) added. \
         2 material(s) not found: default look."
    );
    set_language(Language::Fr);
    assert_eq!(
        import_done(&summary, Path::new("ship.obj")),
        "ship.obj importé : 2 objets, 12 faces. 3 matériau(x) ajouté(s). \
         2 matériau(x) introuvable(s) : aspect par défaut."
    );
    set_language(Language::En);
}

#[test]
fn every_note_shows_up_once_and_in_order() {
    set_language(Language::En);
    let text = import_done(
        &ImportSummary {
            materials: 1,
            unresolved_materials: 1,
            uv_meshes: 1,
            shared_meshes: 1,
            repaired_meshes: 1,
            split_meshes: 1,
            dropped_faces: 1,
            ..summary()
        },
        Path::new("a.glb"),
    );
    let at = |needle: &str| {
        text.find(needle)
            .unwrap_or_else(|| panic!("{needle} in {text}"))
    };
    assert!(at("added") < at("not found") && at("not found") < at("texture coordinates"));
    assert!(at("texture coordinates") < at("instances") && at("instances") < at("repaired"));
    assert!(at("repaired") < at("beyond repair") && at("beyond repair") < at("degenerate"));
    assert!(!text.contains("import-note"), "{text}");
}

#[test]
fn lights_are_counted_in_both_languages_and_in_the_export_message() {
    let summary = ImportSummary {
        lights: 3,
        adjusted_lights: 1,
        ..summary()
    };
    set_language(Language::En);
    assert_eq!(
        import_done(&summary, Path::new("lit.glb")),
        "Imported lit.glb: 2 objects, 12 faces. 3 light(s) added. \
         1 light(s) adjusted (spot turned into a point light, value out of range)."
    );
    set_language(Language::Fr);
    assert_eq!(
        import_done(&summary, Path::new("lit.glb")),
        "lit.glb importé : 2 objets, 12 faces. 3 lumière(s) ajoutée(s). \
         1 lumière(s) adaptée(s) (projecteur en point, valeur hors limites)."
    );
    let exported = space3d_io::ExportSummary {
        meshes: 1,
        faces: 2,
        lights: 2,
        camera: false,
        images: 0,
    };
    assert_eq!(
        super::export_done(&exported, Path::new("a.glb")),
        "a.glb exporté : 1 maillages, 2 faces. 2 lumière(s) écrite(s)."
    );
    set_language(Language::En);
    assert_eq!(
        super::export_done(&exported, Path::new("a.glb")),
        "Exported a.glb: 1 meshes, 2 faces. 2 light(s) written."
    );
}

#[test]
fn the_camera_notes_are_translated() {
    let summary = ImportSummary {
        view_camera: true,
        ignored_cameras: 2,
        ..summary()
    };
    set_language(Language::En);
    assert_eq!(
        import_done(&summary, Path::new("c.glb")),
        "Imported c.glb: 2 objects, 12 faces. View placed on the file's camera. \
         2 other camera(s) ignored (only the first perspective one is used)."
    );
    set_language(Language::Fr);
    assert_eq!(
        import_done(&summary, Path::new("c.glb")),
        "c.glb importé : 2 objets, 12 faces. Vue placée sur la caméra du fichier. \
         2 autre(s) caméra(s) ignorée(s) (seule la première en perspective est reprise)."
    );
    set_language(Language::En);
}

#[test]
fn the_exported_camera_note_is_translated() {
    let exported = space3d_io::ExportSummary {
        meshes: 1,
        faces: 2,
        lights: 0,
        camera: true,
        images: 0,
    };
    set_language(Language::En);
    assert_eq!(
        super::export_done(&exported, Path::new("a.glb")),
        "Exported a.glb: 1 meshes, 2 faces. Current view written as a camera."
    );
    set_language(Language::Fr);
    assert_eq!(
        super::export_done(&exported, Path::new("a.glb")),
        "a.glb exporté : 1 maillages, 2 faces. Vue actuelle écrite comme caméra."
    );
    set_language(Language::En);
}

#[test]
fn texture_coordinates_are_counted_in_both_languages() {
    let summary = ImportSummary {
        uv_meshes: 2,
        ..summary()
    };
    set_language(Language::En);
    assert_eq!(
        import_done(&summary, Path::new("ship.obj")),
        "Imported ship.obj: 2 objects, 12 faces. 2 object(s) with their own texture coordinates (UVs)."
    );
    set_language(Language::Fr);
    assert_eq!(
        import_done(&summary, Path::new("ship.obj")),
        "ship.obj importé : 2 objets, 12 faces. 2 objet(s) avec leurs coordonnées de texture (UV)."
    );
    set_language(Language::En);
}

#[test]
fn texture_images_are_counted_in_both_languages() {
    let imported = ImportSummary {
        images: 2,
        skipped_images: 1,
        ..summary()
    };
    let exported = space3d_io::ExportSummary {
        meshes: 1,
        faces: 2,
        images: 3,
        ..Default::default()
    };
    set_language(Language::En);
    assert_eq!(
        import_done(&imported, Path::new("a.glb")),
        "Imported a.glb: 2 objects, 12 faces. 2 texture image(s) added. \
         1 material(s) without their texture (only PNG is read): plain colour."
    );
    assert_eq!(
        super::export_done(&exported, Path::new("a.glb")),
        "Exported a.glb: 1 meshes, 2 faces. 3 texture image(s) written."
    );
    set_language(Language::Fr);
    assert_eq!(
        import_done(&imported, Path::new("a.glb")),
        "a.glb importé : 2 objets, 12 faces. 2 image(s) de texture ajoutée(s). \
         1 matériau(x) sans leur texture (seul le PNG est lu) : couleur unie."
    );
    assert_eq!(
        super::export_done(&exported, Path::new("a.glb")),
        "a.glb exporté : 1 maillages, 2 faces. 3 image(s) de texture écrite(s)."
    );
    set_language(Language::En);
}
