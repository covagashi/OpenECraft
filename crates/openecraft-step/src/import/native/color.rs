use super::*;

fn references(p: &Parameter, out: &mut Vec<u64>) {
    match p {
        Parameter::Ref(Name::Entity(id)) => out.push(*id),
        Parameter::List(values) => {
            for p in values {
                references(p, out);
            }
        }
        _ => {}
    }
}

impl Source<'_> {
    fn style_color(&self, id: u64, active: &mut HashSet<u64>) -> Option<[u8; 3]> {
        if active.len() >= 64 || !active.insert(id) {
            return None;
        }
        let result = if let Some(p) = self.part(id, "COLOUR_RGB") {
            let values: Option<Vec<_>> = p.iter().skip(1).take(3).map(number).collect();
            values.and_then(|values| {
                let values: [f64; 3] = values.try_into().ok()?;
                values
                    .iter()
                    .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
                    .then(|| values.map(|v| (v * 255.0).round() as u8))
            })
        } else if let Some(p) = self.part(id, "DRAUGHTING_PRE_DEFINED_COLOUR") {
            // The colour names of ISO 10303-46.
            p.first()
                .and_then(string)
                .and_then(|name| match name.to_ascii_lowercase().as_str() {
                    "red" => Some([255, 0, 0]),
                    "green" => Some([0, 255, 0]),
                    "blue" => Some([0, 0, 255]),
                    "yellow" => Some([255, 255, 0]),
                    "magenta" => Some([255, 0, 255]),
                    "cyan" => Some([0, 255, 255]),
                    "black" => Some([0, 0, 0]),
                    "white" => Some([255, 255, 255]),
                    _ => None,
                })
        } else {
            let parameters = [
                "PRESENTATION_STYLE_ASSIGNMENT",
                "PRESENTATION_STYLE_BY_CONTEXT",
                "SURFACE_STYLE_USAGE",
                "SURFACE_SIDE_STYLE",
                "SURFACE_STYLE_FILL_AREA",
                "FILL_AREA_STYLE",
                "FILL_AREA_STYLE_COLOUR",
                "SURFACE_STYLE_RENDERING",
                "SURFACE_STYLE_RENDERING_WITH_PROPERTIES",
            ]
            .iter()
            .find_map(|kind| self.part(id, kind));
            parameters.and_then(|p| {
                let mut ids = Vec::new();
                for p in p {
                    references(p, &mut ids);
                }
                ids.into_iter().find_map(|id| self.style_color(id, active))
            })
        };
        active.remove(&id);
        result
    }

    pub(super) fn colors(&self) -> BTreeMap<u64, [u8; 3]> {
        let mut colors = BTreeMap::new();
        for kind in ["STYLED_ITEM", "OVER_RIDING_STYLED_ITEM"] {
            for (_, p) in self.all(kind) {
                let Some(target) = p.get(2).and_then(reference) else {
                    continue;
                };
                let mut styles = Vec::new();
                if let Some(p) = p.get(1) {
                    references(p, &mut styles);
                }
                if let Some(color) = styles
                    .into_iter()
                    .find_map(|id| self.style_color(id, &mut HashSet::new()))
                {
                    colors.insert(target, color);
                }
            }
        }
        colors
    }

    pub(super) fn face_color(
        &self,
        mut id: u64,
        colors: &BTreeMap<u64, [u8; 3]>,
    ) -> Option<[u8; 3]> {
        let mut seen = HashSet::new();
        while seen.len() < 64 && seen.insert(id) {
            if let Some(color) = colors.get(&id) {
                return Some(*color);
            }
            id = self.part(id, "ORIENTED_FACE")?.get(2).and_then(reference)?;
        }
        None
    }
    /// The types of the entities below `id` that were not read into the table: the first
    /// on each way down, `#n` for one the file lacks.
    pub(super) fn unread(&self, table: &Table, id: u64) -> BTreeSet<String> {
        let (mut pending, mut seen, mut types) = (vec![id], HashSet::new(), BTreeSet::new());
        while let Some(id) = pending.pop() {
            if !seen.insert(id) {
                continue;
            }
            let Some(parts) = self.records.get(&id) else {
                types.insert(format!("#{id}"));
                continue;
            };
            if table.dummy.contains_key(&id) {
                let name = parts
                    .iter()
                    .map(|r| r.name.as_str())
                    .collect::<Vec<_>>()
                    .join("+");
                // The context of a parameter space curve is not read and not needed.
                if !name.contains("_CONTEXT") {
                    types.insert(name);
                }
                continue;
            }
            parts
                .iter()
                .for_each(|r| references(&r.parameter, &mut pending));
        }
        types
    }
}

#[cfg(test)]
mod tests;
