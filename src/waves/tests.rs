use super::*;
use crate::{displays::on, model::Store};
use std::cell::{Cell as Value, RefCell};

#[test]
#[ignore = "Read the current layout and render waves in tmp without setting a Windows wallpaper"]
fn render_local_wave_previews() {
    use windows_sys::Win32::UI::HiDpi::*;
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
    }
    let data = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("StrazcePlochy");
    let mut store = Store::load(&data).unwrap();
    let desktop = crate::desktop::Desktop::read().unwrap();
    store
        .select_setup(&desktop.displays, &desktop.key, &desktop.icons)
        .unwrap();
    let layout = store.active().unwrap();
    let frames = scenes(
        &desktop.displays,
        layout,
        &desktop.icons,
        &store.settings(false),
    )
    .unwrap();
    let dest = Path::new("tmp/wave-preview");
    fs::create_dir_all(dest).unwrap();
    for (i, (_, mut scene)) in frames.into_iter().enumerate() {
        // Keep private photos out of diagnostic images.
        scene.style.photo = None;
        let w = scene.width as usize;
        let h = scene.height as usize;
        let pixels = scene.pixels(dest, w, h).unwrap();
        let file = dest.join(format!("display-{}.bmp", i + 1));
        bitmap(&file, w as u32, h as u32, &pixels).unwrap();
        println!("Display {}: {w}x{h}, {} glows", i + 1, scene.cells.len());
        assert_eq!(fs::metadata(file).unwrap().len(), (54 + w * h * 4) as u64);
    }
    drop(desktop);
    unsafe {
        CoUninitialize();
    }
}

