//! The grid only resolves live, local Explorer entries. Saved layouts (including
//! JSON imports) must never be able to trigger shell lookups on arbitrary paths.
use crate::{engine::Engine, shell::wide};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    mem::{size_of, zeroed},
    rc::Rc,
};
use windows_sys::Win32::UI::{
    Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_SMALLICON},
    WindowsAndMessaging::{DestroyIcon, HICON},
};
pub struct Glyph(pub HICON);
impl Drop for Glyph {
    fn drop(&mut self) {
        unsafe {
            DestroyIcon(self.0);
        }
    }
}

thread_local! {
    static CACHE:RefCell<BTreeMap<String,Option<Rc<Glyph>>>>=const{RefCell::new(BTreeMap::new())};
}
pub fn clear() {
    CACHE.with_borrow_mut(|icons| icons.clear())
}
pub fn get(e: &Engine, id: &str) -> Option<Rc<Glyph>> {
    if e.preview
        || !e.live.contains_key(id)
        || !matches!(id.as_bytes(), [b'a'..=b'z', b':', b'\\', ..])
    {
        return None;
    }
    if let Some(hit) = CACHE.with_borrow(|icons| icons.get(id).cloned()) {
        return hit;
    }
    if CACHE.with_borrow(|icons| icons.len() >= 256) {
        return None;
    }
    // Avoid holding a RefCell borrow across shell callbacks.
    let glyph = unsafe {
        // DRIVE_REMOTE = 4. A mapped network drive can also have a drive letter.
        if windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(wide(&id[..3]).as_ptr()) == 4 {
            return None;
        }
        let mut info: SHFILEINFOW = zeroed();
        SHGetFileInfoW(
            wide(id).as_ptr(),
            0,
            &mut info,
            size_of::<SHFILEINFOW>() as _,
            SHGFI_ICON | SHGFI_SMALLICON,
        );
        (!info.hIcon.is_null()).then(|| Rc::new(Glyph(info.hIcon)))
    };
    CACHE.with_borrow_mut(|icons| icons.insert(id.to_owned(), glyph.clone()));
    glyph
}
