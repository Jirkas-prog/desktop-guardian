use crate::{desktop::Grid, i18n::Text, model::Icons};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub type Cell = (i32, i32);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Region {
    UpperRight,
    Center,
    Custom { start: Cell, end: Cell },
    Nearby,
}

impl Region {
    pub fn bounds(self, s: GridSpec) -> Option<(Cell, Cell)> {
        let w = s.columns;
        let h = s.rows;
        match self {
            Self::Nearby => None,
            Self::UpperRight => Some(((w - 1, 0), ((w - 4).max(0), 3.min(h - 1)))),
            Self::Center => {
                let x = (w - 5).max(0) / 2;
                let y = (h - 5).max(0) / 2;
                Some(((x, y), (w - x - 1, h - y - 1)))
            }
            Self::Custom { start, end } => Some((start, end)),
        }
    }
    pub fn contains(self, s: GridSpec, (x, y): Cell) -> bool {
        self.bounds(s).is_some_and(|((a, b), (c, d))| {
            (a.min(c)..=a.max(c)).contains(&x) && (b.min(d)..=b.max(d)).contains(&y)
        })
    }
    // Rank in concentric square rings. Twice the coordinates preserve the true
    // midpoint of an even-sized grid. Inside cells always precede overflow.
    fn rank(self, s: GridSpec, p: Cell) -> (bool, bool, i32, i32) {
        let ((a, b), (c, d)) = self.bounds(s).unwrap();
        let (u, v) = if self == Self::Center {
            (a + c, b + d)
        } else {
            (2 * a, 2 * b)
        };
        let x = (p.0 * 2 - u).abs();
        let y = (p.1 * 2 - v).abs();
        let outside = !self.contains(s, p);
        let last = p == (0, 0) && (!matches!(self, Self::Custom { .. }) || outside);
        (last, outside, x.max(y), x * x + y * y)
    }
}
pub const RELATIVE: &str = "relative";

// Store integer cell indices. Pixel coordinates exist only at the Explorer boundary.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct GridSpec {
    pub columns: i32,
    pub rows: i32,
    pub size: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<Region>,
    // Preserve the exact spacing of a desktop imported from Explorer on its first run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reference: Option<Reference>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Reference {
    width: i32,
    height: i32,
    x: i32,
    y: i32,
    dx: i32,
    dy: i32,
}

impl Default for GridSpec {
    fn default() -> Self {
        Self {
            columns: 19,
            rows: 8,
            size: 48,
            region: None,
            reference: None,
        }
    }
}
impl GridSpec {
    pub fn from_desktop(g: Grid, icons: &Icons, size: i32) -> Self {
        fn common(values: impl Iterator<Item = i32>) -> i32 {
            let mut counts = BTreeMap::new();
            for v in values {
                *counts.entry(v).or_insert(0usize) += 1;
            }
            counts
                .into_iter()
                .max_by_key(|(_, n)| *n)
                .map(|p| p.0)
                .unwrap_or(0)
        }
        let x = common(icons.values().map(|p| (p.0 - g.left).rem_euclid(g.dx)));
        let y = common(icons.values().map(|p| (p.1 - g.top).rem_euclid(g.dy)));
        let columns = (g.width / g.dx).clamp(1, crate::displays::BAND);
        let rows = (g.height / g.dy).clamp(1, 60);
        let mut spec = Self {
            columns,
            rows,
            size: size.clamp(16, 256),
            region: None,
            reference: None,
        };
        let native = icons
            .values()
            .all(|&(a, b)| (a - g.left - x) % g.dx == 0 && (b - g.top - y) % g.dy == 0);
        if native
            && !icons.is_empty()
            && x < g.dx / 2
            && y < g.dy / 2
            && g.width / g.dx == columns
            && g.height / g.dy == rows
        {
            spec.reference = Some(Reference {
                width: g.width,
                height: g.height,
                x,
                y,
                dx: g.dx,
                dy: g.dy,
            });
        }
        spec
    }

