//! Detached designs never change a live setup until explicitly applied.
use crate::pairs::Side;
use crate::{
    engine::{Action, Engine},
    grid::{Axis, Cell, Draft, Edit, GridSpec, Region},
    i18n::Text,
    model::{Icons, Layout},
};
use serde::{Deserialize, Serialize};

pub const RATIOS: [(i32, i32); 7] = [(16, 9), (16, 10), (4, 3), (3, 2), (21, 9), (32, 9), (5, 4)];
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Template {
    #[serde(default)]
    pub other: Option<Side>,
    #[serde(default)]
    pub other_ratio: Option<usize>,
    pub name: String,
    pub portrait: bool,
    pub ratio: usize,
    pub spec: GridSpec,
    pub cells: Icons,
}
impl Template {
    pub fn valid(&self) -> bool {
        self.ratio < RATIOS.len()
            && self.other_ratio.is_none_or(|i| i < RATIOS.len())
            && self
                .other
                .as_ref()
                .is_none_or(|s| s.valid() && s.portrait != self.portrait)
            && !self.name.trim().is_empty()
            && self.name.chars().count() <= 48
            && self.spec.valid()
            && (self.cells.is_empty() || self.layout().valid())
    }
    pub fn layout(&self) -> Layout {
        let mut l = Layout::new(self.name.clone(), self.cells.clone());
        l.grid = Some(self.spec);
        l
    }
    pub fn aspect(&self) -> (i32, i32) {
        let (a, b) = RATIOS[self.ratio];
        if self.portrait {
            (b, a)
        } else {
            (a, b)
        }
    }
    pub fn map(&self, v: crate::viewport::Viewport) -> [i32; 4] {
        let (a, b) = self.aspect();
        let [x, y, width, height] = v.area([50, 211, 360, 166]);
        let w = width.min(height * a / b);
        let h = height.min(width * b / a);
        [x + (width - w) / 2, y + (height - h) / 2, w, h]
    }
    pub fn rotate(&mut self, portrait: bool) {
        if self.portrait == portrait {
            return;
        }
        let old = Side {
            portrait: self.portrait,
            spec: self.spec,
            cells: std::mem::take(&mut self.cells),
        };
        let next = self.other.take().unwrap_or_else(|| old.clone().flipped());
        self.other = Some(old);
        self.portrait = portrait;
        self.spec = next.spec;
        self.cells = next.cells;
        self.ratio = self.other_ratio.replace(self.ratio).unwrap_or(self.ratio);
    }
    fn apply(&self, mut target: Layout, index: usize) -> Result<Layout, Text> {
        // Only the destination screen contributes IDs. Hidden items stay hidden.
        let mut panel = target.panel(index);
        let mut cells: Icons = self
            .cells
            .iter()
            .filter(|(k, _)| panel.icons.contains_key(*k))
            .map(|(id, &p)| (id.clone(), p))
            .collect();
        let clamp = |(x, y): Cell| (x.min(self.spec.columns - 1), y.min(self.spec.rows - 1));
        for (id, &old) in &panel.icons {
            if !cells.contains_key(id) {
                let slot = self.spec.nearest(clamp(old), &cells)?;
                cells.insert(id.clone(), slot);
            }
        }
        panel.icons = cells;
        panel.grid = Some(self.spec);
        panel.origins.clear();
        for cell in panel.hidden.values_mut() {
            *cell = clamp(*cell);
        }
        target.replace_panel(index, &panel)?;
        let other = self
            .other
            .clone()
            .unwrap_or_else(|| Side::from_panel(&panel, self.portrait).flipped());
        target.other.insert(index, other);
        target.name = self.name.clone();
        Ok(target)
    }
}
impl GridSpec {
    pub(crate) fn transpose(&mut self) {
        // Rebuild using public adjustments to discard any absolute Explorer spacing.
        let old = *self;
        *self = Self::default();
        self.adjust(0, old.rows - self.columns);
        self.adjust(1, old.columns - self.rows);
        self.size = old.size;
        self.region = match old.region {
            Some(Region::Custom {
                start: (x, y),
                end: (a, b),
            }) => Some(Region::Custom {
                start: (y, x),
                end: (b, a),
            }),
            other => other,
        };
    }
}
impl Engine {
    pub fn template(&self) -> Option<&Template> {
        self.store.templates.get(self.template_index)
    }
    pub fn create_template(&mut self, name: &str) -> Result<(), Text> {
        let name = name.trim();
        if name.is_empty()
            || name.chars().count() > 48
            || self
                .store
                .templates
                .iter()
                .any(|a| a.name.to_lowercase() == name.to_lowercase())
        {
            return Err(Text::BadName);
        }
        let display = self.displays.get(self.panel);
        let portrait = display.is_some_and(|d| d.portrait);
        let panel = self.store.active().map(|l| l.panel(self.panel));
        let ratio = display
            .and_then(|d| {
                let w = d.grid.width.max(d.grid.height) as i64;
                let h = d.grid.width.min(d.grid.height) as i64;
                RATIOS
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, (a, b))| {
                        (w * 1000 - h * 1000 * i64::from(*a) / i64::from(*b)).abs()
                    })
                    .map(|(n, _)| n)
            })
            .unwrap_or(0);
        let mut spec = panel.as_ref().and_then(|l| l.grid).unwrap_or_default();
        if panel.is_none() && portrait {
            spec.transpose();
        }
        let t = Template {
            other: self
                .store
                .other_panel(self.panel, portrait)
                .ok()
                .map(|p| Side::from_panel(&p, !portrait)),
            other_ratio: Some(ratio),
            name: name.into(),
            portrait,
            ratio,
            spec,
            cells: panel.map(|l| l.icons).unwrap_or_default(),
        };
        if !t.valid() {
            return Err(Text::Recheck);
        }
        self.change(|s| s.templates.push(t))?;
        self.template_index = self.store.templates.len() - 1;
        self.template_cell = (0, 0);
        self.say(Text::PlanSave);
        Ok(())
    }
    pub fn edit_template(
        &mut self,
        op: impl FnOnce(&mut Template, Cell) -> Result<Cell, Text>,
    ) -> Result<(), Text> {
        let index = self.template_index;
        let original = self.template().ok_or(Text::NoProfile)?;
        let mut next = original.clone();
        let cell = op(&mut next, self.template_cell)?;
        if !next.valid() {
            return Err(Text::Recheck);
        }
        if original != &next {
            self.change(|s| s.templates[index] = next)?;
            self.say(Text::PlanSave);
        }
        self.template_cell = cell;
        Ok(())
    }
    pub fn move_template_icon(&mut self, id: &str, dest: Cell) -> Result<(), Text> {
        self.edit_template(|t, _| {
            let from = t.cells.get(id).copied().ok_or(Text::Recheck)?;
            for p in t.cells.values_mut() {
                if *p == dest {
                    *p = from;
                }
            }
            t.cells.insert(id.into(), dest);
            Ok(dest)
        })
    }
    pub fn step_template(&mut self, axis: Option<(Axis, Edit)>, delta: i32) -> Result<(), Text> {
        self.edit_template(|t, cell| {
            if let Some((axis, edit)) = axis {
                let mut d = Draft::new(t.layout());
                d.selected = cell;
                d.edit(axis, edit)?;
                t.spec = d.spec();
                t.cells = d.layout.icons;
                Ok(d.selected)
            } else {
                t.spec.adjust(2, delta);
                Ok(cell)
            }
        })
    }
    pub fn apply_template(&mut self) -> Result<(), Text> {
        let mut t = self.template().ok_or(Text::NoProfile)?.clone();
        let display = self.displays.get(self.panel).ok_or(Text::PlanMismatch)?;
        t.rotate(display.portrait);
        let l = t.apply(
            self.store.active().ok_or(Text::NoProfile)?.clone(),
            self.panel,
        )?;
        self.manual(Action::Import(l))?;
        self.say(Text::PlanApplied);
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Store;
    #[test]
    fn disconnected_rotation_and_edits_do_not_touch_live_profiles() {
        let mut e = Engine::new(Default::default(), Store::default(), true);
        let before = e.store.active().unwrap().clone();
        e.create_template("External").unwrap();
        let original = e.template().unwrap().clone();
        e.edit_template(|t, _| {
            t.rotate(true);
            t.ratio = 1;
            Ok((0, 0))
        })
        .unwrap();
        assert_eq!(e.template().unwrap().aspect(), (10, 16));
        assert_eq!(e.template().unwrap().spec.rows, original.spec.columns);
        e.step_template(Some((Axis::Column, Edit::Before)), 0)
            .unwrap();
        assert_eq!(e.store.active(), Some(&before));
        let decoded: Store =
            serde_json::from_slice(&serde_json::to_vec(&e.store).unwrap()).unwrap();
        assert_eq!(decoded.templates, e.store.templates);
        let portrait = e.template().unwrap().clone();
        e.apply_template().unwrap();
        assert_eq!(e.store.active().unwrap().other[&0].spec, portrait.spec);
        assert_eq!(e.store.active().unwrap().other[&0].cells, portrait.cells);
        let mut restored = e.template().unwrap().clone();
        restored.rotate(false);
        assert_eq!(restored.ratio, original.ratio);
        restored.rotate(true);
        assert_eq!(restored, portrait);
        assert_eq!(e.store.active().unwrap().name, "External");
        assert_eq!(
            e.store.active().unwrap().grid.unwrap().rows,
            original.spec.rows
        );
        e.displays.clear();
        e.create_template("Disconnected").unwrap();
        e.edit_template(|t, _| {
            t.rotate(true);
            Ok((0, 0))
        })
        .unwrap();
        assert_eq!(e.apply_template(), Err(Text::PlanMismatch));
    }
}
