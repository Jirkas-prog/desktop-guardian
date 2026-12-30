use crate::{
    grid::GridSpec,
    i18n::{Language, Text},
    model::{write_exchange, Icons, Layout, Store, Theme},
    style::Palette,
};
use serde::{Deserialize, Serialize};
use std::{io::Read, path::Path};

pub const MAX_FILE: usize = 56 * 1024 * 1024;
/// Portable user choices. Never include a startup command, wallpaper path or icon identifiers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub language: Language,
    pub theme: Theme,
    pub protect: bool,
    pub corner: bool,
    pub start_at_sign_in: bool,
    pub waves: bool,
    pub style: Palette,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_styles: Vec<Palette>,
    pub grid: GridSpec,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub name: String,
    pub settings: Settings,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    desktop_guardian_settings: u32,
    profile: Preset,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    image_base64: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    extra_images: Vec<Option<String>>,
}

impl Settings {
    pub fn valid(&self) -> bool {
        self.grid.valid() && self.style.valid() && self.extra_styles.iter().all(|s| s.valid())
    }
    pub fn has_photo(&self) -> bool {
        self.style.photo.is_some() || self.extra_styles.iter().any(|s| s.photo.is_some())
    }
    pub fn palette(&self, index: usize) -> Palette {
        index
            .checked_sub(1)
            .and_then(|i| self.extra_styles.get(i))
            .copied()
            .unwrap_or(self.style)
    }
    pub fn set_palette(&mut self, index: usize, style: Palette) {
        if index == 0 {
            self.style = style;
        } else if let Some(slot) = self.extra_styles.get_mut(index - 1) {
            *slot = style;
        }
    }
}

impl Preset {
    pub fn valid(&self) -> bool {
        !self.name.trim().is_empty()
            && self.name.chars().count() <= 64
            && !self.name.chars().any(char::is_control)
            && self.settings.valid()
    }
    pub fn export(&self, path: &Path, dir: &Path) -> Result<(), Text> {
        if !self.valid() {
            return Err(Text::BadPreset);
        }
        let mut profile = self.clone();
        let image_base64 = profile
            .settings
            .style
            .photo
            .take()
            .map(|id| crate::style::pack(dir, id))
            .transpose()?;
        let mut extra_images = Vec::new();
        let mut total = image_base64.as_ref().map_or(0, String::len);
        for style in &mut profile.settings.extra_styles {
            let image = style
                .photo
                .take()
                .map(|id| crate::style::pack(dir, id))
                .transpose()?;
            total += image.as_ref().map_or(0, String::len);
            if total > MAX_FILE {
                return Err(Text::FileError);
            }
            extra_images.push(image);
        }
        let bytes = serde_json::to_vec_pretty(&File {
            desktop_guardian_settings: if extra_images.is_empty() { 1 } else { 2 },
            profile,
            image_base64,
            extra_images,
        })
        .map_err(|_| Text::FileError)?;
        write_exchange(path, &bytes)
    }
    pub fn import(path: &Path, dir: &Path) -> Result<Self, Text> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|_| Text::FileError)?
            .take(MAX_FILE as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Text::FileError)?;
        if bytes.len() > MAX_FILE {
            return Err(Text::BadPreset);
        }
        let mut file: File = serde_json::from_slice(&bytes).map_err(|_| Text::BadPreset)?;
        if file.desktop_guardian_settings != if file.extra_images.is_empty() { 1 } else { 2 }
            || file.extra_images.len() != file.profile.settings.extra_styles.len()
            || file.profile.settings.has_photo()
            || !file.profile.valid()
        {
            return Err(Text::BadPreset);
        }
        file.profile.settings.style.photo = file
            .image_base64
            .map(|s| crate::style::unpack(dir, &s))
            .transpose()?;
        for (style, image) in file
            .profile
            .settings
            .extra_styles
            .iter_mut()
            .zip(file.extra_images)
        {
            style.photo = image.map(|s| crate::style::unpack(dir, &s)).transpose()?;
        }
        Ok(file.profile)
    }
}