    pub fn adjust(&mut self, axis: u32, delta: i32) {
        let old = *self;
        match axis {
            0 => self.columns = (self.columns + delta).clamp(1, crate::displays::BAND),
            1 => self.rows = (self.rows + delta).clamp(1, 60),
            _ => self.size = (self.size + delta * 4).clamp(16, 256),
        }
        if old != *self {
            self.reference = None;
        }
    }
    pub fn destination(self, corner: bool) -> Region {
        self.region.unwrap_or(if corner {
            Region::UpperRight
        } else {
            Region::Nearby
        })
    }
    pub fn valid(self) -> bool {
        if let Some(Region::Custom { start, end }) = self.region {
            if !self.contains(start) || !self.contains(end) {
                return false;
            }
        }
        if !(1..=crate::displays::BAND).contains(&self.columns)
            || !(1..=60).contains(&self.rows)
            || !(16..=256).contains(&self.size)
        {
            return false;
        }
        if let Some(r) = self.reference {
            return (1..=65536).contains(&r.width)
                && (1..=65536).contains(&r.height)
                && (1..=r.width).contains(&r.dx)
                && (1..=r.height).contains(&r.dy)
                && (0..r.dx).contains(&r.x)
                && (0..r.dy).contains(&r.y)
                && r.width / r.dx == self.columns
                && r.height / r.dy == self.rows;
        }
        true
    }
    pub(crate) fn contains(self, (x, y): Cell) -> bool {
        (0..self.columns).contains(&x) && (0..self.rows).contains(&y)
    }
    #[cfg(test)]
    pub fn validate(self, cells: &Icons) -> bool {
        let mut used = BTreeSet::new();
        self.valid()
            && !cells.is_empty()
            && cells.iter().all(|(id, &cell)| {
                !id.is_empty()
                    && id.len() <= 32768
                    && !id.contains('\0')
                    && self.contains(cell)
                    && used.insert(cell)
            })
    }
    pub fn effective_size(self, g: Grid) -> Result<i32, Text> {
        if g.dpi <= 0 || !self.valid() {
            return Err(Text::DesktopError);
        }
        let (w, h) = if let Some(r) = self.reference {
            (
                ratio(r.dx, g.width, r.width),
                ratio(r.dy, g.height, r.height),
            )
        } else {
            (g.width / self.columns, g.height / self.rows)
        };
        let max = (w * 96 / g.dpi - 4).min(h * 96 / g.dpi - 24);
        if max < 16 {
            return Err(Text::TooDense);
        }
        Ok(self.size.min(max))
    }
    pub fn pixel(self, g: Grid, (col, row): Cell) -> Cell {
        let side = ratio(g.size, g.dpi, 96);
        let (x, y) = if let Some(r) = self.reference {
            (
                ratio(r.x + r.dx * col, g.width, r.width),
                ratio(r.y + r.dy * row, g.height, r.height),
            )
        } else {
            (
                ((2 * col + 1) * g.width / self.columns - side) / 2,
                row * g.height / self.rows + 2,
            )
        };
        (
            g.left + x.clamp(0, (g.width - side).max(0)),
            g.top + y.clamp(0, (g.height - side).max(0)),
        )
    }
    pub fn native(self, g: Grid) -> bool {
        self.reference.is_some_and(|r| {
            r.width == g.width && r.height == g.height && r.dx == g.dx && r.dy == g.dy
        })
    }
    fn slots(self) -> impl Iterator<Item = Cell> {
        (0..self.columns)
            .rev()
            .flat_map(move |c| (0..self.rows).map(move |r| (c, r)))
    }

    pub fn nearest(self, target: Cell, cells: &Icons) -> Result<Cell, Text> {
        let used: BTreeSet<_> = cells.values().copied().collect();
        self.slots()
            .filter(|p| !used.contains(p))
            .min_by_key(|&p| distance(p, target))
            .ok_or(Text::NoSpace)
    }

    pub fn plan(
        self,
        g: Grid,
        live: &Icons,
        saved: &Icons,
        mode: Mode,
        corner: bool,
    ) -> Result<Plan, Text> {
        plan_across(&[(self, g)], live, saved, mode, corner, &BTreeSet::new())
    }

    pub fn plan_layout(
        self,
        g: Grid,
        live: &Icons,
        layout: &crate::model::Layout,
        mode: Mode,
        corner: bool,
    ) -> Result<Plan, Text> {
        let origins = layout.origins.values().map(|o| o.cell).collect();
        plan_across(&[(self, g)], live, &layout.icons, mode, corner, &origins)
    }
}

