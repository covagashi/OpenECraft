//! Cross reference settings: format, structure, interruption points, contact images.

use crate::session::Session;
use openecraft_core::engine::{FieldValue, Op, TypedOp};
use openecraft_core::model::{ContactImageForm, ContactImagePlace, CrossRefs, InterruptionMode, XrefPage, XrefStructure};
use openecraft_core::references;
use openecraft_i18n::tr;

/// The cross reference settings `after` instead of the project's, as an edit that stays open while the user types or
/// clicks: one undo step at the commit after the gesture.
pub fn open_xref(session: &mut Session, after: CrossRefs) -> Result<(), String> {
    if after == session.prj.xref {
        return Ok(());
    }
    // Made from the project's own field: the op fits.
    let op = TypedOp::set_field(FieldValue::xref(session.prj.xref.clone()), FieldValue::xref(after));
    session.apply_ops(vec![Op::Typed(op)]).map_err(|e| e.to_string())
}

pub fn structure_title(s: XrefStructure) -> &'static str {
    match s {
        XrefStructure::Different => tr("When it differs from the page"),
        XrefStructure::Always => tr("Always"),
        XrefStructure::Never => tr("Never"),
    }
}

pub fn page_title(p: XrefPage) -> &'static str {
    match p {
        XrefPage::Full => tr("Full page name"),
        XrefPage::LocalInSection => tr("Number within the section if the target is in the same section"),
    }
}

pub fn interruption_title(m: InterruptionMode) -> &'static str {
    match m {
        InterruptionMode::All => tr("All other points of the name"),
        InterruptionMode::Star => tr("Star: the first point refers to all, the others to it"),
        InterruptionMode::Pairs => tr("Pairs in schematic order (1-2, 3-4 …)"),
        InterruptionMode::Chain => tr("Chain: outgoing points to the next page, incoming points to the previous one"),
    }
}

pub fn display_title(d: references::Display) -> &'static str {
    match d {
        references::Display::Automatic => tr("Automatic"),
        references::Display::Never => tr("Never"),
        references::Display::Always => tr("Always"),
    }
}

/// The display switch of the cross references (`own`: the stored value, empty for
/// none) with `inherit` as the entry of no value. Gives the value picked.
pub fn display_row(ui: &mut egui::Ui, id: &str, own: &str, inherit: &'static str) -> Option<String> {
    ui.horizontal(|ui| {
        ui.label(tr("Cross references"));
        display_field(ui, id, own, inherit)
    })
    .inner
}

/// Only the combo box of [`display_row`], for aligned two-column grids.
pub fn display_field(ui: &mut egui::Ui, id: &str, own: &str, inherit: &'static str) -> Option<String> {
    let title = |v: &str| references::Display::from_code(v).map_or(inherit, display_title);
    let mut chosen = own.to_string();
    egui::ComboBox::from_id_salt(id).selected_text(title(&chosen)).show_ui(ui, |ui| {
        ui.selectable_value(&mut chosen, String::new(), inherit);
        for d in references::Display::ALL {
            ui.selectable_value(&mut chosen, d.code().to_string(), display_title(d));
        }
    })
    .response
    .on_hover_text(tr("Automatic: as the drawing decides; Never: no cross references; Always: also those the function beside it of the same device shows"));
    (chosen != own).then_some(chosen)
}

pub fn contact_image_place_title(p: ContactImagePlace) -> &'static str {
    match p {
        ContactImagePlace::Symbol => tr("Below the symbol"),
        ContactImagePlace::PageBottom => tr("At the bottom of the page"),
    }
}

pub fn contact_image_form_title(f: ContactImageForm) -> &'static str {
    match f {
        ContactImageForm::Mirror => tr("Contacts with connection points"),
        ContactImageForm::Cross => tr("Cross with cross references"),
    }
}
