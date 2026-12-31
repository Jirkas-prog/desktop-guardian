use crate::{
    desktop::Grid,
    displays::Display,
    grid::{Cell, GridSpec},
    i18n::Text,
    model::{Icons, Layout},
    settings::Settings,
    style::Palette,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows::{
    core::{HSTRING, PCWSTR, PWSTR},
    Win32::{System::Com::*, UI::Shell::*},
};

#[derive(PartialEq, Eq)]
struct Scene {
    grid: Grid,
    spec: GridSpec,
    cells: Vec<(Cell, usize)>,
    style: Palette,
    width: i32,
    height: i32,
}
impl Scene {
    fn new(g: Grid, l: &Layout, width: i32, height: i32, style: Palette) -> Self {
        Self {
            grid: g,
            style,
            spec: l.grid.unwrap_or_default(),
            cells: l.icons.iter().map(|(id, &p)| (p, l.state(id))).collect(),
            width,
            height,
        }
    }
    fn pixels(&self, dir: &Path, w: usize, h: usize) -> Result<Vec<u32>, Text> {
        let photo = self.style.photo;
        let mut pixels = if let Some(id) = photo {
            crate::style::photo(dir, id, w, h)?
        } else {
            vec![0; w * h]
        };
        let colors = self.style.colors.map(|c| c.color().to_be_bytes());
        // Use the strongest glow of each kind so a dense group does not wash out its neighbors.
        let mut fields = vec![[0u8; 3]; w * h];
        let g = self.grid;
        let s = self.spec;
        let scale_x = w as f32 / self.width as f32;
        let scale_y = h as f32 / self.height as f32;
        let radius = (g.width / s.columns)
            .min(g.height / s.rows)
            .max(g.size * g.dpi / 96);
        for &(cell, state) in &self.cells {
            let (x, y) = s.pixel(g, cell);
            let half = g.size * g.dpi / 192;
            let cx = (x + half) as f32 * scale_x;
            let cy = (y + half) as f32 * scale_y;
            let r = radius as f32 * if state != 0 { 0.94 } else { 0.88 };
            let rx = (scale_x * r).max(1.0);
            let ry = (scale_y * r).max(1.0);

            for j in (cy - 2.4 * ry).max(0.) as usize..h.min((cy + 2.4 * ry + 1.) as usize) {
                let dy = ((j as f32 - cy) / ry).powi(2);
                for i in (cx - 2.4 * rx).max(0.) as usize..w.min((cx + 2.4 * rx + 1.) as usize) {
                    let d = dy + ((i as f32 - cx) / rx).powi(2);
                    let a = ((-d * 1.35).exp() * 255.).round() as u8;
                    let f = &mut fields[j * w + i][state];
                    *f = (*f).max(a);
                }
            }
        }

        for i in 0..w {
            let x = i as f32 / w as f32;
            let a = 0.46 + 0.155 * (x * 6.4 - 0.8).sin() + 0.035 * (x * 13.0).sin();
            let b = 0.64 + 0.17 * (x * 6.5 + 1.7).sin();
            let spread = 0.072 + 0.16 * (0.5 + 0.5 * (x * 7.0 + 1.2).cos());
            for j in 0..h {
                let t = j * w + i;
                let y = j as f32 / h as f32;
                let u = (y - a) / spread;
                let v = (y - b) / (0.28 - spread * 0.52);
                let fog = 1. / (1. + u * u * 1.65);
                let silk = 1. / (1. + v * v * 2.7);
                let thread = |z: f32, count: f32| {
                    let dist = (z * count - (z * count).round()).abs();
                    (1. - dist * 5.7).max(0.).powi(2) * (1. - z.abs() * 0.72).max(0.)
                };
                let wire = thread(u, 14.) * 0.72 + thread(v, 10.) * 0.45;
                let lit = (1. - y) * 0.46 + fog * 0.4 + silk * 0.24;
                let [_, r, g, b] = pixels[t].to_be_bytes();
                let base = if photo.is_some() {
                    [r as f32, g as f32, b as f32]
                } else {
                    [
                        5. + 15. * lit + 12. * silk + 42. * wire,
                        15. + 64. * lit + 37. * silk + 94. * wire,
                        49. + 120. * lit + 26. * fog + 90. * wire,
                    ]
                };
                let f = fields[t].map(|v| v as f32 / 255.);
                let strength = f[0].max(f[1]).max(f[2]);
                let alpha = strength * if photo.is_some() { 0.78 } else { 0.95 };
                let weights = f.map(|v| v * v * v);
                let sum = weights.iter().sum::<f32>().max(1e-20);
                let channel = |i: usize| {
                    let glow = (weights[0] * colors[0][i + 1] as f32
                        + weights[1] * colors[1][i + 1] as f32
                        + weights[2] * colors[2][i + 1] as f32)
                        / sum;
                    (base[i] * (1. - alpha) + glow * alpha).clamp(0., 255.) as u32
                };
                pixels[t] = (channel(0) << 16) | (channel(1) << 8) | channel(2);
            }
        }
        Ok(pixels)
    }
}

impl Layout {
    // Sorted shortcuts can have a reserved cell even while they are disconnected.
    pub fn wall_panel(&self, index: usize, live: &Icons) -> Self {
        let mut panel = self.panel(index);
        panel.icons.retain(|id, _| live.contains_key(id));
        panel.pending.retain(|id| panel.icons.contains_key(id));
        panel.moved.retain(|id| panel.icons.contains_key(id));
        panel
    }
}
impl Display {
    fn dimensions(self) -> (i32, i32) {
        let [left, top, right, bottom] = self.bounds;
        ((right - left).max(1), (bottom - top).max(1))
    }
    fn wall_grid(self) -> Grid {
        Grid {
            left: self.inset.0,
            top: self.inset.1,
            ..self.grid
        }
    }
}
fn scenes(
    displays: &[Display],
    layout: &Layout,
    live: &Icons,
    settings: &Settings,
) -> Result<Vec<(u64, Scene)>, Text> {
    if displays.is_empty() || layout.extra.len() + 1 != displays.len() {
        return Err(Text::DisplayMismatch);
    }
    displays
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let (x, y) = d.dimensions();
            if i64::from(x) * i64::from(y) > 35_000_000
                || displays[..i].iter().any(|other| other.id == d.id)
            {
                return Err(Text::WallpaperIssue);
            }
            let panel = layout.wall_panel(i, live);
            Ok((
                d.id,
                Scene::new(d.wall_grid(), &panel, x, y, settings.palette(i)),
            ))
        })
        .collect()
}
pub fn preview_size(e: &crate::engine::Engine) -> (i32, i32) {
    e.displays
        .get(e.panel)
        .map(|d| {
            let (w, h) = d.dimensions();
            if e.preview_other {
                (h, w)
            } else {
                (w, h)
            }
        })
        .unwrap_or((1, 1))
}
pub fn preview(
    e: &crate::engine::Engine,
    l: &Layout,
    palette: Palette,
    w: usize,
    h: usize,
    demo: bool,
) -> Result<Vec<u32>, Text> {
    let mut g = e
        .displays
        .get(e.panel)
        .ok_or(Text::DisplayMismatch)?
        .wall_grid();
    if e.preview_other {
        std::mem::swap(&mut g.width, &mut g.height);
        std::mem::swap(&mut g.left, &mut g.top);
    }
    let (width, height) = preview_size(e);
    let mut scene = Scene::new(g, l, width, height, palette);
    if demo {
        // Use a fixed demonstration grid even on a desktop with just one column.
        scene.spec = GridSpec::default();
        scene.grid = Grid {
            width,
            height,
            size: (width / 42).max(1),
            dpi: 96,
            ..Default::default()
        };
        let s = scene.spec;
        scene.cells = (0..3)
            .map(|i| (((2 * i + 1) * s.columns / 6, s.rows / 2), i as usize))
            .collect();
    } else if e.sample > 0 {
        let mut live: crate::model::Icons = l
            .icons
            .iter()
            .map(|(id, &p)| (id.clone(), scene.spec.pixel(g, p)))
            .collect();
        let free = (scene.spec.columns * scene.spec.rows) as usize;
        for i in 0..e.sample.min(free.saturating_sub(live.len())) {
            live.insert(format!("\0sample{i:02}"), (g.left, g.top));
        }
        let plan =
            scene
                .spec
                .plan_layout(g, &live, l, crate::grid::Mode::Restore, e.store.corner)?;
        scene.cells.extend(
            plan.cells
                .into_iter()
                .filter(|(k, _)| k.starts_with('\0'))
                .map(|(_, pos)| (pos, 2)),
        );
    }
    scene.pixels(&e.dir, w, h)
}