pub fn plan_across(
    surfaces: &[(GridSpec, Grid)],
    live: &Icons,
    saved: &Icons,
    mode: Mode,
    corner: bool,
    origins: &BTreeSet<Cell>,
) -> Result<Plan, Text> {
    use crate::displays::{local, monitor, on};
    let Some(&(primary, _)) = surfaces.first() else {
        return Err(Text::DesktopError);
    };
    if surfaces.iter().any(|(s, _)| !s.valid()) {
        return Err(Text::ImportError);
    }
    let contains = |p| {
        surfaces
            .get(monitor(p))
            .is_some_and(|(s, _)| s.contains(local(p)))
    };
    let pixel = |p| {
        let (s, g) = surfaces[monitor(p)];
        s.pixel(g, local(p))
    };
    let mut cells = Icons::new();
    let mut used = BTreeSet::new();
    // Installers can insert a shortcut at (0,0) and displace a whole column.
    // Process arrivals before interpreting any changed coordinates as a drag.
    let arrivals = mode != Mode::Capture && live.keys().any(|id| !saved.contains_key(id));
    // Keep stationary icons in place when a drag ends on an occupied cell.
    for (id, &p) in live {
        if let Some(&slot) = saved.get(id) {
            if contains(slot)
                && (arrivals || mode == Mode::Restore || pixel(slot) == p)
                && used.insert(slot)
            {
                cells.insert(id.clone(), slot);
            }
        }
    }
    for (id, &pos) in live {
        if cells.contains_key(id) {
            continue;
        }
        let free = surfaces
            .iter()
            .enumerate()
            .flat_map(|(i, (s, _))| s.slots().map(move |p| on(i, p)))
            .filter(|p| !used.contains(p));
        let region = primary.destination(corner);
        let slot =
            if mode != Mode::Capture && region != Region::Nearby && !saved.contains_key(id) {
                // Within a zone, prefer cells that do not block Put back.
                // A small explicit zone and a full grid still use every slot.
                free.min_by_key(|&p| {
                    let (last, outside, ring, distance) = region.rank(primary, local(p));
                    (
                        monitor(p),
                        last,
                        outside,
                        origins.contains(&p),
                        ring,
                        distance,
                    )
                })
            } else {
                // A drop just inside a screen edge belongs to that monitor,
                // even if the nearest cell by distance lies across the seam.
                let target = surfaces.iter().position(|(_, g)| {
                    (g.left..g.left + g.width).contains(&pos.0)
                        && (g.top..g.top + g.height).contains(&pos.1)
                });
                free.min_by_key(|&p| {
                    (
                        target.is_some_and(|i| monitor(p) != i),
                        arrivals && p == (0, 0),
                        arrivals && origins.contains(&p),
                        distance(pixel(p), pos),
                    )
                })
            }
            .ok_or(Text::NoSpace)?;
        used.insert(slot);
        cells.insert(id.clone(), slot);
    }
    let moves = cells
        .iter()
        .filter_map(|(id, &slot)| {
            let p = pixel(slot);
            (live[id] != p).then(|| (id.clone(), p))
        })
        .collect();
    // Keep positions of absent shortcuts available for a later reconnect.
    if mode != Mode::Capture {
        for (id, &slot) in saved {
            if !cells.contains_key(id) && contains(slot) && used.insert(slot) {
                cells.insert(id.clone(), slot);
            }
        }
    }
    Ok(Plan { cells, moves })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Column,
    Row,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    Before,
    After,
    Remove,
}

