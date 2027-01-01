//! Each setup keeps its own history. Docking carries the primary layout forward.
//! Monitor IDs stay in the local library. Layout exports use monitor numbers.
use crate::{
    desktop::Grid,
    grid::{Cell, GridSpec, Mode, Plan, RELATIVE},
    i18n::Text,
    model::{Icons, Layout, Profiles, Store},
};
use serde::{Deserialize, Serialize};
use std::mem;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Display {
    pub id: u64,
    pub primary: bool,
    pub portrait: bool,
    pub grid: Grid,
    /// Full-screen rectangle in Windows coordinates, independent of Explorer's origin.
    pub bounds: [i32; 4],
    pub inset: (i32, i32),
}

impl Display {
    // A stable local identifier, independent of resolution, work area and DPI.
    pub fn fingerprint(units: &[u16]) -> u64 {
        units
            .iter()
            .take_while(|&&c| c != 0)
            .fold(0xcbf29ce484222325, |h, &c| {
                (h ^ u64::from(c)).wrapping_mul(0x100000001b3)
            })
    }
    fn key(self) -> String {
        format!("{:016x}{}", self.id, if self.portrait { 'p' } else { 'l' })
    }
    pub fn setup(displays: &[Self]) -> String {
        displays
            .iter()
            .map(|d| d.key())
            .collect::<Vec<_>>()
            .join("+")
    }
}

// One band per display. This keeps all original single-display cells unchanged
// and lets undo, hidden positions and drag origins carry a monitor as well.
pub const BAND: i32 = 80;
pub fn monitor(cell: Cell) -> usize {
    (cell.0 / BAND) as usize
}
pub fn local(cell: Cell) -> Cell {
    (cell.0 % BAND, cell.1)
}
pub fn on(index: usize, cell: Cell) -> Cell {
    (index as i32 * BAND + cell.0, cell.1)
}

impl Layout {
    pub fn spec_at(&self, index: usize) -> Option<GridSpec> {
        if index == 0 {
            self.grid
        } else {
            self.extra.get(index - 1).copied()
        }
    }

    pub fn contains(&self, cell: Cell) -> bool {
        cell.0 >= 0
            && self
                .spec_at(monitor(cell))
                .is_some_and(|s| s.contains(local(cell)))
    }

    pub fn surfaces(&self, displays: &[Display]) -> Result<Vec<(GridSpec, Grid)>, Text> {
        if self.extra.len() + 1 != displays.len() {
            return Err(Text::DisplayMismatch);
        }
        displays
            .iter()
            .enumerate()
            .map(|(i, d)| Ok((self.spec_at(i).ok_or(Text::NoProfile)?, d.grid)))
            .collect()
    }
    pub fn effective_size(&self, displays: &[Display]) -> Result<i32, Text> {
        self.surfaces(displays)?
            .into_iter()
            .try_fold(256, |size, (s, g)| Ok(size.min(s.effective_size(g)?)))
    }
    pub fn plan(
        &self,
        displays: &[Display],
        live: &Icons,
        mode: Mode,
        corner: bool,
    ) -> Result<Plan, Text> {
        let origins = self.origins.values().map(|o| o.cell).collect();
        crate::grid::plan_across(
            &self.surfaces(displays)?,
            live,
            &self.icons,
            mode,
            corner,
            &origins,
        )
    }
    pub fn panel(&self, index: usize) -> Self {
        let mut panel = self.clone();
        panel.grid = self.spec_at(index);
        panel.extra.clear();
        panel.other.clear();
        for map in [&mut panel.icons, &mut panel.hidden] {
            map.retain(|_, p| {
                let keep = monitor(*p) == index;
                *p = local(*p);
                keep
            });
        }
        panel.pending.retain(|id| panel.icons.contains_key(id));
        panel.moved.retain(|id| panel.icons.contains_key(id));
        // Include origins on this screen even when the icon now lives elsewhere.
        panel.origins.retain(|_, o| {
            let keep = monitor(o.cell) == index;
            o.cell = local(o.cell);
            keep
        });
        panel
    }