struct Screens {
    outputs: RefCell<Vec<Output>>,
    span: Value<bool>,
    fail: Value<bool>,
    writes: Value<usize>,
    dir: PathBuf,
}
impl Screens {
    fn new(label: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("guardian-panels-{label}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        Self {
            outputs: RefCell::new(vec![
                Output {
                    name: "side".into(),
                    bounds: [-180, -50, 0, 270],
                    image: "forest".into(),
                },
                Output {
                    name: "main".into(),
                    bounds: [0, 0, 320, 180],
                    image: "sea".into(),
                },
            ]),
            span: Value::new(false),
            fail: Value::new(false),
            writes: Value::new(0),
            dir,
        }
    }
    fn image(&self, name: &str) -> String {
        self.outputs
            .borrow()
            .iter()
            .find(|o| o.name == name)
            .unwrap()
            .image
            .clone()
    }
    fn set(&self, name: &str, image: String) {
        self.outputs
            .borrow_mut()
            .iter_mut()
            .find(|o| o.name == name)
            .unwrap()
            .image = image;
    }
    fn run(&self, wall: &mut Wallpaper, settings: &Settings) -> Result<(), Text> {
        let (displays, layout) = sample();
        wall.install(
            self,
            &self.dir,
            &displays,
            scenes(&displays, &layout, &layout.icons, settings)?,
        )
    }
    fn release(&self) {
        Recovery::load(&self.dir)
            .unwrap()
            .release(self, &self.dir, None)
            .unwrap();
    }
}
impl Drop for Screens {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}
impl WallApi for Screens {
    fn outputs(&self) -> Result<Vec<Output>, Text> {
        Ok(self.outputs.borrow().clone())
    }
    fn read(&self, name: &str) -> Result<Original, Text> {
        Ok(Original {
            monitor: name.into(),
            image: self.image(name),
            slides: vec![],
            flags: 0,
            interval: 0,
        })
    }
    fn apply(&self, name: &str, file: &Path) -> Result<(), Text> {
        assert!(original(&self.dir).is_file() && file.is_file());
        if self.fail.get() && name == "side" {
            return Err(Text::WallpaperIssue);
        }
        self.writes.set(self.writes.get() + 1);
        self.set(name, file.to_string_lossy().into_owned());
        Ok(())
    }
    fn restore(&self, item: &Original) -> Result<(), Text> {
        if item.slides.is_empty() {
            self.set(&item.monitor, item.image.clone());
        } else {
            for out in self.outputs.borrow_mut().iter_mut() {
                out.image = "slideshow".into();
            }
        }
        Ok(())
    }
    fn span(&self) -> Result<bool, Text> {
        Ok(self.span.get())
    }
    fn set_span(&self, on: bool) -> Result<(), Text> {
        self.span.set(on);
        Ok(())
    }
}
fn sample() -> ([Display; 2], Layout) {
    let g = Grid {
        left: 180,
        top: 50,
        width: 320,
        height: 170,
        size: 10,
        dpi: 96,
        ..Default::default()
    };
    let displays = [
        Display {
            id: 1,
            primary: true,
            portrait: false,
            bounds: [0, 0, 320, 180],
            inset: (0, 0),
            grid: g,
        },
        Display {
            id: 2,
            primary: false,
            portrait: true,
            bounds: [-180, -50, 0, 270],
            inset: (0, 10),
            grid: Grid {
                left: 0,
                top: 10,
                width: 180,
                height: 310,
                ..g
            },
        },
    ];
    let mut l = Layout::new("desk".into(), Icons::from([("app".into(), (1, 1))]));
    l.grid = Some(GridSpec::default());
    l.extra.push(GridSpec::default());
    (displays, l)
}
#[test]
fn empty_display_has_only_waves_then_receives_a_local_glow() {
    let (displays, mut layout) = sample();
    let settings = Store::default().settings(false);
    let render =
        |layout: &Layout, live: &Icons| scenes(&displays, layout, live, &settings).unwrap();
    let frames = render(&layout, &layout.icons);
    assert_eq!(frames[0].1.cells.len(), 1);
    let side = &frames[1].1;
    assert!(side.cells.is_empty());
    assert_eq!((side.width, side.height), (180, 320));
    let before = side.pixels(Path::new("."), 180, 320).unwrap();
    layout.icons.insert("app".into(), on(1, (6, 3)));
    layout.pending.insert("app".into());
    let absent = render(&layout, &Icons::new());
    assert_eq!(
        absent[1].1.pixels(Path::new("."), 180, 320).unwrap(),
        before
    );
    let moved = render(&layout, &layout.icons);
    assert!(moved[0].1.cells.is_empty());
    assert_eq!(moved[1].1.cells, vec![((6, 3), 2)]);
    let after = moved[1].1.pixels(Path::new("."), 180, 320).unwrap();
    let (x, y) = layout.extra[0].pixel(displays[1].grid, (6, 3));
    let i = ((y + 5) * 180 + x + 5) as usize;
    assert!(after[i] >> 16 > 200 && before[i] >> 16 < 100);
}
#[test]
fn reversed_outputs_independent_images_only_changed_display_updates() {
    let api = Screens::new("reversed");
    let mut wall = Wallpaper::default();
    let mut s = Store::default().settings(false);
    api.span.set(true);
    api.run(&mut wall, &s).unwrap();
    assert!(!api.span.get());
    let main = api.image("main");
    let side = api.image("side");
    assert_ne!(main, side);
    for (path, w, h) in [(&main, 320i32, 180i32), (&side, 180, 320)] {
        let bmp = fs::read(path).unwrap();
        assert_eq!(&bmp[18..22], &w.to_le_bytes());
        assert_eq!(&bmp[22..26], &(-h).to_le_bytes());
    }
    api.run(&mut wall, &s).unwrap();
    assert_eq!(api.writes.get(), 2);
    s.extra_styles.push(Palette::default());
    s.extra_styles[0].colors[1].rgb = 0x44cc55;
    api.run(&mut wall, &s).unwrap();
    assert_eq!(api.writes.get(), 3);
    assert_eq!(api.image("main"), main);
    assert_ne!(api.image("side"), side);
    api.release();
    assert!(api.span.get());
    assert_eq!(api.image("main"), "sea");
    assert_eq!(api.image("side"), "forest");
    assert!(!original(&api.dir).exists());
}
#[test]
fn manual_change_wins_and_disconnected_monitor_waits_for_reconnect() {
    let api = Screens::new("manual");
    let s = Store::default().settings(false);
    let mut wall = Wallpaper::default();
    api.run(&mut wall, &s).unwrap();
    let unplugged = api.outputs.borrow_mut().remove(0);
    api.release();
    assert_eq!(api.image("main"), "sea");
    assert_eq!(Recovery::load(&api.dir).unwrap().monitors.len(), 1);
    api.outputs.borrow_mut().push(unplugged);
    api.release();
    assert_eq!(api.image("side"), "forest");
    wall.display_changed();
    api.run(&mut wall, &s).unwrap();
    api.set("side", "manual".into());
    assert_eq!(api.run(&mut wall, &s), Err(Text::WallpaperChanged));
    assert_eq!(api.image("main"), "sea");
    assert_eq!(api.image("side"), "manual");
}
#[test]
fn photo_on_one_display_leaves_the_other_on_waves() {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
    }
    let api = Screens::new("photo");
    let mut wall = Wallpaper::default();
    let mut s = Store::default().settings(false);
    api.run(&mut wall, &s).unwrap();
    let main = api.image("main");
    let side = fs::read(api.image("side")).unwrap();
    let photo = crate::style::choose(&api.dir, Path::new("docs/guardian.png")).unwrap();
    s.extra_styles.push(Palette {
        photo: Some(photo),
        ..Palette::default()
    });
    api.run(&mut wall, &s).unwrap();
    assert_eq!(api.image("main"), main);
    assert_ne!(fs::read(api.image("side")).unwrap(), side);
    s.extra_styles[0].photo = None;
    api.run(&mut wall, &s).unwrap();
    assert_eq!(fs::read(api.image("side")).unwrap(), side);
    unsafe {
        CoUninitialize();
    }
}
#[test]
fn legacy_mirrored_file_preserves_global_slideshow() {
    let api = Screens::new("legacy");
    let mut legacy = api.read("main").unwrap();
    legacy.slides.push("folder".into());
    fs::write(original(&api.dir), serde_json::to_vec(&legacy).unwrap()).unwrap();
    for out in api.outputs.borrow_mut().iter_mut() {
        out.image = api.dir.join("waves-0.bmp").to_string_lossy().into_owned();
    }
    api.run(&mut Wallpaper::default(), &Store::default().settings(false))
        .unwrap();
    assert_ne!(api.image("main"), api.image("side"));
    api.release();
    assert_eq!(api.image("main"), "slideshow");
    assert_eq!(api.image("side"), "slideshow");
}
#[test]
fn second_failure_rolls_back_first_and_ambiguous_geometry_blocks_all_writes() {
    let api = Screens::new("rollback");
    let s = Store::default().settings(false);
    let mut wall = Wallpaper::default();
    api.fail.set(true);
    api.span.set(true);
    assert_eq!(api.run(&mut wall, &s), Err(Text::WallpaperIssue));
    assert_eq!(api.image("main"), "sea");
    assert_eq!(api.image("side"), "forest");
    assert!(api.span.get());
    assert!(!original(&api.dir).exists());
    api.outputs.borrow_mut()[0].bounds = [0, 0, 320, 180];
    assert_eq!(api.run(&mut wall, &s), Err(Text::DisplayMismatch));
    assert_eq!(api.writes.get(), 1);
}
