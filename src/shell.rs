use crate::i18n::{Language, Text};
use std::{
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{LibraryLoader::GetModuleHandleW, Registry::*},
    UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub const TRAY: u32 = WM_APP + 1;
pub const ACTION: u32 = WM_APP + 2;
pub const OPEN: u32 = 1;
pub const QUICK: u32 = 2;
pub const UPDATE: u32 = 3;
pub const QUIT: u32 = 4;
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "DesktopGuardian";

fn read_value(key: &str, name: &str, kind: u32, data: &mut [u16]) -> Option<usize> {
    let mut size = std::mem::size_of_val(data) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            kind,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut size,
        )
    };
    (rc == ERROR_SUCCESS).then_some(size as usize / 2)
}
pub fn system_dark() -> bool {
    let mut v = [0u16; 2];
    read_value(
        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        "AppsUseLightTheme",
        RRF_RT_REG_DWORD,
        &mut v,
    )
    .is_some()
        && v == [0, 0]
}
fn startup_command() -> Result<String, Text> {
    let exe = std::env::current_exe().map_err(|_| Text::RegistryError)?;
    Ok(format!("\"{}\" /tray", exe.display()))
}
pub fn startup() -> bool {
    let mut buffer = [0u16; 1024];
    let Some(n) = read_value(RUN, RUN_NAME, RRF_RT_REG_SZ, &mut buffer) else {
        return false;
    };
    let value = String::from_utf16_lossy(&buffer[..n]);
    startup_command().is_ok_and(|cmd| value.trim_end_matches('\0').eq_ignore_ascii_case(&cmd))
}
fn set_value(key: &str, name: &str, s: &str) -> Result<(), Text> {
    let value = wide(s);
    let rc = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            REG_SZ,
            value.as_ptr().cast(),
            (value.len() * 2) as u32,
        )
    };
    if rc != ERROR_SUCCESS {
        return Err(Text::RegistryError);
    }
    Ok(())
}
pub fn set_startup(enabled: bool) -> Result<(), Text> {
    if enabled {
        set_value(RUN, RUN_NAME, &startup_command()?)
    } else {
        let rc = unsafe {
            RegDeleteKeyValueW(
                HKEY_CURRENT_USER,
                wide(RUN).as_ptr(),
                wide(RUN_NAME).as_ptr(),
            )
        };
        if rc != ERROR_SUCCESS && rc != ERROR_FILE_NOT_FOUND {
            return Err(Text::RegistryError);
        }
        Ok(())
    }
}

pub fn menu_language(lang: Language) -> Result<(), Text> {
    let mut changed = false;
    for (suffix, label) in [
        ("1Update", Text::Update),
        ("2Quick", Text::Quick),
        ("3Open", Text::Open),
    ] {
        let path = format!(r"Software\Classes\DesktopBackground\shell\DesktopGuardian{suffix}");
        let mut buf = [0u16; 512];
        // Only update verbs owned by the installed package.
        if let Some(len) = read_value(&path, "MUIVerb", RRF_RT_REG_SZ, &mut buf) {
            if buf[..len] != wide(lang.get(label)) {
                set_value(&path, "MUIVerb", lang.get(label))?;
                changed = true;
            }
        }
    }
    if changed {
        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, null(), null());
        }
    }
    Ok(())
}

// The shell, caption and taskbar can request different sizes at the same time.
// LR_SHARED can reuse a previous size. Keep each non-shared handle alive for
// the lifetime of the UI thread, including after a monitor change.
struct Icon(HICON);
impl Drop for Icon {
    fn drop(&mut self) {
        unsafe {
            DestroyIcon(self.0);
        }
    }
}

pub fn icon(pixels: i32) -> HICON {
    use std::{cell::RefCell, collections::BTreeMap};
    thread_local! {
        static CACHE:RefCell<BTreeMap<i32, Icon>>=const{RefCell::new(BTreeMap::new())};
    }
    CACHE.with_borrow_mut(|icons| unsafe {
        if let Some(icon) = icons.get(&pixels) {
            return icon.0;
        }
        let module = GetModuleHandleW(null());
        let handle = LoadImageW(
            module,
            1usize as _,
            IMAGE_ICON,
            pixels,
            pixels,
            LR_DEFAULTCOLOR,
        );
        if handle.is_null() {
            return LoadIconW(module, 1usize as _);
        }
        icons.insert(pixels, Icon(handle));
        handle
    })
}

pub fn window_icons(hwnd: HWND, dpi: u32) {
    unsafe {
        for (role, metric) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
            let size = GetSystemMetricsForDpi(metric, dpi);
            SendMessageW(hwnd, WM_SETICON, role as usize, icon(size) as isize);
        }
    }
}

