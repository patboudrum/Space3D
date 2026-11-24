//! Names for the controls egui leaves anonymous in the accessibility tree.
//!
//! A drag value or a combo box built from an id only has no name for a screen reader: Orca
//! reads "spin button 4.00" instead of "Density, spin button 4.00". The panels draw the caption
//! as a label right before the control, so [`name_controls`] reads that caption off the tree
//! (walked in drawing order) and gives it to the control. The window also gets its title,
//! which egui does not set.

use std::collections::HashMap;

use egui::accesskit::{NodeId, Role, TreeUpdate};

/// Whether a role is a control that needs a caption (a row of them shares one caption).
fn is_captioned(role: Role) -> bool {
    matches!(
        role,
        Role::SpinButton | Role::ComboBox | Role::Slider | Role::TextInput
    )
}

/// Layout-only roles: a caption and its control often sit in different ones.
fn is_transparent(role: Role) -> bool {
    matches!(
        role,
        Role::GenericContainer | Role::Unknown | Role::Pane | Role::Group
    )
}

/// Names the anonymous controls of `update` after the label drawn just before them, and the
/// window `window_title`. Controls that already have a name or a `labelled_by` are left alone.
pub fn name_controls(update: &mut TreeUpdate, window_title: &str) {
    // Lookup only: nothing iterates over this map, so the result does not depend on its order.
    let index: HashMap<NodeId, usize> = update
        .nodes
        .iter()
        .enumerate()
        .map(|(at, (id, _))| (*id, at))
        .collect();
    let root = update.tree.as_ref().map(|tree| tree.root);
    let mut names: Vec<(usize, String)> = Vec::new();
    let mut caption: Option<String> = None;
    // Depth-first, in drawing order.
    let mut stack: Vec<NodeId> = root.into_iter().collect();
    while let Some(id) = stack.pop() {
        let Some(&at) = index.get(&id) else { continue };
        let node = &update.nodes[at].1;
        let role = node.role();
        if role == Role::Label {
            caption = node
                .value()
                .or_else(|| node.label())
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(str::to_owned);
            continue; // its text runs say the same thing
        } else if is_captioned(role) {
            let anonymous = node.label().is_none_or(str::is_empty) && node.labelled_by().is_empty();
            if let (true, Some(text)) = (anonymous, &caption) {
                // A combo box shows its choice as a value Orca does not read.
                let name = match node.value().filter(|choice| !choice.is_empty()) {
                    Some(choice) if role == Role::ComboBox => format!("{text} : {choice}"),
                    _ => text.clone(),
                };
                names.push((at, name));
            }
        } else if !is_transparent(role) {
            caption = None;
        }
        stack.extend(node.children().iter().rev().copied());
    }
    for (at, name) in names {
        update.nodes[at].1.set_label(name);
    }
    if let Some(&at) = root.as_ref().and_then(|root| index.get(root)) {
        let window = &mut update.nodes[at].1;
        if window.label().is_none_or(str::is_empty) {
            window.set_label(window_title);
        }
    }
}

#[cfg(test)]
#[path = "access_names_tests.rs"]
mod tests;