    pub fn replace_panel(&mut self, index: usize, panel: &Self) -> Result<(), Text> {
        let spec = panel.grid.ok_or(Text::NoProfile)?;
        if index == 0 {
            self.grid = Some(spec);
        } else {
            *self.extra.get_mut(index - 1).ok_or(Text::Recheck)? = spec;
        }
        // Explorer's icon size is global, even though row and column counts are local.
        self.grid.as_mut().ok_or(Text::NoProfile)?.size = spec.size;
        for other in &mut self.extra {
            other.size = spec.size;
        }
        for (dest, src) in [
            (&mut self.icons, &panel.icons),
            (&mut self.hidden, &panel.hidden),
        ] {
            dest.retain(|_, p| monitor(*p) != index);
            dest.extend(src.iter().map(|(k, &p)| (k.clone(), on(index, p))));
        }
        self.moved.retain(|id| self.icons.contains_key(id));
        self.pending.retain(|id| self.icons.contains_key(id));
        self.origins
            .retain(|id, o| monitor(o.cell) != index && self.moved.contains(id));
        for (id, o) in &panel.origins {
            if self.moved.contains(id) {
                let mut origin = *o;
                origin.cell = on(index, origin.cell);
                self.origins.insert(id.clone(), origin);
            }
        }
        if !self.valid() {
            return Err(Text::Recheck);
        }
        Ok(())
    }

