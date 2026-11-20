//! The boolean modifier card and its entry in the "Add modifier" menu (ADR-0143).

use space3d_core::{BooleanOp, BooleanParams};

use super::*;

fn boolean_of(stack: &[Modifier]) -> BooleanParams {
    let ModifierKind::Boolean(p) = stack[0].kind else {
        panic!("a boolean")
    };
    p
}

/// A cube overlapping half of the harness's cube (a tool that covers it entirely would leave
/// nothing, and the stack would be refused).
fn mesh(h: &mut Harness, name: &str) -> NodeId {
    let id = h.scene.allocate_id();
    h.history
        .execute(
            &mut h.scene,
            AddNode::new(id, name, NodeKind::Mesh(PrimitiveKind::Cube)).with_transform(
                space3d_core::Transform::from_translation(glam::DVec3::new(1.0, 0.0, 0.0)),
            ),
        )
        .unwrap();
    id
}

fn modifier(op: BooleanOp, tool: NodeId) -> Modifier {
    Modifier::new(ModifierKind::Boolean(BooleanParams {
        op,
        tool: tool.raw(),
    }))
}

fn has_mark(h: &Harness, name: &str) -> bool {
    h.panel.marks.iter().any(|(n, _)| n == name)
}

/// Opens the "Add modifier" menu, then the boolean submenu.
fn open_submenu(h: &mut Harness) {
    let add = h.centre("add");
    assert!(h.click(add).is_empty());
    h.frame(vec![]);
    let boolean = h.centre("add-boolean");
    assert!(
        h.click(boolean).is_empty(),
        "opening a menu changes nothing"
    );
    h.frame(vec![]);
}

#[test]
fn adding_a_boolean_picks_its_tool_and_records_one_step() {
    let mut h = Harness::cube(vec![]);
    let tool = mesh(&mut h, "Cutter");
    open_submenu(&mut h);
    let item = h.centre(&format!("add-boolean-{}", tool.raw()));
    let stack = one_stack(&h.click(item));
    assert_eq!(stack.len(), 1);
    assert_eq!(
        boolean_of(&stack),
        BooleanParams {
            op: BooleanOp::Difference,
            tool: tool.raw()
        }
    );
    assert!(stack[0].enabled);
    assert_eq!(h.stack(), stack, "recorded");
    assert!(h.scene.node(h.node).unwrap().evaluated.is_some());
}

#[test]
fn only_other_meshes_are_offered_as_tools() {
    let mut h = Harness::cube(vec![]);
    let cutter = mesh(&mut h, "Cutter");
    let group = h.scene.allocate_id();
    h.history
        .execute(&mut h.scene, AddNode::new(group, "Empty", NodeKind::Group))
        .unwrap();
    open_submenu(&mut h);
    h.frame(vec![]);
    assert!(has_mark(&h, &format!("add-boolean-{}", cutter.raw())));
    assert!(!has_mark(&h, &format!("add-boolean-{}", group.raw())));
    assert!(!has_mark(&h, &format!("add-boolean-{}", h.node.raw())));
}

#[test]
fn with_no_other_mesh_nothing_can_be_added() {
    let mut h = Harness::cube(vec![]);
    open_submenu(&mut h);
    h.frame(vec![]);
    assert!(
        !h.panel
            .marks
            .iter()
            .any(|(n, _)| n.starts_with("add-boolean-"))
    );
    assert!(h.stack().is_empty());
}

#[test]
fn the_card_changes_the_operation_in_one_step() {
    let mut h = Harness::cube(vec![]);
    let tool = mesh(&mut h, "Cutter");
    h.history
        .execute(
            &mut h.scene,
            SetModifiers::new(h.node, vec![modifier(BooleanOp::Difference, tool)]),
        )
        .unwrap();
    let union = h.centre("boolean-op-0-Union");
    let stack = one_stack(&h.click(union));
    assert_eq!(
        boolean_of(&stack),
        BooleanParams {
            op: BooleanOp::Union,
            tool: tool.raw()
        }
    );
    // Clicking the current operation records nothing.
    let union = h.centre("boolean-op-0-Union");
    assert!(h.click(union).is_empty());
}

#[test]
fn the_card_changes_the_tool() {
    let mut h = Harness::cube(vec![]);
    let first = mesh(&mut h, "First");
    let second = mesh(&mut h, "Second");
    h.history
        .execute(
            &mut h.scene,
            SetModifiers::new(h.node, vec![modifier(BooleanOp::Union, first)]),
        )
        .unwrap();
    let combo = h.centre("boolean-tool-0");
    assert!(h.click(combo).is_empty());
    h.frame(vec![]);
    let item = h.centre(&format!("boolean-tool-0-{}", second.raw()));
    let stack = one_stack(&h.click(item));
    assert_eq!(
        boolean_of(&stack),
        BooleanParams {
            op: BooleanOp::Union,
            tool: second.raw()
        }
    );
}

#[test]
fn the_card_is_named_in_both_languages() {
    space3d_i18n::set_language(Language::En);
    let kind = ModifierKind::Boolean(BooleanParams {
        op: BooleanOp::Union,
        tool: 0,
    });
    assert_eq!(strings::modifier_name(&kind), "Boolean with…");
    assert_eq!(
        strings::properties(PropText::BooleanToolMissing),
        "(object missing)"
    );
    space3d_i18n::set_language(Language::Fr);
    assert_eq!(strings::modifier_name(&kind), "Booléen avec…");
    assert_eq!(
        strings::properties(PropText::BooleanToolMissing),
        "(objet absent)"
    );
    assert!(!strings::modifier_hint(&kind).is_empty());
    space3d_i18n::set_language(Language::En);
}