#[derive(Clone, Debug)]
pub struct Draft {
    pub layout: crate::model::Layout,
    pub selected: Cell,
}
impl Draft {
    pub fn new(layout: crate::model::Layout) -> Self {
        let s = layout.grid.unwrap_or_default();
        Self {
            layout,
            selected: (s.columns / 2, s.rows / 2),
        }
    }
    pub fn spec(&self) -> GridSpec {
        self.layout.grid.unwrap_or_default()
    }
    pub fn edit(&mut self, axis: Axis, op: Edit) -> Result<(), Text> {
        let old = self.spec();
        let column = axis == Axis::Column;
        let size = if column { old.columns } else { old.rows };
        let selected = if column {
            self.selected.0
        } else {
            self.selected.1
        };
        let at = selected + i32::from(op == Edit::After);
        let removing = op == Edit::Remove;
        let mut next = old;
        next.adjust(if column { 0 } else { 1 }, if removing { -1 } else { 1 });
        if next == old {
            return Err(Text::Limit);
        }
        let map = |(x, y): Cell| {
            let v = if column { x } else { y };
            let dest = if removing {
                if v == at {
                    return None;
                }
                v - i32::from(v > at)
            } else {
                v + i32::from(v >= at)
            };
            Some(if column { (dest, y) } else { (x, dest) })
        };
        // Claim unaffected cells first. Only the deleted strip needs new homes.
        let mut mapped = Icons::new();
        let mut displaced = vec![];
        for (id, &cell) in &self.layout.icons {
            if let Some(p) = map(cell) {
                mapped.insert(id.clone(), p);
            } else {
                displaced.push((cell, id));
            }
        }
        displaced.sort();
        for (cell, id) in displaced {
            let slot = next.nearest(cell, &mapped)?;
            mapped.insert(id.clone(), slot);
        }
        if let Some(Region::Custom { start, end }) = old.region {
            let remap = |cell: Cell| {
                map(cell).unwrap_or((cell.0.min(next.columns - 1), cell.1.min(next.rows - 1)))
            };
            next.region = Some(Region::Custom {
                start: remap(start),
                end: remap(end),
            });
        }
        for cell in self.layout.hidden.values_mut() {
            *cell = map(*cell).unwrap_or((cell.0.min(next.columns - 1), cell.1.min(next.rows - 1)));
        }
        // An inserted strip shifts both ends of a move. A deleted origin
        // has no exact replacement. Undoing this edit also restores that origin.
        self.layout.origins.retain(|_, o| {
            if let Some(cell) = map(o.cell) {
                o.cell = cell;
                true
            } else {
                false
            }
        });
        self.layout.icons = mapped;
        self.layout.grid = Some(next);
        let cursor = if removing { at.min(size - 2) } else { at };
        if column {
            self.selected.0 = cursor;
        } else {
            self.selected.1 = cursor;
        }
        Ok(())
    }
}
fn ratio(v: i32, n: i32, d: i32) -> i32 {
    ((v as i64 * n as i64 + d as i64 / 2) / d as i64) as i32
}
fn distance((x, y): Cell, (a, b): Cell) -> i64 {
    (x as i64 - a as i64).pow(2) + (y as i64 - b as i64).pow(2)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Restore,
    Capture,
    Drag,
}
#[derive(Debug)]
pub struct Plan {
    pub moves: Icons,
    pub cells: Icons,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn screen() -> Grid {
        Grid {
            width: 2560,
            height: 1516,
            dx: 133,
            dy: 182,
            dpi: 168,
            size: 48,
            ..Default::default()
        }
    }
    #[test]
    fn exact_migration_and_resolution_roundtrip() {
        let g = screen();
        let live = Icons::from([
            ("a".into(), (24, 2)),
            ("b".into(), (2418, 1276)),
            ("c".into(), (290, 548)),
        ]);
        let s = GridSpec::from_desktop(g, &live, 48);
        assert_eq!((s.columns, s.rows), (19, 8));
        let p = s
            .plan(g, &live, &Icons::new(), Mode::Capture, false)
            .unwrap();
        assert_eq!(p.cells["b"], (18, 7));
        assert!(p.moves.is_empty());
        for (w, h, dpi) in [
            (1920, 1040, 96),
            (3840, 2080, 192),
            (1366, 724, 96),
            (1600, 2460, 168),
        ] {
            let mut resized = Grid {
                width: w,
                height: h,
                left: 100,
                top: 60,
                dpi,
                ..g
            };
            resized.size = s.effective_size(resized).unwrap();
            let projected = s
                .plan(resized, &live, &p.cells, Mode::Restore, true)
                .unwrap();
            assert_eq!(projected.cells, p.cells);
            let back = s
                .plan(g, &projected.moves, &p.cells, Mode::Restore, true)
                .unwrap();
            assert_eq!(back.moves, live);
        }
    }
    #[test]
    fn drop_snaps_and_does_not_displace_stationary_neighbor() {
        let g = screen();
        let s = GridSpec::default();
        let saved = Icons::from([("a".into(), (1, 1)), ("b".into(), (5, 5))]);
        let mut live = Icons::from([
            ("a".into(), s.pixel(g, (5, 5))),
            ("b".into(), s.pixel(g, (5, 5))),
        ]);
        let p = s.plan(g, &live, &saved, Mode::Drag, false).unwrap();
        assert_eq!(p.cells["b"], (5, 5));
        assert_ne!(p.cells["a"], (5, 5));
        let (x, y) = s.pixel(g, (3, 6));
        live.insert("a".into(), (x + 10, y - 4));
        let p = s.plan(g, &live, &saved, Mode::Drag, true).unwrap();
        assert_eq!(p.cells["a"], (3, 6));
        assert_eq!(p.moves["a"], (x, y));
    }
    #[test]
    fn inserting_and_deleting_a_strip_leaves_other_cells_ordered() {
        for axis in [Axis::Column, Axis::Row] {
            let xy = |a, b| if axis == Axis::Column { (a, b) } else { (b, a) };
            let cells = Icons::from([
                ("before".into(), xy(0, 1)),
                ("target".into(), xy(2, 1)),
                ("after".into(), xy(3, 1)),
                ("last".into(), xy(4, 2)),
            ]);
            let mut l = crate::model::Layout::new("test".into(), cells.clone());
            l.grid = Some(GridSpec {
                columns: 5,
                rows: 5,
                ..Default::default()
            });
            let mut d = Draft::new(l);
            d.selected = xy(2, 1);
            d.edit(axis, Edit::Before).unwrap();
            assert_eq!(d.layout.icons["before"], xy(0, 1));
            assert_eq!(d.layout.icons["target"], xy(3, 1));
            assert!(d
                .layout
                .icons
                .values()
                .all(|&(x, y)| if axis == Axis::Column { x != 2 } else { y != 2 }));
            d.edit(axis, Edit::Remove).unwrap();
            assert_eq!(d.layout.icons, cells);
            d.edit(axis, Edit::Remove).unwrap();
            assert_eq!(d.layout.icons.len(), 4);
            assert_eq!(d.layout.icons["after"], xy(2, 1));
            assert_eq!(d.layout.icons["last"], xy(3, 2));
            assert_eq!(d.layout.icons["before"], xy(0, 1));
            assert_ne!(d.layout.icons["target"], xy(2, 1));
            assert!(d.layout.valid());
        }
    }

