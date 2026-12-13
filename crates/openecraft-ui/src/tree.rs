//! Keys of the trees. The node clicked last is the current node of its tree: while the
//! pointer is over the tree, `+` of the numeric keypad opens it, `-` closes it and `*`
//! opens it with every node below it. A node reached by Tab (the keyboard focus) also
//! answers Right and Left. A click does not take the keyboard focus, so the keys of the
//! page stay where they are.

use egui::{CollapsingHeader, CollapsingResponse, Event, Id, Key, Ui};

/// What a key does to the current node of a tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeKey {
    Expand,
    Collapse,
    ExpandAll,
}

/// The action of an input event on the current node; the arrow keys count only with
/// `arrows` (the node has the keyboard focus). Ctrl and Alt keys are left to others.
pub fn tree_key(e: &Event, arrows: bool) -> Option<TreeKey> {
    match e {
        Event::Key { key, pressed: true, modifiers, .. } if !modifiers.command && !modifiers.ctrl && !modifiers.alt => match key {
            Key::Plus => Some(TreeKey::Expand),
            Key::Minus => Some(TreeKey::Collapse),
            Key::ArrowRight if arrows => Some(TreeKey::Expand),
            Key::ArrowLeft if arrows => Some(TreeKey::Collapse),
            _ => None,
        },
        Event::Text(t) if t == "*" => Some(TreeKey::ExpandAll),
        _ => None,
    }
}

/// The node `*` was pressed on; its nodes below are opened as they show, until a frame
/// in which all of them are open (`busy` stays false).
#[derive(Clone, Copy)]
struct ExpandAll {
    root: Id,
    busy: bool,
}

fn mark_id() -> Id {
    Id::unique("tree_expand_all")
}

fn below_id() -> Id {
    Id::unique("tree_expand_all_below")
}

/// The header id of the current node (clicked last).
fn current_id() -> Id {
    Id::unique("tree_current_node")
}

/// The header of the current node of the trees, if any.
pub fn current(ctx: &egui::Context) -> Option<Id> {
    ctx.data(|d| d.get_temp(current_id()))
}

/// A node of a tree: `header` with the id `id_salt` and its `body`, answering the keys of
/// a tree while it is the current node.
pub fn node<R>(ui: &mut Ui, header: CollapsingHeader, id_salt: impl std::hash::Hash + std::fmt::Debug, body: impl FnOnce(&mut Ui) -> R) -> CollapsingResponse<R> {
    let ctx = ui.ctx().clone();
    // The node's own key for `*` (the header's id is known only after it is shown).
    let id = ui.make_persistent_id(egui::IdSalt::new(&id_salt));
    let mark = ctx.data(|d| d.get_temp::<ExpandAll>(mark_id()));
    let root = mark.is_some_and(|m| m.root == id);
    let below = ctx.data(|d| d.get_temp::<bool>(below_id())).unwrap_or(false);
    let header = header.id_salt(id_salt);
    let header = if root || below { header.open(Some(true)) } else { header };
    if root {
        ctx.data_mut(|d| d.insert_temp(mark_id(), ExpandAll { root: id, busy: false }));
    }
    let resp = header.show(ui, |ui| {
        if root {
            ui.data_mut(|d| d.insert_temp(below_id(), true));
        }
        let r = body(ui);
        if root {
            ui.data_mut(|d| d.insert_temp(below_id(), false));
        }
        r
    });
    if (root || below) && resp.openness < 1.0 {
        if let Some(mut m) = ctx.data(|d| d.get_temp::<ExpandAll>(mark_id())) {
            m.busy = true;
            ctx.data_mut(|d| d.insert_temp(mark_id(), m));
        }
    }
    if root {
        if ctx.data(|d| d.get_temp::<ExpandAll>(mark_id())).is_some_and(|m| m.busy) {
            ctx.request_repaint();
        } else {
            ctx.data_mut(|d| d.remove::<ExpandAll>(mark_id()));
        }
    }
    keys(ui, &resp.header_response, id);
    resp
}

/// The keys of a tree on the node `id` whose header is `header`.
fn keys(ui: &Ui, header: &egui::Response, id: Id) {
    let ctx = ui.ctx();
    if header.clicked() {
        ctx.data_mut(|d| d.insert_temp(current_id(), header.id));
    }
    let focused = header.has_focus();
    // Over the tree itself, not over a window in front of it.
    let hovered = ctx.pointer_hover_pos().is_some_and(|p| ui.clip_rect().contains(p) && ctx.layer_id_at(p).is_none_or(|l| l == ui.layer_id()));
    // `+`, `-` and `*` typed into a text field (a filter, a designation) stay there.
    if !focused && (ctx.text_edit_focused() || !(current(ctx) == Some(header.id) && hovered)) {
        return;
    }
    let mut actions = Vec::new();
    ctx.input_mut(|i| {
        i.events.retain(|e| match tree_key(e, focused) {
            Some(a) => {
                actions.push(a);
                false
            }
            None => true,
        })
    });
    let Some(&action) = actions.last() else { return };
    if focused {
        // Left and Right act on the node instead of moving the focus beside it.
        ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
    }
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ctx, header.id, false);
    state.set_open(action != TreeKey::Collapse);
    state.store(ctx);
    if action == TreeKey::ExpandAll {
        ctx.data_mut(|d| d.insert_temp(mark_id(), ExpandAll { root: id, busy: true }));
    }
    ctx.request_repaint();
}

#[cfg(test)]
mod tests;
