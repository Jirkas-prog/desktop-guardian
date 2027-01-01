use crate::i18n::{Language, Text};
use crate::{
    desktop::Grid,
    grid::{GridSpec, Mode, RELATIVE},
    settings::{Preset, Settings},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::Path,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

pub type Icons = BTreeMap<String, (i32, i32)>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub enum Theme {
    #[default]
    System,
    Blue,
    Light,
    Dark,
}

impl Theme {
    pub const ALL: [Theme; 4] = [Self::System, Self::Blue, Self::Light, Self::Dark];
    pub fn label(self) -> Text {
        match self {
            Self::System => Text::System,
            Self::Blue => Text::Blue,
            Self::Light => Text::Light,
            Self::Dark => Text::Dark,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct MoveOrigin {
    pub cell: crate::grid::Cell,
    pub was_new: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Layout {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub other: BTreeMap<usize, crate::pairs::Side>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra: Vec<GridSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<GridSpec>,
    pub name: String,
    pub stamp: String,
    pub icons: Icons,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hidden: Icons,
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub pending: std::collections::BTreeSet<String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub moved: std::collections::BTreeSet<String>,
    // Older layouts have moved flags but no reliable record of the starting cell.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub origins: BTreeMap<String, MoveOrigin>,
}
impl Layout {
    pub fn valid(&self) -> bool {
        self.grid.is_some_and(|spec| {
            spec.valid()
                && self
                    .other
                    .iter()
                    .all(|(i, side)| *i <= self.extra.len() && side.valid())
                && (!self.icons.is_empty() || !self.hidden.is_empty())
                && self.extra.iter().all(|s| s.valid() && s.size == spec.size)
                && {
                    let mut used = std::collections::BTreeSet::new();
                    self.icons.iter().all(|(id, &p)| {
                        !id.is_empty()
                            && id.len() <= 32768
                            && !id.contains('\0')
                            && self.contains(p)
                            && used.insert(p)
                    })
                }
                && self
                    .origins
                    .iter()
                    .all(|(id, origin)| self.moved.contains(id) && self.contains(origin.cell))
                && self.moved.is_disjoint(&self.pending)
                && self.moved.iter().all(|id| self.icons.contains_key(id))
                && self.pending.iter().all(|id| self.icons.contains_key(id))
                && self.hidden.iter().all(|(id, &(x, y))| {
                    !self.icons.contains_key(id)
                        && !id.is_empty()
                        && id.len() <= 32768
                        && !id.contains('\0')
                        && self.contains((x, y))
                })
        })
    }
    pub fn state(&self, id: &str) -> usize {
        if self.pending.contains(id) {
            2
        } else if self.moved.contains(id) {
            1
        } else {
            0
        }
    }
    pub fn reconcile(&mut self, cells: Icons, mark_dragged: bool) {
        self.pending.retain(|id| cells.contains_key(id));
        self.moved.retain(|id| cells.contains_key(id));
        self.origins.retain(|id, _| self.moved.contains(id));
        for (id, &cell) in &cells {
            let Some(&old) = self.icons.get(id) else {
                self.pending.insert(id.clone());
                continue;
            };
            if mark_dragged && old != cell && self.moved.insert(id.clone()) {
                // Keep the first position across consecutive drags, even after a restart.
                let was_new = self.pending.remove(id);
                self.origins
                    .insert(id.clone(), MoveOrigin { cell: old, was_new });
            }
            if self
                .origins
                .get(id)
                .is_some_and(|origin| !origin.was_new && origin.cell == cell)
            {
                self.moved.remove(id);
                self.origins.remove(id);
            }
        }
        let changed_panels = self.icons.len() != cells.len()
            || cells.iter().any(|(id, &p)| {
                self.icons.get(id).is_none_or(|&prev| {
                    crate::displays::monitor(prev) != crate::displays::monitor(p)
                })
            });
        self.icons = cells;
        if changed_panels {
            self.sync_sides();
        }
    }
    pub fn sync_sides(&mut self) {
        for i in self.other.keys().copied().collect::<Vec<_>>() {
            let side = &self.other[&i];
            if let Ok(panel) = side.fit(self.panel(i)) {
                self.other
                    .insert(i, crate::pairs::Side::from_panel(&panel, side.portrait));
            }
        }
    }

    pub fn accept_icon(&mut self, id: &str) {
        self.pending.remove(id);
        self.moved.remove(id);
        self.origins.remove(id);
    }

    pub fn put_back(&self, one: Option<&str>) -> Result<Self, Text> {
        let mut changed = self.clone();
        let mut count = 0;
        for id in &self.moved {
            if one.is_some_and(|target| target != id) {
                continue;
            }
            let origin = self.origins.get(id).ok_or(Text::NoOrigin)?;
            *changed.icons.get_mut(id).ok_or(Text::Missing)? = origin.cell;
            changed.accept_icon(id);
            if origin.was_new {
                changed.pending.insert(id.clone());
            }
            count += 1;
        }
        if count == 0 {
            return Err(Text::Nothing);
        }
        // Check the final map in one pass so a whole chain or swap can be reversed.
        // Never displace a neighbor that was not part of this action.
        if !changed.valid() {
            return Err(Text::CellBusy);
        }
        Ok(changed)
    }
    pub fn edit_visibility(&mut self, id: &str) -> Result<Text, Text> {
        if let Some(&preferred) = self.hidden.get(id) {
            let slot = self.nearest(preferred, &self.icons)?;
            self.hidden.remove(id);
            self.icons.insert(id.to_string(), slot);
            Ok(Text::IconShown)
        } else {
            let slot = self.icons.remove(id).ok_or(Text::Missing)?;
            self.accept_icon(id);
            self.hidden.insert(id.to_string(), slot);
            Ok(Text::IconHidden)
        }
    }
    pub fn title(&self, lang: Language) -> &str {
        if self.name.is_empty() {
            lang.get(Text::DefaultProfile)
        } else {
            &self.name
        }
    }
    pub fn new(name: String, icons: Icons) -> Self {
        Self {
            name,
            extra: vec![],
            other: Default::default(),
            grid: None,
            hidden: Icons::new(),
            pending: Default::default(),
            moved: Default::default(),
            origins: Default::default(),
            stamp: now(),
            icons,
        }
    }
}

pub fn now() -> String {
    let mut t = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    format!(
        "{:04}-{:02}-{:02}  {:02}:{:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Profiles {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings_step: Option<Settings>,
    pub active: usize,
    pub items: Vec<Layout>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Store {
    // Legacy configurations could contain a stale copy of the primary.
    #[serde(default)]
    pub linked_primary: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub last_view: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub templates: Vec<crate::templates::Template>,
    #[serde(default)]
    pub setup: String,
    #[serde(default)]
    pub saved_setups: BTreeMap<String, crate::displays::Memory>,
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub theme: Theme,
    pub protect: bool,
    pub corner: bool,
    pub screens: BTreeMap<String, Profiles>,
    pub history: Vec<(String, Layout)>,
    #[serde(default)]
    pub undo: Vec<Profiles>,
    #[serde(default)]
    pub redo: Vec<Profiles>,
    #[serde(default)]
    pub waves: bool,
    #[serde(default)]
    pub style: crate::style::Palette,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub display_styles: BTreeMap<u64, crate::style::Palette>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<Preset>,
}
impl Default for Store {
    fn default() -> Self {
        Self {
            linked_primary: true,
            templates: vec![],
            last_view: Default::default(),
            setup: String::new(),
            saved_setups: BTreeMap::new(),
            language: Language::Cs,
            theme: Theme::default(),
            protect: true,
            corner: true,
            screens: BTreeMap::new(),
            history: vec![],
            undo: vec![],
            redo: vec![],
            waves: false,
            style: Default::default(),
            display_styles: BTreeMap::new(),
            presets: Vec::new(),
        }
    }
}
const DATA: &str = "desktop-guardian.json";

impl Store {
    pub fn load(dir: &Path) -> Result<Self, Text> {
        let data = dir.join(DATA);
        let old = dir.join("rozlozeni.xml");
        if let Some(store) =
            crate::storage::load(&data, Self::valid_state).map_err(|_| Text::ReadError)?
        {
            Ok(store)
        } else if old.try_exists().map_err(|_| Text::ReadError)? {
            import(&fs::read_to_string(old).map_err(|_| Text::ReadError)?)
        } else {
            Ok(Self::default())
        }
    }

    fn valid_state(s: &Self) -> bool {
        if s.templates.iter().any(|t| !t.valid())
            || !s.style.valid()
            || s.display_styles.values().any(|style| !style.valid())
            || s.presets.iter().any(|p| !p.valid())
            || s.screens.values().any(|p| p.active >= p.items.len())
            || s.saved_setups.contains_key(&s.setup)
            || s.saved_setups.iter().any(|(key, m)| {
                key.is_empty()
                    || !crate::displays::valid_memory(
                        &m.profiles,
                        &m.history,
                        &m.undo,
                        &m.redo,
                        key.split('+').count(),
                    )
            })
        {
            return false;
        }
        if let Some(group) = s.screens.get(RELATIVE) {
            if !crate::displays::valid_memory(
                group,
                &s.history,
                &s.undo,
                &s.redo,
                s.setup.split('+').count(),
            ) {
                return false;
            }
        }
        true
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let path = dir.join(DATA);
        if path.try_exists()? {
            let previous = fs::read(&path)?;
            if serde_json::from_slice::<Self>(&previous).is_ok_and(|s| Self::valid_state(&s)) {
                fs::write(path.with_extension("json.bak"), previous)?;
            }
        }
        crate::storage::save(&path, self)
    }

    pub fn current(&self, key: &str) -> Option<&Layout> {
        let group = self.screens.get(key)?;
        group.items.get(group.active)
    }

    pub fn active(&self) -> Option<&Layout> {
        self.current(RELATIVE)
    }
    pub fn spec(&self) -> GridSpec {
        self.active().and_then(|l| l.grid).unwrap_or_default()
    }
    pub fn active_mut(&mut self) -> &mut Layout {
        let group = self.screens.get_mut(RELATIVE).expect("initialized grid");
        &mut group.items[group.active]
    }
    pub fn checkpoint(&mut self, previous: &Store) {
        if let Some(group) = previous.screens.get(RELATIVE) {
            self.undo.push(group.clone());
            if self.undo.len() > 50 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }
    pub fn navigate(&mut self, back: bool, current: Settings) -> Result<Option<Settings>, Text> {
        let (source, dest) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        let mut target = source.pop().ok_or(Text::Nothing)?;
        let settings = target.settings_step.take();
        let mut prior = self
            .screens
            .insert(RELATIVE.into(), target)
            .ok_or(Text::NoProfile)?;
        prior.settings_step = settings.as_ref().map(|_| current);
        dest.push(prior);
        Ok(settings)
    }
    pub fn capture_edit(&mut self, mut layout: Layout) {
        layout.stamp = now();
        let prior = std::mem::replace(self.active_mut(), layout);
        self.history.insert(0, (RELATIVE.into(), prior));
        self.history.truncate(50);
    }
    pub fn capture_cells(&mut self, spec: GridSpec, cells: Icons) {
        let hidden = self.active().map(|l| l.hidden.clone()).unwrap_or_default();
        self.capture(RELATIVE, cells);
        let p = self.screens.get_mut(RELATIVE).unwrap();
        p.items[p.active].grid = Some(spec);
        p.items[p.active].hidden = hidden;
    }
    pub fn add_cells(&mut self, name: &str, spec: GridSpec, cells: Icons) -> Result<(), Text> {
        self.create(RELATIVE, name, cells)?;
        let p = self.screens.get_mut(RELATIVE).unwrap();
        p.items[p.active].grid = Some(spec);
        Ok(())
    }
    pub fn initialize_grid(&mut self, key: &str, g: Grid, live: &Icons) -> Result<(), Text> {
        if self.active().is_some() {
            return Ok(());
        }
        let mut group = self.screens.get(key).cloned().unwrap_or_else(|| Profiles {
            settings_step: None,
            active: 0,
            items: vec![Layout::new(String::new(), live.clone())],
        });
        // Read v1 and v2 pixel snapshots once. Keep the originals and all history intact.
        let convert = |l: &mut Layout| -> Result<(), Text> {
            let spec = GridSpec::from_desktop(g, &l.icons, g.size);
            let plan = spec.plan(g, &l.icons, &Icons::new(), Mode::Capture, false)?;
            l.icons = plan.cells;
            l.grid = Some(spec);
            Ok(())
        };
        for l in &mut group.items {
            convert(l)?;
        }
        let mut history = vec![];
        for (k, l) in &self.history {
            if k == key {
                let mut copy = l.clone();
                convert(&mut copy)?;
                history.push((RELATIVE.to_string(), copy));
            }
        }
        self.history.splice(0..0, history);
        self.history.truncate(50);
        self.screens.insert(RELATIVE.into(), group);
        Ok(())
    }

    pub fn create(&mut self, key: &str, name: &str, icons: Icons) -> Result<(), Text> {
        let name = name.trim();
        let lower = name.to_lowercase();
        if name.is_empty()
            || [Language::En, Language::Cs]
                .iter()
                .any(|l| l.get(Text::DefaultProfile).to_lowercase() == lower)
            || self
                .screens
                .get(key)
                .is_some_and(|p| p.items.iter().any(|l| l.name.to_lowercase() == lower))
        {
            return Err(Text::BadName);
        }
        let group = self.screens.entry(key.into()).or_insert_with(|| Profiles {
            settings_step: None,
            active: 0,
            items: vec![],
        });
        group.items.push(Layout::new(name.into(), icons));
        group.active = group.items.len() - 1;
        Ok(())
    }

    pub fn capture(&mut self, key: &str, icons: Icons) {
        if let Some(p) = self.screens.get_mut(key) {
            let slot = &mut p.items[p.active];
            let mut fresh = Layout::new(slot.name.clone(), icons);
            fresh.other = slot.other.clone();
            let old = std::mem::replace(slot, fresh);
            self.history.insert(0, (key.into(), old));
            self.history.truncate(50);
        } else {
            self.screens.insert(
                key.into(),
                Profiles {
                    settings_step: None,
                    active: 0,
                    items: vec![Layout::new(String::new(), icons)],
                },
            );
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Exchange {
    desktop_guardian: u32,
    layout: Layout,
}

pub fn export_layout(path: &Path, layout: &Layout) -> Result<(), Text> {
    let file = Exchange {
        desktop_guardian: if layout.extra.is_empty() { 1 } else { 2 },
        layout: layout.clone(),
    };
    let bytes = serde_json::to_vec_pretty(&file).map_err(|_| Text::FileError)?;
    if bytes.len() > 8 * 1024 * 1024 {
        return Err(Text::FileError);
    }
    write_exchange(path, &bytes)
}
pub(crate) fn write_exchange(path: &Path, bytes: &[u8]) -> Result<(), Text> {
    // Never replace a live library or its backup with a single exported profile.
    if let Some(base) = std::env::var_os("LOCALAPPDATA") {
        let folder = Path::new(&base).join("StrazcePlochy");
        let images = folder.join("backgrounds");
        if let (Ok(parent), Ok(images)) = (
            path.parent()
                .unwrap_or_else(|| Path::new("."))
                .canonicalize(),
            images.canonicalize(),
        ) {
            if parent == images {
                return Err(Text::FileError);
            }
        }
        if path
            .parent()
            .and_then(|p| p.canonicalize().ok())
            .is_some_and(|p| folder.canonicalize().ok() == Some(p))
            && path.file_name().is_some_and(|n| {
                [
                    DATA,
                    "desktop-guardian.json.bak",
                    "waves-original.json",
                    "waves-previous.json",
                    "waves-original.tmp",
                    "rozlozeni.xml",
                    "rozlozeni.xml.bak",
                ]
                .iter()
                .any(|name| n.eq_ignore_ascii_case(name))
                    || crate::waves::managed_name(&n.to_string_lossy())
            })
        {
            return Err(Text::FileError);
        }
    }
    if bytes.len() > crate::settings::MAX_FILE {
        return Err(Text::FileError);
    }
    // Write next to the destination and only replace the selected file on success.
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)
        .map_err(|_| Text::FileError)?;
    let result = f.write_all(bytes).and_then(|_| f.sync_all());
    drop(f);
    if result.and_then(|_| fs::rename(&tmp, path)).is_err() {
        let _ = fs::remove_file(tmp);
        return Err(Text::FileError);
    }
    Ok(())
}

pub fn import_layout(path: &Path) -> Result<Layout, Text> {
    use std::io::Read;
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|_| Text::FileError)?
        .take(8 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Text::FileError)?;
    if bytes.len() > 8 * 1024 * 1024 {
        return Err(Text::ImportError);
    }
    let file: Exchange = serde_json::from_slice(&bytes).map_err(|_| Text::ImportError)?;
    let layout = file.layout;
    if file.desktop_guardian != if layout.extra.is_empty() { 1 } else { 2 }
        || !layout.valid()
        || layout
            .other
            .values()
            .any(|side| side.cells.keys().any(|id| id.to_lowercase() != *id))
        || layout.name.chars().count() > 64
        || layout.name.chars().any(char::is_control)
        || layout
            .icons
            .keys()
            .chain(layout.hidden.keys())
            .any(|id| id.to_lowercase() != *id)
    {
        return Err(Text::ImportError);
    }
    Ok(layout)
}

// Read the original XmlSerializer schema without modifying the v1 files.
fn import(xml: &str) -> Result<Store, Text> {
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Library {
        protect: bool,
        corner: bool,
        current: List,
        history: List,
    }
    #[derive(Deserialize)]
    struct List {
        #[serde(rename = "Layout", default)]
        entries: Vec<Old>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Old {
        key: String,
        stamp: String,
        items: Items,
    }
    #[derive(Deserialize)]
    struct Items {
        #[serde(rename = "Place", default)]
        entries: Vec<Place>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Place {
        id: String,
        x: i32,
        y: i32,
    }
    impl Old {
        fn layout(self) -> (String, Layout) {
            let icons = self
                .items
                .entries
                .into_iter()
                .map(|p| (p.id.to_lowercase(), (p.x, p.y)))
                .collect();
            let stamp = self
                .stamp
                .chars()
                .take(19)
                .collect::<String>()
                .replace('T', "  ");
            (
                self.key,
                Layout {
                    name: String::new(),
                    extra: vec![],
                    other: Default::default(),
                    grid: None,
                    hidden: Icons::new(),
                    pending: Default::default(),
                    moved: Default::default(),
                    origins: Default::default(),
                    stamp,
                    icons,
                },
            )
        }
    }
    let old: Library =
        quick_xml::de::from_str(xml.trim_start_matches('\u{feff}')).map_err(|_| Text::ReadError)?;
    let screens = old
        .current
        .entries
        .into_iter()
        .map(Old::layout)
        .map(|(key, item)| {
            (
                key,
                Profiles {
                    settings_step: None,
                    active: 0,
                    items: vec![item],
                },
            )
        })
        .collect();
    let history = old
        .history
        .entries
        .into_iter()
        .take(50)
        .map(Old::layout)
        .collect();
    Ok(Store {
        protect: old.protect,
        corner: old.corner,
        screens,
        history,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_data_survives_language_switch_and_restart() {
        let xml = r#"<Library><Protect>false</Protect><Corner>true</Corner><Current><Layout><Key>wide</Key><Stamp>2026-01-03T19:16:07</Stamp><Items><Place><Id>Čaj &amp; káva</Id><X>-4</X><Y>37</Y></Place></Items></Layout></Current><History/></Library>"#;
        let dir = std::env::temp_dir().join(format!("guardian-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let source = dir.join("rozlozeni.xml");
        fs::write(&source, xml).unwrap();
        let mut s = Store::load(&dir).unwrap();
        assert_eq!(s.language, Language::Cs);
        for lang in [Language::En, Language::Cs] {
            s.language = lang;
            s.save(&dir).unwrap();
            s = Store::load(&dir).unwrap();
            assert_eq!(s.language, lang);
            assert!(!s.protect && s.corner);
            assert_eq!(s.current("wide").unwrap().icons["čaj & káva"], (-4, 37));
            assert_eq!(fs::read_to_string(&source).unwrap(), xml);
        }
        fs::write(dir.join(DATA), "{incomplete").unwrap();
        let recovered = Store::load(&dir).unwrap();
        assert_eq!(recovered.language, Language::Cs);
        assert_eq!(
            recovered.current("wide").unwrap().icons["čaj & káva"],
            (-4, 37)
        );
        fs::remove_file(dir.join("state.redb")).unwrap();
        assert_eq!(Store::load(&dir).unwrap_err(), Text::ReadError);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn profile_history_is_bounded_and_display_specific() {
        let mut s = Store::default();
        for key in ["a", "b"] {
            s.capture(key, Icons::new());
        }
        s.create("a", "Práce", Icons::new()).unwrap();
        assert_eq!(s.create("a", " práce ", Icons::new()), Err(Text::BadName));
        for n in 0..55 {
            s.capture("a", Icons::from([("id".into(), (n, 2))]));
        }
        assert_eq!(s.history.len(), 50);
        assert_eq!(s.history[0].1.icons["id"], (53, 2));
        assert_eq!(s.current("a").unwrap().title(Language::En), "Práce");
        assert_eq!(s.current("b").unwrap().title(Language::En), "Default");
    }
}
#[test]
fn export_import_keeps_size_and_cells_and_rejects_bad_files() {
    let path =
        std::env::temp_dir().join(format!("desktop-guardian-{}-test.json", std::process::id()));
    let mut s = Store::default();
    let spec = GridSpec::default();
    let cells = Icons::from([("dokument".into(), (4, 3)), ("ikona".into(), (12, 1))]);
    s.add_cells("Škola", spec, cells.clone()).unwrap();
    export_layout(&path, s.active().unwrap()).unwrap();
    let mut layout = import_layout(&path).unwrap();
    assert_eq!(layout.icons, cells);
    assert_eq!(layout.grid, Some(spec));
    assert_eq!(layout.name, "Škola");
    let mut hidden = layout.clone();
    hidden.edit_visibility("ikona").unwrap();
    export_layout(&path, &hidden).unwrap();
    assert_eq!(import_layout(&path).unwrap(), hidden);
    hidden.edit_visibility("dokument").unwrap();
    export_layout(&path, &hidden).unwrap();
    assert_eq!(import_layout(&path).unwrap(), hidden);
    hidden.icons.insert("ikona".into(), (1, 1));
    export_layout(&path, &hidden).unwrap();
    assert_eq!(import_layout(&path).unwrap_err(), Text::ImportError);
    for bad in [(4, 3), (-1, 0), (19, 8)] {
        layout.icons.insert("ikona".into(), bad);
        export_layout(&path, &layout).unwrap();
        assert_eq!(import_layout(&path).unwrap_err(), Text::ImportError);
    }
    fs::write(&path, "{}").unwrap();
    assert_eq!(import_layout(&path).unwrap_err(), Text::ImportError);
    fs::remove_file(path).unwrap();
}