    #[test]
    fn installer_arrivals_win_no_existing_cells_even_during_a_drag() {
        let g = screen();
        let spec = GridSpec::default();
        let saved = Icons::from([
            ("first".into(), (0, 0)),
            ("second".into(), (0, 1)),
            ("right".into(), (18, 0)),
        ]);
        let live = Icons::from([
            ("first".into(), spec.pixel(g, (0, 1))),
            ("second".into(), spec.pixel(g, (0, 2))),
            ("right".into(), spec.pixel(g, (18, 0))),
            ("new1".into(), spec.pixel(g, (0, 0))),
            ("new2".into(), spec.pixel(g, (0, 1))),
        ]);
        for corner in [true, false] {
            let p = spec.plan(g, &live, &saved, Mode::Drag, corner).unwrap();
            assert!(spec.validate(&p.cells));
            for (id, cell) in &saved {
                assert_eq!(p.cells[id], *cell);
            }
            if corner {
                assert_eq!(p.cells["new1"], (18, 1));
                assert_eq!(p.cells["new2"], (17, 0));
            }
        }
        let p = spec
            .plan(
                g,
                &Icons::from([("new".into(), spec.pixel(g, (0, 0)))]),
                &Icons::new(),
                Mode::Restore,
                false,
            )
            .unwrap();
        assert_ne!(p.cells["new"], (0, 0));
    }
    #[test]
    fn custom_rectangles_center_and_full_zone_overflow() {
        let mut s = GridSpec::default();
        let saved = Icons::from([("known".into(), (16, 3))]);
        let mut live = Icons::from([("known".into(), (0, 0))]);
        for id in ["a", "b", "c", "d"] {
            live.insert(id.into(), (1, 1));
        }
        s.region = Some(Region::Custom {
            start: (16, 3),
            end: (15, 4),
        });
        let p = s
            .plan(screen(), &live, &saved, Mode::Restore, false)
            .unwrap();
        assert_eq!(p.cells["known"], (16, 3));
        assert_eq!(p.cells["a"], (16, 4));
        assert_eq!(p.cells["b"], (15, 3));
        assert_eq!(p.cells["c"], (15, 4));
        assert!(!s.region.unwrap().contains(s, p.cells["d"]));
        s.region = Some(Region::Center);
        let p = s
            .plan(screen(), &live, &saved, Mode::Restore, true)
            .unwrap();
        assert_eq!(p.cells["a"], (9, 3));
        assert_eq!(p.cells["b"], (9, 4));
        assert_eq!(p.cells["known"], (16, 3));
        s.region = Some(Region::Custom {
            start: (50, 0),
            end: (3, 3),
        });
        assert!(!s.valid());
    }
    #[test]
    fn leave_top_left_until_every_other_cell_is_taken() {
        let s = GridSpec {
            columns: 1,
            rows: 3,
            ..Default::default()
        };
        let g = screen();
        let mut saved = Icons::from([("first".into(), (0, 1))]);
        let mut live = Icons::from([("first".into(), (0, 0)), ("new".into(), (0, 0))]);
        for corner in [true, false] {
            let plan = s.plan(g, &live, &saved, Mode::Restore, corner).unwrap();
            assert_eq!(plan.cells["new"], (0, 2));
            assert_eq!(plan.cells["first"], (0, 1));
        }
        saved.insert("new".into(), (0, 2));
        live.insert("last".into(), (0, 0));
        let plan = s.plan(g, &live, &saved, Mode::Restore, true).unwrap();
        assert_eq!(plan.cells["last"], (0, 0));
    }