fn bitmap(path: &Path, w: u32, h: u32, pixels: &[u32]) -> std::io::Result<()> {
    let bytes = w * h * 4;
    let mut f = std::io::BufWriter::new(fs::File::create(path)?);
    f.write_all(b"BM")?;
    for field in [
        bytes + 54,
        0,
        54,
        40,
        w,
        (-(h as i32)) as u32,
        0x00200001,
        0,
        bytes,
        0,
        0,
        0,
        0,
    ] {
        f.write_all(&field.to_le_bytes())?;
    }
    for p in pixels {
        f.write_all(&p.to_le_bytes())?;
    }
    f.flush()
}

#[derive(Clone, Serialize, Deserialize)]
struct Original {
    monitor: String,
    image: String,
    slides: Vec<String>,
    flags: i32,
    interval: u32,
}

type ResultWin<T> = windows::core::Result<T>;
unsafe fn take(p: PWSTR) -> ResultWin<String> {
    if p.is_null() {
        return Ok(String::new());
    }
    let s = String::from_utf16_lossy(p.as_wide());
    CoTaskMemFree(Some(p.0.cast()));
    Ok(s)
}
fn desktop() -> ResultWin<IDesktopWallpaper> {
    unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Output {
    name: String,
    bounds: [i32; 4],
    image: String,
}

trait WallApi {
    fn outputs(&self) -> Result<Vec<Output>, Text>;
    fn read(&self, name: &str) -> Result<Original, Text>;
    fn apply(&self, name: &str, file: &Path) -> Result<(), Text>;
    fn restore(&self, item: &Original) -> Result<(), Text>;
    fn span(&self) -> Result<bool, Text>;
    fn set_span(&self, on: bool) -> Result<(), Text>;
}
impl WallApi for IDesktopWallpaper {
    fn outputs(&self) -> Result<Vec<Output>, Text> {
        let err = Text::WallpaperIssue;
        let mut outputs = Vec::new();
        unsafe {
            for index in 0..self.GetMonitorDevicePathCount().map_err(|_| err)? {
                let name =
                    take(self.GetMonitorDevicePathAt(index).map_err(|_| err)?).map_err(|_| err)?;
                let Ok(r) = self.GetMonitorRECT(&HSTRING::from(&name)) else {
                    continue;
                };
                if r.right <= r.left || r.bottom <= r.top {
                    continue;
                }
                let image = wallpaper_path(self, &name).map_err(|_| err)?;
                outputs.push(Output {
                    name,
                    bounds: [r.left, r.top, r.right, r.bottom],
                    image,
                });
            }
        }
        if outputs.is_empty() {
            return Err(err);
        }
        Ok(outputs)
    }
    fn read(&self, name: &str) -> Result<Original, Text> {
        let prior = Original::read(self, name).map_err(|_| Text::WallpaperIssue)?;
        if !prior.slides.is_empty() {
            prior.items().map_err(|_| Text::WallpaperIssue)?;
        } else if !prior.image.is_empty() && !Path::new(&prior.image).is_file() {
            return Err(Text::WallpaperIssue);
        }
        Ok(prior)
    }
    fn apply(&self, name: &str, file: &Path) -> Result<(), Text> {
        unsafe { self.SetWallpaper(&HSTRING::from(name), &HSTRING::from(file.as_os_str())) }
            .map_err(|_| Text::WallpaperIssue)
    }
    fn restore(&self, item: &Original) -> Result<(), Text> {
        item.restore(self).map_err(|_| Text::WallpaperIssue)
    }
    fn span(&self) -> Result<bool, Text> {
        unsafe { self.GetPosition() }
            .map(|p| p == DWPOS_SPAN)
            .map_err(|_| Text::WallpaperIssue)
    }
    fn set_span(&self, on: bool) -> Result<(), Text> {
        unsafe { self.SetPosition(if on { DWPOS_SPAN } else { DWPOS_FILL }) }
            .map_err(|_| Text::WallpaperIssue)
    }
}

// Windows can enumerate monitors in a different order than Explorer. Match exact
// desktop rectangles, including negative positions, before touching any wallpaper.
fn match_outputs<'a>(outputs: &'a [Output], displays: &[Display]) -> Result<Vec<&'a Output>, Text> {
    if outputs.len() != displays.len() || outputs.is_empty() {
        return Err(Text::DisplayMismatch);
    }
    displays
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let out = outputs
                .iter()
                .find(|o| o.bounds == d.bounds)
                .ok_or(Text::DisplayMismatch)?;
            if (outputs.len() > 1 && out.name.is_empty())
                || outputs.iter().filter(|o| o.name == out.name).count() != 1
                || displays[..i].iter().any(|other| other.bounds == d.bounds)
            {
                return Err(Text::DisplayMismatch);
            }
            Ok(out)
        })
        .collect()
}
pub fn probe(
    dir: &Path,
    displays: &[Display],
    layout: &Layout,
    live: &Icons,
    settings: &Settings,
) -> Result<(), Text> {
    let w = desktop().map_err(|_| Text::WallpaperIssue)?;
    let outputs = w.outputs()?;
    let matched = match_outputs(&outputs, displays)?;
    let frames = scenes(displays, layout, live, settings)?;
    let mut recovery = Recovery::load(dir)?;
    recovery.capture(&w, dir, &matched)?;
    for (i, (_, scene)) in frames.iter().enumerate() {
        let pixels = scene.pixels(dir, scene.width as usize, scene.height as usize)?;
        println!(
            "Background {}: {}x{}, {} glows, {} pixels, managed={}",
            i + 1,
            scene.width,
            scene.height,
            scene.cells.len(),
            pixels.len(),
            ours(dir, &matched[i].image)
        );
    }
    Ok(())
}
impl Original {
    fn read(w: &IDesktopWallpaper, name: &str) -> ResultWin<Self> {
        unsafe {
            let image = take(w.GetWallpaper(&HSTRING::from(name))?)?;
            let mut slides = Vec::new();
            let mut flags = DESKTOP_SLIDESHOW_OPTIONS(0);
            let mut interval = 0;
            // The slideshow flag can temporarily clear while a show is paused.
            let state = w.GetStatus()?.0;
            let source = w.GetSlideshow();
            if state & DSS_SLIDESHOW.0 != 0
                || (state & DSS_ENABLED.0 != 0
                    && source.as_ref().is_ok_and(|s| s.GetCount().unwrap_or(0) > 0))
            {
                let items = source?;
                for i in 0..items.GetCount()? {
                    slides.push(take(
                        items
                            .GetItemAt(i)?
                            .GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)?,
                    )?);
                }
                w.GetSlideshowOptions(&mut flags, &mut interval)?;
                if slides.is_empty() {
                    return Err(windows::core::Error::from_hresult(
                        windows::Win32::Foundation::E_FAIL,
                    ));
                }
            }
            Ok(Self {
                monitor: name.into(),
                image,
                slides,
                flags: flags.0,
                interval,
            })
        }
    }
    fn items(&self) -> ResultWin<IShellItemArray> {
        let mut pidls = vec![];
        unsafe {
            let items = (|| {
                for name in &self.slides {
                    let mut ptr = null_mut();
                    SHParseDisplayName(&HSTRING::from(name), None, &mut ptr, 0, None)?;
                    pidls.push(ptr.cast_const());
                }
                SHCreateShellItemArrayFromIDLists(&pidls)
            })();
            for ptr in pidls {
                CoTaskMemFree(Some(ptr.cast()));
            }
            items
        }
    }
    fn restore(&self, w: &IDesktopWallpaper) -> ResultWin<()> {
        unsafe {
            if !self.slides.is_empty() {
                w.SetSlideshow(&self.items()?)?;
                w.SetSlideshowOptions(DESKTOP_SLIDESHOW_OPTIONS(self.flags), self.interval)
            } else {
                let id = HSTRING::from(&self.monitor);
                if self.image.is_empty() {
                    w.SetWallpaper(&id, PCWSTR::null())
                } else {
                    w.SetWallpaper(&id, &HSTRING::from(&self.image))
                }
            }
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Recovery {
    monitors: Vec<Original>,
    span: bool,
}
impl Recovery {
    fn load(dir: &Path) -> Result<Self, Text> {
        let bytes = match fs::read(original(dir)) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(_) => return Err(Text::WallpaperIssue),
        };
        // Through 2.8.0 the file contained only the primary display.
        serde_json::from_slice(&bytes)
            .or_else(|_| {
                serde_json::from_slice::<Original>(&bytes).map(|p| Self {
                    monitors: vec![p],
                    span: false,
                })
            })
            .map_err(|_| Text::WallpaperIssue)
    }
    fn save(&self, dir: &Path) -> Result<(), Text> {
        let file = original(dir);
        if self.monitors.is_empty() {
            if file.is_file() {
                fs::remove_file(file).map_err(|_| Text::WriteError)?;
            }
            return Ok(());
        }
        let tmp = dir.join("waves-original.tmp");
        let data = serde_json::to_vec(self).map_err(|_| Text::WriteError)?;
        fs::write(&tmp, data)
            .and_then(|_| fs::rename(tmp, file))
            .map_err(|_| Text::WriteError)
    }
    fn rebind(&mut self, api: &impl WallApi, dir: &Path, outputs: &[&Output]) -> bool {
        if let ([previous], [out]) = (&mut self.monitors[..], outputs) {
            if previous.monitor != out.name
                && follows_primary(
                    &previous.monitor,
                    &out.name,
                    true,
                    ours(dir, &out.image),
                    !previous.slides.is_empty(),
                    out.name.is_empty()
                        && api
                            .read(&previous.monitor)
                            .is_ok_and(|p| ours(dir, &p.image)),
                )
            {
                previous.monitor = out.name.clone();
                return true;
            }
        }
        false
    }
    fn capture(&mut self, api: &impl WallApi, dir: &Path, outputs: &[&Output]) -> Result<(), Text> {
        let rebound = self.rebind(api, dir, outputs);
        self.span |= api.span()?;
        if self.monitors.is_empty() && outputs.iter().any(|o| ours(dir, &o.image)) {
            return Err(Text::WallpaperIssue);
        }
        for out in outputs {
            let managed = ours(dir, &out.image);
            if self.monitors.iter().any(|p| p.monitor == out.name) {
                if !managed && !rebound {
                    return Err(Text::WallpaperChanged);
                }
                continue;
            }
            // Windows can mirror a managed file onto a just-connected screen.
            // Never use our bitmap as the user's original wallpaper.
            let prior = if managed {
                let mut prior = self.monitors.first().ok_or(Text::WallpaperIssue)?.clone();
                prior.monitor = out.name.clone();
                prior
            } else {
                let prior = api.read(&out.name)?;
                if prior.image != out.image {
                    return Err(Text::WallpaperChanged);
                }
                prior
            };
            self.monitors.push(prior);
        }
        Ok(())
    }
    fn release(
        &mut self,
        api: &impl WallApi,
        dir: &Path,
        rollback: Option<&[Output]>,
    ) -> Result<(), Text> {
        let outputs = api.outputs()?;
        let active: Vec<_> = outputs.iter().collect();
        let rebound = self.rebind(api, dir, &active);
        // A slideshow and Span are global Windows choices. Never restart them
        // over a user's new wallpaper on any screen.
        let manual = !rebound
            && outputs.iter().any(|out| {
                !ours(dir, &out.image) && rollback.is_none_or(|before| !before.contains(out))
            });
        if manual {
            fs::copy(original(dir), dir.join("waves-previous.json"))
                .map_err(|_| Text::WriteError)?;
            for item in &mut self.monitors {
                item.slides.clear();
            }
            self.span = false;
        }
        if self.span {
            api.set_span(true)?;
        }
        if let Some(show) = self.monitors.iter().find(|p| !p.slides.is_empty()) {
            api.restore(show)?;
            self.monitors.clear();
        } else {
            for out in &outputs {
                let known = self.monitors.iter().position(|p| p.monitor == out.name);
                if ours(dir, &out.image) {
                    let mut prior = self
                        .monitors
                        .get(known.unwrap_or(0))
                        .ok_or(Text::WallpaperIssue)?
                        .clone();
                    prior.monitor = out.name.clone();
                    api.restore(&prior)?;
                }
            }
            // A disconnected display can still have our file in the Windows cache.
            self.monitors
                .retain(|p| !outputs.iter().any(|o| o.name == p.monitor));
            self.span = false;
        }
        self.save(dir)
    }
}

#[derive(Default)]
pub struct Wallpaper {
    last: Vec<(u64, Scene)>,
    retry: Option<std::time::Instant>,
    checked_restore: bool,
    checked_windows: Option<std::time::Instant>,
}
pub fn managed_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let Some(stem) = lower
        .strip_prefix("waves-")
        .and_then(|s| s.strip_suffix(".bmp"))
    else {
        return false;
    };
    if matches!(stem, "0" | "1") {
        return true;
    }
    stem.split_once('-').is_some_and(|(key, n)| {
        key.len() == 16 && key.bytes().all(|c| c.is_ascii_hexdigit()) && n.parse::<u32>().is_ok()
    })
}
fn ours(dir: &Path, path: &str) -> bool {
    let file = Path::new(path);
    file.parent()
        .is_some_and(|p| p.as_os_str().eq_ignore_ascii_case(dir.as_os_str()))
        && file
            .file_name()
            .is_some_and(|s| managed_name(&s.to_string_lossy()))
}
fn original(dir: &Path) -> PathBuf {
    dir.join("waves-original.json")
}
// Windows can briefly publish a single primary display with an empty device ID.
// Reuse the recovery file only when the new view already has our wallpaper, or
// when an anonymous replacement temporarily hides the managed slideshow display.
fn follows_primary(
    previous: &str,
    current: &str,
    single: bool,
    managed: bool,
    slideshow: bool,
    old_managed: bool,
) -> bool {
    single
        && (previous.is_empty() || current.is_empty())
        && (managed || (current.is_empty() && slideshow && old_managed))
}
fn wallpaper_path(w: &IDesktopWallpaper, id: &str) -> ResultWin<String> {
    unsafe { w.GetWallpaper(&HSTRING::from(id)).and_then(|p| take(p)) }
}
impl Wallpaper {
    pub fn display_changed(&mut self) {
        self.last.clear();
        self.retry = None;
        self.checked_restore = false;
        self.checked_windows = None;
    }
    pub fn needs_restore(&self) -> bool {
        !self.checked_restore
    }
    pub fn update(
        &mut self,
        dir: &Path,
        displays: &[Display],
        l: &Layout,
        live: &Icons,
        settings: &Settings,
    ) -> Result<(), Text> {
        use std::time::{Duration, Instant};
        if self.retry.is_some_and(|t| t > Instant::now()) {
            return Err(Text::WallpaperIssue);
        }
        let frames = scenes(displays, l, live, settings)?;
        if self.last == frames
            && self
                .checked_windows
                .is_some_and(|t| t.elapsed() < Duration::from_secs(12))
        {
            return Ok(());
        }
        self.retry = Some(Instant::now() + Duration::from_secs(8));
        let api = desktop().map_err(|_| Text::WallpaperIssue)?;
        let result = self.install(&api, dir, displays, frames);
        if result.is_ok() || result == Err(Text::WallpaperChanged) {
            self.retry = None;
        }
        result
    }
    fn install(
        &mut self,
        api: &impl WallApi,
        dir: &Path,
        displays: &[Display],
        frames: Vec<(u64, Scene)>,
    ) -> Result<(), Text> {
        let outputs = api.outputs()?;
        let matched = match_outputs(&outputs, displays)?;
        let mut recovery = Recovery::load(dir)?;
        if let Err(err) = recovery.capture(api, dir, &matched) {
            if err == Text::WallpaperChanged && original(dir).is_file() {
                self.last.clear();
                recovery.release(api, dir, None)?;
            }
            return Err(err);
        }
        let mut changes = Vec::new();
        for (frame, out) in frames.iter().zip(&matched) {
            let (id, scene) = frame;
            let prefix = format!("waves-{id:016x}-");
            if self.last.contains(frame)
                && ours(dir, &out.image)
                && Path::new(&out.image)
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with(&prefix))
            {
                continue;
            }
            // Stage every bitmap before the first COM write. Never overwrite an
            // active file, even if Windows mirrored it to a different display.
            let file = (0..=outputs.len())
                .map(|n| dir.join(format!("{prefix}{n}.bmp")))
                .find(|f| {
                    !outputs.iter().any(|o| {
                        f.as_os_str()
                            .eq_ignore_ascii_case(std::ffi::OsStr::new(&o.image))
                    })
                })
                .ok_or(Text::WriteError)?;
            let pixels = scene.pixels(dir, scene.width as usize, scene.height as usize)?;
            bitmap(&file, scene.width as u32, scene.height as u32, &pixels)
                .map_err(|_| Text::WriteError)?;
            changes.push((&out.name, file));
        }
        if !changes.is_empty() {
            if api.outputs()? != outputs {
                return Err(Text::DisplayMismatch);
            }
            recovery.save(dir)?;
            self.checked_restore = false;
            let result = (|| {
                if api.span()? {
                    api.set_span(false)?;
                }
                for (id, file) in changes {
                    api.apply(id, &file)?;
                }
                Ok(())
            })();
            if let Err(err) = result {
                self.last.clear();
                recovery.release(api, dir, Some(&outputs))?;
                return Err(err);
            }
        }
        self.last = frames;
        self.checked_windows = Some(std::time::Instant::now());
        Ok(())
    }
    pub fn restore(&mut self, dir: &Path) -> Result<(), Text> {
        self.display_changed();
        let mut recovery = Recovery::load(dir)?;
        if !recovery.monitors.is_empty() {
            recovery.release(&desktop().map_err(|_| Text::WallpaperIssue)?, dir, None)?;
        }
        self.checked_restore = true;
        Ok(())
    }
}
#[cfg(test)]
mod tests;
#[test]
fn follow_single_display_switch_only_when_guardian_owns_the_wallpaper() {
    assert!(follows_primary("", "panel", true, true, true, false));
    assert!(follows_primary("panel", "", true, false, true, true));
    assert!(!follows_primary("panel", "", false, true, true, true));
    assert!(!follows_primary(
        "panel", "external", true, false, true, true
    ));
    assert!(!follows_primary("", "panel", true, false, true, false));
    assert!(!follows_primary("panel", "", true, false, false, true));
}
#[test]
#[ignore = "Read the Windows wallpaper and rebuild the list in memory, without applying it"]
fn check_wallpaper_backup() {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
    }
    let w = desktop().unwrap();
    let outputs = w.outputs().unwrap();
    let out = outputs
        .iter()
        .find(|o| o.bounds[0] == 0 && o.bounds[1] == 0)
        .unwrap();
    let (id, x, y) = (out.name.clone(), out.bounds[2], out.bounds[3]);
    println!(
        "Outputs: {:?}",
        outputs
            .iter()
            .map(|o| (o.bounds, o.name.is_empty()))
            .collect::<Vec<_>>()
    );
    let active = unsafe { take(w.GetWallpaper(&HSTRING::from(&id)).unwrap()) }.unwrap();
    let local = Path::new(&std::env::var_os("LOCALAPPDATA").unwrap()).join("StrazcePlochy");
    println!(
        "Desktop Guardian wallpaper active: {}",
        ours(&local, &active)
    );
    println!(
        "Status {:?}, slideshow size {:?}, mode {:?}",
        unsafe { w.GetStatus() },
        unsafe { w.GetSlideshow().and_then(|a| a.GetCount()) },
        unsafe { w.GetPosition() }
    );
    let prior = Original::read(&w, &id).unwrap();
    let backup = serde_json::to_vec(&prior).unwrap();
    let saved: Original = serde_json::from_slice(&backup).unwrap();
    if !saved.slides.is_empty() {
        let items = saved.items().unwrap();
        assert_eq!(
            unsafe { items.GetCount().unwrap() } as usize,
            saved.slides.len()
        );
        for (i, s) in saved.slides.iter().enumerate() {
            let name = unsafe {
                take(
                    items
                        .GetItemAt(i as u32)
                        .unwrap()
                        .GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)
                        .unwrap(),
                )
                .unwrap()
            };
            assert!(s.eq_ignore_ascii_case(&name));
        }
    }
    println!(
        "Primary {x}x{y}, {} slideshow sources, original paths and options readable",
        saved.slides.len()
    );
    assert_eq!(prior.flags, saved.flags);
    assert_eq!(prior.interval, saved.interval);
}
#[test]
fn heat_follows_new_icon_and_returns_to_blue() {
    let g = Grid {
        width: 800,
        height: 480,
        dpi: 96,
        size: 28,
        ..Default::default()
    };
    let s = GridSpec::default();
    let mut l = Layout::new(
        "Waves".into(),
        crate::model::Icons::from([("a".into(), (7, 3)), ("b".into(), (0, 0))]),
    );
    l.grid = Some(s);
    let blue = Scene::new(g, &l, 800, 480, Palette::default())
        .pixels(Path::new("."), 800, 480)
        .unwrap();
    let (x, y) = s.pixel(g, (7, 3));
    let i = ((y + 14) * 800 + x + 14) as usize;
    assert!(blue[i] >> 16 < blue[i] & 255);
    l.pending.insert("a".into());
    let red = Scene::new(g, &l, 800, 480, Palette::default())
        .pixels(Path::new("."), 800, 480)
        .unwrap();
    assert!(red[i] >> 16 > 210 && red[0] == blue[0]);
    l.pending.clear();
    l.moved.insert("a".into());
    let mut scene = Scene::new(g, &l, 800, 480, Palette::default());
    let orange = scene.pixels(Path::new("."), 800, 480).unwrap();
    assert!(orange[i] >> 16 > 210 && ((orange[i] >> 8) & 255) > 110 && orange[i] & 255 < 60);
    scene.style.colors[1].rgb = 0x00ff00;
    let green = scene.pixels(Path::new("."), 800, 480).unwrap();
    assert!(((green[i] >> 8) & 255) > 220 && green[0] == blue[0]);
    scene.style.colors[1].saturation = 0;
    let gray = scene.style.colors[1].color().to_be_bytes();
    assert_eq!(gray[1], gray[2]);
    assert_eq!(gray[3], gray[2]);
    l.moved.clear();
    assert_eq!(
        blue,
        Scene::new(g, &l, 800, 480, Palette::default())
            .pixels(Path::new("."), 800, 480)
            .unwrap()
    );
    let path = std::env::temp_dir().join(format!("guardian-{}-preview.bmp", std::process::id()));
    bitmap(&path, 800, 480, &red).unwrap();
    let bytes = fs::read(&path).unwrap();
    assert_eq!(&bytes[..2], b"BM");
    assert_eq!(bytes.len(), 54 + 800 * 480 * 4);
    fs::remove_file(path).unwrap();
}