pub fn tray(hwnd: HWND, op: u32, tip: &str) -> bool {
    unsafe {
        let mut data: NOTIFYICONDATAW = zeroed();
        data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = hwnd;
        data.uID = 1;
        data.uFlags = NIF_MESSAGE | NIF_TIP | NIF_ICON;
        data.uCallbackMessage = TRAY;
        let taskbar = FindWindowW(windows_sys::core::w!("Shell_TrayWnd"), null());
        let dpi = if taskbar.is_null() {
            GetDpiForSystem()
        } else {
            GetDpiForWindow(taskbar)
        };
        data.hIcon = icon(GetSystemMetricsForDpi(SM_CXSMICON, dpi));
        for (c, u) in data.szTip.iter_mut().take(127).zip(tip.encode_utf16()) {
            *c = u;
        }
        if Shell_NotifyIconW(op, &data) != 0 {
            return true;
        }
        // Explorer can restart or restore the same icon during sign-in.
        let retry = match op {
            NIM_ADD => NIM_MODIFY,
            NIM_MODIFY => NIM_ADD,
            _ => return false,
        };
        Shell_NotifyIconW(retry, &data) != 0
    }
}

pub struct Menu(HMENU);
impl Menu {
    pub fn new() -> Self {
        Self(unsafe { CreatePopupMenu() })
    }
    pub fn item(&self, id: u32, label: &str, checked: bool) {
        let flags = if checked {
            MF_CHECKED
        } else if id == 0 {
            MF_GRAYED
        } else {
            MF_STRING
        };
        unsafe {
            AppendMenuW(
                self.0,
                flags,
                id as usize,
                wide(&label.replace('&', "&&")).as_ptr(),
            );
        }
    }
    pub fn line(&self) {
        unsafe {
            AppendMenuW(self.0, MF_SEPARATOR, 0, null());
        }
    }
    pub fn show(&self, hwnd: HWND, anchor: HWND) -> u32 {
        unsafe {
            let mut p: POINT = zeroed();
            if anchor.is_null() {
                GetCursorPos(&mut p);
            } else {
                let mut r = zeroed();
                GetWindowRect(anchor, &mut r);
                p.x = r.left;
                p.y = r.bottom;
            }
            SetForegroundWindow(hwnd);
            let id = TrackPopupMenu(
                self.0,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_WORKAREA,
                p.x,
                p.y,
                0,
                hwnd,
                null(),
            );
            PostMessageW(hwnd, WM_NULL, 0, 0);
            id as u32
        }
    }
}
impl Drop for Menu {
    fn drop(&mut self) {
        unsafe {
            DestroyMenu(self.0);
        }
    }
}
pub enum FileKind {
    Layout,
    Settings,
    Image,
}
pub fn confirm(hwnd: HWND, lang: Language, key: Text) -> bool {
    unsafe {
        MessageBoxW(
            hwnd,
            wide(lang.get(key)).as_ptr(),
            wide(lang.get(Text::Title)).as_ptr(),
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
        ) == IDYES
    }
}
pub fn choose_color(hwnd: HWND, color: u32) -> Option<u32> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    unsafe {
        let mut custom = [0xffffffu32; 16];
        let mut c: CHOOSECOLORW = zeroed();
        c.lStructSize = size_of::<CHOOSECOLORW>() as u32;
        c.hwndOwner = hwnd;
        c.rgbResult = color.swap_bytes() >> 8;
        c.lpCustColors = custom.as_mut_ptr();
        c.Flags = CC_RGBINIT | CC_FULLOPEN;
        (ChooseColorW(&mut c) != 0).then(|| c.rgbResult.swap_bytes() >> 8)
    }
}
pub fn choose_file(
    hwnd: HWND,
    lang: Language,
    save: bool,
    kind: FileKind,
) -> Result<Option<std::path::PathBuf>, Text> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let image = matches!(kind, FileKind::Image);
    let settings = matches!(kind, FileKind::Settings);
    let mut buffer = vec![0u16; 32768];
    if save {
        let name = wide(if settings {
            "DesktopGuardian-settings.json"
        } else {
            "DesktopGuardian-layout.json"
        });
        buffer[..name.len()].copy_from_slice(&name);
    }
    let filter = wide(if image {
        "JPG, PNG, BMP\0*.jpg;*.jpeg;*.png;*.bmp\0"
    } else {
        "Desktop Guardian (*.json)\0*.json\0"
    });
    let title = wide(lang.get(if image {
        Text::ChoosePicture
    } else {
        match (settings, save) {
            (true, true) => Text::FileExport,
            (true, false) => Text::FileImport,
            (false, true) => Text::Export,
            (false, false) => Text::Import,
        }
    }));
    let ext = wide("json");
    unsafe {
        let mut ofn: OPENFILENAMEW = zeroed();
        ofn.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = hwnd;
        ofn.lpstrTitle = title.as_ptr();
        ofn.lpstrFilter = filter.as_ptr();
        ofn.nFilterIndex = 1;
        if !image {
            ofn.lpstrDefExt = ext.as_ptr();
        }
        ofn.lpstrFile = buffer.as_mut_ptr();
        ofn.nMaxFile = buffer.len() as u32;
        ofn.Flags = OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | OFN_HIDEREADONLY
            | if save {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            };
        let result = if save {
            GetSaveFileNameW(&mut ofn)
        } else {
            GetOpenFileNameW(&mut ofn)
        };
        if result == 0 {
            if CommDlgExtendedError() != 0 {
                return Err(Text::FileError);
            }
            return Ok(None);
        }
    }
    let len = buffer.iter().position(|v| *v == 0).ok_or(Text::FileError)?;
    Ok(Some(OsString::from_wide(&buffer[..len]).into()))
}
