fn probe_ms(desktop: bool, idle_ms: u32) -> u32 {
    match (desktop, idle_ms >= 15000) {
        (true, false) => 55,
        (false, true) => 1000,
        _ => 220,
    }
}
#[test]
fn idle_backoff_keeps_the_desktop_responsive() {
    assert_eq!(probe_ms(true, 0), 55);
    assert_eq!(probe_ms(false, 0), 220);
    assert_eq!(probe_ms(true, 15000), 220);
    assert_eq!(probe_ms(false, 15000), 1000);
}
use crate::{
    desktop::{dragging, Desktop, Grid},
    displays::{local, monitor, Display},
    grid::{Axis, Cell, Draft, Edit, GridSpec, Mode, Region, RELATIVE},
    i18n::{Language, Text},
    model::{Icons, Layout, Store},
    settings::{Preset, Settings},
    shell,
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    UI::{
        Input::KeyboardAndMouse::GetAsyncKeyState,
        WindowsAndMessaging::{GetCursorPos, WindowFromPoint},
    },
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IconFilter {
    All,
    Pending,
    Moved,
    Hidden,
}

pub struct GridBuffer {
    draft: Draft,
    undo: Vec<Draft>,
    redo: Vec<Draft>,
}
pub struct Engine {
    pub grid_expanded: bool,
    pub editing_other: bool,
    pub preview_other: bool,
    pub drag: Option<(String, Cell)>,
    alternate: Option<GridBuffer>,
    pub store: Store,
    pub grid: Grid,
    pub displays: Vec<Display>,
    pub panel: usize,
    pub startup: bool,
    pub preview: bool,
    pub issue: Option<Text>,
    pub notice: Option<(Text, Instant)>,
    pub template_move: Option<String>,
    pub template_index: usize,
    pub template_cell: Cell,
    pub draft: Draft,
    pub region: Region,
    pub anchor: Option<Cell>,
    pub region_spec: GridSpec,
    pub wallpaper: crate::waves::Wallpaper,
    pub guard_only: bool,
    last_selected: usize,
    pub draft_undo: Vec<Draft>,
    pub draft_redo: Vec<Draft>,
    pub icon_page: usize,
    pub filter: IconFilter,
    pub query: String,
    pub sample: usize,
    pub preset: Option<usize>,
    pub names: std::collections::BTreeMap<String, String>,
    pub smaller: bool,
    pub dir: PathBuf,
    pub palette: crate::style::Palette,
    pub(crate) live: Icons,
    next_poll: Instant,
    next_count: Instant,
    list: HWND,
    down: Option<(i32, i32)>,
    drop_pending: bool,
    last_change: Option<Instant>,
    attempts: u8,
    reflow: bool,
    restore_native: bool,
}

pub enum Action<'a> {
    Capture,
    Create(&'a str),
    Restore,
    Switch(usize),
    Previous(usize),
    Apply,
    Region,
    Settings(Settings),
    Sorted(Option<&'a str>),
    PutBack(Option<&'a str>),
    Toggle(&'a str),
    Undo,
    Redo,
    Import(Layout),
}

fn search_key(s: &str) -> String {
    s.trim()
        .chars()
        .flat_map(char::to_lowercase)
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| match c {
            'á' | 'ä' | 'à' | 'â' => 'a',
            'č' | 'ć' => 'c',
            'ď' => 'd',
            'é' | 'ě' | 'ë' | 'è' => 'e',
            'í' | 'ï' => 'i',
            'ľ' | 'ĺ' => 'l',
            'ň' => 'n',
            'ó' | 'ö' | 'ô' => 'o',
            'ř' | 'ŕ' => 'r',
            'š' => 's',
            'ť' => 't',
            'ú' | 'ů' | 'ü' => 'u',
            'ý' => 'y',
            'ž' => 'z',
            other => other,
        })
        .collect()
}
impl Engine {
    pub fn new(dir: PathBuf, store: Store, preview: bool) -> Self {
        let restore_native = !preview && dir.join("resume-alignment").is_file();
        let mut e = Self {
            palette: store.style,
            store,
            dir: if preview {
                std::env::temp_dir().join(format!("guardian-preview-{}", std::process::id()))
            } else {
                dir
            },
            preview,
            startup: preview || shell::startup(),
            grid: Grid::default(),
            displays: vec![],
            panel: 0,
            issue: None,
            notice: None,
            template_move: None,
            template_index: 0,
            template_cell: (0, 0),
            draft: Draft::new(Layout::new(String::new(), Icons::new())),
            grid_expanded: false,
            editing_other: false,
            preview_other: false,
            drag: None,
            alternate: None,
            region: Region::UpperRight,
            anchor: None,
            region_spec: GridSpec::default(),
            wallpaper: Default::default(),
            draft_undo: vec![],
            draft_redo: vec![],
            icon_page: 0,
            filter: IconFilter::All,
            query: String::new(),
            sample: 0,
            preset: None,
            names: Default::default(),
            smaller: false,
            live: Icons::new(),
            next_poll: Instant::now(),
            next_count: Instant::now(),
            list: std::ptr::null_mut(),
            down: None,
            drop_pending: false,
            last_change: None,
            attempts: 0,
            reflow: false,
            restore_native,
            guard_only: false,
            last_selected: 0,
        };
        if preview {
            e.grid = Grid {
                width: 1920,
                height: 1040,
                dx: 96,
                dy: 100,
                dpi: 96,
                size: 48,
                ..Default::default()
            };
            e.displays.push(Display {
                id: 1,
                primary: true,
                portrait: false,
                grid: e.grid,
                bounds: [0, 0, 1920, 1080],
                inset: (0, 0),
            });
            e.store.setup = Display::setup(&e.displays);
            let mut cells = Icons::new();
            for (col, rows) in [(0, 8), (1, 5), (2, 3), (12, 4), (13, 4), (14, 2), (18, 3)] {
                for row in 0..rows {
                    cells.insert(format!("{col}-{row}"), (col, row));
                }
            }
            let spec = GridSpec::default();
            e.live = cells
                .iter()
                .map(|(id, &p)| (id.clone(), spec.pixel(e.grid, p)))
                .collect();
            let labels = [
                "Calendar",
                "Camera",
                "Design",
                "Documents",
                "Downloads",
                "Finances",
                "Gallery",
                "Mail",
                "Maps",
                "Meetings",
                "Music",
                "Notes",
                "Paint",
                "Personal",
                "Photos",
                "Presentations",
                "Projects",
                "Reading",
                "Reports",
                "Research",
                "Schedule",
                "School",
                "Spreadsheets",
                "Studio",
                "Tasks",
                "Templates",
                "Tools",
                "Videos",
                "Work",
            ];
            for (id, label) in cells.keys().zip(labels) {
                e.names.insert(id.clone(), label.into());
            }
            e.store.capture_cells(spec, cells);
            e.store.ensure_pair(&e.displays).unwrap();
            e.store.active_mut().moved.insert("12-3".into());
            e.store.active_mut().origins.insert(
                "12-3".into(),
                crate::model::MoveOrigin {
                    cell: (9, 2),
                    was_new: false,
                },
            );
            for id in ["18-0", "18-1", "18-2"] {
                e.store.active_mut().pending.insert(id.to_owned());
            }
            e.store.screens.get_mut(RELATIVE).unwrap().items[0].stamp =
                "2026-12-28  09:41:00".into();
        } else {
            if let Err(err) = shell::menu_language(e.store.language) {
                e.say(err);
            }
            e.poll();
        }
        e.begin_draft();
        e
    }

    pub fn display_changed(&mut self) {
        self.wallpaper.display_changed();
        self.next_poll = Instant::now();
        self.down = None;
        self.drop_pending = false;
        self.reflow = true;
        self.last_change = Some(Instant::now());
    }

    pub fn preview_displays(&mut self) {
        assert!(self.preview);
        let grid = Grid {
            left: self.grid.width,
            width: 1080,
            height: 1900,
            ..self.grid
        };
        self.displays.push(Display {
            id: 2,
            primary: false,
            portrait: true,
            grid,
            bounds: [1920, 0, 3000, 1920],
            inset: (0, 0),
        });
        for (id, p) in &mut self.live {
            if id.starts_with("12-") || id.starts_with("13-") || id.starts_with("14-") {
                p.0 += 1080;
                p.1 += 500;
            }
        }
        self.store
            .select_setup(&self.displays, "", &self.live)
            .unwrap();
        // Populate the demo's secondary monitor by explicitly capturing its sample positions.
        self.manual(Action::Capture).unwrap();
        self.store.active_mut().stamp = "2026-12-30  10:15:00".into();
        self.panel = 1;
        self.begin_draft();
    }

    pub fn display_name(&self, index: usize) -> String {
        let lang = self.store.language;
        let Some(d) = self.displays.get(index) else {
            return lang.get(Text::Preview).into();
        };
        let orientation = lang.get(if d.portrait {
            Text::Portrait
        } else {
            Text::Landscape
        });
        if self.displays.len() == 1 {
            format!("{}  ·  {}", lang.get(Text::Preview), orientation)
        } else {
            format!(
                "{} {}/{}  ·  {}",
                lang.get(Text::Monitor),
                index + 1,
                self.displays.len(),
                orientation
            )
        }
    }

    pub fn begin_draft(&mut self) {
        self.grid_expanded = false;
        self.editing_other = false;
        self.alternate = None;
        self.drag = None;
        if let Some(layout) = self.store.active() {
            self.draft = Draft::new(layout.panel(self.panel));
            if !self.live.is_empty() {
                self.draft
                    .layout
                    .icons
                    .retain(|id, _| self.live.contains_key(id));
                self.draft
                    .layout
                    .moved
                    .retain(|id| self.live.contains_key(id));
                self.draft
                    .layout
                    .origins
                    .retain(|id, _| self.live.contains_key(id));
                self.draft
                    .layout
                    .pending
                    .retain(|id| self.live.contains_key(id));
            }
        }
        self.draft_undo.clear();
        self.draft_redo.clear();
    }
    pub fn portrait(&self, index: usize) -> bool {
        self.displays.get(index).is_some_and(|d| d.portrait)
    }
    pub fn choose_side(&mut self, portrait: bool) -> Result<(), Text> {
        if self.editing_other == (self.portrait(self.panel) != portrait) {
            return Ok(());
        }
        if self.alternate.is_none() {
            let l = self
                .store
                .other_panel(self.panel, self.portrait(self.panel))?;
            self.alternate = Some(GridBuffer {
                draft: Draft::new(l),
                undo: vec![],
                redo: vec![],
            });
        }
        let b = self.alternate.as_mut().unwrap();
        std::mem::swap(&mut self.draft, &mut b.draft);
        std::mem::swap(&mut self.draft_undo, &mut b.undo);
        std::mem::swap(&mut self.draft_redo, &mut b.redo);
        self.editing_other = !self.editing_other;
        self.drag = None;
        Ok(())
    }
    pub fn draft_history_available(&self) -> bool {
        !self.draft_undo.is_empty()
            || !self.draft_redo.is_empty()
            || self
                .alternate
                .as_ref()
                .is_some_and(|b| !b.undo.is_empty() || !b.redo.is_empty())
    }
    pub fn move_icon(&mut self, id: &str, dest: Cell) -> Result<(), Text> {
        let mut next = self.draft.clone();
        let from = *next.layout.icons.get(id).ok_or(Text::Missing)?;
        if !next.spec().contains(dest) {
            return Err(Text::Recheck);
        }
        if from == dest {
            return Ok(());
        }
        let other = next
            .layout
            .icons
            .iter()
            .find_map(|(k, &cell)| (cell == dest).then(|| k.clone()));
        if let Some(other) = other {
            next.layout.icons.insert(other.clone(), from);
            next.layout.accept_icon(&other);
        }
        next.layout.icons.insert(id.to_owned(), dest);
        next.layout.accept_icon(id);
        next.selected = dest;
        self.record_draft(next);
        Ok(())
    }
    pub fn draft_fits(&self) -> bool {
        let Some(display) = self.displays.get(self.panel) else {
            return false;
        };
        let fits = |draft: &Draft, other: bool| {
            let mut g = display.grid;
            if other {
                std::mem::swap(&mut g.width, &mut g.height);
            }
            let spec = draft.spec();
            spec.effective_size(g)
                .is_ok_and(|size| spec.size <= self.store.spec().size || size == spec.size)
        };
        fits(&self.draft, self.editing_other)
            && self
                .alternate
                .as_ref()
                .is_none_or(|b| b.undo.is_empty() || fits(&b.draft, !self.editing_other))
    }
    pub fn save_drafts(&mut self) -> Result<(), Text> {
        if !self.draft_fits() {
            return Err(Text::TooDense);
        }
        let orientation = self.portrait(self.panel);
        let was_other = self.editing_other;
        self.choose_side(orientation)?;
        let result = if self.draft_undo.is_empty() {
            match &self.alternate {
                Some(b) if !b.undo.is_empty() => {
                    self.save_offline(self.panel, b.draft.layout.clone())
                }
                _ => Ok(()),
            }
        } else {
            self.manual(Action::Apply)
        };
        if result.is_err() && was_other {
            self.choose_side(!orientation)?;
        }
        result
    }
    fn save_offline(&mut self, index: usize, side: Layout) -> Result<(), Text> {
        let mut layout = self.store.active().ok_or(Text::NoProfile)?.clone();
        if side.name != layout.name || side.stamp != layout.stamp {
            return Err(Text::Recheck);
        }
        let saved = crate::pairs::Side::from_panel(&side, !self.portrait(index));
        if !saved.valid() {
            return Err(Text::Recheck);
        }
        layout.other.insert(index, saved);
        let mut next = self.store.clone();
        next.checkpoint(&self.store);
        next.capture_edit(layout);
        self.commit(next)?;
        self.say(Text::PlanSave);
        Ok(())
    }
    pub fn save_region(&mut self) -> Result<(), Text> {
        if !self.preview_other {
            return self.manual(Action::Region);
        }
        let mut layout = self.store.other_panel(0, self.portrait(0))?;
        let mut spec = layout.grid.ok_or(Text::NoProfile)?;
        if spec != self.region_spec {
            return Err(Text::Recheck);
        }
        spec.region = Some(self.region);
        layout.grid = Some(spec);
        self.save_offline(0, layout)
    }
    pub fn begin_region(&mut self) {
        self.region_spec = if self.preview_other {
            self.store
                .other_panel(0, self.portrait(0))
                .ok()
                .and_then(|l| l.grid)
                .unwrap_or_else(|| self.store.spec())
        } else {
            self.store.spec()
        };
        self.region = self.region_spec.destination(self.store.corner);
        self.anchor = None;
    }
    pub fn pick_region(&mut self, p: Cell) {
        if let Some(start) = self.anchor.take() {
            self.region = Region::Custom { start, end: p };
        } else {
            self.anchor = Some(p);
            self.region = Region::Custom { start: p, end: p };
        }
    }
    pub fn draft_step(&mut self, edit: Option<(Axis, Edit)>, size_delta: i32) -> Result<(), Text> {
        let mut next = self.draft.clone();
        if let Some((axis, op)) = edit {
            next.edit(axis, op)?;
        } else {
            let mut s = next.spec();
            s.adjust(2, size_delta);
            if s == next.spec() {
                return Err(Text::Limit);
            }
            next.layout.grid = Some(s);
        }
        self.record_draft(next);
        Ok(())
    }
    fn record_draft(&mut self, next: Draft) {
        self.draft_undo
            .push(std::mem::replace(&mut self.draft, next));
        if self.draft_undo.len() > 50 {
            self.draft_undo.remove(0);
        }
        self.draft_redo.clear();
    }
    pub fn draft_history(&mut self, back: bool) -> Result<(), Text> {
        let (from, to) = if back {
            (&mut self.draft_undo, &mut self.draft_redo)
        } else {
            (&mut self.draft_redo, &mut self.draft_undo)
        };
        let other = from.pop().ok_or(Text::Nothing)?;
        to.push(std::mem::replace(&mut self.draft, other));
        Ok(())
    }
    pub fn name<'a>(&'a self, id: &'a str) -> &'a str {
        self.names
            .get(id)
            .map(|s| s.as_str())
            .unwrap_or_else(|| id.rsplit(['\\', '/']).next().unwrap_or(id))
    }
    pub fn icon_ids(&self) -> Vec<&str> {
        let Some(l) = self.store.active() else {
            return vec![];
        };
        let needle = search_key(&self.query);
        let mut ids = l
            .icons
            .keys()
            .chain(l.hidden.keys())
            .filter(|id| {
                self.live.contains_key(*id)
                    && (needle.is_empty() || search_key(self.name(id)).contains(&needle))
                    && match self.filter {
                        IconFilter::All => true,
                        IconFilter::Hidden => l.hidden.contains_key(*id),
                        IconFilter::Moved => l.moved.contains(*id),
                        IconFilter::Pending => l.pending.contains(*id),
                    }
            })
            .map(String::as_str)
            .collect::<Vec<_>>();
        ids.sort_by_cached_key(|id| self.name(id).to_lowercase());
        ids
    }
    fn update_names(&mut self, d: &Desktop) {
        self.names.retain(|id, _| d.icons.contains_key(id));
        for id in d.icons.keys() {
            if !self.names.contains_key(id) {
                if let Some(name) = d.name(id) {
                    self.names.insert(id.clone(), name);
                }
            }
        }
    }
    pub fn say(&mut self, text: Text) {
        self.notice = Some((text, Instant::now()));
    }
    pub fn status(&self) -> Text {
        if self.guard_only {
            return Text::GuardMode;
        }
        match self.issue {
            Some(Text::DesktopError) => Text::Waiting,
            Some(_) => Text::Blocked,
            None if self.store.active().is_none() => Text::Waiting,
            None if self.store.protect => Text::Protected,
            None => Text::Paused,
        }
    }

    pub fn change(&mut self, f: impl FnOnce(&mut Store)) -> Result<(), Text> {
        let mut next = self.store.clone();
        f(&mut next);
        self.commit(next)
    }
    fn commit(&mut self, next: Store) -> Result<(), Text> {
        if !self.preview {
            next.save(&self.dir).map_err(|_| Text::WriteError)?;
        }
        self.store = next;
        self.attempts = 0;
        Ok(())
    }
    pub fn language(&mut self, language: Language) -> Result<(), Text> {
        self.change(|s| s.language = language)?;
        if !self.preview {
            shell::menu_language(language)?;
        }
        Ok(())
    }
    pub fn toggle_waves(&mut self) -> Result<(), Text> {
        let on = !self.store.waves;
        if !self.preview {
            if on {
                if self.grid.width <= 0 || self.grid.height <= 0 || self.issue.is_some() {
                    return Err(Text::DesktopError);
                }
                self.wallpaper.update(
                    &self.dir,
                    &self.displays,
                    self.store.active().ok_or(Text::NoProfile)?,
                    &self.live,
                    &self.store.settings(self.startup),
                )?;
            } else {
                self.wallpaper.restore(&self.dir)?;
            }
        }
        if let Err(e) = self.change(|s| s.waves = on) {
            if on && !self.preview {
                let _ = self.wallpaper.restore(&self.dir);
            }
            return Err(e);
        }
        self.say(if on { Text::WavesOn } else { Text::WavesOff });
        Ok(())
    }
    fn sync_wallpaper(&mut self) {
        if self.preview {
            return;
        }
        if !self.store.waves {
            if self.wallpaper.needs_restore() {
                if let Err(err) = self.wallpaper.restore(&self.dir) {
                    self.say(err);
                }
            }
            return;
        }
        if let Some(l) = self.store.active() {
            if let Err(err) = self.wallpaper.update(
                &self.dir,
                &self.displays,
                l,
                &self.live,
                &self.store.settings(self.startup),
            ) {
                if err == Text::WallpaperChanged {
                    let _ = self.change(|s| s.waves = false);
                }
                self.say(err);
            }
        }
    }
    pub fn selected_settings(&self) -> Settings {
        self.preset
            .and_then(|i| self.store.presets.get(i))
            .map(|p| p.settings.clone())
            .unwrap_or_else(|| self.store.settings(self.startup))
    }
    pub fn add_preset(&mut self, profile: Preset, import: bool) -> Result<(), Text> {
        let mut next = self.store.clone();
        next.add_preset(profile, import)?;
        self.commit(next)?;
        self.preset = Some(self.store.presets.len() - 1);
        self.say(if import {
            Text::PresetImported
        } else {
            Text::PresetSaved
        });
        Ok(())
    }
    pub fn edit_preset(&mut self, remove: bool) -> Result<(), Text> {
        let i = self
            .preset
            .filter(|&i| i < self.store.presets.len())
            .ok_or(Text::NoProfile)?;
        let current = self.store.settings(self.startup);
        self.change(|s| {
            if remove {
                s.presets.remove(i);
            } else {
                s.presets[i].settings = current;
            }
        })?;
        if remove {
            self.preset = None;
        }
        self.say(if remove {
            Text::PresetRemoved
        } else {
            Text::PresetSaved
        });
        Ok(())
    }

    fn settings_effects(
        &mut self,
        from: &Settings,
        to: &Settings,
        layout: &Layout,
    ) -> Result<(), Text> {
        if self.preview {
            return Ok(());
        }
        if from.start_at_sign_in != to.start_at_sign_in {
            shell::set_startup(to.start_at_sign_in)?;
        }
        if from.language != to.language {
            shell::menu_language(to.language)?;
        }
        if to.waves {
            self.wallpaper
                .update(&self.dir, &self.displays, layout, &self.live, to)?;
        } else if from.waves {
            self.wallpaper.restore(&self.dir)?;
        }
        Ok(())
    }
    pub fn toggle_startup(&mut self) -> Result<(), Text> {
        if !self.preview {
            shell::set_startup(!self.startup)?;
        }
        self.startup = !self.startup;
        Ok(())
    }

    pub fn manual(&mut self, action: Action) -> Result<(), Text> {
        let d = if self.preview {
            None
        } else {
            Some(Desktop::read()?)
        };
        let live = if let Some(d) = &d {
            if d.auto {
                return Err(Text::AutoArrange);
            }
            if d.displays != self.displays
                || self.store.setup != Display::setup(&d.displays)
                || (self.reflow && self.last_change.is_some())
            {
                self.next_poll = Instant::now();
                return Err(Text::Busy);
            }
            &d.icons
        } else {
            &self.live
        };
        let mut next = self.store.clone();
        let layout = self.store.active().ok_or(Text::NoProfile)?;
        let spec = self.store.spec();
        let mut persist = true;
        let old_settings = self.store.settings(self.startup);
        let mut config = None;
        let navigating = matches!(action, Action::Undo | Action::Redo);
        let recaptured = matches!(
            action,
            Action::Capture | Action::Create(_) | Action::Import(_)
        );
        let msg = match action {
            Action::Capture | Action::Create(_) => {
                let visible = visible_icons(live, &layout.hidden);
                let p = layout.plan(&self.displays, &visible, Mode::Capture, false)?;
                if let Action::Create(name) = action {
                    next.add_cells(name, spec, p.cells)?;
                    next.active_mut().extra = layout.extra.clone();
                    next.active_mut().other = layout.other.clone();
                    next.active_mut().hidden = layout.hidden.clone();
                    Text::NewOk
                } else {
                    next.capture_cells(spec, p.cells);
                    next.active_mut().extra = layout.extra.clone();
                    Text::SaveOk
                }
            }
            Action::Settings(settings) => {
                if settings == old_settings {
                    return Ok(());
                }
                let changed = layout.with_grid(settings.grid)?;
                if changed != *layout {
                    next.capture_edit(changed);
                }
                config = Some(settings);
                Text::PresetApplied
            }
            Action::Region => {
                if spec != self.region_spec {
                    return Err(Text::Recheck);
                }
                let mut changed = layout.clone();
                let mut s = spec;
                s.region = Some(self.region);
                if !s.valid() {
                    return Err(Text::Recheck);
                }
                changed.grid = Some(s);
                if changed == *layout {
                    return Ok(());
                }
                next.capture_edit(changed);
                Text::RegionOk
            }
            Action::PutBack(id) => {
                if layout
                    .moved
                    .iter()
                    .any(|key| id.is_none_or(|target| target == key) && !live.contains_key(key))
                {
                    return Err(Text::Missing);
                }
                next.capture_edit(layout.put_back(id)?);
                if id.is_some() {
                    Text::Returned
                } else {
                    Text::ReturnedAll
                }
            }
            Action::Sorted(id) => {
                let mut changed = layout.clone();
                if let Some(id) = id {
                    changed.accept_icon(id);
                } else {
                    for (id, &cell) in &layout.icons {
                        if crate::displays::monitor(cell) == self.panel && live.contains_key(id) {
                            changed.accept_icon(id);
                        }
                    }
                }
                if changed == *layout {
                    return Ok(());
                }
                next.capture_edit(changed);
                Text::SortedOk
            }
            Action::Apply => {
                let target = self.draft.spec();
                if self.draft.layout.name != layout.name || self.draft.layout.stamp != layout.stamp
                {
                    return Err(Text::Recheck);
                }
                let mut changed = layout.clone();
                changed.replace_panel(self.panel, &self.draft.layout)?;
                if let Some(b) = &self.alternate {
                    changed.other.insert(
                        self.panel,
                        crate::pairs::Side::from_panel(&b.draft.layout, !self.portrait(self.panel)),
                    );
                }
                for id in self.draft.layout.icons.keys() {
                    if layout.state(id) != 0 && self.draft.layout.state(id) == 0 {
                        changed.accept_icon(id);
                    }
                }
                if changed.effective_size(&self.displays)? < target.size && target.size > spec.size
                {
                    return Err(Text::TooDense);
                }
                if changed == *layout {
                    return Ok(());
                }
                next.capture_edit(changed);
                Text::GridOk
            }
            Action::Toggle(id) => {
                if !live.contains_key(id) {
                    return Err(Text::Missing);
                }
                let mut changed = layout.clone();
                let msg = changed.edit_visibility(id)?;
                next.capture_edit(changed);
                msg
            }
            Action::Undo | Action::Redo => {
                let back = matches!(action, Action::Undo);
                config = next.navigate(back, old_settings.clone())?;
                if back {
                    Text::Undone
                } else {
                    Text::Redone
                }
            }
            Action::Import(mut input) => {
                if input.extra.len() + 1 != self.displays.len() {
                    return Err(Text::DisplayMismatch);
                }
                if !input.valid() {
                    return Err(Text::ImportError);
                }
                input.align_import(&self.displays)?;
                let grid = input.grid.ok_or(Text::ImportError)?;
                if !input
                    .icons
                    .keys()
                    .chain(input.hidden.keys())
                    .any(|id| live.contains_key(id))
                {
                    return Err(Text::NoMatch);
                }
                let prefix = next.language.get(Text::Imported);
                let name = if input.name.is_empty() {
                    prefix
                } else {
                    input.name.trim()
                };
                let base: String = name.chars().take(40).collect();
                let mut candidate = base.clone();
                let mut index = 2;
                while next.screens[RELATIVE]
                    .items
                    .iter()
                    .any(|l| l.name.to_lowercase() == candidate.to_lowercase())
                {
                    candidate = format!("{base} ({index})");
                    index += 1;
                }
                next.add_cells(&candidate, grid, input.icons)?;
                next.active_mut().extra = input.extra;
                next.active_mut().other = input.other;
                next.active_mut().hidden = input.hidden;
                next.active_mut().pending = input.pending;
                next.active_mut().moved = input.moved;
                next.active_mut().origins = input.origins;
                Text::ImportOk
            }
            Action::Switch(i) => {
                let group = next.screens.get_mut(RELATIVE).ok_or(Text::NoProfile)?;
                if i >= group.items.len() {
                    return Err(Text::NoProfile);
                }
                group.active = i;
                Text::RestoreOk
            }
            Action::Previous(i) => {
                let (key, old) = self.store.history.get(i).ok_or(Text::NoProfile)?;
                if key != RELATIVE || old.name != layout.name {
                    return Err(Text::NoProfile);
                }
                next.capture_edit(old.clone());
                Text::RestoreOk
            }
            Action::Restore => {
                persist = false;
                Text::RestoreOk
            }
        };
        if let Some(s) = &config {
            next.language = s.language;
            next.theme = s.theme;
            next.protect = s.protect;
            next.corner = s.corner;
            next.waves = s.waves;
            next.apply_styles(s);
        }
        next.ensure_pair(&self.displays)?;
        if recaptured {
            next.active_mut().sync_sides();
        }
        let target = next.active().ok_or(Text::NoProfile)?;
        let visible = visible_icons(live, &target.hidden);
        let planned = target.plan(&self.displays, &visible, Mode::Restore, next.corner)?;
        let size = target.effective_size(&self.displays)?;
        if persist {
            next.active_mut().reconcile(planned.cells.clone(), false);
            if !navigating {
                next.checkpoint(&self.store);
                if config.is_some() {
                    next.undo.last_mut().ok_or(Text::NoProfile)?.settings_step =
                        Some(old_settings.clone());
                }
            }
        }
        let mut attempted_effects = false;
        let result = (|| -> Result<(), Text> {
            if let Some(d) = d {
                self.position(d, next.active().ok_or(Text::NoProfile)?, next.corner)?;
            } else {
                self.grid.size = size;
                for d in &mut self.displays {
                    d.grid.size = size;
                }
                self.live.extend(planned.moves);
            }
            if let Some(s) = &config {
                attempted_effects = true;
                self.settings_effects(&old_settings, s, next.active().ok_or(Text::NoProfile)?)?;
            }
            if persist {
                self.commit(next)?;
            }
            Ok(())
        })();
        if let Err(err) = result {
            if let Some(s) = &config {
                let prior = self.store.active().unwrap().clone();
                if !self.preview {
                    if let Ok(d) = Desktop::read() {
                        let _ = self.position(d, &prior, self.store.corner);
                    }
                }
                if attempted_effects {
                    let mut restore = old_settings;
                    if err == Text::WallpaperChanged {
                        // Windows has a newer manual wallpaper. Do not overwrite that choice.
                        restore.waves = false;
                        let _ = self.change(|store| store.waves = false);
                    }
                    let _ = self.settings_effects(s, &restore, &prior);
                }
            }
            return Err(err);
        }
        if let Some(s) = &config {
            self.startup = s.start_at_sign_in;
        }
        self.issue = None;
        self.reflow = false;
        self.attempts = 0;
        self.last_change = None;
        self.drop_pending = false;
        self.say(msg);
        self.sync_wallpaper();
        Ok(())
    }

    // Only touch Explorer's own alignment when it would fight a custom grid.
    fn position(&mut self, mut d: Desktop, layout: &Layout, corner: bool) -> Result<bool, Text> {
        if dragging() {
            return Err(Text::Busy);
        }
        if self.store.setup != Display::setup(&d.displays) {
            return Err(Text::Busy);
        }
        let hidden = &layout.hidden;
        let spec = layout.grid.ok_or(Text::NoProfile)?;
        let size = layout.effective_size(&d.displays)?;
        let mut changed = false;
        if d.grid.size != size {
            d.set_size(size)?;
            d = Desktop::read()?;
            if d.grid.size != size {
                return Err(Text::SnapError);
            }
            changed = true;
        }
        if d.auto || self.store.setup != Display::setup(&d.displays) {
            return Err(Text::Busy);
        }
        let needs_custom = !layout.extra.is_empty() || !spec.native(d.grid) || !hidden.is_empty();
        if needs_custom && d.snap {
            d.set_snap(false)?;
            let _ = std::fs::write(self.dir.join("resume-alignment"), b"1");
            self.restore_native = true;
            changed = true;
        }
        if changed {
            d = Desktop::read()?;
        }
        let visible = visible_icons(&d.icons, hidden);
        if d.auto || self.store.setup != Display::setup(&d.displays) {
            return Err(Text::Busy);
        }
        let mut plan = layout.plan(&d.displays, &visible, Mode::Restore, corner)?;
        d.park(hidden, &mut plan.moves);
        if !hidden.is_empty() {
            d.selection(hidden, false)?;
        }
        if !plan.moves.is_empty() {
            d.apply(&plan.moves)?;
            changed = true;
        }
        // Return the icons to visible cells before asking Explorer to align them.
        if !needs_custom && self.restore_native && !d.snap {
            d.set_snap(true)?;
            self.restore_native = false;
            let _ = std::fs::remove_file(self.dir.join("resume-alignment"));
            changed = true;
        }
        self.smaller = size != spec.size;
        self.displays = d.displays;
        self.grid = d.grid;
        self.list = d.list;
        self.live = d.icons;
        self.live.extend(plan.moves);
        Ok(changed)
    }
    pub fn has_hidden(&self) -> bool {
        !self.preview && self.store.active().is_some_and(|l| !l.hidden.is_empty())
    }
    pub fn selection_focus(&self) -> bool {
        self.has_hidden() && Desktop::focused(self.list)
    }
    pub fn select_visible(&self) -> Result<(), Text> {
        let d = Desktop::read()?;
        if Desktop::focused(d.list) {
            d.selection(&self.store.active().ok_or(Text::NoProfile)?.hidden, true)?;
        }
        Ok(())
    }
    pub fn guard_selection(&mut self) {
        if !self.has_hidden() || self.list.is_null() {
            return;
        }
        use windows_sys::Win32::UI::{
            Controls::LVM_GETSELECTEDCOUNT,
            WindowsAndMessaging::{SendMessageTimeoutW, SMTO_ABORTIFHUNG},
        };
        let mut n = 0;
        if unsafe {
            SendMessageTimeoutW(
                self.list,
                LVM_GETSELECTEDCOUNT,
                0,
                0,
                SMTO_ABORTIFHUNG,
                20,
                &mut n,
            )
        } == 0
        {
            return;
        }
        if n > 0 && self.last_selected != n {
            if let Ok(d) = Desktop::read() {
                if d.selection(&self.store.active().unwrap().hidden, false)
                    .is_err()
                {
                    return;
                }
            } else {
                return;
            }
        }
        self.last_selected = n;
    }
    pub fn minimal(&mut self, on: bool) {
        if self.guard_only == on {
            return;
        }
        self.guard_only = on;
        self.next_poll = Instant::now();
        if on && self.store.waves {
            let _ = self.wallpaper.restore(&self.dir);
        }
        if !on {
            self.reflow = true;
            self.last_change = None;
        }
    }
    pub fn release(&mut self, uninstall: bool) {
        if self.preview {
            return;
        }
        if self.store.waves || self.dir.join("waves-original.json").is_file() {
            let _ = self.wallpaper.restore(&self.dir);
        }
        // A normal exit leaves the icons parked. MSI removal explicitly returns
        // them to the work area, even if the user previously exited the app.
        if self.has_hidden() && !uninstall {
            return;
        }
        if let Ok(d) = Desktop::read() {
            if let Some(l) = self.store.active() {
                let spec = self.store.spec();
                let mut occupied = l.icons.clone();
                let mut moves = Icons::new();
                for (id, &pref) in &l.hidden {
                    if !d.icons.contains_key(id) {
                        continue;
                    }
                    // Even if all cells filled up, never strand an icon outside the view.
                    let slot = l.nearest(pref, &occupied).unwrap_or(pref);
                    occupied.insert(id.clone(), slot);
                    let i = monitor(slot);
                    let g = d.displays.get(i).map_or(d.grid, |m| m.grid);
                    moves.insert(
                        id.clone(),
                        l.spec_at(i).unwrap_or(spec).pixel(g, local(slot)),
                    );
                }
                if !moves.is_empty() {
                    let _ = d.apply(&moves);
                }
            }
            if self.restore_native && d.set_snap(true).is_ok() {
                let _ = std::fs::remove_file(self.dir.join("resume-alignment"));
            }
        }
    }

    // Sampling the mouse button avoids installing a system hook. No Explorer
    // calls run during a drag. A release only counts if it started on the desktop.
    fn mouse_busy(&mut self) -> bool {
        unsafe {
            let mut p = POINT { x: 0, y: 0 };
            if GetAsyncKeyState(1) < 0 {
                if self.down.is_none()
                    && GetCursorPos(&mut p) != 0
                    && WindowFromPoint(p) == self.list
                {
                    self.down = Some((p.x, p.y));
                }
                return true;
            }
            if let Some((x, y)) = self.down.take() {
                if GetCursorPos(&mut p) != 0
                    && (x.abs_diff(p.x) > 4 || y.abs_diff(p.y) > 4)
                    && WindowFromPoint(p) == self.list
                {
                    self.drop_pending = true;
                    self.next_poll = Instant::now() + Duration::from_millis(130);
                }
            }
        }
        dragging()
    }

    // Slow down idle probes only when there is no drag or hidden-icon guard.
    pub fn tick_ms(&self) -> u32 {
        if self.preview {
            return 500;
        }
        if self.down.is_some() || self.drop_pending || self.has_hidden() {
            return 55;
        }
        let mut pt = POINT { x: 0, y: 0 };
        let desktop = !self.list.is_null()
            && unsafe { GetCursorPos(&mut pt) != 0 && WindowFromPoint(pt) == self.list };
        use windows_sys::Win32::{
            System::SystemInformation::GetTickCount,
            UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
        };
        let mut last = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        let idle = unsafe {
            if GetLastInputInfo(&mut last) != 0 {
                GetTickCount().wrapping_sub(last.dwTime)
            } else {
                0
            }
        };
        probe_ms(desktop, idle)
    }

    pub fn poll(&mut self) -> bool {
        self.poll_scheduled(false)
    }

    pub fn poll_scheduled(&mut self, background: bool) -> bool {
        let mut refresh = false;
        if self
            .notice
            .is_some_and(|(_, at)| at.elapsed() >= Duration::from_secs(8))
        {
            self.notice = None;
            refresh = true;
        }
        if self.guard_only {
            if Instant::now() >= self.next_poll && !dragging() {
                self.next_poll = Instant::now() + Duration::from_secs(2);
                if let Ok(d) = Desktop::read() {
                    self.list = d.list;
                    if let Some(l) = self.store.active() {
                        let mut moves = Icons::new();
                        d.park(&l.hidden, &mut moves);
                        if !d.auto && !moves.is_empty() {
                            if d.snap && d.set_snap(false).is_ok() {
                                self.restore_native = true;
                                let _ = std::fs::write(self.dir.join("resume-alignment"), b"1");
                            }
                            let _ = d.apply(&moves);
                        }
                    }
                }
            }
            return refresh;
        }
        if self.preview || self.mouse_busy() {
            return refresh;
        }
        if Instant::now() < self.next_poll {
            if self.list.is_null() || Instant::now() < self.next_count {
                return refresh;
            }
            // Check the cheap list count more often than the complete set of PIDLs.
            self.next_count = Instant::now() + Duration::from_millis(220);
            use windows_sys::Win32::UI::{
                Controls::LVM_GETITEMCOUNT,
                WindowsAndMessaging::{SendMessageTimeoutW, SMTO_ABORTIFHUNG},
            };
            let mut n = 0usize;
            if unsafe {
                SendMessageTimeoutW(
                    self.list,
                    LVM_GETITEMCOUNT,
                    0,
                    0,
                    SMTO_ABORTIFHUNG,
                    40,
                    &mut n,
                )
            } == 0
                || n == self.live.len()
            {
                return refresh;
            }
        }
        // New icons bypass the full-scan deadline through the count probe above.
        // Display notifications and a completed drag also set their own deadlines.
        let quiet = background
            && !self.reflow
            && self.last_change.is_none()
            && self.attempts == 0
            && self.issue.is_none();
        self.next_poll = Instant::now() + Duration::from_millis(if quiet { 15000 } else { 1800 });
        let old = self.issue;
        match self.check() {
            Ok(changed) => {
                self.issue = None;
                if !self.reflow && self.last_change.is_none() {
                    self.sync_wallpaper();
                }
                refresh |= changed;
            }
            Err(e) => self.issue = Some(e),
        }
        refresh || old != self.issue
    }

    fn check(&mut self) -> Result<bool, Text> {
        let d = Desktop::read()?;
        if d.auto {
            return Err(Text::AutoArrange);
        }
        let changed_display = d.displays != self.displays || d.list != self.list;
        if changed_display && self.store.setup == Display::setup(&d.displays) {
            self.store.ensure_pair(&d.displays)?;
        }
        self.update_names(&d);
        self.list = d.list;
        let mut refresh = false;
        self.reflow |= changed_display;
        let deliberate = std::mem::take(&mut self.drop_pending) && !self.reflow;
        if deliberate || changed_display {
            self.attempts = 0;
        }
        let changed = changed_display || self.live != d.icons;
        let new_item = !changed_display && d.icons.keys().any(|id| !self.live.contains_key(id));
        if new_item {
            self.attempts = 0;
            self.last_change = None;
            refresh = true;
        }
        if changed && !deliberate && !new_item {
            self.last_change = Some(Instant::now());
            self.grid = d.grid;
            self.displays = d.displays;
            self.live = d.icons;
            self.next_poll = Instant::now() + Duration::from_millis(750);
            return Ok(true);
        }
        if !deliberate
            && self
                .last_change
                .is_some_and(|at| at.elapsed() < Duration::from_millis(700))
        {
            return Ok(refresh);
        }
        // Explorer can report transient screen configurations while docking.
        // Wait for stable geometry and icon positions before switching libraries.
        if !self.store.linked_primary
            || self.store.active().is_none()
            || self.store.setup != Display::setup(&d.displays)
        {
            let mut next = self.store.clone();
            next.select_setup(&d.displays, &d.key, &d.icons)?;
            let notify = !self.store.setup.is_empty();
            self.commit(next)?;
            self.panel = 0;
            self.preview_other = false;
            self.palette = self.store.palette(0);
            self.wallpaper.display_changed();
            self.icon_page = 0;
            self.begin_draft();
            self.begin_region();
            self.sample = 0;
            if notify {
                self.say(Text::SetupChanged);
            }
            refresh = true;
        }
        let keep = self.store.protect || self.last_change.is_none() || self.attempts > 0;
        let mode = if deliberate || (!keep && !self.reflow) {
            Mode::Drag
        } else {
            Mode::Restore
        };
        self.last_change = None;
        let spec = self.store.spec();
        let layout = self.store.active().unwrap();
        let hidden = layout.hidden.clone();
        let visible = visible_icons(&d.icons, &hidden);
        let arrivals = visible.keys().any(|id| !layout.icons.contains_key(id));
        let mut p = match layout.plan(&d.displays, &visible, mode, self.store.corner) {
            Ok(p) => p,
            Err(Text::NoSpace) => {
                // With no vacant cell an extra item must be left to Explorer. Still
                // protect the known icons if Windows moved them during installation.
                let known: Icons = visible
                    .into_iter()
                    .filter(|(id, _)| layout.icons.contains_key(id))
                    .collect();
                let mut fixed = layout.plan(&d.displays, &known, Mode::Restore, true)?.moves;
                d.park(&hidden, &mut fixed);
                if self.attempts < 3 && !fixed.is_empty() {
                    d.apply(&fixed)?;
                    self.attempts += 1;
                }
                self.live = d.icons;
                self.grid = d.grid;
                return Err(Text::NoSpace);
            }
            Err(err) => return Err(err),
        };
        // Drop temporary highlights when those shortcuts disappear.
        // Keep the saved positions of sorted shortcuts for a later reconnect.
        p.cells
            .retain(|id, _| layout.state(id) == 0 || visible.contains_key(id));
        let save = p.cells != layout.icons;
        if self.attempts >= 3 && !p.moves.is_empty() {
            return Err(Text::MoveError);
        }
        let mut adjusted = layout.clone();
        if save {
            adjusted.reconcile(p.cells, deliberate);
        }
        let moved = self.position(d, &adjusted, self.store.corner)?;
        self.reflow = false;
        if save {
            let mut next = self.store.clone();
            let layout = self.store.active().unwrap();
            let region = spec.destination(self.store.corner);
            let overflow = arrivals
                && region != Region::Nearby
                && adjusted
                    .icons
                    .iter()
                    .any(|(id, &p)| !layout.icons.contains_key(id) && !region.contains(spec, p));
            next.capture_edit(adjusted);
            if overflow {
                self.say(Text::Overflow);
            }
            if mode == Mode::Drag && !arrivals {
                next.checkpoint(&self.store);
            }
            self.commit(next)?;
            refresh = true;
        }
        if moved {
            self.attempts += 1;
            self.next_poll = Instant::now() + Duration::from_millis(450);
        } else {
            self.attempts = 0;
        }
        Ok(refresh || moved)
    }
}

fn visible_icons(live: &Icons, hidden: &Icons) -> Icons {
    live.iter()
        .filter(|(id, _)| !hidden.contains_key(*id))
        .map(|(id, &p)| (id.clone(), p))
        .collect()
}

#[test]
fn preview_can_switch_profiles_restore_history_and_change_language_without_io() {
    let mut e = Engine::new(PathBuf::new(), Store::default(), true);
    e.manual(Action::Create("Škola")).unwrap();
    let mut spec = e.store.spec();
    spec.adjust(0, -1);
    e.begin_draft();
    e.draft_step(Some((Axis::Column, Edit::Remove)), 0).unwrap();
    e.manual(Action::Apply).unwrap();
    assert_eq!(e.store.spec(), spec);
    e.language(Language::En).unwrap();
    e.manual(Action::Previous(0)).unwrap();
    assert_eq!(e.store.active().unwrap().title(e.store.language), "Škola");
    assert_eq!(e.store.spec().columns, 19);
    e.manual(Action::Switch(0)).unwrap();
    assert_eq!(e.store.active().unwrap().title(e.store.language), "Default");
    e.manual(Action::Capture).unwrap();
    let input = e.store.active().unwrap().clone();
    e.manual(Action::Import(input.clone())).unwrap();
    e.manual(Action::Import(input)).unwrap();
    assert_eq!(e.store.active().unwrap().name, "Imported (2)");
    assert_eq!(e.store.screens[RELATIVE].items.len(), 4);
}
#[test]
fn undo_redo_persist_across_restart_and_new_edits_clear_redo() {
    let mut e = Engine::new(PathBuf::new(), Store::default(), true);
    let initial = e.store.active().unwrap().clone();
    e.draft_step(Some((Axis::Column, Edit::Before)), 0).unwrap();
    e.draft_step(Some((Axis::Row, Edit::Remove)), 0).unwrap();
    let changed = e.draft.layout.clone();
    e.draft_history(true).unwrap();
    assert_ne!(changed, e.draft.layout);
    e.draft_history(false).unwrap();
    assert_eq!(changed, e.draft.layout);
    e.manual(Action::Apply).unwrap();
    e.manual(Action::Toggle("0-0")).unwrap();
    assert!(e.store.active().unwrap().hidden.contains_key("0-0"));
    e.manual(Action::Undo).unwrap();
    assert_eq!(e.store.active().unwrap().icons, changed.icons);
    let dir = std::env::temp_dir().join(format!("guardian-undo-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    e.store.save(&dir).unwrap();
    e.store = Store::load(&dir).unwrap();
    std::fs::remove_file(dir.join("desktop-guardian.json")).unwrap();
    std::fs::remove_file(dir.join("state.redb")).unwrap();
    std::fs::remove_dir(dir).unwrap();
    e.manual(Action::Redo).unwrap();
    assert!(e.store.active().unwrap().hidden.contains_key("0-0"));
    e.manual(Action::Undo).unwrap();
    e.manual(Action::Undo).unwrap();
    assert_eq!(e.store.active().unwrap(), &initial);
    e.manual(Action::Create("Other")).unwrap();
    assert_eq!(e.manual(Action::Redo), Err(Text::Nothing));
    e.manual(Action::Undo).unwrap();
    assert_eq!(e.store.screens[RELATIVE].items.len(), 1);
}

#[test]
fn hidden_icon_frees_its_cell_and_returns_to_the_nearest_open_slot() {
    let mut e = Engine::new(PathBuf::new(), Store::default(), true);
    e.manual(Action::Toggle("0-0")).unwrap();
    let active = e.store.active_mut();
    let old = active.hidden["0-0"];
    active.icons.insert("new".into(), old);
    e.live.insert("new".into(), (5, 5));
    e.manual(Action::Toggle("0-0")).unwrap();
    let l = e.store.active().unwrap();
    assert_eq!(l.icons["new"], old);
    assert_ne!(l.icons["0-0"], old);
    assert!(l.valid() && l.hidden.is_empty());
    e.manual(Action::Undo).unwrap();
    assert!(e.store.active().unwrap().hidden.contains_key("0-0"));
}
#[test]
fn zone_and_pending_are_per_profile_and_undoable() {
    let mut e = Engine::new(PathBuf::new(), Store::default(), true);
    e.begin_region();
    e.pick_region((12, 2));
    e.pick_region((8, 5));
    let prior = e.store.active().unwrap().icons.clone();
    e.manual(Action::Region).unwrap();
    assert_eq!(e.store.active().unwrap().icons, prior);
    assert_eq!(
        e.store.spec().region,
        Some(Region::Custom {
            start: (12, 2),
            end: (8, 5)
        })
    );
    e.manual(Action::Sorted(Some("18-0"))).unwrap();
    assert_eq!(e.store.active().unwrap().pending.len(), 2);
    e.manual(Action::Sorted(None)).unwrap();
    assert_eq!(e.store.active().unwrap().pending.len(), 0);
    e.manual(Action::Undo).unwrap();
    assert_eq!(e.store.active().unwrap().pending.len(), 2);
    e.manual(Action::Undo).unwrap();
    e.manual(Action::Undo).unwrap();
    assert_eq!(e.store.spec().region, None);
    e.manual(Action::Redo).unwrap();
    e.manual(Action::Create("Work")).unwrap();
    e.begin_region();
    e.region = Region::Center;
    e.manual(Action::Region).unwrap();
    e.manual(Action::Switch(0)).unwrap();
    assert_eq!(
        e.store.spec().region,
        Some(Region::Custom {
            start: (12, 2),
            end: (8, 5)
        })
    );
    let l = e.store.active_mut();
    let mut live = l.icons.clone();
    live.insert("arrived".into(), (7, 2));
    l.reconcile(live.clone(), false);
    assert!(l.pending.contains("arrived"));
    live.insert("arrived".into(), (7, 1));
    l.reconcile(live, true);
    assert!(!l.pending.contains("arrived"));
    assert_eq!(l.pending.len(), 3);
}

#[test]
fn three_states_survive_reload_and_undo_without_marking_automatic_reflow() {
    let mut e = Engine::new(PathBuf::new(), Store::default(), true);
    e.manual(Action::Capture).unwrap();
    let mut icons = e.store.active().unwrap().icons.clone();
    let id = "new";
    let p = (9, 4);
    e.live.insert(id.into(), e.store.spec().pixel(e.grid, p));
    let l = e.store.active_mut();
    icons.insert(id.into(), p);
    l.reconcile(icons.clone(), false);
    assert_eq!(l.state(id), 2);
    icons.insert(id.into(), (8, 4));
    l.reconcile(icons.clone(), false);
    assert_eq!(l.state(id), 2);
    icons.insert(id.into(), (9, 4));
    icons.insert("0-0".into(), (7, 4));
    l.reconcile(icons, true);
    assert_eq!((l.state("0-0"), l.state(id), l.state("0-1")), (1, 1, 0));
    assert!(l.valid());
    e.store = serde_json::from_slice(&serde_json::to_vec(&e.store).unwrap()).unwrap();
    e.filter = IconFilter::Moved;
    assert_eq!(e.icon_ids().len(), 2);
    e.manual(Action::Sorted(Some(id))).unwrap();
    assert_eq!(e.icon_ids(), vec!["0-0"]);
    e.manual(Action::Capture).unwrap();
    assert!(e.icon_ids().is_empty());
    e.manual(Action::Undo).unwrap();
    assert_eq!(e.icon_ids(), vec!["0-0"]);
    e.manual(Action::Undo).unwrap();
    assert_eq!(e.icon_ids().len(), 2);
    e.manual(Action::Toggle(id)).unwrap();
    assert_eq!(e.icon_ids(), vec!["0-0"]);
    assert!(e.store.active().unwrap().valid());
}
#[test]
fn apply_settings_undo_redo_and_reject_too_small_grid() {
    let mut e = Engine::new(PathBuf::new(), Store::default(), true);
    let initial = e.store.settings(e.startup);
    let layout = e.store.active().unwrap().clone();
    let mut s = initial.clone();
    s.language = Language::En;
    s.protect = false;
    s.theme = crate::model::Theme::Dark;
    s.waves = true;
    s.start_at_sign_in = false;
    s.style.colors[2].saturation = 25;
    s.style.colors[1].rgb = 0x44ff88;
    s.grid.region = Some(Region::Center);
    s.grid.adjust(0, -2);
    let profile = Preset {
        name: "Studio".into(),
        settings: s.clone(),
    };
    e.add_preset(profile.clone(), true).unwrap();
    e.add_preset(profile, true).unwrap();
    assert_eq!(e.store.presets[1].name, "Studio (2)");
    assert_eq!(e.store.settings(e.startup), initial);
    e.manual(Action::Settings(e.selected_settings())).unwrap();
    assert_eq!(e.store.settings(e.startup), s);
    let changed = e.store.active().unwrap().clone();
    assert_eq!(changed.icons.len(), layout.icons.len());
    assert_eq!(changed.icons["0-0"], layout.icons["0-0"]);
    assert_eq!(changed.pending, layout.pending);
    assert!(changed.valid());
    e.store = serde_json::from_slice(&serde_json::to_vec(&e.store).unwrap()).unwrap();
    e.manual(Action::Undo).unwrap();
    assert_eq!(e.store.settings(e.startup), initial);
    assert_eq!(e.store.active().unwrap(), &layout);
    e.manual(Action::Redo).unwrap();
    assert_eq!(e.store.settings(e.startup), s);
    assert_eq!(e.store.active().unwrap(), &changed);
    s.grid.adjust(0, -50);
    assert_eq!(e.manual(Action::Settings(s)), Err(Text::NoSpace));
    assert_eq!(e.store.active().unwrap(), &changed);
    e.edit_preset(true).unwrap();
    assert_eq!(e.store.presets.len(), 1);
    assert_eq!(e.store.active().unwrap(), &changed);
}
#[test]
fn preview_samples_do_not_modify_the_layout() {
    let mut e = Engine::new(PathBuf::new(), Store::default(), true);
    e.manual(Action::Capture).unwrap();
    let current = e.store.active().unwrap().clone();
    let render = |e: &Engine| {
        crate::waves::preview(e, e.store.active().unwrap(), e.store.style, 320, 180, false).unwrap()
    };
    let original = render(&e);
    assert!(!original.iter().any(|c| c >> 16 > 210));
    e.sample = 5;
    let simulated = render(&e);
    assert_ne!(simulated, original);
    assert!(simulated.iter().any(|c| c >> 16 > 210));
    e.sample = 0;
    assert_eq!(render(&e), original);
    assert_eq!(e.store.active().unwrap(), &current);
}

#[test]
fn reverse_one_drag_after_multiple_moves_restart_and_an_unrelated_change() {
    let mut e = Engine::new(PathBuf::new(), Store::default(), true);
    let mut cells = e.store.active().unwrap().icons.clone();
    for cell in [(5, 3), (7, 6)] {
        cells.insert("0-0".into(), cell);
        e.store.active_mut().reconcile(cells.clone(), true);
        e.live
            .insert("0-0".into(), e.store.spec().pixel(e.grid, cell));
    }
    e.manual(Action::Toggle("0-1")).unwrap();
    let before = e.store.active().unwrap().clone();
    assert_eq!(before.origins["0-0"].cell, (0, 0));
    e.store = serde_json::from_slice(&serde_json::to_vec(&e.store).unwrap()).unwrap();
    e.manual(Action::PutBack(Some("0-0"))).unwrap();
    let l = e.store.active().unwrap();
    assert_eq!(l.icons["0-0"], (0, 0));
    assert_eq!(l.state("0-0"), 0);
    assert_eq!(l.state("12-3"), 1);
    assert_eq!(l.hidden, before.hidden);
    assert_eq!(l.pending, before.pending);
    assert!(!l.origins.contains_key("0-0"));
    e.manual(Action::Undo).unwrap();
    assert_eq!(e.store.active().unwrap(), &before);
    e.manual(Action::Redo).unwrap();
    assert_eq!(e.store.active().unwrap().icons["0-0"], (0, 0));
}
#[test]
fn new_icon_recovers_new_status_but_dragging_back_a_saved_icon_turns_it_blue() {
    let mut e = Engine::new(PathBuf::new(), Store::default(), true);
    let l = e.store.active_mut();
    let original = l.icons.clone();
    let mut shifted = original.clone();
    shifted.insert("18-0".into(), (7, 4));
    shifted.insert("0-0".into(), (10, 4));
    l.reconcile(shifted, true);
    assert_eq!(l.state("18-0"), 1);
    assert_eq!(l.state("0-0"), 1);
    l.reconcile(original, true);
    assert_eq!(l.state("18-0"), 1);
    assert_eq!(l.state("0-0"), 0);
    e.manual(Action::PutBack(Some("18-0"))).unwrap();
    assert_eq!(e.store.active().unwrap().state("18-0"), 2);
    e.manual(Action::Sorted(Some("12-3"))).unwrap();
    assert!(e.store.active().unwrap().origins.is_empty());
}
#[test]
fn occupied_cells_block_partial_returns_but_swaps_can_be_reversed_together() {
    let mut e = Engine::new(PathBuf::new(), Store::default(), true);
    e.manual(Action::Capture).unwrap();
    let old = e.store.active().unwrap().icons.clone();
    let mut swapped = old.clone();
    swapped.insert("0-0".into(), old["0-1"]);
    swapped.insert("0-1".into(), old["0-0"]);
    e.store.active_mut().reconcile(swapped.clone(), true);
    let undo = e.store.undo.len();
    assert_eq!(e.manual(Action::PutBack(Some("0-0"))), Err(Text::CellBusy));
    assert_eq!(e.store.undo.len(), undo);
    assert_eq!(e.store.active().unwrap().icons, swapped);
    e.manual(Action::PutBack(None)).unwrap();
    assert_eq!(e.store.active().unwrap().icons, old);
    assert!(e.store.active().unwrap().moved.is_empty());
    e.manual(Action::Undo).unwrap();
    assert_eq!(e.store.active().unwrap().icons, swapped);
    e.manual(Action::Sorted(Some("0-1"))).unwrap();
    assert_eq!(e.manual(Action::PutBack(None)), Err(Text::CellBusy));
    assert_eq!(e.store.active().unwrap().icons, swapped);
}
#[test]
fn move_origins_follow_grid_edits_and_reject_invalid_or_missing_positions() {
    let mut e = Engine::new(PathBuf::new(), Store::default(), true);
    let d = &mut e.draft;
    d.selected = (1, 1);
    d.edit(Axis::Column, Edit::Before).unwrap();
    d.edit(Axis::Row, Edit::Before).unwrap();
    assert_eq!(d.layout.origins["12-3"].cell, (10, 3));
    let back = d.layout.put_back(None).unwrap();
    assert_eq!(back.icons["12-3"], (10, 3));
    d.selected = (10, 3);
    d.edit(Axis::Column, Edit::Remove).unwrap();
    assert!(d.layout.origins.is_empty());
    assert!(d.layout.valid());
    assert_eq!(d.layout.put_back(None), Err(Text::NoOrigin));
    let l = e.store.active_mut();
    l.origins.get_mut("12-3").unwrap().cell = (999, 3);
    assert!(!l.valid());
    l.origins.clear();
    assert!(l.valid());
    assert_eq!(l.put_back(Some("12-3")), Err(Text::NoOrigin));
}
#[test]
fn search_uses_visible_labels_and_czech_accents_across_filters() {
    let mut e = Engine::new(PathBuf::new(), Store::default(), true);
    e.names.insert("0-0".into(), "Příliš žluťoučký kůň".into());
    e.query = "  zLuTOucky KuN ".into();
    assert_eq!(e.icon_ids(), ["0-0"]);
    e.filter = IconFilter::Hidden;
    assert!(e.icon_ids().is_empty());
    e.manual(Action::Toggle("0-0")).unwrap();
    e.query = "pr\u{30c}i\u{301}lis".into();
    assert_eq!(e.icon_ids(), ["0-0"]);
}

#[test]
fn display_appearance_follows_device_and_supports_undo() {
    let mut e = Engine::new(PathBuf::new(), Store::default(), true);
    e.preview_displays();
    let original = e.store.settings(false);
    let mut changed = e.store.settings(e.startup);
    let mut accent = changed.palette(1);
    accent.colors[1].saturation = 35;
    accent.photo = Some(987);
    changed.set_palette(1, accent);
    e.manual(Action::Settings(changed)).unwrap();
    assert_eq!(e.store.palette(0), original.style);
    assert_eq!(e.store.palette(1), accent);
    e.manual(Action::Undo).unwrap();
    assert_eq!(e.store.palette(1), original.palette(1));
    e.manual(Action::Redo).unwrap();
    let mut saved: Store = serde_json::from_slice(&serde_json::to_vec(&e.store).unwrap()).unwrap();
    e.displays[1].portrait = false;
    e.displays.swap(0, 1);
    saved.setup = Display::setup(&e.displays);
    assert_eq!(saved.palette(0), accent);
    assert_eq!(saved.palette(1), original.style);
}
#[test]
fn secondary_grid_profiles_and_redo_keep_both_monitors_separate() {
    let mut e = Engine::new(PathBuf::new(), Store::default(), true);
    e.preview_displays();
    let first = e.store.active().unwrap().clone();
    assert_eq!(first.panel(1).icons.len(), 10);
    e.manual(Action::Create("Dock")).unwrap();
    let created = e.store.active().unwrap().clone();
    assert_eq!(created.icons, first.icons);
    assert_eq!(created.extra, first.extra);
    e.begin_draft();
    e.draft_step(Some((Axis::Column, Edit::Before)), 0).unwrap();
    e.manual(Action::Apply).unwrap();
    let changed = e.store.active().unwrap().clone();
    assert_eq!(created.panel(0).icons, changed.panel(0).icons);
    assert_eq!(changed.extra[0].columns, created.extra[0].columns + 1);
    e.manual(Action::Undo).unwrap();
    assert_eq!(e.store.active(), Some(&created));
    e.manual(Action::Redo).unwrap();
    assert_eq!(e.store.active(), Some(&changed));
    e.manual(Action::Capture).unwrap();
    assert_eq!(e.store.active().unwrap().extra, changed.extra);
    e.manual(Action::Switch(0)).unwrap();
    assert_eq!(e.store.active(), Some(&first));
    e.manual(Action::Import(changed.clone())).unwrap();
    assert_eq!(e.store.active().unwrap().icons, changed.icons);
    assert_eq!(e.store.active().unwrap().extra, changed.extra);
    let mut solo = Engine::new(PathBuf::new(), Store::default(), true);
    assert_eq!(
        solo.manual(Action::Import(changed)),
        Err(Text::DisplayMismatch)
    );
    assert_eq!(solo.store.screens[RELATIVE].items.len(), 1);
}

#[test]
fn custom_zone_after_undo_redo_and_grid_removal() {
    let mut e = Engine::new(PathBuf::new(), Store::default(), true);
    e.begin_region();
    e.pick_region((18, 0));
    e.pick_region((14, 4));
    e.manual(Action::Region).unwrap();
    e.begin_draft();
    e.draft.selected = (5, 2);
    e.draft_step(Some((Axis::Column, Edit::Before)), 0).unwrap();
    for undo in [true, false, true] {
        e.draft_history(undo).unwrap();
    }
    e.draft_step(Some((Axis::Column, Edit::Remove)), 0).unwrap();
    e.draft_step(Some((Axis::Row, Edit::After)), 0).unwrap();
    e.draft_step(None, -1).unwrap();
    e.manual(Action::Apply).unwrap();
    e.manual(Action::Undo).unwrap();
    e.manual(Action::Redo).unwrap();
    let grid = e.store.spec();
    assert_eq!((grid.columns, grid.rows, grid.size), (18, 9, 44));
    assert_eq!(
        grid.region,
        Some(Region::Custom {
            start: (17, 0),
            end: (13, 5)
        })
    );
}
