//! A modeless tray panel. Only a snapshot crosses threads, never Explorer COM
//! objects. Dismissing the panel does not wait for a desktop scan or repaint.
use crate::{
    engine::Engine,
    i18n::{Language, Text},
    model::Theme,
    shell::{ACTION, OPEN, QUIT, UPDATE},
    view::{self, px, CANCEL, RESTORE},
};
use std::{
    mem::zeroed,
    ptr::{null, null_mut},
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Duration,
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::DRAWITEMSTRUCT, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*,
        },
    },
};

pub const MINIMAL: u32 = 34;
pub const WIDTH: i32 = 316;
const SHOW: u32 = WM_APP + 3;
const STOP: u32 = WM_APP + 4;
const STYLE: u32 = WS_POPUP | WS_BORDER | WS_CLIPCHILDREN;

pub struct Snapshot {
    pub lang: Language,
    pub theme: Theme,
    pub profile: String,
    pub hidden: bool,
    pub guard_only: bool,
}
impl Snapshot {
    pub fn height(&self) -> i32 {
        if self.hidden {
            340
        } else {
            246
        }
    }
}

pub struct Panel {
    hwnd: HWND,
    sender: Sender<Snapshot>,
}
impl Panel {
    pub fn new(main: HWND, preview: bool) -> Option<Self> {
        let main = main as usize;
        let (sender, receiver) = mpsc::channel();
        let (ready, wait) = mpsc::channel();
        thread::Builder::new()
            .name("quick-menu".into())
            .spawn(move || unsafe {
                let hwnd = create(main as HWND, preview);
                if !hwnd.is_null() && ready.send(hwnd as usize).is_ok() {
                    events(hwnd, receiver);
                }
            })
            .ok()?;
        let hwnd = wait.recv_timeout(Duration::from_secs(2)).ok()? as HWND;
        Some(Self { hwnd, sender })
    }

    pub unsafe fn show(&self, app: &Engine) -> bool {
        let lang = app.store.language;
        let profile = app.store.active().map_or_else(
            || lang.get(Text::NoLayout).to_owned(),
            |l| format!("{}  ·  {}", l.title(lang), lang.icons(l.icons.len())),
        );
        let data = Snapshot {
            lang,
            theme: app.store.theme,
            profile,
            hidden: app.has_hidden(),
            guard_only: app.guard_only,
        };
        self.sender.send(data).is_ok() && PostMessageW(self.hwnd, SHOW, 0, 0) != 0
    }

    pub unsafe fn hide(&self) {
        PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
    }
}
impl Drop for Panel {
    fn drop(&mut self) {
        unsafe {
            PostMessageW(self.hwnd, STOP, 0, 0);
        }
    }
}

unsafe fn create(main: HWND, preview: bool) -> HWND {
    let class = if preview {
        w!("DesktopGuardianQuickPreview")
    } else {
        w!("DesktopGuardianQuick")
    };
    let instance = GetModuleHandleW(null());
    let mut wc: WNDCLASSW = zeroed();
    wc.style = CS_DROPSHADOW;
    wc.hInstance = instance;
    wc.lpfnWndProc = Some(procedure);
    wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
    wc.lpszClassName = class;
    RegisterClassW(&wc);
    let hwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        class,
        null(),
        STYLE,
        0,
        0,
        1,
        1,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if !hwnd.is_null() {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, main as isize);
    }
    hwnd
}

fn position(at: i32, size: i32, start: i32, end: i32, gap: i32) -> i32 {
    let after = at + gap;
    let before = at - size - gap;
    let pos = if after + size <= end { after } else { before };
    pos.clamp(start, (end - size).max(start))
}

