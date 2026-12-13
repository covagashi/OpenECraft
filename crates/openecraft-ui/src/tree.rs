//! Keys of the trees: while the header of a node has the keyboard focus (Tab, or a
//! click on it), `+` of the numeric keypad and Right open it, `-` and Left close it and
//! `*` opens it with every node below it.

use egui::{CollapsingHeader, CollapsingResponse, Event, Id, Key, Ui};

/// What a key does to the node of a tree that has the focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeKey {
    Expand,
    Collapse,
    ExpandAll,
}

/// The action of an input event on the focused node (Ctrl and Alt keys are left to others).
pub fn tree_key(e: &Event) -> Option<TreeKey> {
    match e {
        Event::Key { key, pressed: true, modifiers, .. } if !modifiers.command && !modifiers.ctrl && !modifiers.alt => match key {
            Key::Plus | Key::ArrowRight => Some(TreeKey::Expand),
            Key::Minus | Key::ArrowLeft => Some(TreeKey::Collapse),
            _ => None,
        },
        Event::Text(t) if t == "*" => Some(TreeKey::ExpandAll),
        _ => None,
    }
}

/// The node `*` was pressed on and until when its nodes below are opened as they show.
#[derive(Clone, Copy)]
struct ExpandAll {
    root: Id,
    until: f64,
}

/// How long the nodes below open after `*`: they appear one level per frame or two.
const EXPAND_ALL_SECONDS: f64 = 1.0;

fn mark_id() -> Id {
    Id::unique("tree_expand_all")
}

fn below_id() -> Id {
    Id::unique("tree_expand_all_below")
}

/// A node of a tree: `header` with the id `id_salt` and its `body`, answering the keys of
/// a tree while its header has the keyboard focus.
pub fn node<R>(ui: &mut Ui, header: CollapsingHeader, id_salt: impl std::hash::Hash + std::fmt::Debug, body: impl FnOnce(&mut Ui) -> R) -> CollapsingResponse<R> {
    let ctx = ui.ctx().clone();
    // The node's own key for `*` (the header's id is known only after it is shown).
    let id = ui.make_persistent_id(egui::IdSalt::new(&id_salt));
    let now = ctx.input(|i| i.time);
    let root = ctx.data(|d| d.get_temp::<ExpandAll>(mark_id())).is_some_and(|m| m.root == id && m.until > now);
    let below = ctx.data(|d| d.get_temp::<bool>(below_id())).unwrap_or(false);
    let header = header.id_salt(id_salt);
    let header = if root || below { header.open(Some(true)) } else { header };
    if root {
        ctx.request_repaint();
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
    keys(ui, &resp.header_response, id);
    resp
}

/// The keys of a tree on the node `id` whose header is `header`.
fn keys(ui: &Ui, header: &egui::Response, id: Id) {
    if header.clicked() {
        header.request_focus();
    }
    if !header.has_focus() {
        return;
    }
    let ctx = ui.ctx();
    let mut actions = Vec::new();
    ctx.input_mut(|i| {
        i.events.retain(|e| match tree_key(e) {
            Some(a) => {
                actions.push(a);
                false
            }
            None => true,
        })
    });
    let Some(&action) = actions.last() else { return };
    // Left and Right act on the node instead of moving the focus beside it.
    ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ctx, header.id, false);
    state.set_open(action != TreeKey::Collapse);
    state.store(ctx);
    if action == TreeKey::ExpandAll {
        let until = ctx.input(|i| i.time) + EXPAND_ALL_SECONDS;
        ctx.data_mut(|d| d.insert_temp(mark_id(), ExpandAll { root: id, until }));
    }
    ctx.request_repaint();
}

#[cfg(test)]
mod tests;
