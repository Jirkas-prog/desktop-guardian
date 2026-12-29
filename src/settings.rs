use crate::{
    grid::GridSpec,
    i18n::{Language, Text},
    model::{write_exchange, Icons, Layout, Store, Theme},
};
use serde::{Deserialize, Serialize};
use std::{io::Read, path::Path};

pub const MAX_FILE: usize = 28 * 1024 * 1024;
/// Portable user choices. Never include a startup command, wallpaper path or icon identifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub language: Language,
    pub theme: Theme,
    pub protect: bool,
    pub corner: bool,
    pub start_at_sign_in: bool,
    pub waves: bool,
    pub style: crate::style::Palette,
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
}

impl Preset {
    pub fn valid(&self) -> bool {
        !self.name.trim().is_empty()
            && self.name.chars().count() <= 64
            && !self.name.chars().any(char::is_control)
            && self.settings.grid.valid()
            && self.settings.style.valid()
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
        let bytes = serde_json::to_vec_pretty(&File {
            desktop_guardian_settings: 1,
            profile,
            image_base64,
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
        if file.desktop_guardian_settings != 1
            || file.profile.settings.style.photo.is_some()
            || !file.profile.valid()
        {
            return Err(Text::BadPreset);
        }
        file.profile.settings.style.photo = file
            .image_base64
            .map(|s| crate::style::unpack(dir, &s))
            .transpose()?;
        Ok(file.profile)
    }
}

impl Store {
    pub fn settings(&self, start_at_sign_in: bool) -> Settings {
        Settings {
            language: self.language,
            theme: self.theme,
            protect: self.protect,
            corner: self.corner,
            start_at_sign_in,
            style: self.style,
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
        if self.icons.len() > (s.columns * s.rows) as usize {
            return Err(Text::NoSpace);
        }
        let mut changed = self.clone();
        let mut cells = Icons::new();
        let mut displaced = vec![];
        for (id, &(x, y)) in &self.icons {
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
        if !changed.valid() {
            return Err(Text::BadPreset);
        }
        Ok(changed)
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
        fs::write(&file, b"BMbroken").unwrap();
        assert_eq!(crate::style::choose(&root, &file), Err(Text::ImageIssue));
        assert_eq!(crate::style::unpack(&root, "YWJj"), Err(Text::ImageIssue));
        fs::remove_dir_all(&root).unwrap();
        unsafe {
            CoUninitialize();
        }
    }
}