unsafe fn show(hwnd: HWND, data: Snapshot) {
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    let mut monitor: MONITORINFO = zeroed();
    monitor.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut monitor) == 0 {
        return;
    }
    let area = monitor.rcWork;
    // Move the hidden window to its destination before querying per-monitor DPI.
    dismiss(hwnd);
    SetWindowPos(
        hwnd,
        null_mut(),
        pt.x,
        pt.y,
        1,
        1,
        SWP_NOACTIVATE | SWP_NOZORDER,
    );
    let dpi = GetDpiForWindow(hwnd).max(96) as i32;
    let mut r = RECT {
        left: 0,
        top: 0,
        right: px(WIDTH, dpi),
        bottom: px(data.height(), dpi),
    };
    AdjustWindowRectExForDpi(&mut r, STYLE, 0, WS_EX_TOOLWINDOW, dpi as u32);
    let (width, height) = (r.right - r.left, r.bottom - r.top);
    let gap = px(6, dpi);
    let x = position(pt.x, width, area.left, area.right, gap);
    let y = position(pt.y, height, area.top, area.bottom, gap);
    SetWindowPos(hwnd, HWND_TOP, x, y, width, height, SWP_NOACTIVATE);
    view::refresh_quick(hwnd, data, dpi);
    ShowWindow(hwnd, SW_SHOW);
    if IsWindowVisible(hwnd) == 0 {
        ShowWindow(hwnd, SW_SHOW);
    }
    SetForegroundWindow(hwnd);
    SetFocus(GetDlgItem(hwnd, CANCEL as i32));
    SetTimer(hwnd, 1, 80, None);
}

unsafe fn dismiss(hwnd: HWND) {
    KillTimer(hwnd, 1);
    if IsWindowVisible(hwnd) != 0 {
        ShowWindow(hwnd, SW_HIDE);
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => view::paint(hwnd),
        WM_ERASEBKGND => return 1,
        WM_DRAWITEM if lp != 0 => {
            view::draw_button(&*(lp as *const DRAWITEMSTRUCT));
            return 1;
        }
        WM_COMMAND if lp != 0 && wp >> 16 == 0 => {
            dismiss(hwnd);
            if matches!(wp as u32, UPDATE | RESTORE | OPEN | QUIT | MINIMAL) {
                let main = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as HWND;
                PostMessageW(main, ACTION, wp, 0);
            }
        }
        WM_ACTIVATE if wp as u16 == WA_INACTIVE as u16 => dismiss(hwnd),
        WM_CANCELMODE => {
            dismiss(hwnd);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        WM_CLOSE | WM_DISPLAYCHANGE | WM_DPICHANGED => dismiss(hwnd),
        WM_TIMER => {
            // Some shell surfaces do not take focus on a click outside.
            if GetAsyncKeyState(VK_LBUTTON as i32) < 0 || GetAsyncKeyState(VK_RBUTTON as i32) < 0 {
                let mut pt = zeroed();
                let mut rect = zeroed();
                if GetCursorPos(&mut pt) != 0
                    && GetWindowRect(hwnd, &mut rect) != 0
                    && PtInRect(&rect, pt) == 0
                {
                    dismiss(hwnd);
                }
            }
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

unsafe fn events(hwnd: HWND, receiver: Receiver<Snapshot>) {
    let mut msg: MSG = zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        match msg.message {
            SHOW => {
                if let Ok(data) = receiver.try_recv() {
                    show(hwnd, data);
                }
            }
            STOP => break,
            WM_KEYDOWN if msg.wParam == VK_ESCAPE as usize => dismiss(hwnd),
            WM_KEYDOWN if msg.wParam == VK_RETURN as usize => {
                let focus = GetFocus();
                if IsChild(hwnd, focus) != 0 {
                    SendMessageW(focus, BM_CLICK, 0, 0);
                }
            }
            _ => {
                if IsDialogMessageW(hwnd, &msg) == 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
    }
    DestroyWindow(hwnd);
}

#[cfg(test)]
mod tests {
    use super::position;
    #[test]
    fn fits_around_pointer_and_taskbar() {
        assert_eq!(position(0, 300, 0, 1600, 6), 6);
        assert_eq!(position(1599, 300, 0, 1540, 6), 1240);
        assert_eq!(position(-4, 300, -1600, 0, 6), -310);
        assert_eq!(position(400, 300, 100, 450, 6), 100);
        assert_eq!(position(0, 300, 0, 200, 6), 0);
    }
}
