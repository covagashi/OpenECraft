//! Ctrl+Tab and Ctrl+Shift+Tab switch to the next and the previous tab of the dialog or
//! pane in front. The Ctrl key itself on every system (Cmd+Tab is the application
//! switcher of macOS); the app decides which tabs are in front.

/// The tab after `current` in `tabs` (before it with `back`), going round at the ends.
pub fn cycle<T: Copy + PartialEq>(tabs: &[T], current: T, back: bool) -> T {
    let Some(at) = tabs.iter().position(|t| *t == current) else { return tabs.first().copied().unwrap_or(current) };
    let n = tabs.len();
    tabs[if back { (at + n - 1) % n } else { (at + 1) % n }]
}

/// Ctrl+Tab (`Some(false)`) or Ctrl+Shift+Tab (`Some(true)`) pressed in an event.
pub fn ctrl_tab(e: &egui::Event) -> Option<bool> {
    match e {
        egui::Event::Key { key: egui::Key::Tab, pressed: true, modifiers, .. } if modifiers.ctrl && !modifiers.alt && !modifiers.mac_cmd => Some(modifiers.shift),
        _ => None,
    }
}

/// Takes the Ctrl+Tab presses of this frame out of the input: whether the last one goes
/// back (with Shift).
pub fn take(ctx: &egui::Context) -> Option<bool> {
    let mut last = None;
    ctx.input_mut(|i| {
        i.events.retain(|e| match ctrl_tab(e) {
            Some(back) => {
                last = Some(back);
                false
            }
            None => true,
        })
    });
    last
}

#[cfg(test)]
mod tests;
