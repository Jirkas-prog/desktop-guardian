use crate::{
    desktop::Grid,
    grid::{Cell, GridSpec},
    i18n::Text,
    model::Layout,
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
            let cx = (x - g.left + half) as f32 * scale_x;
            let cy = (y - g.top + half) as f32 * scale_y;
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

pub fn preview_size(e: &crate::engine::Engine) -> (i32, i32) {
    if e.preview {
        return (e.grid.width.max(1), e.grid.height.max(1));
    }
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    unsafe {
        (
            GetSystemMetrics(SM_CXSCREEN).max(1),
            GetSystemMetrics(SM_CYSCREEN).max(1),
        )
    }
}
pub fn preview(
    e: &crate::engine::Engine,
    l: &Layout,
    palette: Palette,
    w: usize,
    h: usize,
    demo: bool,
) -> Result<Vec<u32>, Text> {
    let g = e.grid;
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

#[derive(Serialize, Deserialize)]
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
fn monitor(w: &IDesktopWallpaper) -> ResultWin<(String, i32, i32)> {
    unsafe {
        for index in 0..w.GetMonitorDevicePathCount()? {
            let name = take(w.GetMonitorDevicePathAt(index)?)?;
            if let Ok(r) = w.GetMonitorRECT(&HSTRING::from(&name)) {
                if r.left == 0 && r.top == 0 && r.right > 0 && r.bottom > 0 {
                    return Ok((name, r.right, r.bottom));
                }
            }
        }
    }
    Err(windows::core::Error::from_hresult(
        windows::Win32::Foundation::E_FAIL,
    ))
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

#[derive(Default)]
pub struct Wallpaper {
    last: Option<Scene>,
    retry: Option<std::time::Instant>,
}

fn ours(dir: &Path, path: &str) -> bool {
    ["waves-0.bmp", "waves-1.bmp"]
        .iter()
        .any(|name| dir.join(name).to_string_lossy().eq_ignore_ascii_case(path))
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
fn single_display() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CMONITORS};
    unsafe { GetSystemMetrics(SM_CMONITORS) == 1 }
}
fn wallpaper_path(w: &IDesktopWallpaper, id: &str) -> ResultWin<String> {
    unsafe { w.GetWallpaper(&HSTRING::from(id)).and_then(|p| take(p)) }
}
impl Wallpaper {
    pub fn display_changed(&mut self) {
        self.last = None;
        self.retry = None;
    }
    pub fn update(&mut self, dir: &Path, g: Grid, l: &Layout, style: Palette) -> Result<(), Text> {
        use std::time::{Duration, Instant};
        if self.retry.is_some_and(|t| t > Instant::now()) {
            return Err(Text::WallpaperIssue);
        }
        if let Some(last) = &self.last {
            if *last == Scene::new(g, l, last.width, last.height, style) {
                return Ok(());
            }
        }
        self.retry = Some(Instant::now() + Duration::from_secs(8));
        let err = Text::WallpaperIssue;
        let w = desktop().map_err(|_| err)?;
        let (id, x, y) = monitor(&w).map_err(|_| err)?;
        if x as i64 * y as i64 > 35_000_000 {
            return Err(err);
        }
        let mid = HSTRING::from(&id);
        let current = unsafe { w.GetWallpaper(&mid).and_then(|p| take(p)) }.map_err(|_| err)?;
        let backup = original(dir);
        let mut managed = ours(dir, &current);
        let mut rebind = None;
        if backup.exists() {
            let mut previous: Original =
                serde_json::from_slice(&fs::read(&backup).map_err(|_| err)?).map_err(|_| err)?;
            if previous.monitor != id {
                let old_managed =
                    wallpaper_path(&w, &previous.monitor).is_ok_and(|path| ours(dir, &path));
                if !follows_primary(
                    &previous.monitor,
                    &id,
                    single_display(),
                    managed,
                    !previous.slides.is_empty(),
                    old_managed,
                ) {
                    return Err(err);
                }
                managed = true;
                previous.monitor = id.clone();
                rebind = Some(previous);
            }
        }
        if !managed && (self.last.take().is_some() || backup.exists()) {
            // A manual change in Windows takes precedence.
            if backup.exists() {
                fs::rename(&backup, dir.join("waves-previous.json"))
                    .map_err(|_| Text::WriteError)?;
            }
            self.retry = None;
            return Err(Text::WallpaperChanged);
        }
        if managed && !backup.exists() {
            return Err(err);
        }
        let scene = Scene::new(g, l, x, y, style);
        let pixels = scene.pixels(dir, x as usize, y as usize)?;
        if !managed {
            let prior = Original::read(&w, &id).map_err(|_| err)?;
            if !prior.slides.is_empty() {
                prior.items().map_err(|_| err)?;
            }
            if prior.slides.is_empty()
                && !prior.image.is_empty()
                && !Path::new(&prior.image).is_file()
            {
                return Err(err);
            }
            rebind = Some(prior);
        }
        if let Some(prior) = rebind {
            let data = serde_json::to_vec(&prior).map_err(|_| err)?;
            let tmp = dir.join("waves-original.tmp");
            fs::write(&tmp, data)
                .and_then(|_| fs::rename(tmp, &backup))
                .map_err(|_| Text::WriteError)?;
        }
        let file = dir.join(if current.ends_with("waves-0.bmp") {
            "waves-1.bmp"
        } else {
            "waves-0.bmp"
        });

        bitmap(&file, x as u32, y as u32, &pixels).map_err(|_| Text::WriteError)?;
        unsafe { w.SetWallpaper(&mid, &HSTRING::from(file.as_os_str())) }.map_err(|_| err)?;
        self.last = Some(scene);
        self.retry = None;
        Ok(())
    }
    pub fn restore(&mut self, dir: &Path) -> Result<(), Text> {
        let path = original(dir);
        self.retry = None;
        self.last = None;
        if !path.is_file() {
            return Ok(());
        }
        let err = Text::WallpaperIssue;
        let mut state: Original =
            serde_json::from_slice(&fs::read(&path).map_err(|_| err)?).map_err(|_| err)?;
        let w = desktop().map_err(|_| err)?;
        if single_display() {
            if let Ok((id, _, _)) = monitor(&w) {
                if state.monitor != id
                    && (state.monitor.is_empty() || id.is_empty())
                    && wallpaper_path(&w, &id).is_ok_and(|p| ours(dir, &p))
                {
                    state.monitor = id;
                }
            }
        }
        let current = wallpaper_path(&w, &state.monitor).map_err(|_| err)?;
        if ours(dir, &current) {
            state.restore(&w).map_err(|_| err)?;
        }
        fs::remove_file(path).map_err(|_| Text::WriteError)?;
        Ok(())
    }
}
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
    let (id, x, y) = monitor(&w).unwrap();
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
