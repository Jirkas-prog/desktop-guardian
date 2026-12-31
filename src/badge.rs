//! Render a live local shell icon once. Cache only for the lifetime of the window.
use base64::Engine as _;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    mem::{size_of, zeroed},
    ptr::null_mut,
};
use windows_sys::Win32::{Graphics::Gdi::*, UI::WindowsAndMessaging::*};
thread_local! { static CACHE:RefCell<BTreeMap<String,String>>=const{RefCell::new(BTreeMap::new())};}
pub fn clear() {
    CACHE.with_borrow_mut(|v| v.clear())
}
pub fn get(key: &str, load: impl FnOnce() -> Option<String>) -> String {
    if let Some(v) = CACHE.with_borrow(|v| v.get(key).cloned()) {
        return v;
    }
    if CACHE.with_borrow(|v| v.len() >= 256) {
        return String::new();
    }
    let value = load().unwrap_or_default();
    CACHE.with_borrow_mut(|v| v.insert(key.to_string(), value.clone()));
    value
}
pub unsafe fn encode(icon: HICON) -> Option<String> {
    let dc = CreateCompatibleDC(null_mut());
    if dc.is_null() {
        return None;
    }
    let mut info: BITMAPINFO = zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = 40;
    info.bmiHeader.biHeight = -40;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut bits = null_mut();
    let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if bitmap.is_null() {
        DeleteDC(dc);
        return None;
    }
    let old = SelectObject(dc, bitmap);
    let ok = DrawIconEx(dc, 0, 0, icon, 40, 40, 0, null_mut(), DI_NORMAL);
    GdiFlush();
    let mut pixels = std::slice::from_raw_parts(bits.cast::<u8>(), 6400).to_vec();
    SelectObject(dc, old);
    DeleteObject(bitmap);
    DeleteDC(dc);
    if ok == 0 {
        return None;
    }
    for p in pixels.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        let a = p[3] as u16;
        if a > 0 && a < 255 {
            for c in &mut p[..3] {
                *c = (*c as u16 * 255 / a).min(255) as u8;
            }
        }
    }
    let mut buf = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut buf, 40, 40);
        enc.set_color(png::ColorType::Rgba);
        enc.write_header().ok()?.write_image_data(&pixels).ok()?;
    }
    Some(base64::engine::general_purpose::STANDARD.encode(buf))
}