impl Store {
    // Match local choices by device, but exchange only the display order.
    fn display_ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.setup
            .split('+')
            .filter_map(|key| u64::from_str_radix(key.get(..16)?, 16).ok())
    }
    pub fn palette(&self, index: usize) -> Palette {
        self.display_ids()
            .nth(index)
            .and_then(|id| self.display_styles.get(&id))
            .copied()
            .unwrap_or(self.style)
    }
    pub fn apply_styles(&mut self, s: &Settings) {
        let ids: Vec<_> = self.display_ids().collect();
        if ids.is_empty() {
            self.style = s.style;
        }
        for (i, id) in ids.into_iter().enumerate() {
            self.display_styles.insert(id, s.palette(i));
        }
    }
    pub fn settings(&self, start_at_sign_in: bool) -> Settings {
        Settings {
            language: self.language,
            theme: self.theme,
            protect: self.protect,
            corner: self.corner,
            start_at_sign_in,
            style: self.palette(0),
            extra_styles: self
                .display_ids()
                .skip(1)
                .map(|id| self.display_styles.get(&id).copied().unwrap_or(self.style))
                .collect(),
            waves: self.waves,
            grid: self.spec(),
        }
    }
    pub fn add_preset(&mut self, mut p: Preset, import: bool) -> Result<(), Text> {
        p.name = p.name.trim().to_owned();
        if !p.valid() {
            return Err(if import {
                Text::BadPreset
            } else {
                Text::BadName
            });
        }
        let base: String = p.name.chars().take(48).collect();
        let mut seq = 2;
        while self
            .presets
            .iter()
            .any(|old| old.name.to_lowercase() == p.name.to_lowercase())
            || [Language::En, Language::Cs]
                .iter()
                .any(|lang| lang.get(Text::CurrentSettings).to_lowercase() == p.name.to_lowercase())
        {
            if !import {
                return Err(Text::BadName);
            }
            p.name = format!("{base} ({seq})");
            seq += 1;
        }
        self.presets.push(p);
        Ok(())
    }
}

impl Layout {
    /// Retain the current layout. Only icons outside a smaller grid need new cells.
    pub fn with_grid(&self, s: GridSpec) -> Result<Self, Text> {
        if !s.valid() {
            return Err(Text::BadPreset);
        }
        let panel = self.panel(0);
        if panel.icons.len() > (s.columns * s.rows) as usize {
            return Err(Text::NoSpace);
        }
        let mut changed = panel.clone();
        let mut cells = Icons::new();
        let mut displaced = vec![];
        for (id, &(x, y)) in &panel.icons {
            if x < s.columns && y < s.rows {
                cells.insert(id.clone(), (x, y));
            } else {
                displaced.push(((x, y), id));
            }
        }
        displaced.sort();
        for (cell, id) in displaced {
            let slot = s.nearest(cell, &cells)?;
            cells.insert(id.clone(), slot);
        }
        changed.icons = cells;
        changed.origins.retain(|_, o| s.contains(o.cell));
        for (x, y) in changed.hidden.values_mut() {
            *x = (*x).min(s.columns - 1);
            *y = (*y).min(s.rows - 1);
        }
        changed.grid = Some(s);
        let mut layout = self.clone();
        layout
            .replace_panel(0, &changed)
            .map_err(|_| Text::BadPreset)?;
        Ok(layout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{env, fs};
    use windows::Win32::System::Com::*;
    #[test]
    fn picture_roundtrip_across_two_libraries_and_reject_bad_profiles() {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
        }
        let root = env::temp_dir().join(format!(
            "guardian-photos-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let other = root.join("other");
        let file = root.join("settings.json");
        let sample = Path::new("docs/guardian.png");
        let photo = crate::style::choose(&root, sample).unwrap();
        let mut settings = Store::default().settings(true);
        settings.waves = true;
        settings.style.photo = Some(photo);
        settings.style.colors[0].saturation = 30;
        let preset = Preset {
            name: "Fotografie".into(),
            settings,
        };
        preset.export(&file, &root).unwrap();
        let json = fs::read_to_string(&file).unwrap();
        assert!(
            !json.contains("guardian.png") && !json.contains("icons") && !json.contains("photo")
        );
        assert!(json.contains("image_base64"));
        assert_eq!(Preset::import(&file, &other).unwrap(), preset);
        assert_eq!(
            crate::style::photo(&root, photo, 180, 180).unwrap(),
            crate::style::photo(&other, photo, 180, 180).unwrap()
        );
        assert_eq!(crate::model::import_layout(&file), Err(Text::ImportError));
        for (old, new) in [
            ("\"saturation\": 30", "\"saturation\": 101"),
            ("\"colors\":", "\"photo\": 1, \"colors\":"),
            (
                "\"desktop_guardian_settings\": 1",
                "\"desktop_guardian_settings\": 99",
            ),
            ("\"columns\": 19", "\"columns\": -5"),
        ] {
            let bad = json.replace(old, new);
            assert_ne!(bad, json);
            fs::write(&file, bad).unwrap();
            assert_eq!(Preset::import(&file, &other), Err(Text::BadPreset));
        }
        let mut dual = preset.clone();
        let second = Palette {
            photo: Some(crate::style::choose(&root, Path::new("docs/colors.png")).unwrap()),
            ..Palette::default()
        };
        dual.settings.extra_styles.push(second);
        dual.export(&file, &root).unwrap();
        assert_eq!(Preset::import(&file, &other).unwrap(), dual);
        assert!(!fs::read_to_string(&file).unwrap().contains("photo"));
        fs::write(&file, b"BMbroken").unwrap();
        assert_eq!(crate::style::choose(&root, &file), Err(Text::ImageIssue));
        assert_eq!(crate::style::unpack(&root, "YWJj"), Err(Text::ImageIssue));
        fs::remove_dir_all(&root).unwrap();
        unsafe {
            CoUninitialize();
        }
    }
}
