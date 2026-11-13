//! Details shared by the building kinds: lit windows on vertical faces, trim bands, antennas and
//! a tapered box. Every part is its own closed shell, like the ship's details.

use glam::{DMat4, DVec3};
use space3d_mesh::primitives::cuboid;
use space3d_mesh::{HalfEdgeMesh, MeshError};

use crate::parts::MeshBuilder;
use crate::rng::GenRng;
use crate::surface::Surface;

/// Most windows a whole building may carry; it bounds face counts whatever the size.
pub(crate) const WINDOW_BUDGET: usize = 2400;
/// Window grid pitch on a face (a face never gets a finer grid than this).
const CELL_W: f64 = 1.2;
const CELL_H: f64 = 1.6;
/// How far a window box stands out of / sinks into the wall.
const LIFT: f64 = 0.1;
const SINK: f64 = 0.05;

/// A vertical rectangle of a building on which windows can be placed.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Face {
    /// Centre of the rectangle.
    pub centre: DVec3,
    /// Horizontal outward unit normal.
    pub normal: DVec3,
    pub width: f64,
    pub height: f64,
}

/// The four vertical sides of the axis-aligned box `size` centred on `centre`.
pub(crate) fn box_sides(centre: DVec3, size: DVec3) -> [Face; 4] {
    let h = size * 0.5;
    let face = |normal: DVec3, offset: DVec3, width: f64| Face {
        centre: centre + offset,
        normal,
        width,
        height: size.y,
    };
    [
        face(DVec3::X, DVec3::new(h.x, 0.0, 0.0), size.z),
        face(DVec3::NEG_X, DVec3::new(-h.x, 0.0, 0.0), size.z),
        face(DVec3::Z, DVec3::new(0.0, 0.0, h.z), size.x),
        face(DVec3::NEG_Z, DVec3::new(0.0, 0.0, -h.z), size.x),
    ]
}

/// Lit windows on `faces`: a grid per face, each cell lit with probability `density`.
///
/// The grid is as fine as [`CELL_W`] × [`CELL_H`] allows but coarsens so that the whole call
/// stays within [`WINDOW_BUDGET`]; the ground row stays dark on tall faces. One random
/// sub-stream per face.
pub(crate) fn windows(
    builder: &mut MeshBuilder,
    faces: &[Face],
    density: f64,
    rng: &GenRng,
) -> Result<(), MeshError> {
    if density <= 0.0 || faces.is_empty() {
        return Ok(());
    }
    let cap = (WINDOW_BUDGET / faces.len()).max(1) as u64;
    for (k, face) in faces.iter().enumerate() {
        let mut r = rng.fork("window", k as u64);
        let mut cols = ((face.width / CELL_W) as u64).max(1);
        let mut rows = ((face.height / CELL_H) as u64).max(1);
        while cols * rows > cap && (cols > 1 || rows > 1) {
            if rows >= cols {
                rows = rows.div_ceil(2);
            } else {
                cols = cols.div_ceil(2);
            }
        }
        let (pu, pv) = (face.width / cols as f64, face.height / rows as f64);
        let window = cuboid(DVec3::new(pu * 0.5, pv * 0.55, LIFT + SINK))?;
        let (v, n) = (DVec3::Y, face.normal);
        let u = v.cross(n);
        let corner = face.centre - u * (face.width * 0.5) - v * (face.height * 0.5);
        for row in 0..rows {
            for col in 0..cols {
                let lit = r.chance(density);
                if !lit || (row == 0 && rows > 2) {
                    continue;
                }
                let at = corner
                    + u * ((col as f64 + 0.5) * pu)
                    + v * ((row as f64 + 0.5) * pv)
                    + n * ((LIFT - SINK) * 0.5);
                let frame =
                    DMat4::from_cols(u.extend(0.0), v.extend(0.0), n.extend(0.0), at.extend(1.0));
                builder.push_as(&window, frame, Surface::Window);
            }
        }
    }
    Ok(())
}

/// A trim box of `size` centred on `centre`.
pub(crate) fn trim(builder: &mut MeshBuilder, centre: DVec3, size: DVec3) -> Result<(), MeshError> {
    builder.push_as(
        &cuboid(size)?,
        DMat4::from_translation(centre),
        Surface::Trim,
    );
    Ok(())
}

/// A thin mast of `height` standing at `base`, with a beacon on top.
pub(crate) fn antenna(
    builder: &mut MeshBuilder,
    base: DVec3,
    height: f64,
    thickness: f64,
) -> Result<(), MeshError> {
    trim(
        builder,
        base + DVec3::new(0.0, height * 0.5, 0.0),
        DVec3::new(thickness, height, thickness),
    )?;
    beacon(
        builder,
        base + DVec3::new(0.0, height, 0.0),
        thickness * 2.5,
    )
}

/// A glowing cube of edge `size` sitting on `base`.
pub(crate) fn beacon(builder: &mut MeshBuilder, base: DVec3, size: f64) -> Result<(), MeshError> {
    builder.push_as(
        &cuboid(DVec3::splat(size))?,
        DMat4::from_translation(base + DVec3::new(0.0, size * 0.5, 0.0)),
        Surface::Beacon,
    );
    Ok(())
}

/// A box whose footprint goes from `bottom` to `top` (X, Z sizes) over `height`, centred on the
/// origin.
pub(crate) fn frustum(
    bottom: (f64, f64),
    top: (f64, f64),
    height: f64,
) -> Result<HalfEdgeMesh, MeshError> {
    // Same vertex numbering and faces as `cuboid`: index = x + 2y + 4z.
    let positions: Vec<DVec3> = (0..8u32)
        .map(|i| {
            let bit = |b: u32| f64::from((i >> b) & 1) - 0.5;
            let (sx, sz) = if i & 2 == 0 { bottom } else { top };
            DVec3::new(bit(0) * sx, bit(1) * height, bit(2) * sz)
        })
        .collect();
    let faces = [
        [1, 3, 7, 5],
        [0, 4, 6, 2],
        [2, 6, 7, 3],
        [0, 1, 5, 4],
        [4, 5, 7, 6],
        [0, 2, 3, 1],
    ];
    HalfEdgeMesh::from_polygons(&positions, &faces)
}
