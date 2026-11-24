use super::*;
use egui::accesskit::{Node, Tree, TreeId};

fn id(n: u64) -> NodeId {
    NodeId(n)
}

fn node(role: Role) -> Node {
    Node::new(role)
}

fn label(text: &str) -> Node {
    let mut n = node(Role::Label);
    n.set_value(text);
    n
}

fn update(children: Vec<(u64, Node)>) -> TreeUpdate {
    let mut root = node(Role::Window);
    root.set_children(children.iter().map(|(n, _)| id(*n)).collect::<Vec<_>>());
    let mut nodes = vec![(id(0), root)];
    nodes.extend(children.into_iter().map(|(n, node)| (id(n), node)));
    TreeUpdate {
        nodes,
        tree: Some(Tree::new(id(0))),
        tree_id: TreeId::ROOT,
        focus: id(0),
    }
}

fn label_of(update: &TreeUpdate, n: u64) -> Option<String> {
    let (_, node) = update.nodes.iter().find(|(i, _)| *i == id(n))?;
    node.label().map(str::to_owned)
}

#[test]
fn a_control_takes_the_label_drawn_before_it() {
    let mut combo = node(Role::ComboBox);
    combo.set_value("Industrial");
    let mut u = update(vec![
        (1, label("Style")),
        (2, combo),
        (3, label("Density")),
        (4, node(Role::SpinButton)),
    ]);
    name_controls(&mut u, "Space3D");
    assert_eq!(label_of(&u, 2).as_deref(), Some("Style : Industrial"));
    assert_eq!(label_of(&u, 4).as_deref(), Some("Density"));
}

#[test]
fn a_row_of_controls_shares_its_caption() {
    let mut u = update(vec![
        (1, label("Position")),
        (2, node(Role::SpinButton)),
        (3, node(Role::SpinButton)),
        (4, node(Role::SpinButton)),
    ]);
    name_controls(&mut u, "Space3D");
    for n in 2..=4 {
        assert_eq!(label_of(&u, n).as_deref(), Some("Position"), "{n}");
    }
}

#[test]
fn another_widget_in_between_breaks_the_link() {
    let mut u = update(vec![
        (1, label("Density")),
        (2, node(Role::Button)),
        (3, node(Role::SpinButton)),
        (4, node(Role::SpinButton)),
    ]);
    name_controls(&mut u, "Space3D");
    assert_eq!(label_of(&u, 3), None);
    assert_eq!(label_of(&u, 4), None);
}

#[test]
fn an_existing_name_or_relation_is_kept() {
    let mut named = node(Role::SpinButton);
    named.set_label("Size");
    let mut related = node(Role::ComboBox);
    related.push_labelled_by(id(1));
    let mut u = update(vec![(1, label("Other")), (2, named), (3, related)]);
    name_controls(&mut u, "Space3D");
    assert_eq!(label_of(&u, 2).as_deref(), Some("Size"));
    assert_eq!(label_of(&u, 3), None);
}

#[test]
fn the_window_gets_its_title_unless_it_has_one() {
    let mut u = update(vec![]);
    name_controls(&mut u, "Space3D — scene");
    assert_eq!(label_of(&u, 0).as_deref(), Some("Space3D — scene"));
    name_controls(&mut u, "Other");
    assert_eq!(label_of(&u, 0).as_deref(), Some("Space3D — scene"));
}

#[test]
fn blank_captions_and_missing_nodes_are_ignored() {
    let mut u = update(vec![(1, label("  ")), (2, node(Role::SpinButton))]);
    u.nodes[0].1.push_child(id(99)); // a child that is not in the update
    name_controls(&mut u, "Space3D");
    assert_eq!(label_of(&u, 2), None);
}
