//! Instances and the two-level hierarchy: objects that share a mesh are stored once.
//!
//! Objects with the same mesh, face materials and material (the same `Arc`s) become
//! *instances* of one bottom-level tree built in the mesh's own space; a top-level tree over the
//! instances' world boxes finds them. The shader moves the ray into the instance's space, walks
//! the bottom-level tree there and brings the hit triangle back to the world (so a city of
//! repeated buildings costs one building's triangles, not thousands). Objects used once are
//! flattened as before into one *world* instance that needs no transform at all.
//!
//! Layout of [`Geometry::bvh`]: the top-level nodes first (root = node 0, its leaves index
//! [`Geometry::instances`]), then each bottom-level tree, with global node and triangle indices.

use std::collections::HashMap;
use std::ops::Range;

use glam::{DMat4, DVec3, Mat3};

use crate::bodies::ID_MASK;
use crate::bvh::{Bvh, push_object};
use crate::scene::PtScene;

/// One bottom-level tree: its triangles in [`Bvh::tris`] and its root node.
#[derive(Debug, Clone)]
pub(crate) struct Blas {
    /// Its triangles (global indices).
    pub tris: Range<usize>,
    /// Its root node (global index).
    pub root: u32,
}

/// One placed copy of a bottom-level tree.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Instance {
    /// Index into [`Geometry::blas`].
    pub blas: usize,
    /// Its space to the world (camera-relative); `None` for the world instance (identity).
    pub to_world: Option<DMat4>,
    /// Identifier of the object this copy places (the ID pass); 0 for the world instance, whose
    /// triangles carry their own.
    pub id: u32,
}

/// Everything the shader walks: triangles, nodes and the instances that place them.
#[derive(Debug, Default)]
pub(crate) struct Geometry {
    /// Top-level nodes, then every bottom-level tree.
    pub bvh: Bvh,
    /// The trees.
    pub blas: Vec<Blas>,
    /// The instances, in the order of the top-level leaves.
    pub instances: Vec<Instance>,
    /// Triangles as the image shows them (an instance counts all of its triangles).
    pub logical_triangles: usize,
}

/// Instances are told apart by mesh, face materials and material (identity of the `Arc`s).
type Key = (usize, Option<usize>, u32);

/// An object's matrix can place a mesh only if it can be inverted.
fn placeable(m: &DMat4) -> bool {
    m.is_finite() && m.determinant().abs() > 1e-30 && m.inverse().is_finite()
}

/// The world box of `local` (min, max) moved by `m`, padded against rounding.
fn world_box(local: ([f32; 3], [f32; 3]), m: &DMat4) -> ([f32; 3], [f32; 3]) {
    let (mut lo, mut hi) = (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY));
    for corner in 0..8 {
        let pick = |k: usize| {
            f64::from(if corner >> k & 1 == 0 {
                local.0[k]
            } else {
                local.1[k]
            })
        };
        let p = m.transform_point3(DVec3::new(pick(0), pick(1), pick(2)));
        lo = lo.min(p);
        hi = hi.max(p);
    }
    let pad = 1e-5 * (1.0 + lo.abs().max(hi.abs()).max_element());
    (
        (lo - pad).as_vec3().to_array(),
        (hi + pad).as_vec3().to_array(),
    )
}

