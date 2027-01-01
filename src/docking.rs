//! An extended desktop adds panels to the primary layout. Explorer may have
//! already scattered the icons by the time the display change arrives.
use crate::{
    displays::{local, monitor, on, Display},
    grid::{GridSpec, RELATIVE},
    i18n::Text,
    model::{Icons, Layout, Profiles, Store},
};

fn device(key: &str) -> &str {
    key.trim_end_matches(['l', 'p'])
}

impl Store {
    // A user upgrading while docked never gets a topology change. Recover the
    // solo layout once, retaining the old composite in the local history.
    pub(crate) fn upgrade_primary(&mut self) -> Result<bool, Text> {
        if self.linked_primary {
            return Ok(false);
        }
        if let Some((key, _)) = self.setup.split_once('+') {
            if let (Some(docked), Some(memory)) = (self.active(), self.saved_setups.get(key)) {
                let single = &memory.profiles.items[memory.profiles.active];
                let repaired = compose(single, key, docked, &self.setup)?;
                if repaired != *docked {
                    self.history.insert(0, (RELATIVE.into(), docked.clone()));
                    self.history.truncate(50);
                    *self.active_mut() = repaired;
                }
            }
        }
        self.linked_primary = true;
        Ok(true)
    }

    pub(crate) fn dock_profiles(
        &self,
        displays: &[Display],
        rotated: Option<Profiles>,
        saved: Option<&Profiles>,
    ) -> Result<Option<Profiles>, Text> {
        let key = Display::setup(displays);
        let Some(primary) = displays.first() else {
            return Err(Text::DesktopError);
        };
        let main_key = key.split('+').next().unwrap();
        let old_key = self.setup.split('+').next().unwrap();
        let source = if device(old_key) == device(main_key) || self.setup.is_empty() {
            self.active().map(|l| (l, self.setup.as_str()))
        } else {
            // A different physical primary must never inherit the last one's cells.
            let solo = self
                .last_view
                .get(device(main_key))
                .map_or(main_key, String::as_str);
            self.saved_setups
                .get(solo)
                .map(|m| (&m.profiles.items[m.profiles.active], solo))
        };
        let Some((source, source_key)) = source else {
            return Ok(rotated);
        };
        let mut current = source.clone();
        let previous: Vec<_> = source_key.split('+').collect();
        if !source_key.is_empty() && previous[0].ends_with('p') != primary.portrait {
            current.rotate_panel(0, primary, None)?;
        }
        // Keep the latest edits on any secondary that stayed connected, even
        // when adding a third monitor changes its index in the sorted list.
        for (d, token) in displays.iter().zip(key.split('+')).skip(1) {
            if let Some(i) = previous.iter().position(|k| device(k) == device(token)) {
                if previous[i].ends_with('p') != d.portrait {
                    current.rotate_panel(i, d, None)?;
                }
            }
        }
        let mut target = rotated.or_else(|| saved.cloned()).unwrap_or_else(|| {
            let mut blank = Layout::new(current.name.clone(), Icons::new());
            blank.grid = current.grid;
            blank.stamp.clone_from(&current.stamp);
            blank.extra = displays[1..]
                .iter()
                .map(|d| GridSpec::from_desktop(d.grid, &Icons::new(), d.grid.size))
                .collect();
            Profiles {
                items: vec![blank],
                active: 0,
                settings_step: None,
            }
        });
        let slot = &mut target.items[target.active];
        *slot = compose(&current, source_key, slot, &key)?;
        Ok(Some(target))
    }
}