    pub fn nearest(&self, preferred: Cell, occupied: &Icons) -> Result<Cell, Text> {
        let first = monitor(preferred);
        for i in std::iter::once(first).chain((0..=self.extra.len()).filter(|&i| i != first)) {
            let spec = self.spec_at(i).ok_or(Text::NoProfile)?;
            let busy = occupied
                .iter()
                .filter(|(_, p)| monitor(**p) == i)
                .map(|(k, &p)| (k.clone(), local(p)))
                .collect();
            if let Ok(p) = spec.nearest(local(preferred), &busy) {
                return Ok(on(i, p));
            }
        }
        Err(Text::NoSpace)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Memory {
    pub profiles: Profiles,
    pub history: Vec<(String, Layout)>,
    pub undo: Vec<Profiles>,
    pub redo: Vec<Profiles>,
}

pub fn valid_memory(
    profiles: &Profiles,
    history: &[(String, Layout)],
    undo: &[Profiles],
    redo: &[Profiles],
    count: usize,
) -> bool {
    let fits = |l: &Layout| l.extra.len() + 1 == count && l.valid();
    std::iter::once(profiles).chain(undo).chain(redo).all(|p| {
        p.active < p.items.len()
            && p.items.iter().all(fits)
            && p.settings_step
                .as_ref()
                .is_none_or(crate::settings::Settings::valid)
    }) && history.iter().all(|(key, l)| key != RELATIVE || fits(l))
}

impl Store {
    pub(crate) fn select_memory(
        &mut self,
        displays: &[Display],
        legacy: &str,
        live: &Icons,
        paired: Option<Profiles>,
    ) -> Result<bool, Text> {
        let primary = *displays.first().ok_or(Text::DesktopError)?;
        let key = Display::setup(displays);
        if self.setup == key && self.active().is_some() {
            return Ok(false);
        }
        // The pre-2.8 library only managed the primary display. Retain it,
        // including its history, even on an upgrade while docked.
        if self.setup.is_empty() {
            if self.active().is_none() && self.screens.contains_key(legacy) {
                self.initialize_grid(legacy, primary.grid, live)?;
            }
            if self.active().is_some() {
                self.setup = primary.key();
                if self.setup == key {
                    return Ok(true);
                }
            }
        }
        let previous = self.active().cloned();
        let same_primary = self.setup.split('+').next() == Some(primary.key().as_str());
        if let Some(profiles) = self.screens.remove(RELATIVE) {
            self.saved_setups.insert(
                mem::take(&mut self.setup),
                Memory {
                    profiles,
                    history: mem::take(&mut self.history),
                    undo: mem::take(&mut self.undo),
                    redo: mem::take(&mut self.redo),
                },
            );
        }
        let profiles = if let Some(saved) = self.saved_setups.remove(&key) {
            self.history = saved.history;
            self.undo = saved.undo;
            self.redo = saved.redo;
            paired.unwrap_or(saved.profiles)
        } else if let Some(paired) = paired {
            paired
        } else {
            // Start a new configuration from the actual desktop. Preserve
            // hidden icons and do not inherit undo steps from another setup.
            let mut profile = previous.unwrap_or_else(|| Layout::new(String::new(), Icons::new()));
            profile.other.clear();
            let visible: Icons = live
                .iter()
                .filter(|(k, _)| !profile.hidden.contains_key(*k))
                .map(|(k, &p)| (k.clone(), p))
                .collect();
            let size = profile.grid.map_or(primary.grid.size, |s| s.size);
            let mut specs = displays.iter().enumerate().map(|(i, d)| {
                let g = d.grid;
                let here: Icons = visible
                    .iter()
                    .filter(|(_, p)| {
                        (g.left..g.left + g.width).contains(&p.0)
                            && (g.top..g.top + g.height).contains(&p.1)
                    })
                    .map(|(k, &p)| (k.clone(), p))
                    .collect();
                let mut s = GridSpec::from_desktop(g, &here, size);
                if i == 0 {
                    if let Some(single) = self.saved_setups.get(&primary.key()) {
                        let group = &single.profiles;
                        s = group.items[group.active].grid.unwrap_or(s);
                        s.size = size;
                    }
                }
                s
            });
            profile.grid = specs.next();
            profile.extra = specs.collect();
            // A new portrait grid can have fewer native cells than the
            // landscape desktop. Make room before mapping a single icon.
            let mut capacity = profile
                .grid
                .iter()
                .chain(&profile.extra)
                .map(|s| s.columns * s.rows)
                .sum::<i32>();
            while (capacity as usize) < visible.len() {
                let mut choice = None;
                let mut best = 0;
                for (i, d) in displays.iter().enumerate() {
                    let spec = profile.spec_at(i).ok_or(Text::NoProfile)?;
                    for axis in [0, 1] {
                        let mut bigger = spec;
                        bigger.adjust(axis, 1);
                        if let Ok(size) = bigger.effective_size(d.grid) {
                            if size > best && bigger != spec {
                                best = size;
                                choice = Some((i, bigger, spec));
                            }
                        }
                    }
                }
                let (i, bigger, old) = choice.ok_or(Text::NoSpace)?;
                capacity += bigger.columns * bigger.rows - old.columns * old.rows;
                if i == 0 {
                    profile.grid = Some(bigger);
                } else {
                    profile.extra[i - 1] = bigger;
                }
            }
            let spec = profile.grid.ok_or(Text::NoProfile)?;
            for p in profile.hidden.values_mut() {
                *p = (local(*p).0.min(spec.columns - 1), p.1.min(spec.rows - 1));
            }
            profile.icons.clear();
            let plan = profile.plan(displays, &visible, Mode::Capture, false)?;
            profile.icons = plan.cells;
            profile.pending.retain(|k| profile.icons.contains_key(k));
            profile.moved.retain(|k| profile.icons.contains_key(k));
            profile.origins.retain(|id, o| {
                same_primary
                    && profile.moved.contains(id)
                    && spec.contains(o.cell)
                    && profile.icons.get(id) != Some(&o.cell)
            });
            profile.stamp = crate::model::now();
            for (index, d) in displays.iter().enumerate() {
                let side =
                    crate::pairs::Side::from_panel(&profile.panel(index), d.portrait).flipped();
                profile.other.insert(index, side);
            }
            if !profile.valid() {
                return Err(Text::NoProfile);
            }
            Profiles {
                active: 0,
                items: vec![profile],
                settings_step: None,
            }
        };
        self.setup = key;
        self.screens.insert(RELATIVE.into(), profiles);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        grid::{Axis, Draft, Edit, Region},
        model::{export_layout, import_layout},
    };
    fn screen(id: u64, left: i32, top: i32, portrait: bool) -> Display {
        Display {
            id,
            primary: id == 1,
            portrait,
            bounds: [0; 4],
            inset: (0, 0),
            grid: Grid {
                left,
                top,
                width: if portrait { 1080 } else { 1920 },
                height: if portrait { 1920 } else { 1080 },
                dx: 100,
                dy: 100,
                dpi: 96,
                size: 48,
            },
        }
    }
    fn desk() -> Icons {
        Icons::from([("alpha".into(), (104, 102)), ("beta".into(), (904, 602))])
    }
    fn pixels(l: &Layout, displays: &[Display]) -> Icons {
        l.icons
            .iter()
            .map(|(id, &p)| {
                let i = monitor(p);
                (
                    id.clone(),
                    l.spec_at(i).unwrap().pixel(displays[i].grid, local(p)),
                )
            })
            .collect()
    }
    #[test]
    fn a_new_portrait_grid_expands_to_fit_without_rewriting_landscape() {
        let wide = [screen(1, 0, 0, false)];
        let mut tall = [screen(1, 0, 0, true)];
        tall[0].grid.width = 300;
        tall[0].grid.height = 600;
        let live = (0..23)
            .map(|i| (format!("app-{i}"), ((i % 10) * 100 + 4, (i / 10) * 100 + 2)))
            .collect();
        let mut s = Store::default();
        s.select_setup(&wide, "", &live).unwrap();
        let original = s.active().unwrap().clone();
        s.select_setup(&tall, "", &live).unwrap();
        assert_eq!(s.active().unwrap().icons.len(), 23);
        assert!(s.active().unwrap().valid());
        assert!(s.active().unwrap().effective_size(&tall).is_ok());
        s.select_setup(&wide, "", &live).unwrap();
        // The previously unused portrait side now remembers a denser screen mode.
        assert_eq!(s.active().unwrap().panel(0), original.panel(0));
        assert!(s.active().unwrap().other[&0]
            .spec
            .effective_size(tall[0].grid)
            .is_ok());
    }

    #[test]
    fn legacy_docked_upgrade_keeps_solo_profiles_history_and_hidden() {
        let single = screen(1, 0, 0, false);
        let dual = [single, screen(2, -1920, 0, false)];
        let live = desk();
        let mut store = Store::default();
        store.initialize_grid("old", single.grid, &live).unwrap();
        let original = store.clone();
        let mut layout = store.active().unwrap().clone();
        layout.edit_visibility("beta").unwrap();
        store.capture_edit(layout);
        store.checkpoint(&original);
        let before = store.active().unwrap().clone();
        store.select_setup(&dual, "", &live).unwrap();
        assert!(store.undo.is_empty() && store.history.is_empty());
        assert_eq!(store.active().unwrap().hidden, before.hidden);
        assert!(store.active().unwrap().valid());
        store.select_setup(&[single], "", &live).unwrap();
        let mut migrated = store.active().unwrap().clone();
        let other = migrated.other.remove(&0).unwrap();
        assert!(other.portrait && other.valid());
        assert_eq!(migrated, before);
        assert_eq!(store.undo.len(), 1);
        assert_eq!(store.history.len(), 1);
        store.navigate(true, store.settings(false)).unwrap();
        assert_eq!(store.active(), original.active());
    }

    #[test]
    fn orientations_and_profiles_round_trip_after_restart() {
        let landscape = [screen(1, 0, 0, false)];
        let portrait = [screen(1, 0, 0, true)];
        let live = desk();
        let mut s = Store::default();
        s.select_setup(&landscape, "", &live).unwrap();
        let wide = s.active().unwrap().clone();
        s.select_setup(&portrait, "", &live).unwrap();
        assert_eq!(s.spec().columns, 10);
        let before = s.clone();
        s.add_cells("Reading", s.spec(), s.active().unwrap().icons.clone())
            .unwrap();
        s.active_mut().grid.as_mut().unwrap().region = Some(Region::Center);
        s.active_mut().icons.insert("alpha".into(), (4, 17));
        let tall = s.active().unwrap().clone();
        s.checkpoint(&before);
        s.navigate(true, s.settings(false)).unwrap();
        s.select_setup(&landscape, "", &live).unwrap();
        assert_eq!(s.active(), Some(&wide));
        assert!(s.redo.is_empty());
        let dir = std::env::temp_dir().join(format!("guardian-rotate-{}", std::process::id()));
        s.save(&dir).unwrap();
        let mut s = Store::load(&dir).unwrap();
        std::fs::remove_file(dir.join("desktop-guardian.json")).unwrap();
        std::fs::remove_file(dir.join("state.redb")).unwrap();
        std::fs::remove_dir(dir).unwrap();
        s.select_setup(&portrait, "", &live).unwrap();
        s.navigate(false, s.settings(false)).unwrap();
        assert_eq!(s.active(), Some(&tall));
        assert_eq!(
            s.active()
                .unwrap()
                .plan(&portrait, &live, Mode::Restore, true)
                .unwrap()
                .cells,
            tall.icons
        );
        let mut scaled = portrait;
        scaled[0].grid.width = 1440;
        scaled[0].grid.dpi = 144;
        assert!(!s.select_setup(&scaled, "", &live).unwrap());
        assert_eq!(s.active(), Some(&tall));
    }

    #[test]
    fn two_displays_reconnect_left_above_and_right_without_stealing_cells() {
        let one = screen(1, 0, 0, false);
        let dual = [one, screen(2, -1080, -200, true)];
        let mut live = desk();
        let mut s = Store::default();
        s.select_setup(&[one], "", &live).unwrap();
        let solo = s.active().unwrap().clone();
        live.insert("beta".into(), (-971, -95));
        s.select_setup(&dual, "", &live).unwrap();
        assert_eq!(s.active().unwrap().panel(0).icons, solo.icons);
        // Only a deliberate drag may transfer a known item to a new screen.
        let mut l = s.active().unwrap().clone();
        let drop = l.plan(&dual, &live, Mode::Drag, false).unwrap();
        l.reconcile(drop.cells, true);
        assert_eq!(monitor(l.icons["beta"]), 1);
        assert_eq!(local(l.icons["beta"]), local(l.icons["alpha"]));
        l.accept_icon("beta");
        assert!(l.valid());
        let mut positions = pixels(&l, &dual);
        positions.insert("alpha".into(), (-1, 37));
        let p = l.plan(&dual, &positions, Mode::Drag, false).unwrap();
        l.reconcile(p.cells, true);
        assert_eq!(monitor(l.icons["alpha"]), 1);
        assert_eq!(l.origins["alpha"].cell, solo.icons["alpha"]);
        assert_eq!(
            l.put_back(Some("alpha")).unwrap().icons["alpha"],
            solo.icons["alpha"]
        );
        s.capture_edit(l.clone());
        for other in [
            vec![one],
            vec![one, screen(2, 1920, 0, false)],
            vec![one, screen(3, -1080, 0, true)],
        ] {
            s.select_setup(&other, "", &desk()).unwrap();
            if other.len() == 1 {
                assert_eq!(s.active(), Some(&solo));
            }
            assert_ne!(s.setup, Display::setup(&dual));
            s.select_setup(&dual, "", &live).unwrap();
            assert_eq!(s.active(), Some(&l));
        }
        for (x, y) in [(0, -1920), (1920, 0), (-1080, 0)] {
            let changed = [one, screen(2, x, y, true)];
            assert!(!s.select_setup(&changed, "", &live).unwrap());
            let p = l.plan(&changed, &desk(), Mode::Restore, true).unwrap();
            assert_eq!(p.moves, pixels(&l, &changed));
            assert_eq!(p.cells, l.icons);
        }
    }

    #[test]
    fn secondary_edits_hide_show_export_and_invalid_screen() {
        let setup = [screen(1, 0, 0, false), screen(2, 1920, 0, true)];
        let mut live = desk();
        live.insert("beta".into(), (2024, 102));
        let mut s = Store::default();
        s.select_setup(&setup, "", &live).unwrap();
        let mut layout = s.active().unwrap().clone();
        let mut draft = Draft::new(layout.panel(1));
        draft.selected = (0, 0);
        draft.edit(Axis::Column, Edit::Before).unwrap();
        layout.replace_panel(1, &draft.layout).unwrap();
        assert_eq!(layout.icons["beta"], on(1, (2, 1)));
        assert_eq!(layout.icons["alpha"], (1, 1));
        layout.edit_visibility("beta").unwrap();
        assert_eq!(layout.hidden["beta"], on(1, (2, 1)));
        layout.edit_visibility("beta").unwrap();
        assert_eq!(layout.icons["beta"], on(1, (2, 1)));
        let file =
            std::env::temp_dir().join(format!("guardian-displays-{}.json", std::process::id()));
        export_layout(&file, &layout).unwrap();
        assert_eq!(import_layout(&file).unwrap(), layout);
        std::fs::remove_file(file).unwrap();
        assert_eq!(layout.surfaces(&setup[..1]), Err(Text::DisplayMismatch));
        layout.icons.insert("bad".into(), on(2, (0, 0)));
        assert!(!layout.valid());
    }

    #[test]
    fn upgrading_while_docked_repairs_stale_primary_once_and_keeps_history() {
        let single = screen(1, 0, 0, false);
        let dual = [screen(1, 1920, 0, false), screen(2, 0, 0, false)];
        let mut s = Store::default();
        let live: Icons = (0..48)
            .map(|i| {
                (
                    format!("item-{i}"),
                    ((i % 16) * 100 + 4, (i / 16) * 100 + 2),
                )
            })
            .collect();
        s.select_setup(&[single], "", &live).unwrap();
        s.active_mut().grid.as_mut().unwrap().region = Some(Region::Center);
        let expected = s.active().unwrap().clone();
        s.select_setup(&dual, "", &live).unwrap();
        assert_eq!(s.active().unwrap().panel(0), expected.panel(0));
        let bad = s.active_mut();
        for i in 0..10 {
            let id = format!("item-{i}");
            bad.icons.insert(id.clone(), (7 + i % 3, 4 + i / 3));
            bad.pending.insert(id);
        }
        bad.icons.insert("obsolete".into(), (18, 9));
        bad.icons.insert("external-only".into(), on(1, (4, 4)));
        bad.sync_sides();
        assert!(bad.valid());
        let stale = bad.clone();
        let mut json = serde_json::to_value(s).unwrap();
        json.as_object_mut().unwrap().remove("linked_primary");
        let mut s: Store = serde_json::from_value(json).unwrap();
        let displaced = pixels(&stale, &dual);
        assert!(s.select_setup(&dual, "", &displaced).unwrap());
        let l = s.active().unwrap();
        assert_eq!(l.panel(0), expected.panel(0));
        assert_eq!(l.other[&0], expected.other[&0]);
        assert_eq!(l.panel(1).icons, stale.panel(1).icons);
        assert_eq!(s.history[0].1, stale);
        let p = l
            .plan(&dual, &pixels(l, &dual), Mode::Restore, true)
            .unwrap();
        assert!(p.moves.is_empty());
        s.active_mut().icons.insert("item-1".into(), (17, 5));
        let mut restarted: Store =
            serde_json::from_value(serde_json::to_value(s).unwrap()).unwrap();
        assert!(!restarted.select_setup(&dual, "", &live).unwrap());
        assert_eq!(restarted.active().unwrap().icons["item-1"], (17, 5));
    }

    #[test]
    fn primary_edits_follow_docking_both_ways_even_with_a_new_arrival() {
        let one = screen(1, 0, 0, false);
        let dual = [one, screen(2, 1920, 0, false)];
        let mut s = Store::default();
        let mut live = desk();
        s.select_setup(&[one], "", &live).unwrap();
        s.select_setup(&dual, "", &live).unwrap();
        s.active_mut().icons.insert("alpha".into(), (11, 3));
        s.active_mut().grid.as_mut().unwrap().adjust(1, -1);
        s.active_mut()
            .other
            .get_mut(&0)
            .unwrap()
            .cells
            .insert("alpha".into(), (2, 11));
        s.active_mut().extra[0].adjust(0, -2);
        let stored = s.active().unwrap().clone();
        s.select_setup(&[one], "", &live).unwrap();
        assert_eq!(s.active().unwrap().panel(0), stored.panel(0));
        assert_eq!(s.active().unwrap().other[&0], stored.other[&0]);
        s.active_mut().icons.insert("alpha".into(), (18, 1));
        s.active_mut().edit_visibility("beta").unwrap();
        let expected = s.active().unwrap().panel(0);
        live.remove("beta");
        live.insert("alpha".into(), (2010, 6));
        live.insert("new".into(), (4, 2));
        s.select_setup(&dual, "", &live).unwrap();
        let l = s.active().unwrap();
        assert_eq!(l.panel(0), expected);
        assert_eq!(l.extra, stored.extra);
        let p = l.plan(&dual, &live, Mode::Restore, true).unwrap();
        s.active_mut().reconcile(p.cells, false);
        assert_eq!(s.active().unwrap().icons["alpha"], (18, 1));
        assert_eq!(
            s.active().unwrap().pending.iter().collect::<Vec<_>>(),
            ["new"]
        );
        assert!(s.active().unwrap().hidden.contains_key("beta"));
    }

    #[test]
    fn monitor_identity_survives_reindexing_and_rotation_while_docking() {
        let wide = screen(1, 0, 0, false);
        let right = screen(3, 1920, 0, false);
        let dual = [wide, right];
        let triple = [wide, screen(2, -1920, 0, false), right];
        let mut live = desk();
        live.insert("other".into(), (2024, 202));
        let mut s = Store::default();
        s.select_setup(&dual, "", &live).unwrap();
        let layout = s.active().unwrap().clone();
        s.select_setup(&triple, "", &live).unwrap();
        assert_eq!(s.active().unwrap().panel(0), layout.panel(0));
        assert_eq!(s.active().unwrap().panel(2), layout.panel(1));
        assert!(s.active().unwrap().panel(1).icons.is_empty());
        s.active_mut().icons.insert("other".into(), on(2, (3, 4)));
        let tall = [screen(1, 0, 0, true), right];
        s.select_setup(&tall, "", &live).unwrap();
        assert_eq!(s.active().unwrap().panel(0).icons, layout.other[&0].cells);
        assert_eq!(s.active().unwrap().icons["other"], on(1, (3, 4)));
        s.select_setup(&dual, "", &live).unwrap();
        assert_eq!(s.active().unwrap().panel(0).icons, layout.panel(0).icons);
        assert_eq!(s.active().unwrap().icons["other"], on(1, (3, 4)));
    }

    #[test]
    fn full_primary_spills_only_new_items_onto_the_second_display() {
        let displays = [screen(1, 0, 0, false), screen(2, 1920, 0, false)];
        let mut s = GridSpec::default();
        s.adjust(0, -80);
        s.adjust(1, -60);
        let mut l = Layout::new("desk".into(), Icons::from([("alpha".into(), (0, 0))]));
        l.grid = Some(s);
        l.extra = vec![s];
        let plan = l.plan(&displays, &desk(), Mode::Restore, true).unwrap();
        assert_eq!(plan.cells["alpha"], (0, 0));
        assert_eq!(plan.cells["beta"], on(1, (0, 0)));
        let mut full = desk();
        full.insert("extra".into(), (104, 202));
        assert_eq!(
            l.plan(&displays, &full, Mode::Restore, true).unwrap_err(),
            Text::NoSpace
        );
    }
}