impl Geometry {
    /// Groups the objects of `scene`, builds the trees and the top-level tree (positions are
    /// relative to `eye`).
    pub(crate) fn build(scene: &PtScene, eye: DVec3) -> Self {
        let mut groups: Vec<Vec<usize>> = Vec::new();
        let mut lookup: HashMap<Key, usize> = HashMap::new(); // lookup only: never iterated
        for (i, o) in scene.objects.iter().enumerate() {
            let key = (
                std::sync::Arc::as_ptr(&o.mesh) as usize,
                o.face_materials.as_ref().map(|f| f.as_ptr() as usize),
                o.material,
            );
            let g = *lookup.entry(key).or_insert_with(|| {
                groups.push(Vec::new());
                groups.len() - 1
            });
            groups[g].push(i);
        }
        let mut world = Vec::new();
        let mut trees: Vec<Bvh> = Vec::new();
        let mut placed: Vec<(usize, Option<DMat4>, u32)> = Vec::new(); // (tree, matrix, id)
        let mut shared = Vec::new();
        for g in groups {
            if let [only] = g[..] {
                let o = &scene.objects[only];
                push_object(&mut world, o, o.world, eye, scene.smooth_angle);
            } else {
                shared.push(g);
            }
        }
        if !world.is_empty() {
            trees.push(Bvh::build(world));
            placed.push((0, None, 0));
        }
        for g in shared {
            let mut local = Vec::new();
            push_object(
                &mut local,
                &scene.objects[g[0]],
                DMat4::IDENTITY,
                DVec3::ZERO,
                scene.smooth_angle,
            );
            if local.is_empty() {
                continue;
            }
            let tree = trees.len();
            trees.push(Bvh::build(local));
            for &i in &g {
                let m = DMat4::from_translation(-eye) * scene.objects[i].world;
                if placeable(&m) {
                    placed.push((tree, Some(m), scene.objects[i].id & ID_MASK));
                }
            }
        }
        let boxes: Vec<_> = placed
            .iter()
            .map(|&(tree, m, _)| {
                let root = &trees[tree].nodes[0];
                let local = (root.min, root.max);
                m.map_or(local, |m| world_box(local, &m))
            })
            .collect();
        let (order, top) = Bvh::over_boxes(&boxes);
        let mut bvh = Bvh {
            tris: Vec::new(),
            nodes: top,
        };
        let mut blas = Vec::new();
        for tree in trees {
            let count = tree.tris.len();
            let (root, first) = bvh.append(tree);
            blas.push(Blas {
                tris: first as usize..first as usize + count,
                root,
            });
        }
        let instances: Vec<Instance> = order
            .iter()
            .map(|&i| {
                let (tree, to_world, id) = placed[i as usize];
                Instance {
                    blas: tree,
                    to_world,
                    id,
                }
            })
            .collect();
        let logical_triangles = instances.iter().map(|i| blas[i.blas].tris.len()).sum();
        Self {
            bvh,
            blas,
            instances,
            logical_triangles,
        }
    }

    /// The linear part of each instance's matrix (identity for the world instance), with its
    /// bottom-level tree: what the emitter list needs to measure world areas.
    pub(crate) fn placements(&self) -> Vec<(usize, Mat3)> {
        self.instances
            .iter()
            .map(|i| {
                let linear = i
                    .to_world
                    .map_or(Mat3::IDENTITY, |m| Mat3::from_mat4(m.as_mat4()));
                (i.blas, linear)
            })
            .collect()
    }

    /// Triangle ranges of the trees.
    pub(crate) fn blas_ranges(&self) -> Vec<Range<usize>> {
        self.blas.iter().map(|b| b.tris.clone()).collect()
    }