// One shell item can only have one position. An explicit assignment to a
// returning secondary takes precedence over its temporary undocked position.
fn compose(source: &Layout, old: &str, target: &Layout, key: &str) -> Result<Layout, Text> {
    let previous: Vec<_> = old.split('+').map(device).collect();
    let next: Vec<_> = key.split('+').map(device).collect();
    let mut result = source.panel(0);
    result.name.clone_from(&target.name);
    let primary = result.grid.ok_or(Text::NoProfile)?;
    if let Some(side) = source.other.get(&0) {
        result.other.insert(0, side.clone());
    }
    for (i, id) in next.iter().enumerate().skip(1) {
        let (owner, index) = match previous.iter().position(|k| k == id) {
            Some(j) => (source, j),
            None => (target, i),
        };
        let mut spec = owner.spec_at(index).ok_or(Text::DisplayMismatch)?;
        spec.size = primary.size;
        result.extra.push(spec);
        if let Some(side) = owner.other.get(&index) {
            result.other.insert(i, side.clone());
        }
        for (item, &pos) in owner.icons.iter().chain(&owner.hidden) {
            if monitor(pos) != index {
                continue;
            }
            result.icons.remove(item);
            result.hidden.remove(item);
            result.moved.remove(item);
            result.pending.remove(item);
            result.origins.remove(item);
            let dest = on(i, local(pos));
            if owner.hidden.contains_key(item) {
                result.hidden.insert(item.clone(), dest);
            } else {
                result.icons.insert(item.clone(), dest);
                if owner.pending.contains(item) {
                    result.pending.insert(item.clone());
                }
                if owner.moved.contains(item) {
                    result.moved.insert(item.clone());
                }
            }
        }
    }

    // Only items from a departing panel need a temporary home. Reserve
    // everybody else's cells first. Never capture the shell's transient pixels.
    for (item, &pos) in source.icons.iter().chain(&source.hidden) {
        if monitor(pos) == 0 || result.icons.contains_key(item) || result.hidden.contains_key(item)
        {
            continue;
        }
        let prior = target
            .icons
            .get(item)
            .or_else(|| target.hidden.get(item))
            .copied()
            .filter(|&p| monitor(p) == 0 && result.contains(p));
        let preferred = prior.unwrap_or_else(|| {
            let (x, y) = local(pos);
            (x.min(primary.columns - 1), y.min(primary.rows - 1))
        });
        if source.hidden.contains_key(item) {
            result.hidden.insert(item.clone(), preferred);
        } else {
            let cell = result.nearest(preferred, &result.icons)?;
            result.icons.insert(item.clone(), cell);
            let owner = if prior.is_some() { target } else { source };
            if owner.pending.contains(item) {
                result.pending.insert(item.clone());
            }
            if owner.moved.contains(item) {
                result.moved.insert(item.clone());
            }
        }
    }

    // Rebase undo origins by monitor identity rather than the old slot number.
    result.origins.clear();
    for item in &result.moved {
        let i = monitor(result.icons[item]);
        let (owner, keys) = if previous.contains(&next[i]) && source.moved.contains(item) {
            (source, &previous)
        } else {
            (target, &next)
        };
        if let Some(mut origin) = owner.origins.get(item).copied() {
            if let Some(j) = next
                .iter()
                .position(|id| Some(id) == keys.get(monitor(origin.cell)))
            {
                origin.cell = on(j, local(origin.cell));
                if result.contains(origin.cell) {
                    result.origins.insert(item.clone(), origin);
                }
            }
        }
    }
    if let (Some(side), Some(before)) = (result.other.get_mut(&0), target.other.get(&0)) {
        // Recover the portrait/landscape positions of returning icons too.
        for (id, &cell) in &before.cells {
            if result.icons.get(id).is_some_and(|&p| monitor(p) == 0)
                && !side.cells.contains_key(id)
                && side.spec.contains(cell)
                && !side.cells.values().any(|&p| p == cell)
            {
                side.cells.insert(id.clone(), cell);
            }
        }
    }
    result.sync_sides();
    // A round trip by itself is not a new edit.
    let stamp = std::mem::replace(&mut result.stamp, target.stamp.clone());
    if result != *target {
        result.stamp = stamp;
    }
    if !result.valid() {
        return Err(Text::Recheck);
    }
    Ok(result)
}
