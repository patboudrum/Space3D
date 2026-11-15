//! Tests of the light tree builder.

use super::*;

/// `n` unit-flux leaves of size 0.1 at pseudo-random places in a cube of side `spread`.
fn scatter(n: usize, spread: f32) -> Vec<Leaf> {
    let mut s = 12345u32;
    let mut rnd = move || {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (s >> 8) as f32 / (1u32 << 24) as f32
    };
    (0..n)
        .map(|i| {
            let c = [rnd() * spread, rnd() * spread, rnd() * spread];
            Leaf {
                lo: c,
                hi: c.map(|v| v + 0.1),
                flux: 1.0 + (i % 3) as f32,
                inst: i as u32,
                tri: 7,
                area: 0.5,
                axis: Vec3::new(rnd() - 0.5, rnd() - 0.5, rnd() - 0.5)
                    .normalize_or(Vec3::Y)
                    .to_array(),
                cos_o: 1.0,
            }
        })
        .collect()
}

fn depth(nodes: &[Node], mut at: usize) -> u32 {
    let mut d = 0;
    while nodes[at].parent != NO_PARENT {
        at = nodes[at].parent as usize;
        d += 1;
    }
    d
}

fn check(leaves: &[Leaf]) -> Vec<Node> {
    let n = leaves.len();
    let nodes = build(leaves);
    assert_eq!(nodes.len(), 2 * n - 1);
    assert_eq!(nodes[0].parent, NO_PARENT);
    let mut seen = vec![0u32; nodes.len()];
    let mut stack = vec![0usize];
    while let Some(i) = stack.pop() {
        seen[i] += 1;
        if i < n - 1 {
            let node = nodes[i];
            let (a, b) = (nodes[node.a as usize], nodes[node.b as usize]);
            assert_eq!((a.parent, b.parent), (i as u32, i as u32));
            assert!((node.flux - a.flux - b.flux).abs() <= 1e-4 * node.flux);
            for k in 0..3 {
                assert!(node.lo[k] <= a.lo[k].min(b.lo[k]) && node.hi[k] >= a.hi[k].max(b.hi[k]));
            }
            stack.extend([node.a as usize, node.b as usize]);
        }
    }
    assert!(seen.iter().all(|&s| s == 1), "every node is reached once");
    // Every ancestor's cone holds the (two-sided) axis of the leaves under it.
    for l in 0..n {
        let axis = Vec3::from(nodes[n - 1 + l].axis);
        let mut at = nodes[n - 1 + l].parent;
        while at != NO_PARENT {
            let up = nodes[at as usize];
            let line = axis.dot(Vec3::from(up.axis)).abs().clamp(0.0, 1.0).acos();
            assert!(
                line <= up.cos_o.clamp(-1.0, 1.0).acos() + 1e-3,
                "leaf {l} under {at}"
            );
            at = up.parent;
        }
    }
    for (k, l) in leaves.iter().enumerate() {
        let leaf = nodes[n - 1 + k];
        assert_eq!((leaf.a, leaf.b, leaf.flux), (l.inst, l.tri, l.flux));
    }
    nodes
}

#[test]
fn the_tree_covers_every_leaf_once() {
    for n in [1, 2, 3, 37, 500] {
        check(&scatter(n, 20.0));
    }
    assert!(build(&[]).is_empty());
}

#[test]
fn leaves_at_one_place_still_make_a_balanced_tree() {
    let nodes = check(&scatter(256, 0.0));
    let deepest = (255..511).map(|i| depth(&nodes, i)).max().unwrap();
    assert!(deepest <= 9, "{deepest}");
}

#[test]
fn two_far_clusters_are_split_at_the_root() {
    let mut leaves = scatter(40, 1.0);
    for l in &mut leaves[20..] {
        l.lo = l.lo.map(|v| v + 1000.0);
        l.hi = l.hi.map(|v| v + 1000.0);
    }
    let nodes = check(&leaves);
    let (a, b) = (nodes[nodes[0].a as usize], nodes[nodes[0].b as usize]);
    let (near, far) = if a.lo[0] < b.lo[0] { (a, b) } else { (b, a) };
    assert!(near.hi[0] < 10.0 && far.lo[0] > 900.0);
}

#[test]
fn the_same_leaves_give_the_same_tree() {
    let leaves = scatter(300, 30.0);
    assert_eq!(bytes(&build(&leaves)), bytes(&build(&leaves)));
}
