use crate::i18n::Text;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows::Win32::{Graphics::Imaging::*, System::Com::*, UI::Shell::SHCreateMemStream};
use windows_sys::Win32::Security::Cryptography::*;

const MAX_IMAGE: usize = 20 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tint {
    pub rgb: u32,
    pub saturation: u8,
}
impl Tint {
    pub fn color(self) -> u32 {
        let [_, r, g, b] = self.rgb.to_be_bytes();
        let gray = (54 * r as u32 + 183 * g as u32 + 19 * b as u32) >> 8;
        let s = u32::from(self.saturation.min(100));
        let mix = |v: u8| (v as u32 * s + gray * (100 - s) + 50) / 100;
        (mix(r) << 16) | (mix(g) << 8) | mix(b)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palette {
    pub colors: [Tint; 3],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<u64>,
}
impl Default for Palette {
    fn default() -> Self {
        Self {
            colors: [0x1879ff, 0xff8a15, 0xf8273b].map(|rgb| Tint {
                rgb,
                saturation: 100,
            }),
            photo: None,
        }
    }
}
impl Palette {
    pub fn valid(self) -> bool {
        self.colors
            .iter()
            .all(|c| c.rgb <= 0xffffff && c.saturation <= 100)
    }
}

fn image_path(dir: &Path, id: u64) -> PathBuf {
    dir.join("backgrounds").join(format!("{id:016x}.img"))
}
fn read(path: &Path) -> Result<Vec<u8>, Text> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take((MAX_IMAGE + 1) as u64).read_to_end(&mut bytes))
        .map_err(|_| Text::ImageIssue)?;
    if bytes.len() > MAX_IMAGE {
        return Err(Text::ImageIssue);
    }
    Ok(bytes)
}
pub fn choose(dir: &Path, path: &Path) -> Result<u64, Text> {
    store(dir, &read(path)?)
}
fn store(dir: &Path, bytes: &[u8]) -> Result<u64, Text> {
    // A profile may contain image bytes, never a path for the importer to open.
    decode(bytes, 96, 60)?;
    use std::hash::{DefaultHasher, Hasher};
    let mut hasher = DefaultHasher::new();
    hasher.write(bytes);
    let id = hasher.finish();
    let path = image_path(dir, id);
    fs::create_dir_all(dir.join("backgrounds")).map_err(|_| Text::WriteError)?;
    if !path.exists() {
        let mut f = fs::File::create_new(&path).map_err(|_| Text::WriteError)?;
        f.write_all(bytes)
            .and_then(|_| f.sync_all())
            .map_err(|_| Text::WriteError)?;
    }
    if read(&path)? != bytes {
        return Err(Text::WriteError);
    }
    Ok(id)
}
pub fn photo(dir: &Path, id: u64, w: usize, h: usize) -> Result<Vec<u32>, Text> {
    decode(&read(&image_path(dir, id))?, w, h)
}
fn decode(bytes: &[u8], w: usize, h: usize) -> Result<Vec<u32>, Text> {
    if bytes.len() > MAX_IMAGE
        || !(bytes.starts_with(b"\x89PNG\r\n\x1a\n")
            || bytes.starts_with(b"\xff\xd8\xff")
            || bytes.starts_with(b"BM"))
        || w == 0
        || h == 0
        || w.saturating_mul(h) > 35_000_000
    {
        return Err(Text::ImageIssue);
    }
    let work = || -> windows::core::Result<Vec<u32>> {
        unsafe {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let stream =
                SHCreateMemStream(Some(bytes)).ok_or_else(windows::core::Error::from_win32)?;
            let d = factory.CreateDecoderFromStream(
                &stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnDemand,
            )?;
            let frame = d.GetFrame(0)?;
            let (mut x, mut y) = (0, 0);
            frame.GetSize(&mut x, &mut y)?;
            if x == 0 || y == 0 || u64::from(x) * u64::from(y) > 100_000_000 {
                return Err(windows::core::Error::from_hresult(
                    windows::Win32::Foundation::E_INVALIDARG,
                ));
            }
            let (x, y) = (x as usize, y as usize);
            let cw = x.min(y * w / h).max(1);
            let ch = y.min(x * h / w).max(1);
            let clip = factory.CreateBitmapClipper()?;
            clip.Initialize(
                &frame,
                &WICRect {
                    X: ((x - cw) / 2) as i32,
                    Y: ((y - ch) / 2) as i32,
                    Width: cw as i32,
                    Height: ch as i32,
                },
            )?;
            let scale = factory.CreateBitmapScaler()?;
            scale.Initialize(&clip, w as u32, h as u32, WICBitmapInterpolationModeFant)?;
            let source = WICConvertBitmapSource(&GUID_WICPixelFormat32bppBGR, &scale)?;
            let mut pixels = vec![0u32; w * h];
            // Little-endian BGRX matches the DIB used by the preview and the BMP writer.
            let buf = std::slice::from_raw_parts_mut(pixels.as_mut_ptr().cast::<u8>(), w * h * 4);
            source.CopyPixels(std::ptr::null(), (w * 4) as u32, buf)?;
            Ok(pixels)
        }
    };
    work().map_err(|_| Text::ImageIssue)
}

pub fn pack(dir: &Path, id: u64) -> Result<String, Text> {
    let bytes = read(&image_path(dir, id))?;
    let mut buf = vec![0u8; bytes.len().div_ceil(3) * 4 + 1];
    let mut n = buf.len() as u32;
    if unsafe {
        CryptBinaryToStringA(
            bytes.as_ptr(),
            bytes.len() as u32,
            CRYPT_STRING_BASE64 | CRYPT_STRING_NOCRLF,
            buf.as_mut_ptr(),
            &mut n,
        )
    } == 0
    {
        return Err(Text::ImageIssue);
    }
    buf.truncate(n as usize);
    String::from_utf8(buf).map_err(|_| Text::ImageIssue)
}
pub fn unpack(dir: &Path, s: &str) -> Result<u64, Text> {
    if s.is_empty()
        || s.len() > MAX_IMAGE.div_ceil(3) * 4
        || s.len() % 4 != 0
        || s.as_bytes().contains(&0)
    {
        return Err(Text::BadPreset);
    }
    let mut bytes = vec![0u8; s.len() / 4 * 3];
    let mut n = bytes.len() as u32;
    if unsafe {
        CryptStringToBinaryA(
            s.as_ptr(),
            s.len() as u32,
            CRYPT_STRING_BASE64,
            bytes.as_mut_ptr(),
            &mut n,
            null_mut(),
            null_mut(),
        )
    } == 0
    {
        return Err(Text::BadPreset);
    }
    bytes.truncate(n as usize);
    store(dir, &bytes)
}
