//! The dialogs of the editor (settings, properties, page and project properties, the
//! small dialogs of the tools) behave alike: they open centred over the editor (or
//! beside a point), keep the place and size the user gave them, and Esc closes the one
//! on top. `Dialogs` decides which one that is without drawing anything. Tab and
//! Shift+Tab move the keyboard focus through the fields of the dialog on top and stay
//! in it: from the last field Tab goes back to the first, from the first Shift+Tab to
//! the last.

/// The dialogs shown and the one Esc closes.
#[derive(Default)]
pub struct Dialogs {
    /// Dialogs shown in the last frame.
    pub open: Vec<egui::Id>,
    /// Dialogs shown in this frame.
    pub shown: Vec<egui::Id>,
    /// The dialog Esc closes in this frame.
    pub close: Option<egui::Id>,
    /// The dialog on top.
    pub top: Option<egui::Id>,
    /// Frames in which Tab keeps the focus in the dialog on top (this one and the next
    /// two: egui hands on the focus from the last field in the next frame, and from the
    /// title bar of the window in the one after).
    pub tabbing: u8,
    /// The Tab that started `tabbing` was Shift+Tab.
    pub tab_back: bool,
}

/// The dialog on top: the last of `open` in the window order (back to front), or the
/// one opened last when none of them is ordered yet.
pub fn topmost(order: &[egui::Id], open: &[egui::Id]) -> Option<egui::Id> {
    order.iter().rev().find(|id| open.contains(id)).or_else(|| open.last()).copied()
}

/// The id of the window of the dialog `id_source`.
pub fn dialog_id(id_source: &str) -> egui::Id {
    egui::Id::unique(("dialog", id_source))
}

/// The window (area) of the widget with the keyboard focus.
fn focus_layer(ctx: &egui::Context) -> Option<egui::Id> {
    ctx.memory(|m| m.focused()).and_then(|f| ctx.read_response(f)).map(|r| r.layer_id.id)
}

impl Dialogs {
    /// Start of a frame: `esc` pressed (not taken by anything else) closes the dialog on
    /// top of `order` (window layers, back to front). Returns whether a dialog takes it.
    pub fn begin(&mut self, esc: bool, order: &[egui::Id]) -> bool {
        self.open = std::mem::take(&mut self.shown);
        self.top = topmost(order, &self.open);
        self.close = if esc { self.top } else { None };
        self.close.is_some()
    }

    /// Start of a frame, after [`Dialogs::begin`], before anything is drawn: Tab or
    /// Shift+Tab pressed while no widget or one of the dialog on top has the keyboard
    /// focus keeps the focus in that dialog.
    pub fn tab(&mut self, ctx: &egui::Context) {
        let tab = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key { key: egui::Key::Tab, pressed: true, modifiers, .. } if !modifiers.ctrl && !modifiers.command && !modifiers.alt => Some(modifiers.shift),
                _ => None,
            })
        });
        let inside = self.top.is_some() && focus_layer(ctx).is_none_or(|l| Some(l) == self.top);
        match tab {
            Some(back) if inside => {
                self.tabbing = 3;
                self.tab_back = back;
            }
            _ => self.tabbing = self.tabbing.saturating_sub(1),
        }
    }

    /// Dialog `id` is shown in this frame; true when Esc closes it (it is gone then).
    pub fn shown(&mut self, id: egui::Id) -> bool {
        if self.close == Some(id) {
            return true;
        }
        if !self.shown.contains(&id) {
            self.shown.push(id);
        }
        false
    }

    /// Dialog `id` opens in this frame (it was not shown in the last one).
    pub fn opens(&self, id: egui::Id) -> bool {
        !self.open.contains(&id)
    }

    /// The window of the dialog `id_source` titled `title`: centred over the editor the first
    /// time, then where the user left it; a dialog with `at` opens with its top left
    /// corner there every time. The bool is true when Esc closes the dialog in this frame.
    pub fn window(&mut self, ctx: &egui::Context, title: impl Into<egui::WidgetText>, id_source: &str, at: Option<egui::Pos2>) -> (egui::Window<'static>, bool) {
        let id = dialog_id(id_source);
        // Recover dialogs collapsed by a command in older versions: these windows
        // have no collapse button with which to reopen their contents.
        if let Some(mut state) = egui::collapsing_header::CollapsingState::load(ctx, id.with("collapsing")) {
            state.set_open(true);
            state.store(ctx);
        }
        let opens = self.opens(id);
        let esc = self.shown(id);
        // Tab went past the last field (or came from nowhere): to the first field, Shift+Tab
        // past the first to the last, over the title bar of the window.
        let title_bar = id.with("__title_click");
        if self.tabbing > 0 && self.top == Some(id) {
            let focus = ctx.memory(|m| m.focused());
            if focus == Some(title_bar) || focus_layer(ctx) != Some(id) {
                let layer = egui::LayerId::new(egui::Order::Middle, id);
                let fields: Vec<egui::Id> = ctx.viewport(|v| v.prev_pass.widgets.get_layer(layer).filter(|w| w.enabled && w.sense.is_focusable() && w.id != title_bar).map(|w| w.id).collect());
                let to = if self.tab_back { fields.last() } else { fields.first() };
                ctx.memory_mut(|m| match to {
                    Some(&to) => {
                        m.request_focus(to);
                        m.move_focus(egui::FocusDirection::None);
                    }
                    // Not drawn before: the first field that asks for the focus.
                    None => {
                        if let Some(f) = m.focused() {
                            m.surrender_focus(f);
                        }
                        m.move_focus(egui::FocusDirection::Next);
                    }
                });
            }
        }
        let w = egui::Window::new(title).id(id).collapsible(false).constrain(true);
        let w = match at {
            Some(at) if opens => w.pivot(egui::Align2::LEFT_TOP).current_pos(at),
            Some(at) => w.pivot(egui::Align2::LEFT_TOP).default_pos(at),
            None => w.pivot(egui::Align2::CENTER_CENTER).default_pos(ctx.content_rect().center()),
        };
        (w, esc)
    }

    /// Dialog `id_source` used the Esc it was given for a step of its own and stays open:
    /// it is on top for the next Esc again.
    pub fn stays(&mut self, id_source: &str) {
        let id = dialog_id(id_source);
        if !self.shown.contains(&id) {
            self.shown.push(id);
        }
    }
}
