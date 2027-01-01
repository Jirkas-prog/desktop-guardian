//! One independent grid per orientation. Coordinates are always monitor-local.
//! The live half stays in Layout for backwards compatibility. Never project
//! the dormant half onto Explorer until the monitor actually rotates.
use crate::{
    displays::Display,
    grid::{GridSpec, RELATIVE},
    i18n::Text,
    model::{Icons, Layout, Profiles, Store},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Side {
    pub portrait: bool,
    pub spec: GridSpec,
    pub cells: Icons,
}
impl Side {
    pub fn from_panel(panel: &Layout, portrait: bool) -> Self {
        Self {
            portrait,
            spec: panel.grid.unwrap_or_default(),
            cells: panel.icons.clone(),
        }
    }
    pub fn valid(&self) -> bool {
        let mut used = BTreeSet::new();
        self.spec.valid()
            && self.cells.iter().all(|(id, &p)| {
                !id.is_empty()
                    && id.len() <= 32768
                    && !id.contains('\0')
                    && self.spec.contains(p)
                    && used.insert(p)
            })
    }
    pub fn flipped(mut self) -> Self {
        self.portrait = !self.portrait;
        // An 80-column layout cannot be transposed into more than 60 rows.
        if self.spec.columns <= 60 {
            self.spec.transpose();
            for cell in self.cells.values_mut() {
                *cell = (cell.1, cell.0);
            }
        }
        self
    }
    // The target may be a tiny display mode that cannot fit even 16 px icons.
    fn accommodate(&mut self, display: &Display) -> Result<(), Text> {
        let g = display.grid;
        if self.spec.effective_size(g).is_ok() {
            return Ok(());
        }
        let mut spec = GridSpec::default();
        for (axis, limit) in [
            (0, g.width * 96 / g.dpi.max(1) / 20),
            (1, g.height * 96 / g.dpi.max(1) / 40),
        ] {
            let dim = if axis == 0 {
                self.spec.columns
            } else {
                self.spec.rows
            };
            spec.adjust(
                axis,
                dim.min(limit).max(1) - if axis == 0 { spec.columns } else { spec.rows },
            );
        }
        spec.size = self.spec.size;
        spec.effective_size(g)?;
        self.spec = spec;
        self.cells.retain(|_, cell| spec.contains(*cell));
        Ok(())
    }
    pub fn fit(&self, mut panel: Layout) -> Result<Layout, Text> {
        let mut spec = self.spec;
        // New shortcuts can arrive while a side is inactive. Reserve every
        // existing position first and only expand a full grid when necessary.
        while ((spec.columns * spec.rows) as usize) < panel.icons.len() {
            let before = spec;
            spec.adjust(if spec.rows < 60 { 1 } else { 0 }, 1);
            if spec == before {
                return Err(Text::NoSpace);
            }
        }
        let mut cells: Icons = self
            .cells
            .iter()
            .filter(|(k, _)| panel.icons.contains_key(*k))
            .map(|(k, &v)| (k.clone(), v))
            .collect();
        let clamp = |(x, y): (i32, i32)| (x.min(spec.columns - 1), y.min(spec.rows - 1));
        for (id, &pos) in &panel.icons {
            if !cells.contains_key(id) {
                cells.insert(id.clone(), spec.nearest(clamp(pos), &cells)?);
            }
        }
        for pos in panel.hidden.values_mut() {
            *pos = clamp(*pos);
        }
        panel.origins.clear();
        panel.grid = Some(spec);
        panel.icons = cells;
        Ok(panel)
    }
}

fn family(setup: &str) -> String {
    setup
        .split('+')
        .map(|key| key.trim_end_matches(['p', 'l']))
        .collect::<Vec<_>>()
        .join("+")
}
fn flipped_key(key: &str, index: usize) -> String {
    key.split('+')
        .enumerate()
        .map(|(i, k)| {
            if i != index {
                return k.to_owned();
            }
            let mut k = k.to_owned();
            let suffix = if k.pop() == Some('p') { 'l' } else { 'p' };
            k.push(suffix);
            k
        })
        .collect::<Vec<_>>()
        .join("+")
}
impl Store {
    pub fn other_panel(&self, index: usize, portrait: bool) -> Result<Layout, Text> {
        let layout = self.active().ok_or(Text::NoProfile)?;
        let panel = layout.panel(index);
        if let Some(side) = layout.other.get(&index) {
            return side.fit(panel);
        }
        // Pre-pair releases stored a separate configuration for each rotation.
        if let Some(saved) = self.saved_setups.get(&flipped_key(&self.setup, index)) {
            if let Some(prior) = saved.profiles.items.iter().find(|l| l.name == layout.name) {
                return Side::from_panel(&prior.panel(index), !portrait).fit(panel);
            }
        }
        Side::from_panel(&panel, portrait).flipped().fit(panel)
    }

    // Upgrade an old profile once, before a capture can change its initial layout.
    pub fn ensure_pair(&mut self, displays: &[Display]) -> Result<(), Text> {
        for (index, d) in displays.iter().enumerate() {
            let Some(layout) = self.active() else {
                return Ok(());
            };
            if layout.other.contains_key(&index) || layout.spec_at(index).is_none() {
                continue;
            }
            let panel = self.other_panel(index, d.portrait)?;
            self.active_mut()
                .other
                .insert(index, Side::from_panel(&panel, !d.portrait));
        }
        Ok(())
    }
    pub fn select_setup(
        &mut self,
        displays: &[Display],
        legacy: &str,
        live: &Icons,
    ) -> Result<bool, Text> {
        let key = Display::setup(displays);
        let repaired = self.upgrade_primary()?;
        if self.setup == key && self.active().is_some() {
            return Ok(repaired);
        }
        let old = self.setup.clone();
        let group = family(&key);
        let source_key = if family(&old) == group {
            Some(old.clone())
        } else {
            self.last_view.get(&group).cloned()
        };
        let source = source_key.as_ref().and_then(|k| {
            if k == &key || family(k) != group {
                return None;
            }
            if *k == old {
                self.screens.get(RELATIVE)
            } else {
                self.saved_setups.get(k).map(|m| &m.profiles)
            }
        });
        let saved = self.saved_setups.get(&key).map(|m| &m.profiles);
        let paired = if let (Some(profiles), Some(k)) = (source, source_key.as_ref()) {
            Some(rotate_group(profiles, k, displays, saved)?)
        } else {
            None
        };
        let paired = if family(&old) != group {
            self.dock_profiles(displays, paired, saved)?
        } else {
            paired
        };
        let changed = self.select_memory(displays, legacy, live, paired)?;
        self.ensure_pair(displays)?;
        if !old.is_empty() && self.saved_setups.contains_key(&old) {
            self.last_view.insert(family(&old), old);
        }
        self.last_view.remove(&group);
        Ok(changed)
    }
}
impl Layout {
    pub(crate) fn rotate_panel(
        &mut self,
        i: usize,
        d: &Display,
        prior: Option<&Layout>,
    ) -> Result<(), Text> {
        let current = self.panel(i);
        let outgoing = Side::from_panel(&current, !d.portrait);
        let mut incoming = self
            .other
            .remove(&i)
            .or_else(|| prior.map(|p| Side::from_panel(&p.panel(i), d.portrait)))
            .unwrap_or_else(|| outgoing.clone().flipped());
        incoming.accommodate(d)?;
        let panel = incoming.fit(current)?;
        panel.grid.ok_or(Text::NoProfile)?.effective_size(d.grid)?;
        self.replace_panel(i, &panel)?;
        self.other.insert(i, outgoing);
        Ok(())
    }
    // A file can be imported with any combination of physical orientations.
    // Older files have no opposite side, so keep their original interpretation.
    pub fn align_import(&mut self, displays: &[Display]) -> Result<(), Text> {
        for (i, d) in displays.iter().enumerate() {
            if self.other.get(&i).is_some_and(|s| s.portrait == d.portrait) {
                self.rotate_panel(i, d, None)?;
            }
        }
        Ok(())
    }
}
fn rotate_group(
    source: &Profiles,
    old: &str,
    displays: &[Display],
    saved: Option<&Profiles>,
) -> Result<Profiles, Text> {
    let mut group = source.clone();
    for layout in &mut group.items {
        let prior = saved.and_then(|g| g.items.iter().find(|l| l.name == layout.name));
        for (i, (key, d)) in old.split('+').zip(displays).enumerate() {
            if key.ends_with('p') == d.portrait {
                continue;
            }
            layout.rotate_panel(i, d, prior)?;
        }
    }
    // Preserve legacy profiles that used to exist only in the target orientation.
    if let Some(saved) = saved {
        for profile in &saved.items {
            if !group.items.iter().any(|p| p.name == profile.name) {
                group.items.push(profile.clone());
            }
        }
    }
    Ok(group)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        engine::{Action, Engine},
        grid::{Axis, Edit},
        model::{export_layout, import_layout},
    };
    fn preview() -> Engine {
        Engine::new(Default::default(), Store::default(), true)
    }
    fn rotate(d: &mut Display) {
        d.portrait = !d.portrait;
        std::mem::swap(&mut d.grid.width, &mut d.grid.height);
    }
    #[test]
    fn changing_the_library_while_docked_survives_reconnecting_rotated() {
        let mut e = preview();
        e.preview_displays();
        e.manual(Action::Create("Work")).unwrap();
        e.choose_side(false).unwrap();
        let id = e.draft.layout.icons.keys().next().unwrap().clone();
        e.move_icon(&id, (1, 1)).unwrap();
        e.save_drafts().unwrap();
        let mut s = e.store;
        let solo = &e.displays[..1];
        s.select_setup(solo, "", &e.live).unwrap();
        assert_ne!(s.active().unwrap().name, "Work");
        let mut s: Store = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        rotate(&mut e.displays[1]);
        s.select_setup(&e.displays, "", &e.live).unwrap();
        let work = s.active().unwrap();
        assert_eq!(work.name, "Work");
        assert_eq!(work.panel(1).icons[&id], (1, 1));
        assert!(work.valid());
    }
    #[test]
    fn older_portrait_profile_has_priority_over_generated_positions() {
        let mut e = preview();
        rotate(&mut e.displays[0]);
        e.store.select_setup(&e.displays, "", &e.live).unwrap();
        let mut old = e.store.active().unwrap().clone();
        old.icons.insert("0-0".into(), (4, 5));
        old.other.clear();
        let mut restored = preview();
        restored.store.active_mut().other.clear();
        restored.store.saved_setups.insert(
            e.store.setup,
            crate::displays::Memory {
                profiles: Profiles {
                    active: 0,
                    items: vec![old],
                    settings_step: None,
                },
                history: vec![],
                undo: vec![],
                redo: vec![],
            },
        );
        restored.store.ensure_pair(&restored.displays).unwrap();
        let wide = restored.store.active().unwrap();
        assert_eq!(wide.icons["0-0"], (0, 0));
        assert_eq!(wide.other[&0].cells["0-0"], (4, 5));
    }
    #[test]
    fn drag_swap_and_history_are_local_to_each_side() {
        let mut e = preview();
        let wide = e.draft.clone();
        e.move_icon("0-0", (0, 1)).unwrap();
        assert_eq!(e.draft.layout.icons["0-1"], (0, 0));
        e.choose_side(true).unwrap();
        let tall = e.draft.clone();
        assert_eq!(tall.layout.icons["0-0"], (0, 0));
        e.move_icon("0-0", (4, 6)).unwrap();
        e.draft_history(true).unwrap();
        assert_eq!(e.draft.layout, tall.layout);
        e.choose_side(false).unwrap();
        assert_eq!(e.draft.layout.icons["0-0"], (0, 1));
        e.draft_history(true).unwrap();
        assert_eq!(e.draft.layout, wide.layout);
        e.draft_history(false).unwrap();
        e.choose_side(true).unwrap();
        e.draft_history(false).unwrap();
        e.draft_step(Some((Axis::Column, Edit::Before)), 0).unwrap();
        e.save_drafts().unwrap();
        let layout = e.store.active().unwrap();
        assert_eq!(layout.icons["0-0"], (0, 1));
        assert_eq!(layout.grid, wide.layout.grid);
        assert_eq!(layout.other[&0].spec.columns, tall.spec().columns + 1);
        assert_eq!(layout.other[&0].cells["0-0"], (5, 6));
        assert!(layout.valid());
    }
    #[test]
    fn edit_inactive_external_then_rotate_restart_and_capture() {
        let mut e = preview();
        e.preview_displays();
        let original = e.store.active().unwrap().clone();
        let primary = original.panel(0);
        let external = original.panel(1);
        let id = external.icons.keys().next().unwrap();
        e.choose_side(false).unwrap();
        e.draft_step(Some((Axis::Row, Edit::After)), 0).unwrap();
        let spec = e.draft.spec();
        let dest = (spec.columns - 1, spec.rows - 1);
        e.move_icon(id, dest).unwrap();
        e.save_drafts().unwrap();
        let inactive = e.store.active().unwrap().clone();
        assert_eq!(inactive.icons, original.icons);
        assert_eq!(inactive.extra, original.extra);
        assert_eq!(inactive.other[&1].cells[id], dest);
        e.manual(Action::Capture).unwrap();
        assert_eq!(e.store.active().unwrap().other[&1], inactive.other[&1]);
        let mut s: Store = serde_json::from_slice(&serde_json::to_vec(&e.store).unwrap()).unwrap();
        rotate(&mut e.displays[1]);
        s.select_setup(&e.displays, "", &Icons::new()).unwrap();
        let swapped = s.active().unwrap();
        assert_eq!(swapped.panel(0).icons, primary.icons);
        assert_eq!(swapped.panel(1).icons[id], dest);
        assert_eq!(swapped.extra[0], spec);
        assert_eq!(swapped.other[&1].cells, external.icons);
        rotate(&mut e.displays[1]);
        s.select_setup(&e.displays, "", &Icons::new()).unwrap();
        assert_eq!(s.active().unwrap().icons, original.icons);
        assert_eq!(s.active().unwrap().other[&1], inactive.other[&1]);
    }
    #[test]
    fn both_sides_survive_exchange_and_new_items_fill_free_cells() {
        let mut e = preview();
        e.choose_side(true).unwrap();
        e.move_icon("0-0", (3, 4)).unwrap();
        e.save_drafts().unwrap();
        let mut layout = e.store.active().unwrap().clone();
        let file = std::env::temp_dir().join(format!("dg-pair-{}.json", std::process::id()));
        export_layout(&file, &layout).unwrap();
        let decoded = import_layout(&file).unwrap();
        std::fs::remove_file(file).unwrap();
        assert_eq!(decoded, layout);
        e.manual(Action::Import(decoded)).unwrap();
        assert_eq!(e.store.active().unwrap().other, layout.other);
        let mut rotated = layout.clone();
        let mut display = e.displays[0];
        rotate(&mut display);
        rotated.align_import(&[display]).unwrap();
        assert_eq!(rotated.grid, Some(layout.other[&0].spec));
        assert_eq!(rotated.icons["0-0"], (3, 4));
        assert_eq!(rotated.other[&0].cells, layout.icons);
        let mut cells = layout.icons.clone();
        cells.insert("new".into(), (3, 4));
        layout.reconcile(cells, false);
        assert_eq!(layout.other[&0].cells["0-0"], (3, 4));
        assert_ne!(layout.other[&0].cells["new"], (3, 4));
        assert!(layout.valid());
        layout
            .other
            .get_mut(&0)
            .unwrap()
            .cells
            .insert("new".into(), (3, 4));
        assert!(!layout.valid());
    }
}
