//! Ctrl+Tab and Ctrl+Shift+Tab switch to the next and the previous tab of the dialog in
//! front.

/// The tab after `current` in `tabs` (before it with `back`), going round at the ends.
pub fn cycle<T: Copy + PartialEq>(tabs: &[T], current: T, back: bool) -> T {
    let Some(at) = tabs.iter().position(|t| *t == current) else { return tabs.first().copied().unwrap_or(current) };
    let n = tabs.len();
    tabs[if back { (at + n - 1) % n } else { (at + 1) % n }]
}

/// Ctrl+Tab (Ctrl+Shift+Tab back) switches `current` to the next of `tabs` when `ui` is
/// in the window in front; true when it did.
pub fn ctrl_tab<T: Copy + PartialEq>(ui: &egui::Ui, current: &mut T, tabs: &[T]) -> bool {
    let front = ui.ctx().memory(|m| m.layer_ids().filter(|l| l.order == egui::Order::Middle).last());
    if front != Some(ui.layer_id()) || tabs.is_empty() {
        return false;
    }
    let ctrl = egui::Modifiers::COMMAND;
    let back = ui.input_mut(|i| {
        // With Shift first: Ctrl+Tab also matches Ctrl+Shift+Tab.
        if i.consume_key(ctrl | egui::Modifiers::SHIFT, egui::Key::Tab) {
            Some(true)
        } else if i.consume_key(ctrl, egui::Key::Tab) {
            Some(false)
        } else {
            None
        }
    });
    match back {
        Some(back) => {
            *current = cycle(tabs, *current, back);
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests;
