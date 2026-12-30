use crate::{displays::Display, i18n::Text, model::Icons};
use std::{
    collections::BTreeMap,
    mem::{size_of, zeroed},
    ptr::null_mut,
};
use windows::{
    core::{Interface, VARIANT},
    Win32::{
        Foundation::POINT as Point,
        System::Com::*,
        UI::Shell::{Common::ITEMIDLIST, *},
    },
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{
            HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::GetAsyncKeyState,
            WindowsAndMessaging::*,
        },
    },
};

struct Owned<T>(*mut T);
impl<T> Drop for Owned<T> {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0.cast())) }
    }
}

pub fn dragging() -> bool {
    unsafe { GetAsyncKeyState(1) < 0 || GetAsyncKeyState(2) < 0 }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Grid {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub dx: i32,
    pub dy: i32,
    pub dpi: i32,
    pub size: i32,
}
pub struct Desktop {
    pub key: String,
    pub displays: Vec<Display>,
    pub grid: Grid,
    pub icons: Icons,
    pub auto: bool,
    pub snap: bool,
    pub list: HWND,
    left_edge: i32,
    view: IFolderView,
    ids: BTreeMap<String, Owned<ITEMIDLIST>>,
}
unsafe extern "system" fn monitor(h: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> i32 {
    let mut m: MONITORINFOEXW = zeroed();
    m.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(h, &mut m.monitorInfo) == 0 {
        return 0;
    }
    (*(data as *mut Vec<MONITORINFOEXW>)).push(m);
    1
}

impl Desktop {
    pub fn read() -> Result<Self, Text> {
        unsafe {
            let shells: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)
                .map_err(|_| Text::DesktopError)?;
            let dispatch = shells
                .FindWindowSW(
                    &VARIANT::from(0i32),
                    &VARIANT::default(),
                    SWC_DESKTOP,
                    &mut 0,
                    SWFO_NEEDDISPATCH,
                )
                .map_err(|_| Text::DesktopError)?;
            let service: IServiceProvider = dispatch.cast().map_err(|_| Text::DesktopError)?;
            let browser: IShellBrowser = service
                .QueryService(&SID_STopLevelBrowser)
                .map_err(|_| Text::DesktopError)?;
            let shell = browser
                .QueryActiveShellView()
                .map_err(|_| Text::DesktopError)?;
            let view: IFolderView = shell.cast().map_err(|_| Text::DesktopError)?;
            let h = shell.GetWindow().map_err(|_| Text::DesktopError)?.0;
            let list = FindWindowExW(h, null_mut(), w!("SysListView32"), std::ptr::null());
            let h = if list.is_null() { h } else { list };
            let mut monitors: Vec<MONITORINFOEXW> = vec![];
            if EnumDisplayMonitors(
                null_mut(),
                std::ptr::null(),
                Some(monitor),
                &mut monitors as *mut _ as isize,
            ) == 0
            {
                return Err(Text::DesktopError);
            }
            monitors.sort_by_key(|m| (m.monitorInfo.rcMonitor.left, m.monitorInfo.rcMonitor.top));
            let bounds = monitors
                .iter()
                .map(|m| &m.monitorInfo)
                .find(|m| m.dwFlags & MONITORINFOF_PRIMARY != 0)
                .ok_or(Text::DesktopError)?
                .rcWork;
            let mut origin = POINT {
                x: bounds.left,
                y: bounds.top,
            };
            if ScreenToClient(h, &mut origin) == 0 {
                return Err(Text::DesktopError);
            }
            let mut spacing = Point::default();
            view.GetSpacing(&mut spacing)
                .map_err(|_| Text::DesktopError)?;
            let (dx, dy) = (spacing.x, spacing.y);
            let mut grid = Grid {
                left: origin.x,
                top: origin.y,
                width: bounds.right - bounds.left,
                height: bounds.bottom - bounds.top,
                dx,
                dy,
                dpi: GetDpiForWindow(h) as i32,
                size: 0,
            };
            if dx <= 0 || dy <= 0 || grid.width < dx || grid.height < dy {
                return Err(Text::DesktopError);
            }
            let screens = monitors
                .iter()
                .map(|m| {
                    let r = m.monitorInfo.rcMonitor;
                    format!(
                        "{}x{}at{}y{}",
                        r.right - r.left,
                        r.bottom - r.top,
                        r.left,
                        r.top
                    )
                })
                .collect::<Vec<_>>()
                .join("_");
            let key = format!("{}_{}_{}x{}", screens, GetDpiForWindow(h), dx, dy);
            // The high-level wrapper maps both S_OK and S_FALSE to Ok(()).
            let hr = (view.vtable().GetAutoArrange)(view.as_raw());
            hr.ok().map_err(|_| Text::DesktopError)?;
            let auto = hr.0 == 0;
            let v: IFolderView2 = view.cast().map_err(|_| Text::DesktopError)?;
            let flags = v.GetCurrentFolderFlags().map_err(|_| Text::DesktopError)?;
            let snap = flags & FWF_SNAPTOGRID.0 as u32 != 0;
            let mut size = 0;
            v.GetViewModeAndIconSize(&mut FOLDERVIEWMODE::default(), &mut size)
                .map_err(|_| Text::DesktopError)?;
            if grid.dpi <= 0 || size <= 0 {
                return Err(Text::DesktopError);
            }
            grid.size = size;
            let mut displays = Vec::new();
            for m in &monitors {
                let info = m.monitorInfo;
                let work = info.rcWork;
                let mut start = POINT {
                    x: work.left,
                    y: work.top,
                };
                if ScreenToClient(h, &mut start) == 0 {
                    return Err(Text::DesktopError);
                }
                // Explorer exposes a single list view, with one icon size and DPI.
                let area = Grid {
                    left: start.x,
                    top: start.y,
                    width: work.right - work.left,
                    height: work.bottom - work.top,
                    ..grid
                };
                if area.width < dx || area.height < dy {
                    return Err(Text::DesktopError);
                }
                let mut device: DISPLAY_DEVICEW = zeroed();
                device.cb = size_of::<DISPLAY_DEVICEW>() as u32;
                let identity = if EnumDisplayDevicesW(
                    m.szDevice.as_ptr(),
                    0,
                    &mut device,
                    EDD_GET_DEVICE_INTERFACE_NAME,
                ) != 0
                    && device.DeviceID[0] != 0
                {
                    &device.DeviceID[..]
                } else {
                    &m.szDevice[..]
                };
                let r = info.rcMonitor;
                displays.push(Display {
                    id: Display::fingerprint(identity),
                    portrait: r.bottom - r.top > r.right - r.left,
                    primary: info.dwFlags & MONITORINFOF_PRIMARY != 0,
                    grid: area,
                    bounds: [r.left, r.top, r.right, r.bottom],
                    inset: (work.left - r.left, work.top - r.top),
                });
            }
            displays.sort_by_key(|m| (!m.primary, m.id));
            let count = view
                .ItemCount(SVGIO_ALLVIEW)
                .map_err(|_| Text::DesktopError)?;
            if count <= 0 {
                return Err(Text::DesktopError);
            }
            let mut ids = BTreeMap::new();
            let mut icons = Icons::new();
            for index in 0..count {
                let item = Owned(view.Item(index).map_err(|_| Text::DesktopError)?);
                if item.0.is_null() {
                    return Err(Text::DesktopError);
                }
                let name = SHGetNameFromIDList(item.0, SIGDN_DESKTOPABSOLUTEPARSING)
                    .map_err(|_| Text::DesktopError)?;
                let _guard = Owned(name.0);
                let id = name
                    .to_string()
                    .map_err(|_| Text::DesktopError)?
                    .to_lowercase();
                let pos = view
                    .GetItemPosition(item.0)
                    .map_err(|_| Text::DesktopError)?;
                if id.is_empty() || icons.insert(id.clone(), (pos.x, pos.y)).is_some() {
                    return Err(Text::DesktopError);
                }
                ids.insert(id, item);
            }
            Ok(Self {
                view,
                ids,
                icons,
                key,
                displays,
                grid,
                auto,
                snap,
                list: h,
                left_edge: origin.x - bounds.left
                    + monitors
                        .iter()
                        .map(|m| m.monitorInfo.rcMonitor.left)
                        .min()
                        .unwrap_or(0),
            })
        }
    }

    pub fn name(&self, id: &str) -> Option<String> {
        let item = self.ids.get(id)?;
        unsafe {
            let name = SHGetNameFromIDList(item.0, SIGDN_NORMALDISPLAY).ok()?;
            let _guard = Owned(name.0);
            name.to_string().ok()
        }
    }

    // These are view coordinates only. Nothing here changes the file or its attributes.
    // Never dispatch selection to a folder window, the desktop's rename box,
    // a search field or any other window that owns keyboard focus.
    pub fn focused(list: HWND) -> bool {
        if list.is_null() {
            return false;
        }
        unsafe {
            let mut info: GUITHREADINFO = zeroed();
            info.cbSize = size_of::<GUITHREADINFO>() as u32;
            GetGUIThreadInfo(0, &mut info) != 0 && info.hwndFocus == list && info.flags == 0
        }
    }

    pub fn selection(&self, hidden: &Icons, all: bool) -> Result<(), Text> {
        unsafe {
            let view: IFolderView2 = self.view.cast().map_err(|_| Text::DesktopError)?;
            let mut selected = vec![];
            for (id, pidl) in &self.ids {
                if all {
                    if !hidden.contains_key(id) {
                        selected.push(pidl.0.cast_const());
                    }
                } else if hidden.contains_key(id)
                    && view
                        .GetSelectionState(pidl.0)
                        .map_err(|_| Text::DesktopError)?
                        & SVSI_SELECT.0 as u32
                        != 0
                {
                    selected.push(pidl.0.cast_const());
                }
            }
            if selected.is_empty() {
                if all {
                    self.view
                        .SelectItem(-1, SVSI_DESELECTOTHERS.0 as u32)
                        .map_err(|_| Text::DesktopError)?;
                }
                return Ok(());
            }
            let flags = if all {
                SVSI_SELECT.0 | SVSI_DESELECTOTHERS.0
            } else {
                SVSI_DESELECT.0
            };
            self.view
                .SelectAndPositionItems(
                    selected.len() as u32,
                    selected.as_ptr(),
                    None,
                    flags as u32,
                )
                .map_err(|_| Text::DesktopError)
        }
    }
    pub fn park(&self, hidden: &Icons, moves: &mut Icons) {
        for (i, id) in hidden.keys().enumerate() {
            if let Some(&pos) = self.icons.get(id) {
                let target = (
                    self.left_edge - 2048 - (i % 32) as i32 * 320,
                    (i / 32) as i32 * 320,
                );
                if target != pos {
                    moves.insert(id.clone(), target);
                }
            }
        }
    }
    pub fn set_snap(&self, enabled: bool) -> Result<(), Text> {
        let v: IFolderView2 = self.view.cast().map_err(|_| Text::SnapError)?;
        let bit = FWF_SNAPTOGRID.0 as u32;
        unsafe {
            v.SetCurrentFolderFlags(bit, if enabled { bit } else { 0 })
                .map_err(|_| Text::SnapError)?;
            if (v.GetCurrentFolderFlags().map_err(|_| Text::SnapError)? & bit != 0) != enabled {
                return Err(Text::SnapError);
            }
        }
        Ok(())
    }
    pub fn set_size(&self, size: i32) -> Result<(), Text> {
        let v: IFolderView2 = self.view.cast().map_err(|_| Text::SnapError)?;
        unsafe {
            v.SetViewModeAndIconSize(FVM_ICON, size)
                .map_err(|_| Text::SnapError)
        }
    }
    pub fn apply(&self, moves: &Icons) -> Result<(), Text> {
        if self.auto {
            return Err(Text::AutoArrange);
        }
        if moves.is_empty() {
            return Ok(());
        }
        if dragging() {
            return Err(Text::Busy);
        }
        let mut ids = Vec::new();
        let mut positions = Vec::new();
        for (id, &(x, y)) in moves {
            ids.push(self.ids.get(id).ok_or(Text::DesktopError)?.0.cast_const());
            positions.push(Point { x, y });
        }
        unsafe {
            self.view
                .SelectAndPositionItems(
                    ids.len() as u32,
                    ids.as_ptr(),
                    Some(positions.as_ptr()),
                    SVSI_POSITIONITEM.0 as u32,
                )
                .map_err(|_| Text::MoveError)
        }
    }
}
#[test]
#[ignore = "Creates one disposable desktop item and checks Explorer alignment"]
fn live_grid_probe() {
    use crate::grid::GridSpec;
    use std::{path::PathBuf, thread::sleep, time::Duration};
    let folder = PathBuf::from(
        std::env::var_os("GUARDIAN_TEST_DESKTOP").expect("Provide a test desktop directory"),
    );
    let path = folder.join(format!("DesktopGuardian-check-{}.txt", std::process::id()));
    let id = path.to_string_lossy().to_lowercase();
    unsafe {
        windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
    }
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
    }
    for _ in 0..50 {
        if !dragging() {
            break;
        }
        sleep(Duration::from_millis(100));
    }
    let initial = Desktop::read().unwrap();
    assert!(!initial.auto && !dragging());
    std::fs::File::create_new(&path).unwrap();
    let move_test_item = |desktop: &Desktop, moves: &Icons| -> Result<(), Text> {
        // Respect manual mouse activity during this opt-in integration test.
        for _ in 0..50 {
            match desktop.apply(moves) {
                Err(Text::Busy) => sleep(Duration::from_millis(100)),
                other => return other,
            }
        }
        Err(Text::Busy)
    };
    let test = (|| -> Result<(), Text> {
        for _ in 0..30 {
            sleep(Duration::from_millis(100));
            let desktop = Desktop::read()?;
            if !desktop.icons.contains_key(&id) {
                continue;
            }
            let spec = GridSpec::from_desktop(initial.grid, &initial.icons, initial.grid.size);
            let saved = spec.plan(
                initial.grid,
                &initial.icons,
                &Icons::new(),
                crate::grid::Mode::Capture,
                false,
            )?;
            let placed = spec.plan(
                desktop.grid,
                &desktop.icons,
                &saved.cells,
                crate::grid::Mode::Restore,
                true,
            )?;
            if placed.moves.keys().any(|key| key != &id) {
                return Err(Text::MoveError);
            }
            move_test_item(&desktop, &placed.moves)?;
            sleep(Duration::from_millis(200));
            let desktop = Desktop::read()?;
            if desktop.icons.get(&id) != Some(&spec.pixel(desktop.grid, placed.cells[&id])) {
                return Err(Text::MoveError);
            }
            println!(
                "The new test icon was placed in free cell {:?} without moving its neighbors.",
                placed.cells[&id]
            );
            use crate::{
                engine::{Action, Engine},
                model::Store,
            };
            let mut store = Store::default();
            store.capture_cells(spec, placed.cells.clone());
            let folder =
                std::env::temp_dir().join(format!("guardian-visibility-{}", std::process::id()));
            std::fs::create_dir(&folder).map_err(|_| Text::WriteError)?;
            let mut engine = Engine::new(folder.clone(), store, false);
            sleep(Duration::from_millis(850));
            engine.poll();
            let mut run = |action: Action| -> Result<(), Text> {
                for _ in 0..50 {
                    if !dragging() {
                        break;
                    }
                    sleep(Duration::from_millis(100));
                }
                engine.manual(action)
            };
            run(Action::Toggle(&id))?;
            sleep(Duration::from_millis(2200));
            let check = Desktop::read()?;
            println!(
                "Hidden position after settling {:?}, alignment={}, other moves={}",
                check.icons.get(&id),
                check.snap,
                initial
                    .icons
                    .iter()
                    .filter(|(k, pos)| check.icons.get(*k) != Some(*pos))
                    .count()
            );
            if initial
                .icons
                .iter()
                .any(|(k, pos)| check.icons.get(k) != Some(pos))
                || !path.is_file()
                || !check
                    .icons
                    .get(&id)
                    .is_some_and(|p| p.0 < check.left_edge - 1024)
            {
                return Err(Text::MoveError);
            }
            println!("The test item stayed in its folder and left the visible desktop.");
            let view: IFolderView2 = check.view.cast().map_err(|_| Text::DesktopError)?;
            let pidl = check.ids[&id].0.cast_const();
            let selected = || unsafe {
                view.GetSelectionState(pidl)
                    .map(|s| s & SVSI_SELECT.0 as u32 != 0)
                    .map_err(|_| Text::DesktopError)
            };
            // Exercise the same selector as Ctrl+A with only the test item eligible.
            // If Explorer already has a selection, leave it intact.
            let existing =
                unsafe { view.ItemCount(SVGIO_SELECTION) }.map_err(|_| Text::DesktopError)?;
            if existing == 0 && !dragging() {
                let mut excluded = check.icons.clone();
                excluded.remove(&id);
                check.selection(&excluded, true)?;
                if unsafe { view.ItemCount(SVGIO_SELECTION) }.map_err(|_| Text::DesktopError)? != 1
                {
                    return Err(Text::MoveError);
                }
                println!(
                    "Select-visible included the test item and excluded all {} other items.",
                    excluded.len()
                );
            } else {
                unsafe {
                    check
                        .view
                        .SelectAndPositionItems(1, &pidl, None, SVSI_SELECT.0 as u32)
                        .map_err(|_| Text::DesktopError)?;
                }
            }
            let was = selected()?;
            check.selection(&Icons::from([(id.clone(), (0, 0))]), false)?;
            println!(
                "Disposable selected {was}, remains selected {}",
                selected()?
            );
            if !was || selected()? {
                return Err(Text::MoveError);
            }
            println!("Selection protection removed the hidden item.");
            run(Action::Undo)?;
            sleep(Duration::from_millis(650));
            let returned = Desktop::read()?;
            if returned.icons.get(&id) != desktop.icons.get(&id) || returned.snap != initial.snap {
                println!(
                    "Undo position {:?} expected {:?}, snap={}",
                    returned.icons.get(&id),
                    desktop.icons.get(&id),
                    returned.snap
                );
                return Err(Text::MoveError);
            }
            println!("Undo restored the exact position and the original alignment.");
            run(Action::Redo)?;
            sleep(Duration::from_millis(300));
            if Desktop::read()?.icons.get(&id) != check.icons.get(&id) {
                return Err(Text::MoveError);
            }
            println!("Redo hid the test icon again.");
            engine.minimal(true);
            engine.poll();
            engine.release(false);
            drop(engine);
            sleep(Duration::from_millis(1000));
            let closed = Desktop::read()?;
            if !path.is_file() || closed.icons.get(&id) != check.icons.get(&id) {
                return Err(Text::MoveError);
            }
            println!("Closing the application kept the test item parked and the file accessible.");
            let state = Store::load(&folder)?;
            let mut reopened = Engine::new(folder.clone(), state, false);
            reopened.release(true);
            sleep(Duration::from_millis(450));
            let restored = Desktop::read()?;
            if restored.icons.get(&id) != desktop.icons.get(&id) || restored.snap != initial.snap {
                return Err(Text::MoveError);
            }
            println!("Uninstall cleanup restored visibility and alignment.");
            if restored.snap {
                restored.set_snap(false)?;
            }
            for file in [
                "desktop-guardian.json",
                "desktop-guardian.json.bak",
                "state.redb",
            ] {
                let _ = std::fs::remove_file(folder.join(file));
            }
            let _ = std::fs::remove_dir(folder);
            sleep(Duration::from_millis(160));
            let view = Desktop::read()?;
            let g = view.grid;
            let mut s = GridSpec::from_desktop(g, &initial.icons, g.size);
            s.adjust(0, -1);
            let choices = (0..s.columns).flat_map(|x| (0..s.rows).map(move |y| (x, y)));
            let target = choices
                .map(|p| s.pixel(g, p))
                .find(|&(x, y)| {
                    x > g.width / 3
                        && x < g.width * 2 / 3
                        && y > g.height / 3
                        && y < g.height * 2 / 3
                        && initial.icons.values().all(|&(a, b)| {
                            a.abs_diff(x) > g.dx as u32 || b.abs_diff(y) > g.dy as u32
                        })
                })
                .ok_or(Text::NoSpace)?;
            move_test_item(&view, &Icons::from([(id.clone(), target)]))?;
            sleep(Duration::from_millis(350));
            let after = Desktop::read()?;
            println!(
                "Test item requested {target:?}, measured {:?}, snap={}",
                after.icons.get(&id),
                after.snap
            );
            return if after.icons.get(&id) == Some(&target) {
                Ok(())
            } else {
                Err(Text::MoveError)
            };
        }
        Err(Text::DesktopError)
    })();
    if let Err(e) = &test {
        println!("Integration check failed {e:?}");
    }
    std::fs::remove_file(&path).unwrap();
    sleep(Duration::from_millis(450));
    let now = Desktop::read().unwrap();
    if now.snap != initial.snap {
        now.set_snap(initial.snap).unwrap();
    }
    sleep(Duration::from_millis(300));
    // Explorer may keep a deleted item's PIDL until its next directory notification.
    for _ in 0..40 {
        if Desktop::read().is_ok_and(|d| !d.icons.contains_key(&id)) {
            break;
        }
        sleep(Duration::from_millis(100));
    }
    let end = Desktop::read().unwrap();
    let intact = initial
        .icons
        .iter()
        .filter(|(k, pos)| end.icons.get(*k) == Some(*pos))
        .count();
    println!(
        "{} of {} original positions unchanged, original snap restored={}",
        intact,
        initial.icons.len(),
        end.snap == initial.snap
    );
    assert_eq!(end.snap, initial.snap);
    assert_eq!(intact, initial.icons.len());
    assert!(!end.icons.contains_key(&id));
    test.unwrap();
}