    #[test]
    fn new_icons_fill_from_right_and_full_grids_reject_changes() {
        let g = screen();
        let s = GridSpec {
            columns: 2,
            rows: 1,
            ..Default::default()
        };
        let mut live = Icons::from([("a".into(), (0, 0)), ("b".into(), (0, 0))]);
        let p = s
            .plan(g, &live, &Icons::new(), Mode::Restore, true)
            .unwrap();
        assert_eq!(p.cells["a"], (1, 0));
        assert_eq!(p.cells["b"], (0, 0));
        live.insert("c".into(), (0, 0));
        assert_eq!(
            s.plan(g, &live, &p.cells, Mode::Restore, true).unwrap_err(),
            Text::NoSpace
        );
        let mut layout = crate::model::Layout::new("one".into(), p.cells);
        layout.grid = Some(s);
        let mut draft = Draft::new(layout.clone());
        assert_eq!(draft.edit(Axis::Column, Edit::Remove), Err(Text::NoSpace));
        assert_eq!(draft.layout, layout);
    }
}

#[test]
fn arrivals_avoid_return_cells_without_ignoring_the_zone_or_losing_capacity() {
    use crate::model::{Layout, MoveOrigin};
    let g = Grid {
        width: 1920,
        height: 1040,
        dpi: 96,
        size: 48,
        ..Default::default()
    };
    let mut s = GridSpec::default();
    let mut layout = Layout::new("Studio".into(), Icons::from([("moved".into(), (4, 4))]));
    let origin = (18, 0);
    layout.moved.insert("moved".into());
    layout.origins.insert(
        "moved".into(),
        MoveOrigin {
            cell: origin,
            was_new: false,
        },
    );
    let live = Icons::from([
        ("moved".into(), s.pixel(g, (4, 4))),
        ("arrival".into(), s.pixel(g, origin)),
    ]);
    for corner in [true, false] {
        let plan = s
            .plan_layout(g, &live, &layout, Mode::Restore, corner)
            .unwrap();
        assert_ne!(plan.cells["arrival"], origin);
        assert_eq!(plan.cells["moved"], (4, 4));
        if corner {
            assert!(Region::UpperRight.contains(s, plan.cells["arrival"]));
        }
    }
    s.region = Some(Region::Custom {
        start: origin,
        end: origin,
    });
    let p = s
        .plan_layout(g, &live, &layout, Mode::Restore, true)
        .unwrap();
    assert_eq!(p.cells["arrival"], origin);
    s.region = None;
    let mut full = layout.icons.clone();
    for cell in s.slots().filter(|&p| p != origin && p != (4, 4)) {
        full.insert(format!("item{cell:?}"), cell);
    }
    layout.icons = full;
    let mut arrivals = layout
        .icons
        .iter()
        .map(|(k, &p)| (k.clone(), s.pixel(g, p)))
        .collect::<Icons>();
    arrivals.insert("new".into(), (0, 0));
    let p = s
        .plan_layout(g, &arrivals, &layout, Mode::Restore, true)
        .unwrap();
    assert_eq!(p.cells["new"], origin);
    assert!(s.validate(&p.cells));
}