    /// The instances as the shader reads them: seven `vec4` (112 bytes) each — the rows of the
    /// world-to-instance matrix, the rows of the instance-to-world matrix, then
    /// `(root node, first emitter + 1 or 0, is the world instance, identifier)` as integers.
    /// `emit_base[i]` is the instance's slot in the emitter list (0 = none).
    pub(crate) fn instance_bytes(&self, emit_base: &[u32]) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.instances.len() * 112 + 128);
        for (k, inst) in self.instances.iter().enumerate() {
            let m = inst.to_world.unwrap_or(DMat4::IDENTITY);
            for matrix in [m.inverse().as_mat4(), m.as_mat4()] {
                for r in 0..3 {
                    for c in [matrix.x_axis, matrix.y_axis, matrix.z_axis, matrix.w_axis] {
                        out.extend(c[r].to_le_bytes());
                    }
                }
            }
            let info = [
                self.blas[inst.blas].root,
                emit_base.get(k).copied().unwrap_or(0),
                u32::from(inst.to_world.is_none()),
                inst.id,
            ];
            info.iter().for_each(|v| out.extend(v.to_le_bytes()));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::scene::PtObject;
    use space3d_mesh::{FlatMesh, primitives};

    fn cube() -> Arc<FlatMesh> {
        Arc::new(primitives::cube(1.0).expect("cube").flat_mesh())
    }

    fn at(x: f64) -> DMat4 {
        DMat4::from_translation(DVec3::new(x, 0.0, 0.0))
    }

    #[test]
    fn objects_sharing_a_mesh_are_stored_once() {
        let (a, b) = (cube(), cube());
        let scene = PtScene {
            objects: vec![
                PtObject::new(a.clone(), at(0.0), 0),
                PtObject::new(a.clone(), at(5.0), 0),
                PtObject::new(a.clone(), at(9.0), 0),
                PtObject::new(b, at(20.0), 0), // same shape, another `Arc`: alone, flattened
            ],
            ..PtScene::default()
        };
        let g = Geometry::build(&scene, DVec3::ZERO);
        let per = a.indices.len() / 3;
        // The world instance (1 object) + 3 instances of one tree.
        assert_eq!(g.instances.len(), 4);
        assert_eq!(g.blas.len(), 2);
        assert_eq!(g.bvh.tris.len(), 2 * per);
        assert_eq!(g.logical_triangles, 4 * per);
        assert_eq!(
            g.instances.iter().filter(|i| i.to_world.is_none()).count(),
            1
        );
    }

    #[test]
    fn a_different_material_is_a_different_tree() {
        let a = cube();
        let scene = PtScene {
            objects: vec![
                PtObject::new(a.clone(), at(0.0), 1),
                PtObject::new(a.clone(), at(5.0), 1),
                PtObject::new(a.clone(), at(9.0), 2),
                PtObject::new(a.clone(), at(12.0), 2),
            ],
            ..PtScene::default()
        };
        let g = Geometry::build(&scene, DVec3::ZERO);
        assert_eq!((g.blas.len(), g.instances.len()), (2, 4));
        let materials: Vec<u32> = g
            .blas
            .iter()
            .map(|b| g.bvh.tris[b.tris.start].material)
            .collect();
        assert_eq!(materials, [1, 2]);
    }

    #[test]
    fn a_singular_matrix_places_nothing() {
        let a = cube();
        let flat = DMat4::from_scale(DVec3::new(1.0, 0.0, 1.0));
        let scene = PtScene {
            objects: vec![
                PtObject::new(a.clone(), at(0.0), 0),
                PtObject::new(a.clone(), flat, 0),
                PtObject::new(a.clone(), DMat4::from_scale(DVec3::splat(f64::NAN)), 0),
            ],
            ..PtScene::default()
        };
        let g = Geometry::build(&scene, DVec3::ZERO);
        assert_eq!(g.instances.len(), 1);
    }

    #[test]
    fn top_level_boxes_hold_the_moved_triangles() {
        let a = cube();
        let eye = DVec3::new(1e6, 0.0, 0.0);
        let scene = PtScene {
            objects: (0..6)
                .map(|i| {
                    let m = at(1e6 + f64::from(i) * 4.0) * DMat4::from_rotation_y(0.7);
                    PtObject::new(a.clone(), m, 0)
                })
                .collect(),
            ..PtScene::default()
        };
        let g = Geometry::build(&scene, eye);
        assert_eq!(g.instances.len(), 6);
        // The top-level root covers every instance's moved box (camera-relative: small numbers).
        for inst in &g.instances {
            let m = inst.to_world.expect("instanced");
            let root = &g.bvh.nodes[g.blas[inst.blas].root as usize];
            let (lo, hi) = world_box((root.min, root.max), &m);
            let top = &g.bvh.nodes[0];
            for k in 0..3 {
                assert!(top.min[k] <= lo[k] + 1e-3 && top.max[k] >= hi[k] - 1e-3);
            }
        }
    }

    #[test]
    fn the_layout_does_not_depend_on_hashing() {
        let (a, b) = (cube(), cube());
        let make = || PtScene {
            objects: vec![
                PtObject::new(a.clone(), at(0.0), 0),
                PtObject::new(b.clone(), at(3.0), 0),
                PtObject::new(a.clone(), at(6.0), 0),
                PtObject::new(b.clone(), at(9.0), 0),
            ],
            ..PtScene::default()
        };
        let first = Geometry::build(&make(), DVec3::ZERO);
        for _ in 0..4 {
            let again = Geometry::build(&make(), DVec3::ZERO);
            assert_eq!(first.bvh.node_bytes(), again.bvh.node_bytes());
            assert_eq!(first.instance_bytes(&[]), again.instance_bytes(&[]));
        }
    }
}
