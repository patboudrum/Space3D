//! Storage of the surface → material links of a generated node (format version 6).

use space3d_gen::Surface;

use super::ProjectError;
use crate::material::MaterialId;
use crate::scene::Scene;

/// `[surface id, material id]` pairs as written in the file.
pub(super) type SurfaceDoc = (String, u32);

pub(super) fn to_doc(links: &[(Surface, MaterialId)]) -> Vec<SurfaceDoc> {
    links
        .iter()
        .map(|&(surface, material)| (surface.id().to_owned(), material.raw()))
        .collect()
}

/// Reads the links back, refusing unknown surfaces, unknown materials and repeated surfaces.
pub(super) fn from_doc(
    scene: &Scene,
    node: u64,
    doc: &[SurfaceDoc],
) -> Result<Vec<(Surface, MaterialId)>, ProjectError> {
    let bad = |what: String| ProjectError::Invalid(format!("node {node} {what}"));
    let mut links: Vec<(Surface, MaterialId)> = Vec::with_capacity(doc.len());
    for (name, raw) in doc {
        let surface =
            Surface::from_id(name).ok_or_else(|| bad(format!("has unknown surface `{name}`")))?;
        let material = MaterialId::from_raw(*raw);
        if scene.material(material).is_none() {
            return Err(bad(format!("uses unknown material {raw} for `{name}`")));
        }
        if links.iter().any(|(s, _)| *s == surface) {
            return Err(bad(format!("lists surface `{name}` twice")));
        }
        links.push((surface, material));
    }
    Ok(links)
}
