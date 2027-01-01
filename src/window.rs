mod dashboard;
mod finder;
use crate::web;
use crate::{
    engine::{Action, Engine, IconFilter},
    grid::{Axis, Edit, RELATIVE},
    i18n::{Language, Text},
    model::{Store, Theme},
    quick::{Panel, MINIMAL},
    settings::Preset,
    shell::*,
    view::*,
};
use std::{
    cell::RefCell,
    collections::VecDeque,
    mem::zeroed,
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::*},
        UI::{
            Controls::{DRAWITEMSTRUCT, EM_SETSEL},
            HiDpi::*,
            Input::KeyboardAndMouse::{
                GetCapture, GetFocus, GetKeyState, RegisterHotKey, ReleaseCapture, SetCapture,
                SetFocus, UnregisterHotKey, MOD_CONTROL, MOD_NOREPEAT, VK_CONTROL, VK_DOWN,
                VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_UP,
            },
            Shell::{NIM_ADD, NIM_DELETE, NIM_MODIFY},
            WindowsAndMessaging::*,
        },
    },
};

const CLASS: *const u16 = w!("DesktopGuardianWindow");
const REFLOW: u32 = 180;
const DRAG_ABORT: u32 = 181;
const CELLS: u32 = (WIDTH * HEIGHT) as u32;
const STYLE: u32 = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN;
const TRAY_MENU: u32 = 37;
const DISPLAY_CHANGED: u32 = 36;
const TICK: u32 = 30;
const TRAY_RETRY: usize = 2;
const UNINSTALL: u32 = 35;
const SELECT_VISIBLE: i32 = 72;
const RELOAD: u32 = 31;
const HIDE: u32 = 32;
const RECREATE_TRAY: u32 = 33;
thread_local! {
    static TASKBAR_CREATED: u32 = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    static DEFERRED: RefCell<VecDeque<WPARAM>> = const { RefCell::new(VecDeque::new()) };
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if matches!(msg, WM_COMMAND | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX) {
        if let Some(result) = finder::notify(hwnd, msg, wp, lp, view_dark()) {
            return result;
        }
    }
    let send = |id: u32| {
        PostMessageW(hwnd, ACTION, id as usize, 0);
    };
    match msg {
        WM_PAINT => paint(hwnd),
        WM_CTLCOLOREDIT if lp != 0 && matches!(GetDlgCtrlID(lp as HWND) as u32, SEARCH | EDIT) => {
            return edit_brush(wp as _)
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE if web::fallback_active() => {
            if msg != WM_LBUTTONDOWN && GetCapture() != hwnd {
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            let viewport =
                crate::viewport::Viewport::read(hwnd, window_scale(hwnd, GetDpiForWindow(hwnd)));
            let pos = viewport.point(lp).filter(|&(x, y)| x < WIDTH && y < HEIGHT);
            if msg == WM_LBUTTONDOWN {
                if let Some((x, y)) = pos {
                    if IsWindowVisible(GetDlgItem(hwnd, APPLY as i32)) != 0
                        || IsWindowVisible(GetDlgItem(hwnd, PLAN_APPLY as i32)) != 0
                    {
                        SetCapture(hwnd);
                    }
                    send(PICK + (y * WIDTH + x) as u32);
                }
            } else if msg == WM_LBUTTONUP {
                if let Some((x, y)) = pos {
                    send(PICK + 2 * CELLS + (y * WIDTH + x) as u32);
                } else {
                    send(DRAG_ABORT);
                }
                ReleaseCapture();
            } else if let Some((x, y)) = pos {
                SetCursor(LoadCursorW(null_mut(), IDC_SIZEALL));
                send(PICK + CELLS + (y * WIDTH + x) as u32);
            }
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => send(DRAG_ABORT),
        WM_ERASEBKGND => return 1,
        WM_DRAWITEM if lp != 0 => {
            draw_button(&*(lp as *const DRAWITEMSTRUCT));
            return 1;
        }
        WM_COMMAND if lp != 0 && wp as u16 as u32 == SEARCH && wp >> 16 == EN_CHANGE as usize => {
            send(SEARCH)
        }
        WM_COMMAND if lp != 0 && wp >> 16 == 0 && wp as u32 != EDIT => send(wp as u32),
        TRAY => match lp as u32 {
            WM_LBUTTONUP => send(OPEN),
            WM_RBUTTONUP | WM_CONTEXTMENU => send(TRAY_MENU),
            _ => (),
        },
        WM_TIMER if wp == web::TIMEOUT => web::expire(hwnd),
        WM_TIMER if wp == TRAY_RETRY => send(RECREATE_TRAY),
        WM_TIMER => send(TICK),
        WM_DISPLAYCHANGE => send(DISPLAY_CHANGED),
        WM_SETTINGCHANGE | WM_THEMECHANGED => send(RELOAD),
        ACTION if wp as u32 == TRAY_MENU => {
            EndMenu();
        }
        WM_CLOSE => {
            EndMenu();
            send(HIDE);
        }
        // Native menus and dialogs run their own message loops. If they
        // dispatch a command, replay it once the engine can be borrowed again.
        ACTION
            if matches!(
                wp as u32,
                OPEN | QUICK | UPDATE | RESTORE | MINIMAL | HIDE | QUIT | UNINSTALL | RECREATE_TRAY
            ) =>
        {
            DEFERRED.with_borrow_mut(|pending| pending.push_back(wp));
            EndMenu();
        }
        WM_GETMINMAXINFO => {
            let m = &mut *(lp as *mut MINMAXINFO);
            let scale = window_scale(hwnd, GetDpiForWindow(hwnd)).min(108);
            let (w, h) = size((scale * 4 / 5).max(64));
            m.ptMinTrackSize = POINT { x: w, y: h };
            return 0;
        }
        WM_SIZE if wp == SIZE_MINIMIZED as usize => send(HIDE),
        WM_SIZE if web::active() => web::resize(hwnd),
        WM_SIZE => send(REFLOW),
        _ if msg != 0 && TASKBAR_CREATED.with(|&m| m == msg) => send(RECREATE_TRAY),
        WM_DPICHANGED => {
            let rect = &*(lp as *const RECT);
            let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
            SetWindowPos(
                hwnd,
                null_mut(),
                rect.left,
                rect.top,
                w,
                h,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            send(RELOAD);
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

unsafe fn size(dpi: i32) -> (i32, i32) {
    let mut r = RECT {
        left: 0,
        top: 0,
        right: px(WIDTH + crate::viewport::NAV, dpi),
        bottom: px(HEIGHT + crate::viewport::TOP, dpi),
    };
    AdjustWindowRectExForDpi(&mut r, STYLE, 0, 0, dpi as u32);
    (r.right - r.left, r.bottom - r.top)
}
unsafe fn work(hwnd: HWND) -> RECT {
    let h = MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY);
    let mut info: MONITORINFO = zeroed();
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(h, &mut info);
    info.rcWork
}
unsafe fn window_scale(hwnd: HWND, dpi: u32) -> i32 {
    let area = work(hwnd);
    let max_x = (area.right - area.left - 24) * 96 / (WIDTH + crate::viewport::NAV);
    let max_y = (area.bottom - area.top - 96) * 96 / (HEIGHT + crate::viewport::TOP);
    (dpi as i32).min(max_x).min(max_y).max(72)
}
unsafe fn open(hwnd: HWND) {
    if IsIconic(hwnd) != 0 {
        ShowWindow(hwnd, SW_RESTORE);
    } else if IsWindowVisible(hwnd) == 0 {
        ShowWindow(hwnd, SW_SHOW);
    }
    if IsWindowVisible(hwnd) == 0 {
        ShowWindow(hwnd, SW_SHOWNORMAL);
    }
    SetForegroundWindow(hwnd);
}
unsafe fn error(hwnd: HWND, lang: Language, err: Text) {
    MessageBoxW(
        hwnd,
        wide(lang.get(err)).as_ptr(),
        wide(lang.get(Text::Title)).as_ptr(),
        MB_OK | MB_ICONWARNING,
    );
}

struct Window {
    hwnd: HWND,
    app: Engine,
    page: Page,
    tip: String,
}
impl Window {
    unsafe fn refresh(&mut self, reload: bool) {
        if reload {
            window_icons(self.hwnd, GetDpiForWindow(self.hwnd));
        }
        let e = &self.app;
        let l = e.store.language;
        let tip = format!("{} · {}", l.get(Text::Title), l.get(e.status()));
        if !e.preview && (reload || tip != self.tip) {
            if tray(
                self.hwnd,
                if self.tip.is_empty() {
                    NIM_ADD
                } else {
                    NIM_MODIFY
                },
                &tip,
            ) {
                KillTimer(self.hwnd, TRAY_RETRY);
                self.tip = tip;
            } else {
                SetTimer(self.hwnd, TRAY_RETRY, 2000, None);
                self.tip.clear();
            }
        }
        if IsWindowVisible(self.hwnd) == 0 && !e.preview {
            return;
        }
        if dashboard::show(self.hwnd, e, self.page) {
            return;
        }
        refresh(
            self.hwnd,
            e,
            self.page,
            window_scale(self.hwnd, GetDpiForWindow(self.hwnd)),
        );
    }

    unsafe fn menu(&self, id: u32) -> u32 {
        let menu = Menu::new();
        let e = &self.app;
        let s = &e.store;
        let t = |k| s.language.get(k);
        if id == PLAN_RATIO {
            if let Some(t) = e.template() {
                for (i, &(x, y)) in crate::templates::RATIOS.iter().enumerate() {
                    let (a, b) = if t.portrait { (y, x) } else { (x, y) };
                    menu.item(RATIO_BASE + i as u32, &format!("{a} : {b}"), i == t.ratio);
                }
            }
        } else if id == DISPLAY_PICK {
            for i in 0..e.displays.len() {
                menu.item(DISPLAY_BASE + i as u32, &e.display_name(i), i == e.panel);
            }
        } else if id == THEME {
            for (i, theme) in Theme::ALL.into_iter().enumerate() {
                menu.item(THEME_BASE + i as u32, t(theme.label()), s.theme == theme);
            }
        } else if id == HISTORY {
            let mut found = false;
            if let Some(active) = s.active() {
                for (i, (key, layout)) in s.history.iter().enumerate() {
                    if key == RELATIVE && layout.name == active.name {
                        menu.item(
                            HISTORY_BASE + i as u32,
                            &format!(
                                "{}   ·   {}",
                                layout.stamp,
                                s.language.icons(layout.icons.len())
                            ),
                            false,
                        );
                        found = true;
                    }
                }
            }
            if !found {
                menu.item(0, t(Text::NoHistory), false);
            }
        } else {
            if let Some(group) = s.screens.get(RELATIVE) {
                for (i, layout) in group.items.iter().enumerate() {
                    menu.item(
                        PROFILE_BASE + i as u32,
                        layout.title(s.language),
                        i == group.active,
                    );
                }
            }
            menu.item(NEW, t(Text::NewProfile), false);
        }
        menu.show(self.hwnd, GetDlgItem(self.hwnd, id as i32))
    }

    fn tray_menu(&mut self) -> u32 {
        let e = &mut self.app;
        if !e.preview {
            e.startup = startup();
        }
        let t = |key| e.store.language.get(key);
        let menu = Menu::new();
        menu.item(OPEN, t(Text::Open), false);
        menu.line();
        menu.item(UPDATE, t(Text::Update), false);
        menu.item(RESTORE, t(Text::Restore), false);
        if e.has_hidden() || e.guard_only {
            menu.item(
                MINIMAL,
                t(if e.guard_only {
                    Text::ResumeApp
                } else {
                    Text::OnlyGuard
                }),
                false,
            );
        }
        menu.line();
        menu.item(STARTUP, t(Text::Startup), e.startup);
        menu.item(CONFIG, t(Text::Settings), false);
        menu.line();
        menu.item(
            QUIT,
            t(if e.has_hidden() {
                Text::ExitAll
            } else {
                Text::Exit
            }),
            false,
        );
        menu.show(self.hwnd, null_mut())
    }
    fn create_named(&mut self, name: String) -> Result<(), Text> {
        let e = &mut self.app;
        if self.page == Page::NewTemplate {
            e.create_template(&name)?;
            self.page = Page::Templates;
        } else if self.page == Page::SavePreset {
            e.add_preset(
                Preset {
                    name,
                    settings: e.store.settings(e.startup),
                },
                false,
            )?;
            self.page = Page::Presets;
        } else {
            e.manual(Action::Create(&name))?;
            self.page = Page::Home;
        }
        Ok(())
    }
    unsafe fn command(&mut self, id: u32) -> Result<(), Text> {
        let e = &mut self.app;
        if id < PICK && id != DRAG_ABORT {
            e.drag = None;
            e.template_move = None;
        }
        let id = match id {
            EDIT_MONITOR | EDIT_SECOND => {
                let index = preview_slots(e).nth((id - EDIT_MONITOR) as usize);
                if let Some(index) = index {
                    e.panel = index;
                    e.preview_other = false;
                    e.sample = 0;
                    e.palette = e.store.palette(index);
                }
                GRID
            }
            GO_WAVES | WALL_CARD => WAVES,
            LAYOUTS_CARD => PLANS,
            GO_PRESETS => PRESETS,
            ZONE_CARD | GO_ZONE => ZONE,
            _ => id,
        };
        match id {
            GUIDE => {
                let cs = e.store.language == Language::Cs;
                let info = if cs {
                    "Kliknutím na Upravit otevřete mřížku monitoru.\nProfily rozložení lze připravit i bez připojeného monitoru.\n\nCtrl+K   Hledat funkce a profily\nCtrl+F   Najít ikonu\nCtrl+Z / Ctrl+Y   Zpět a znovu"
                } else {
                    "Choose Edit grid on a display to change its grid.\nYou can prepare a layout profile even without its display.\n\nCtrl+K   Find tools and profiles\nCtrl+F   Find an icon\nCtrl+Z / Ctrl+Y   Undo and redo"
                };
                MessageBoxW(
                    self.hwnd,
                    wide(info).as_ptr(),
                    wide(e.store.language.get(Text::Title)).as_ptr(),
                    MB_OK | MB_ICONINFORMATION,
                );
            }
            DISPLAY_CHANGED => self.app.display_changed(),
            OPEN => open(self.hwnd),
            HOME => self.page = Page::Home,
            PLANS => {
                self.page = Page::Templates;
                open(self.hwnd);
            }
            PLAN_NEW => self.page = Page::NewTemplate,
            PLAN_PREV | PLAN_NEXT => {
                let n = e.store.templates.len();
                if n > 0 {
                    e.template_index = if id == PLAN_NEXT {
                        (e.template_index + 1) % n
                    } else {
                        (e.template_index + n - 1) % n
                    };
                    e.template_cell = (0, 0);
                }
            }
            PLAN_DELETE if e.template().is_some() => {
                let l = e.store.language;
                if MessageBoxW(
                    self.hwnd,
                    wide(l.get(Text::PlanDelete)).as_ptr(),
                    wide(l.get(Text::Title)).as_ptr(),
                    MB_ICONQUESTION | MB_YESNO | MB_DEFBUTTON2,
                ) == IDYES
                {
                    let i = e.template_index;
                    e.change(|s| {
                        s.templates.remove(i);
                    })?;
                    e.template_index = i.min(e.store.templates.len().saturating_sub(1));
                    e.template_cell = (0, 0);
                }
            }
            PLAN_WIDE | PLAN_TALL if self.page == Page::Grid => e.choose_side(id == PLAN_TALL)?,
            PLAN_WIDE | PLAN_TALL
                if matches!(self.page, Page::Waves | Page::Colors | Page::Area) =>
            {
                let index = if self.page == Page::Area { 0 } else { e.panel };
                let other = e.portrait(index) != (id == PLAN_TALL);
                if other != e.preview_other {
                    e.preview_other = other;
                    if self.page == Page::Area {
                        e.begin_region();
                    }
                }
            }
            PLAN_WIDE | PLAN_TALL => e.edit_template(|t, _| {
                t.rotate(id == PLAN_TALL);
                Ok((0, 0))
            })?,
            i if (RATIO_BASE..RATIO_BASE + crate::templates::RATIOS.len() as u32).contains(&i) => e
                .edit_template(|t, cell| {
                    t.ratio = (i - RATIO_BASE) as usize;
                    Ok(cell)
                })?,
            PLAN_APPLY => {
                e.apply_template()?;
                self.page = Page::Home;
            }
            UNDO | REDO if matches!(self.page, Page::Templates | Page::NewTemplate) => {}

            CANCEL => {
                self.page = match self.page {
                    Page::Presets | Page::Waves => Page::Settings,
                    Page::SavePreset => Page::Presets,
                    Page::NewTemplate => Page::Templates,
                    Page::Colors => Page::Waves,
                    _ => Page::Home,
                }
            }
            CONFIG => {
                if !e.preview {
                    e.startup = startup();
                }
                self.page = Page::Settings;
                open(self.hwnd);
            }
            NEW => {
                self.page = Page::Create;
                open(self.hwnd);
            }
            CREATE => {
                let mut buf = [0u16; 50];
                let len = GetDlgItemTextW(self.hwnd, EDIT as i32, buf.as_mut_ptr(), 50);
                let name = String::from_utf16_lossy(&buf[..len as usize]);
                self.create_named(name)?;
            }
            ZOOM_GRID if self.page == Page::Grid => e.grid_expanded = !e.grid_expanded,
            GRID => {
                if self.page != Page::Grid {
                    e.begin_draft();
                }
                self.page = Page::Grid;
                open(self.hwnd);
            }
            SEARCH if self.page == Page::Icons => {
                let mut buf = [0u16; 129];
                let len =
                    GetDlgItemTextW(self.hwnd, SEARCH as i32, buf.as_mut_ptr(), buf.len() as i32);
                e.query = String::from_utf16_lossy(&buf[..len as usize]);
                e.icon_page = 0;
            }
            CLEAR_QUERY if self.page == Page::Icons => {
                let search = GetDlgItem(self.hwnd, SEARCH as i32);
                SetWindowTextW(search, w!(""));
                SetFocus(search);
                e.query.clear();
                e.icon_page = 0;
            }
            ICONS => {
                if self.page != Page::Icons {
                    e.query.clear();
                }
                self.page = Page::Icons;
                e.icon_page = 0;
                e.filter = IconFilter::All;
                open(self.hwnd);
            }
            ALL | PENDING | MOVED | HIDDEN => {
                if self.page != Page::Icons {
                    e.query.clear();
                    self.page = Page::Icons;
                }
                e.filter = match id {
                    PENDING => IconFilter::Pending,
                    MOVED => IconFilter::Moved,
                    HIDDEN => IconFilter::Hidden,
                    _ => IconFilter::All,
                };
                e.icon_page = 0;
            }
            NEXT_PAGE | PREV_PAGE => {
                let max = e.icon_ids().len().saturating_sub(1) / PER_PAGE;
                e.icon_page = if id == NEXT_PAGE {
                    (e.icon_page + 1).min(max)
                } else {
                    e.icon_page.min(max).saturating_sub(1)
                };
            }
            FIRST_ICON..=LAST_ICON | SORT_FIRST..=SORT_LAST | BACK_FIRST..=BACK_LAST
                if self.page == Page::Icons =>
            {
                let ids = e.icon_ids();
                let page = e.icon_page.min(ids.len().saturating_sub(1) / PER_PAGE);
                let first = match id {
                    FIRST_ICON..=LAST_ICON => FIRST_ICON,
                    SORT_FIRST..=SORT_LAST => SORT_FIRST,
                    _ => BACK_FIRST,
                };
                let name = ids
                    .get(page * PER_PAGE + (id - first) as usize)
                    .ok_or(Text::Missing)?
                    .to_string();
                e.manual(match first {
                    FIRST_ICON => Action::Toggle(&name),
                    SORT_FIRST => Action::Sorted(Some(&name)),
                    _ => Action::PutBack(Some(&name)),
                })?;
                e.icon_page = page.min(e.icon_ids().len().saturating_sub(1) / PER_PAGE);
            }
            BACK_ALL
                if self.page == Page::Icons
                    && e.query.is_empty()
                    && e.filter == IconFilter::Moved =>
            {
                e.manual(Action::PutBack(None))?;
                e.icon_page = 0;
            }
            UNDO | REDO => {
                if self.page == Page::Grid && (e.editing_other || e.draft_history_available()) {
                    e.draft_history(id == UNDO)?;
                } else {
                    e.manual(if id == UNDO {
                        Action::Undo
                    } else {
                        Action::Redo
                    })?;
                    if self.page == Page::Grid {
                        e.begin_draft();
                    } else if self.page == Page::Area {
                        e.begin_region();
                    } else if self.page == Page::Colors {
                        e.palette = e.store.palette(e.panel);
                    }
                }
            }
            STEP_FIRST..=STEP_LAST | LEFT_OF | ABOVE
                if matches!(self.page, Page::Grid | Page::Templates) =>
            {
                let op = match id {
                    44 => Some((Axis::Column, Edit::Remove)),
                    45 => Some((Axis::Column, Edit::After)),
                    46 => Some((Axis::Row, Edit::Remove)),
                    47 => Some((Axis::Row, Edit::After)),
                    LEFT_OF => Some((Axis::Column, Edit::Before)),
                    ABOVE => Some((Axis::Row, Edit::Before)),
                    _ => None,
                };
                let delta = if id == 48 { -1 } else { 1 };
                if self.page == Page::Templates {
                    e.step_template(op, delta)?;
                } else {
                    e.draft_step(op, delta)?;
                }
            }
            APPLY => {
                e.save_drafts()?;
                self.page = Page::Home;
            }
            DRAG_ABORT => {
                e.drag = None;
            }
            i if i >= PICK => {
                let code = (i - PICK) / CELLS;
                let local = (i - PICK) % CELLS;
                let (u, w) = ((local as i32) % WIDTH, (local as i32) / WIDTH);
                if self.page == Page::Home && code == 0 {
                    let selected = previews(e).into_iter().find(|(_, [x, y, a, b])| {
                        (*x..*x + *a).contains(&u) && (*y..*y + *b).contains(&w)
                    });
                    if let Some((index, area)) = selected {
                        let tall = u >= side_area(area, true)[0];
                        e.panel = index;
                        e.palette = e.store.palette(index);
                        e.begin_draft();
                        e.choose_side(tall)?;
                        self.page = Page::Grid;
                    }
                    return Ok(());
                }
                let v = crate::viewport::Viewport::read(
                    self.hwnd,
                    window_scale(self.hwnd, GetDpiForWindow(self.hwnd)),
                );
                if let Some(bounds) = editor_area(e, self.page, v) {
                    let spec = match self.page {
                        Page::Templates => e.template().ok_or(Text::NoProfile)?.spec,
                        Page::Area => e.region_spec,
                        _ => e.draft.spec(),
                    };
                    let at = cell_at(bounds, spec, (v.x(u), v.y(w)));
                    let Some(dest) = at else {
                        if code != 1 {
                            e.drag = None;
                            e.template_move = None;
                        }
                        return Ok(());
                    };
                    if self.page == Page::Area {
                        if code == 0 {
                            e.pick_region(dest);
                        }
                        return Ok(());
                    }
                    let template = self.page == Page::Templates;
                    let select = |e: &mut Engine| {
                        if template {
                            e.template_cell = dest
                        } else {
                            e.draft.selected = dest
                        }
                    };
                    match code {
                        0 => {
                            // The old two-click template interaction remains available.
                            if template {
                                if let Some(id) = e.template_move.take() {
                                    e.move_template_icon(&id, dest)?;
                                    e.drag = None;
                                    return Ok(());
                                }
                            }
                            let cells = if template {
                                &e.template().ok_or(Text::NoProfile)?.cells
                            } else {
                                &e.draft.layout.icons
                            };
                            let id = cells
                                .iter()
                                .find_map(|(id, &p)| (p == dest).then(|| id.clone()));
                            if template {
                                e.template_move = id.clone();
                            }
                            e.drag = id.map(|id| (id, dest));
                            select(e);
                        }
                        1 => {
                            if e.drag.is_some() {
                                select(e);
                            }
                        }
                        2 => {
                            if let Some((id, from)) = e.drag.take() {
                                if from != dest {
                                    if template {
                                        e.template_move = None;
                                        e.move_template_icon(&id, dest)?;
                                    } else {
                                        e.move_icon(&id, dest)?;
                                    }
                                }
                            }
                        }
                        _ => (),
                    }
                }
            }
            IMPORT | EXPORT => {
                if let Some(path) =
                    choose_file(self.hwnd, e.store.language, id == EXPORT, FileKind::Layout)?
                {
                    if id == EXPORT {
                        crate::model::export_layout(
                            &path,
                            e.store.active().ok_or(Text::NoProfile)?,
                        )?;
                        e.say(Text::ExportOk);
                    } else {
                        e.manual(Action::Import(crate::model::import_layout(&path)?))?;
                        self.page = Page::Home;
                    }
                }
            }
            UPDATE => e.manual(Action::Capture)?,
            RESTORE => e.manual(Action::Restore)?,
            CS | EN => e.language(if id == CS { Language::Cs } else { Language::En })?,
            STARTUP => e.toggle_startup()?,
            ZONE => {
                e.preview_other = false;
                e.begin_region();
                self.page = Page::Area;
                open(self.hwnd);
            }
            PRESETS => {
                self.page = Page::Presets;
                e.preset = None;
            }
            PICK_PRESET => {
                let menu = Menu::new();
                menu.item(
                    1,
                    e.store.language.get(Text::CurrentSettings),
                    e.preset.is_none(),
                );
                menu.line();
                for (i, p) in e.store.presets.iter().enumerate() {
                    menu.item(i as u32 + 2, &p.name, e.preset == Some(i));
                }
                let pick = menu.show(self.hwnd, GetDlgItem(self.hwnd, id as i32));
                if pick > 0 {
                    e.preset = pick.checked_sub(2).map(|i| i as usize);
                }
            }
            NEW_PRESET => self.page = Page::SavePreset,
            REPLACE_PRESET | DELETE_PRESET => {
                let remove = id == DELETE_PRESET;
                if confirm(
                    self.hwnd,
                    e.store.language,
                    if remove {
                        Text::ConfirmRemove
                    } else {
                        Text::ConfirmReplace
                    },
                ) {
                    e.edit_preset(remove)?;
                }
            }
            APPLY_PRESET => e.manual(Action::Settings(e.selected_settings()))?,
            IMPORT_PRESET | EXPORT_PRESET => {
                let save = id == EXPORT_PRESET;
                let lang = e.store.language;
                if save
                    && e.selected_settings().has_photo()
                    && !confirm(self.hwnd, lang, Text::ShareImage)
                {
                    return Ok(());
                }
                if let Some(path) = choose_file(self.hwnd, lang, save, FileKind::Settings)? {
                    if save {
                        let profile = e
                            .preset
                            .and_then(|i| e.store.presets.get(i))
                            .cloned()
                            .unwrap_or_else(|| Preset {
                                name: lang.get(Text::MySettings).into(),
                                settings: e.store.settings(e.startup),
                            });
                        profile.export(&path, &e.dir)?;
                        e.say(Text::ExportedSettings);
                    } else {
                        e.add_preset(Preset::import(&path, &e.dir)?, true)?;
                    }
                }
            }
            WAVES => {
                e.preview_other = false;
                e.sample = 0;
                self.page = Page::Waves;
                open(self.hwnd);
            }
            SAMPLE_FIRST..=SAMPLE_LAST => e.sample = SAMPLES[(id - SAMPLE_FIRST) as usize],
            COLORS => {
                self.page = Page::Colors;
                e.palette = e.store.palette(e.panel);
            }
            COLOR_FIRST..=COLOR_LAST => {
                let tint = &mut e.palette.colors[(id - COLOR_FIRST) as usize];
                if let Some(rgb) = choose_color(self.hwnd, tint.rgb) {
                    tint.rgb = rgb;
                }
            }
            SAT_FIRST..=SAT_LAST => {
                let offset = id - SAT_FIRST;
                let c = &mut e.palette.colors[(offset / 2) as usize];
                c.saturation = if offset % 2 == 0 {
                    c.saturation.saturating_sub(5)
                } else {
                    (c.saturation + 5).min(100)
                };
            }
            CHOOSE_IMAGE => {
                if let Some(path) =
                    choose_file(self.hwnd, e.store.language, false, FileKind::Image)?
                {
                    e.palette.photo = Some(crate::style::choose(&e.dir, &path)?);
                }
            }
            USE_WAVES => e.palette.photo = None,
            RESET_COLORS => e.palette.colors = crate::style::Palette::default().colors,
            APPLY_COLORS => {
                let mut s = e.store.settings(e.startup);
                s.set_palette(e.panel, e.palette);
                e.manual(Action::Settings(s))?;
                e.say(Text::PaletteOk);
                e.sample = 0;
                self.page = Page::Waves;
            }
            TOGGLE_WAVES if self.page == Page::Waves => e.toggle_waves()?,
            TOPRIGHT | CENTER | NEAR if self.page == Page::Area => {
                use crate::grid::Region;
                e.anchor = None;
                e.region = match id {
                    TOPRIGHT => Region::UpperRight,
                    CENTER => Region::Center,
                    _ => Region::Nearby,
                };
            }
            APPLY_ZONE if self.page == Page::Area => {
                e.save_region()?;
                self.page = Page::Home;
            }
            SORT_ALL if self.page == Page::Waves => e.manual(Action::Sorted(None))?,
            PROTECT => e.change(|s| s.protect = !s.protect)?,
            i if i >= HISTORY_BASE => e.manual(Action::Previous((i - HISTORY_BASE) as usize))?,
            i if i >= PROFILE_BASE => e.manual(Action::Switch((i - PROFILE_BASE) as usize))?,
            i if i >= DISPLAY_BASE => {
                let index = (i - DISPLAY_BASE) as usize;
                if index < e.displays.len() {
                    e.panel = index;
                    e.preview_other = false;
                    e.sample = 0;
                    e.palette = e.store.palette(index);
                    e.begin_draft();
                }
            }
            i if i >= THEME_BASE => {
                if let Some(&theme) = Theme::ALL.get((i - THEME_BASE) as usize) {
                    e.change(|s| s.theme = theme)?;
                }
            }
            _ => (),
        }
        Ok(())
    }

    unsafe fn events(&mut self) {
        let hwnd = self.hwnd;
        let mut m: MSG = zeroed();
        let mut finder = None;
        let mut interval = self.app.tick_ms();
        SetTimer(hwnd, 1, interval, None);
        let mut registered = false;
        let mut uninstall = false;
        let mut panel: Option<Panel> = None;
        loop {
            if let Some(command) = DEFERRED.with_borrow_mut(VecDeque::pop_front) {
                m.hwnd = hwnd;
                m.message = ACTION;
                m.wParam = command;
            } else if GetMessageW(&mut m, null_mut(), 0, 0) <= 0 {
                break;
            }
            if m.hwnd == hwnd && m.message == web::ACTION {
                match m.wParam as u32 {
                    web::FAILED if web::current(m.lParam as u64) => web::fail(hwnd),
                    web::INPUT => {
                        if let Some(action) = web::next() {
                            self.app.notice = None;
                            if self.app.guard_only {
                                self.app.minimal(false)
                            }
                            if let Err(err) = self.input(&action) {
                                self.app.say(err)
                            }
                        }
                    }
                    _ => {}
                }
                self.refresh(false);
                continue;
            }
            if web::active()
                && (m.hwnd != hwnd || matches!(m.message, WM_KEYDOWN | WM_CHAR | WM_KEYUP))
            {
                TranslateMessage(&m);
                DispatchMessageW(&m);
                continue;
            }
            if let Some(action) = finder::Finder::<u32>::route(&mut finder, &m) {
                if let Some(mut id) = action {
                    if id >= TEMPLATE_RESULT {
                        self.app.template_index = (id - TEMPLATE_RESULT) as usize;
                        self.app.template_cell = (0, 0);
                        id = PLANS;
                    }
                    PostMessageW(hwnd, ACTION, id as usize, 0);
                }
                continue;
            }
            if web::fallback_active()
                && (finder::shortcut(&m)
                    || (m.message == ACTION && m.hwnd == hwnd && m.wParam == FIND as usize))
            {
                finder = finder::Finder::open(
                    hwnd,
                    self.app.store.language == Language::Cs,
                    commands(&self.app),
                );
                continue;
            }
            if m.message == ACTION && matches!(m.wParam as u32, HIDE | REFLOW | QUIT) {
                finder = None;
            }
            if m.message == WM_HOTKEY && m.wParam == SELECT_VISIBLE as usize && m.hwnd == hwnd {
                if self.app.selection_focus() {
                    let _ = self.app.select_visible();
                }
                continue;
            }
            if m.message == ACTION && m.hwnd == hwnd {
                let mut id = m.wParam as u32;
                if id == TICK {
                    // Scope the shortcut to the actual desktop list. Folder windows,
                    // rename fields and other programs keep their own Ctrl+A.
                    let focus = self.app.selection_focus();
                    if focus && !registered {
                        registered =
                            RegisterHotKey(hwnd, SELECT_VISIBLE, MOD_CONTROL | MOD_NOREPEAT, 65)
                                != 0;
                    } else if !focus && registered {
                        UnregisterHotKey(hwnd, SELECT_VISIBLE);
                        registered = false;
                    }
                    self.app.guard_selection();
                    let next = self.app.tick_ms();
                    if next != interval {
                        interval = next;
                        SetTimer(hwnd, 1, interval, None);
                    }
                    if !self.app.poll_scheduled(
                        (interval >= 220 || self.app.has_hidden()) && IsWindowVisible(hwnd) == 0,
                    ) {
                        continue;
                    }
                }
                if id == TRAY_MENU {
                    if let Some(p) = &panel {
                        p.hide();
                    }
                    id = self.tray_menu();
                    if id == 0 {
                        continue;
                    }
                }
                if id == QUICK {
                    if panel.is_none() {
                        panel = Panel::new(hwnd, self.app.preview);
                    }
                    if !panel.as_ref().is_some_and(|p| p.show(&self.app)) {
                        panel = None;
                        open(hwnd);
                    }
                    continue;
                }
                if matches!(id, OPEN | HIDE | QUIT | UNINSTALL) {
                    if let Some(p) = &panel {
                        p.hide();
                    }
                }
                if matches!(id, THEME | PROFILE | HISTORY | DISPLAY_PICK | PLAN_RATIO) {
                    id = self.menu(id);
                    if id == 0 {
                        continue;
                    }
                }
                if id == RECREATE_TRAY {
                    self.tip.clear();
                }
                if id == UNINSTALL {
                    uninstall = true;
                    break;
                }
                if id == MINIMAL {
                    self.app.minimal(!self.app.guard_only);
                    ShowWindow(hwnd, SW_HIDE);
                    dashboard::release(hwnd);
                    release_grid_icons();
                    self.refresh(false);
                    continue;
                }
                if id == QUIT || (id == HIDE && self.app.preview) {
                    break;
                }
                if id == HIDE {
                    ShowWindow(hwnd, SW_HIDE);
                    dashboard::release(hwnd);
                    release_grid_icons();
                    continue;
                }
                if id == REFLOW && web::active() {
                    web::resize(hwnd);
                    continue;
                }
                if id == REFLOW {
                    if IsWindowVisible(hwnd) != 0 {
                        refresh(
                            hwnd,
                            &self.app,
                            self.page,
                            window_scale(hwnd, GetDpiForWindow(hwnd)),
                        );
                    }
                    continue;
                }
                if id == DRAG_ABORT {
                    if self.app.drag.take().is_some() {
                        self.app.template_move = None;
                        self.refresh(false);
                    }
                    continue;
                }
                if (PICK + CELLS..PICK + 2 * CELLS).contains(&id) {
                    if self.app.drag.is_none() {
                        continue;
                    }
                    let selected = (self.app.template_cell, self.app.draft.selected);
                    let _ = self.command(id);
                    if selected != (self.app.template_cell, self.app.draft.selected) {
                        refresh(
                            hwnd,
                            &self.app,
                            self.page,
                            window_scale(hwnd, GetDpiForWindow(hwnd)),
                        );
                    }
                    continue;
                }
                if id != TICK && id != RELOAD && id != RECREATE_TRAY {
                    if self.app.guard_only && id < PICK && id != STARTUP {
                        self.app.minimal(false);
                    }
                    self.app.notice = None;
                    if let Err(err) = self.command(id) {
                        self.app.say(err);
                        if IsWindowVisible(hwnd) == 0 {
                            error(hwnd, self.app.store.language, err);
                        }
                    }
                }
                self.refresh(id == RELOAD);
                continue;
            }
            if m.message == WM_KEYDOWN {
                let key = m.wParam as u16;
                let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
                let search = GetDlgItem(hwnd, SEARCH as i32);
                let searching =
                    self.page == Page::Icons && !search.is_null() && GetFocus() == search;
                if ctrl
                    && key == 70
                    && !matches!(
                        self.page,
                        Page::Create | Page::SavePreset | Page::NewTemplate
                    )
                {
                    if self.page != Page::Icons {
                        self.page = Page::Icons;
                        self.app.filter = IconFilter::All;
                        self.app.query.clear();
                        self.app.icon_page = 0;
                        self.app.notice = None;
                        self.refresh(false);
                    }
                    let field = GetDlgItem(hwnd, SEARCH as i32);
                    SetFocus(field);
                    SendMessageW(field, EM_SETSEL, 0, -1);
                    continue;
                }
                if ctrl && key == 65 && searching {
                    SendMessageW(search, EM_SETSEL, 0, -1);
                    continue;
                }
                if !matches!(
                    self.page,
                    Page::Create | Page::SavePreset | Page::NewTemplate
                ) && !searching
                    && ctrl
                    && matches!(key, 89 | 90)
                {
                    PostMessageW(
                        hwnd,
                        ACTION,
                        if key == 90 { UNDO } else { REDO } as usize,
                        0,
                    );
                    continue;
                }
                if self.page == Page::Grid && matches!(key, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) {
                    let s = self.app.draft.spec();
                    let (x, y) = self.app.draft.selected;
                    self.app.draft.selected = (
                        (x + i32::from(key == VK_RIGHT) - i32::from(key == VK_LEFT))
                            .clamp(0, s.columns - 1),
                        (y + i32::from(key == VK_DOWN) - i32::from(key == VK_UP))
                            .clamp(0, s.rows - 1),
                    );
                    self.refresh(false);
                    continue;
                }
                let id = match m.wParam as u16 {
                    VK_ESCAPE if self.page == Page::Icons && !self.app.query.is_empty() => {
                        CLEAR_QUERY
                    }
                    VK_RETURN if searching => continue,
                    VK_ESCAPE if self.page == Page::Grid && self.app.grid_expanded => ZOOM_GRID,
                    VK_ESCAPE
                        if matches!(
                            self.page,
                            Page::Create
                                | Page::SavePreset
                                | Page::Templates
                                | Page::NewTemplate
                                | Page::Grid
                                | Page::Area
                                | Page::Waves
                                | Page::Colors
                                | Page::Presets
                        ) =>
                    {
                        CANCEL
                    }
                    VK_ESCAPE => HIDE,
                    VK_RETURN
                        if GetFocus() == GetDlgItem(hwnd, EDIT as i32)
                            && matches!(
                                self.page,
                                Page::Create | Page::SavePreset | Page::NewTemplate
                            ) =>
                    {
                        CREATE
                    }
                    VK_RETURN => GetDlgCtrlID(GetFocus()) as u32,
                    _ => 0,
                };
                if id != 0 {
                    PostMessageW(hwnd, ACTION, id as usize, 0);
                    continue;
                }
            }
            if IsDialogMessageW(hwnd, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        if registered {
            UnregisterHotKey(hwnd, SELECT_VISIBLE);
        }
        if !self.app.preview {
            tray(hwnd, NIM_DELETE, "");
            self.app.release(uninstall);
        }
        dashboard::release(hwnd);
        DestroyWindow(hwnd);
    }
}

pub unsafe fn run(dir: PathBuf, arg: &str) {
    let preview = matches!(
        arg,
        "--preview" | "--preview-en" | "--preview-settings" | "--preview-displays"
    );
    let action = match arg {
        "/stop" => QUIT,
        "/remove" => UNINSTALL,
        "/quick" => QUICK,
        "/update" => UPDATE,
        "/tray" => 0,
        _ => OPEN,
    };
    let mut single = null_mut();
    if !preview {
        single = CreateMutexW(null(), 1, w!("Local\\DesktopGuardian_Main"));
        if single.is_null() {
            return;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            for _ in 0..60 {
                let other = FindWindowW(CLASS, null());
                if !other.is_null() {
                    if action != 0 {
                        if matches!(action, OPEN | QUICK) {
                            let mut pid = 0;
                            GetWindowThreadProcessId(other, &mut pid);
                            if pid != 0 {
                                AllowSetForegroundWindow(pid);
                            }
                        }
                        PostMessageW(other, ACTION, action as usize, 0);
                    }
                    break;
                }
                Sleep(50);
            }
            if matches!(action, QUIT | UNINSTALL) {
                WaitForSingleObject(single, 8000);
            }
            CloseHandle(single);
            return;
        }
        if action == QUIT {
            CloseHandle(single);
            return;
        }
    }
    let store = if preview {
        Store {
            language: if arg == "--preview" {
                Language::Cs
            } else {
                Language::En
            },
            ..Store::default()
        }
    } else {
        match Store::load(&dir) {
            Ok(s) => s,
            Err(err) => {
                error(null_mut(), Language::Cs, err);
                return;
            }
        }
    };
    let class = if preview {
        w!("DesktopGuardianPreview")
    } else {
        CLASS
    };
    let instance = GetModuleHandleW(null());
    let mut wc: WNDCLASSW = zeroed();
    wc.lpfnWndProc = Some(procedure);
    wc.hInstance = instance;
    wc.hIcon = icon(GetSystemMetricsForDpi(SM_CXICON, GetDpiForSystem()));
    wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
    wc.lpszClassName = class;
    if RegisterClassW(&wc) == 0 {
        return;
    }
    let (width, height) = size(window_scale(null_mut(), GetDpiForSystem()));
    let area = work(null_mut());
    let hwnd = CreateWindowExW(
        0,
        class,
        wide(store.language.get(Text::Title)).as_ptr(),
        STYLE,
        area.left + (area.right - area.left - width) / 2,
        area.top + (area.bottom - area.top - height) / 2,
        width,
        height,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if hwnd.is_null() {
        return;
    }
    let mut app = Engine::new(dir, store, preview);
    if arg == "--preview-displays" {
        app.preview_displays();
    }
    let page = if arg == "--preview-settings" {
        Page::Settings
    } else {
        Page::Home
    };
    let mut window = Window {
        hwnd,
        app,
        page,
        tip: String::new(),
    };
    window.refresh(true);
    if action != 0 {
        PostMessageW(hwnd, ACTION, action as usize, 0);
    }
    window.events();
    if !preview {
        ReleaseMutex(single);
        CloseHandle(single);
    }
}

#[cfg(test)]
#[test]
fn hidden_surface_does_not_stack_native_controls() {
    unsafe {
        // A hidden top-level window still keeps WS_VISIBLE on its children.
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("STATIC"),
            w!("Surface test"),
            WS_POPUP,
            0,
            0,
            1050,
            760,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!hwnd.is_null());
        check_fallback_cycle(hwnd);
        DestroyWindow(hwnd);
    }
}

#[cfg(test)]
pub(crate) unsafe fn check_fallback_cycle(hwnd: HWND) {
    let search = || GetDlgItem(hwnd, FIND as i32);

    let e = Engine::new(Default::default(), Store::default(), true);
    // An old reflow must not create controls while the dashboard is closed.
    refresh(hwnd, &e, Page::Icons, 96);
    assert!(search().is_null(), "stale reflow created a native overlay");
    for page in [Page::Icons, Page::NewTemplate] {
        web::use_native();
        refresh(hwnd, &e, page, 96);
        assert!(!search().is_null());
        let field = if page == Page::Icons { SEARCH } else { EDIT };
        assert!(!GetDlgItem(hwnd, field as i32).is_null());
        dashboard::release(hwnd);
        refresh(hwnd, &e, page, 96);
        assert!(search().is_null());
        assert!(GetDlgItem(hwnd, field as i32).is_null());
    }
}
