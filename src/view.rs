use crate::{
    engine::{Engine, IconFilter},
    i18n::{Language, Text::*},
    model::Theme,
    shell::{system_dark, wide, UPDATE},
};
use std::{cell::RefCell, mem::zeroed, ptr::null_mut};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        UI::{Controls::*, WindowsAndMessaging::*},
    },
};

pub const WIDTH: i32 = 784;
pub const HEIGHT: i32 = 574;
pub const HOME: u32 = 10;
pub const CONFIG: u32 = 11;
pub const PROFILE: u32 = 12;
pub const NEW: u32 = 13;
pub const RESTORE: u32 = 14;
pub const HISTORY: u32 = 15;
pub const CS: u32 = 16;
pub const EN: u32 = 17;
pub const THEME: u32 = 18;
pub const PROTECT: u32 = 19;
pub const ZONE: u32 = 20;
pub const TOPRIGHT: u32 = 65;
pub const CENTER: u32 = 66;
pub const NEAR: u32 = 67;
pub const APPLY_ZONE: u32 = 68;
pub const WAVES: u32 = 69;
pub const TOGGLE_WAVES: u32 = 70;
pub const SORT_ALL: u32 = 71;
pub const SORT_FIRST: u32 = 72;
pub const SORT_LAST: u32 = 76;
pub const ZONE_BOX: [i32; 4] = [49, 160, 407, 214];
pub const STARTUP: u32 = 21;
pub const CANCEL: u32 = 22;
pub const CREATE: u32 = 23;
pub const EDIT: u32 = 24;
pub const SEARCH: u32 = 25;
pub const BACK_FIRST: u32 = 105;
pub const BACK_LAST: u32 = 109;
pub const BACK_ALL: u32 = 110;
pub const CLEAR_QUERY: u32 = 111;
pub const GRID: u32 = 40;
pub const IMPORT: u32 = 41;
pub const EXPORT: u32 = 42;
pub const APPLY: u32 = 43;
pub const STEP_FIRST: u32 = 44;
pub const STEP_LAST: u32 = 49;
pub const LEFT_OF: u32 = 50;
pub const ABOVE: u32 = 51;
pub const UNDO: u32 = 52;
pub const REDO: u32 = 53;
pub const ICONS: u32 = 54;
pub const ALL: u32 = 55;
pub const HIDDEN: u32 = 56;
pub const PREV_PAGE: u32 = 57;
pub const NEXT_PAGE: u32 = 58;
pub const FIRST_ICON: u32 = 60;
pub const LAST_ICON: u32 = 64;
pub const PER_PAGE: usize = 5;
pub const PICK: u32 = 200_000;
pub const GRID_BOX: [i32; 4] = [49, 160, 358, 174];
pub const PROFILE_BASE: u32 = 1000;
pub const HISTORY_BASE: u32 = 100_000;
pub const THEME_BASE: u32 = 500;
pub const PENDING: u32 = 77;
pub const SAMPLE_FIRST: u32 = 78;
pub const SAMPLE_LAST: u32 = 81;
pub const SAMPLES: [usize; 4] = [0, 1, 5, 12];
pub const PRESETS: u32 = 82;
pub const PICK_PRESET: u32 = 83;
pub const NEW_PRESET: u32 = 84;
pub const APPLY_PRESET: u32 = 85;
pub const IMPORT_PRESET: u32 = 86;
pub const EXPORT_PRESET: u32 = 87;
pub const REPLACE_PRESET: u32 = 88;
pub const DELETE_PRESET: u32 = 89;
pub const COLORS: u32 = 90;
pub const COLOR_FIRST: u32 = 91;
pub const COLOR_LAST: u32 = 93;
pub const SAT_FIRST: u32 = 94;
pub const SAT_LAST: u32 = 99;
pub const CHOOSE_IMAGE: u32 = 100;
pub const USE_WAVES: u32 = 101;
pub const RESET_COLORS: u32 = 102;
pub const APPLY_COLORS: u32 = 103;
pub const MOVED: u32 = 104;
pub const DISPLAY_PICK: u32 = 112;
pub const DISPLAY_BASE: u32 = 600;
fn address(cell: crate::grid::Cell, multi: bool) -> String {
    let (x, y) = crate::displays::local(cell);
    if multi {
        format!(
            "M{} · {} × {}",
            crate::displays::monitor(cell) + 1,
            x + 1,
            y + 1
        )
    } else {
        format!("{} · {}", x + 1, y + 1)
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Grid,
    Icons,
    Area,
    Waves,
    Colors,
    Presets,
    SavePreset,
    Settings,
    Create,
}

type Color = u32;
type Area = [i32; 4];

#[test]
fn display_selector_and_maps_fit_both_languages_and_scales() {
    let mut e = Engine::new(Default::default(), Default::default(), true);
    e.preview_displays();
    for language in [Language::Cs, Language::En] {
        e.store.language = language;
        for dpi in [96, 120, 144, 168, 192, 216] {
            let frame = Frame::compose(&e, Page::Home, dpi);
            let pick = frame.buttons.iter().find(|b| b.id == DISPLAY_PICK).unwrap();
            assert!(pick.caption.contains(language.get(Portrait)));
            let waves = Frame::compose(&e, Page::Waves, dpi);
            assert!(waves
                .buttons
                .iter()
                .any(|b| b.id == DISPLAY_PICK && b.caption == pick.caption));
            assert!(waves
                .items
                .iter()
                .any(|item| matches!(item, Item::Bitmap(_, _, w, h) if w<h)));
            let maps = previews(&e);
            let [x, y, w, h] = maps[1].1;
            assert!(w < h && maps[0].1[0] + maps[0].1[2] < x);
            assert!(px(y, dpi) > px(pick.area[1] + pick.area[3], dpi));
            assert!(px(x + w, dpi) <= px(428, dpi));
            assert!(px(y + h, dpi) <= px(332, dpi));
        }
    }
}

pub fn fit_grid(area: Area, display: Option<&crate::displays::Display>) -> Area {
    let Some(d) = display.filter(|d| d.portrait) else {
        return area;
    };
    let [x, y, w, h] = area;
    let width = (h * d.grid.width / d.grid.height.max(1)).clamp(74, w);
    [x + (w - width) / 2, y, width, h]
}

// Use the very same rectangles for drawing and hit testing.
pub fn previews(e: &Engine) -> Vec<(usize, Area)> {
    let area = [50, 155, 378, 177];
    if e.displays.len() != 2 {
        return vec![(e.panel, fit_grid(area, e.displays.get(e.panel)))];
    }
    let aspect = |index: usize| {
        let g = e.displays[index].grid;
        (g.width as f64 / g.height.max(1) as f64).clamp(0.5, 2.4)
    };
    let h = (356.0 / (aspect(0) + aspect(1))).min(137.0);
    let widths = [
        (h * aspect(0)).round() as i32,
        (h * aspect(1)).round() as i32,
    ];
    let mut order = [0, 1];
    order.sort_by_key(|&i| (e.displays[i].grid.left, e.displays[i].grid.top));
    let mut x = 50 + (378 - widths.iter().sum::<i32>() - 18) / 2;
    order
        .into_iter()
        .map(|i| {
            let rect = [x, 162 + (137 - h as i32) / 2, widths[i], h as i32];
            x += widths[i] + 18;
            (i, rect)
        })
        .collect()
}
#[derive(Clone, Copy)]
struct Palette {
    bg: Color,
    blue: bool,
    header: Color,
    pressed: Color,
    indicator: Color,
    card: Color,
    ink: Color,
    muted: Color,
    line: Color,
    accent: Color,
    tint: Color,
    link: Color,
    dark: bool,
}
impl Palette {
    fn new(theme: Theme) -> Self {
        Self::resolve(theme, theme == Theme::System && system_dark())
    }
    fn resolve(theme: Theme, system: bool) -> Self {
        let dark = theme == Theme::Dark || (theme == Theme::System && system);
        if dark {
            Self {
                blue: true,
                header: 0x091d40,
                pressed: 0x205791,
                indicator: 0x8bc4ff,
                bg: 0x101621,
                card: 0x192333,
                ink: 0xf2f6ff,
                muted: 0xbdcde4,
                line: 0x435875,
                accent: 0x154989,
                tint: 0x233f60,
                link: 0x9fceff,
                dark,
            }
        } else {
            Self {
                blue: theme != Theme::Light,
                header: 0x0e459c,
                pressed: 0x104ca4,
                indicator: 0x155fd2,
                bg: if theme != Theme::Light {
                    0xe9f2ff
                } else {
                    0xf1f5fb
                },
                card: 0xffffff,
                ink: 0x112746,
                muted: 0x485f7e,
                line: 0xd6e0ef,
                accent: 0x155fd2,
                tint: 0xe6efff,
                link: 0x1157bb,
                dark,
            }
        }
    }
}

enum Item {
    Brand(Area),
    Bitmap(Area, Vec<u32>, i32, i32),
    Box(Area, i32, Color, Color),
    Label(Area, String, i32, i32, Color, u32),
}
#[derive(Clone, Copy)]
enum Style {
    Tab(bool),
    Close,
    Primary,
    Normal,
    Disabled,
    Select,
    Swatch(u32),
    Quiet,
    Choice(bool),
    Switch(bool),
}
struct Button {
    id: u32,
    area: Area,
    caption: String,
    style: Style,
}
struct Frame {
    scale: i32,
    grid_error: Option<crate::i18n::Text>,
    p: Palette,
    colors: [u32; 3],
    items: Vec<Item>,
    buttons: Vec<Button>,
}
thread_local! {static FRAME:RefCell<Option<Frame>>=const{RefCell::new(None)};}

impl Frame {
    fn panel(&mut self, area: Area) {
        self.items
            .push(Item::Box(area, 14, self.p.card, self.p.line));
    }
    fn fill(&mut self, area: Area, r: i32, color: Color) {
        self.items.push(Item::Box(area, r, color, color));
    }
    fn label(&mut self, area: Area, s: impl Into<String>, size: i32, weight: i32, color: Color) {
        self.items
            .push(Item::Label(area, s.into(), size, weight, color, DT_LEFT));
    }
    fn right(&mut self, area: Area, s: impl Into<String>, size: i32, color: Color) {
        self.items
            .push(Item::Label(area, s.into(), size, 500, color, DT_RIGHT));
    }
    fn button(&mut self, id: u32, area: Area, caption: impl Into<String>, style: Style) {
        self.buttons.push(Button {
            id,
            area,
            caption: caption.into(),
            style,
        });
    }
    fn map(
        &mut self,
        [x, y, w, h]: Area,
        spec: crate::grid::GridSpec,
        layout: &crate::model::Layout,
        region: Option<crate::grid::Region>,
        selection: Option<(i32, i32)>,
    ) {
        self.fill([x, y, w, h], 11, 0x103777);
        let (cols, rows) = (spec.columns, spec.rows);
        let (iw, ih) = (w - 20, h - 18);
        let point = |col: i32, row: i32| {
            (
                x + 10 + (2 * col + 1) * iw / (2 * cols),
                y + 9 + (2 * row + 1) * ih / (2 * rows),
            )
        };
        let cells = &layout.icons;
        if let Some(((a, b), (c, d))) = region.and_then(|r| r.bounds(spec)) {
            let ox = a.min(c) * iw / cols;
            let oy = b.min(d) * ih / rows;
            let rw = (a.max(c) + 1) * iw / cols - ox;
            let rh = (b.max(d) + 1) * ih / rows - oy;
            self.items.push(Item::Box(
                [x + 10 + ox, y + 9 + oy, rw, rh],
                5,
                0x126782,
                0x4af0d2,
            ));
            if matches!(region, Some(crate::grid::Region::Custom { .. })) {
                let (u, v) = point(a, b);
                self.fill([u - 7, v - 7, 14, 14], 7, 0xfed48a);
            }
        }
        if let Some((col, row)) = selection {
            let (a, b) = point(col, row);
            self.fill([a - iw / cols / 2, y + 5, iw / cols, h - 10], 3, 0x1957a7);
            self.fill([x + 5, b - ih / rows / 2, w - 10, ih / rows], 3, 0x1957a7);
            self.fill(
                [a - iw / cols / 2, b - ih / rows / 2, iw / cols, ih / rows],
                3,
                0x36d8bf,
            );
        }
        for col in 0..cols {
            for row in 0..rows {
                let (u, v) = point(col, row);
                self.fill([u - 1, v - 1, 2, 2], 1, 0x4072aa);
            }
        }
        let side = (iw / cols)
            .min(ih / rows)
            .min((spec.size / 5).clamp(5, 15))
            .max(2);
        for (id, &(col, row)) in cells {
            if !spec.contains((col, row)) {
                continue;
            }
            let (u, v) = point(col, row);
            self.fill(
                [u - side / 2, v - side / 2, side, side],
                2,
                if selection == Some((col, row)) {
                    0x092e65
                } else {
                    self.colors[layout.state(id)]
                },
            );
        }
    }

    fn wallpaper(&mut self, e: &Engine, edit: bool) {
        let t = |key| e.store.language.get(key);
        let p = self.p;
        self.panel([28, 98, 728, 356]);
        self.label(
            [49, 110, 360, 40],
            t(if edit { ColorPage } else { WaveTitle }),
            19,
            650,
            p.ink,
        );
        let Some(ref l) = e.store.active().map(|l| l.wall_panel(e.panel, &e.live)) else {
            return;
        };
        let palette = if edit {
            e.palette
        } else {
            e.store.palette(e.panel)
        };
        let mut area = if edit {
            [49, 161, 282, 173]
        } else {
            [49, 158, 407, 219]
        };
        let (width, height) = crate::waves::preview_size(e);
        let [x, y, bw, bh] = area;
        let w = bw.min((bh * width / height).max(1));
        let h = bh.min((bw * height / width).max(1));
        area = [x + (bw - w) / 2, y + (bh - h) / 2, w, h];
        let w = px(area[2], self.scale);
        let h = px(area[3], self.scale);
        match crate::waves::preview(e, l, palette, w as usize, h as usize, edit) {
            Ok(pixels) => self.items.push(Item::Bitmap(area, pixels, w, h)),
            Err(err) => {
                self.grid_error = Some(err);
                self.fill(area, 9, p.bg);
            }
        }
        let labels = [SortedLegend, MovedLegend, PendingLegend];
        if edit {
            if e.displays.len() > 1 {
                self.label(
                    [350, 110, 220, 40],
                    e.display_name(e.panel),
                    14,
                    600,
                    p.link,
                );
            }
            self.right([194, 110, 137, 40], t(Demo), 14, p.link);
            self.right([552, 110, 181, 40], t(Saturation), 14, p.muted);
            for (i, key) in labels.into_iter().enumerate() {
                let c = palette.colors[i];
                let y = 160 + 62 * i as i32;
                self.label([352, y, 108, 42], t(key), 15, 600, p.ink);
                self.button(
                    COLOR_FIRST + i as u32,
                    [460, y, 126, 42],
                    format!("#{:06X}", c.rgb),
                    Style::Swatch(c.color()),
                );
                self.button(
                    SAT_FIRST + 2 * i as u32,
                    [597, y, 37, 42],
                    "−",
                    if c.saturation == 0 {
                        Style::Disabled
                    } else {
                        Style::Normal
                    },
                );
                self.items.push(Item::Label(
                    [634, y, 62, 42],
                    format!("{} %", c.saturation),
                    15,
                    600,
                    p.ink,
                    DT_CENTER,
                ));
                self.button(
                    SAT_FIRST + 2 * i as u32 + 1,
                    [696, y, 37, 42],
                    "+",
                    if c.saturation == 100 {
                        Style::Disabled
                    } else {
                        Style::Normal
                    },
                );
            }
            self.button(
                CHOOSE_IMAGE,
                [49, 350, 158, 37],
                t(ChoosePicture),
                Style::Choice(palette.photo.is_some()),
            );
            self.button(
                USE_WAVES,
                [216, 350, 115, 37],
                t(UseWaves),
                Style::Choice(palette.photo.is_none()),
            );
            self.label(
                [49, 391, 278, 34],
                "JPG   ·   PNG   ·   BMP     /     20 MB",
                13,
                500,
                p.muted,
            );
            self.button(
                RESET_COLORS,
                [350, 350, 156, 37],
                t(ResetColors),
                Style::Quiet,
            );
            self.button(CANCEL, [448, 396, 98, 40], t(Cancel), Style::Normal);
            self.button(
                APPLY_COLORS,
                [555, 396, 178, 40],
                t(ApplyColors),
                Style::Primary,
            );
        } else {
            self.right(
                [258, 110, 198, 40],
                t(if e.sample > 0 { Demo } else { WavePreview }),
                14,
                p.link,
            );
            if e.displays.len() > 1 {
                self.button(
                    DISPLAY_PICK,
                    [477, 107, 256, 40],
                    e.display_name(e.panel),
                    Style::Select,
                );
            } else {
                self.right(
                    [485, 110, 248, 40],
                    t(if palette.photo.is_some() {
                        Picture
                    } else {
                        Experimental
                    }),
                    14,
                    p.muted,
                );
            }
            let fresh = l.pending.len();
            let moved = l.moved.len();
            let counts = [l.icons.len() - fresh - moved, moved, fresh];
            for (i, key) in labels.into_iter().enumerate() {
                let y = 155 + 37 * i as i32;
                self.fill([482, y + 11, 14, 14], 7, palette.colors[i].color());
                if i > 0 && counts[i] > 0 {
                    self.button(
                        if i == 1 { MOVED } else { PENDING },
                        [505, y, 158, 35],
                        format!("{}   ›", t(key)),
                        Style::Quiet,
                    );
                } else {
                    self.label([507, y, 175, 36], t(key), 16, 600, p.ink);
                }
                self.right([681, y, 52, 36], counts[i].to_string(), 16, p.ink);
            }
            self.button(
                SORT_ALL,
                [477, 275, 256, 40],
                t(SortedAll),
                if fresh + moved == 0 {
                    Style::Disabled
                } else {
                    Style::Normal
                },
            );
            self.button(
                COLORS,
                [477, 327, 256, 42],
                format!("{}   ›", t(ColorPage)),
                Style::Normal,
            );
            self.button(
                TOGGLE_WAVES,
                [477, 386, 256, 44],
                t(if e.store.waves {
                    DisableWaves
                } else {
                    EnableWaves
                }),
                Style::Primary,
            );
            let spec = l.grid.unwrap_or_default();
            let free = ((spec.columns * spec.rows) as usize).saturating_sub(l.icons.len());
            for (i, n) in SAMPLES.into_iter().enumerate() {
                let (x, width) = if i == 0 {
                    (49, 137)
                } else {
                    (197 + (i as i32 - 1) * 90, 79)
                };
                self.button(
                    SAMPLE_FIRST + i as u32,
                    [x, 390, width, 40],
                    if i == 0 {
                        t(LiveView).to_string()
                    } else {
                        format!("+{n}")
                    },
                    if n > free {
                        Style::Disabled
                    } else {
                        Style::Choice(e.sample == n)
                    },
                );
            }
        }
    }

    fn presets(&mut self, e: &Engine) {
        use crate::grid::Region;
        let t = |key| e.store.language.get(key);
        let p = self.p;
        let selected = e.preset.and_then(|i| e.store.presets.get(i));
        let s = e.selected_settings();
        let grid = s.grid;
        let state = |b| t(if b { On } else { Off }).to_owned();
        self.panel([28, 98, 306, 356]);
        self.panel([348, 98, 408, 356]);
        self.label([49, 110, 256, 40], t(Presets), 19, 650, p.ink);
        self.label([368, 110, 350, 40], t(Contents), 19, 650, p.ink);
        let enabled = if selected.is_some() {
            Style::Normal
        } else {
            Style::Disabled
        };
        self.button(
            PICK_PRESET,
            [49, 159, 264, 42],
            selected
                .map(|p| p.name.as_str())
                .unwrap_or(t(CurrentSettings)),
            Style::Select,
        );
        self.button(NEW_PRESET, [49, 212, 264, 40], t(SavePreset), Style::Normal);
        self.button(
            REPLACE_PRESET,
            [49, 262, 127, 37],
            t(ReplacePreset),
            enabled,
        );
        self.button(DELETE_PRESET, [186, 262, 127, 37], t(RemovePreset), enabled);
        self.fill([49, 311, 264, 1], 0, p.line);
        self.button(IMPORT_PRESET, [49, 324, 127, 38], t(Import), Style::Normal);
        self.button(EXPORT_PRESET, [186, 324, 127, 38], t(Export), Style::Normal);
        self.button(
            APPLY_PRESET,
            [49, 383, 264, 46],
            t(ApplyPreset),
            if s == e.store.settings(e.startup) {
                Style::Disabled
            } else {
                Style::Primary
            },
        );
        let zone = match grid.destination(s.corner) {
            Region::Custom {
                start: (a, b),
                end: (c, d),
            } => format!("{} · {}  →  {} · {}", a + 1, b + 1, c + 1, d + 1),
            Region::UpperRight => t(RightCorner).into(),
            Region::Center => t(CenterZone).into(),
            Region::Nearby => t(NearbyZone).into(),
        };
        let rows = [
            (
                LanguageLabel,
                if s.language == Language::Cs {
                    "Čeština".into()
                } else {
                    "English".into()
                },
            ),
            (Appearance, t(s.theme.label()).into()),
            (
                GridTitle,
                format!(
                    "{} × {}     ·     {} px",
                    grid.columns, grid.rows, grid.size
                ),
            ),
            (Zone, zone),
            (Protection, state(s.protect)),
            (Startup, state(s.start_at_sign_in)),
            (
                Background,
                format!(
                    "{}   ·   {}",
                    if !s.extra_styles.is_empty() {
                        format!("{} × {}", t(Monitor), s.extra_styles.len() + 1)
                    } else {
                        t(if s.style.photo.is_some() {
                            Picture
                        } else {
                            WaveTitle
                        })
                        .to_string()
                    },
                    state(s.waves)
                ),
            ),
        ];
        for (i, (key, val)) in rows.into_iter().enumerate() {
            let y = 151 + 35 * i as i32;
            self.label([368, y, 188, 33], t(key), 14, 500, p.muted);
            self.right([551, y, 183, 33], val, 14, p.ink);
            self.fill([368, y + 33, 366, 1], 0, p.line);
        }
        for (i, c) in s.palette(e.panel).colors.into_iter().enumerate() {
            let x = 370 + 126 * i as i32;
            self.fill([x, 412, 16, 16], 8, c.color());
            self.label(
                [x + 26, 402, 86, 36],
                format!("{} %", c.saturation),
                14,
                600,
                p.ink,
            );
        }
    }
    fn compose(e: &Engine, page: Page, scale: i32) -> Self {
        let p = Palette::new(e.store.theme);
        let mut f = Self {
            scale,
            grid_error: None,
            colors: e.store.palette(e.panel).colors.map(|c| c.color()),
            p,
            items: vec![],
            buttons: vec![],
        };
        let lang = e.store.language;
        let t = |key| lang.get(key);
        f.fill([0, 0, WIDTH, HEIGHT], 0, p.bg);
        f.fill([0, 0, WIDTH, 74], 0, if p.blue { p.header } else { p.card });
        f.fill([0, 73, WIDTH, 1], 0, p.line);
        f.items.push(Item::Brand([27, 17, 40, 40]));
        f.label(
            [79, 14, 221, 45],
            t(Title),
            22,
            650,
            if p.blue { 0xffffff } else { p.ink },
        );
        f.button(
            HOME,
            [273, 17, 110, 40],
            t(Overview),
            Style::Tab(matches!(page, Page::Home | Page::Create)),
        );
        f.button(
            GRID,
            [387, 17, 87, 40],
            t(GridTitle),
            Style::Tab(page == Page::Grid),
        );
        f.button(
            ICONS,
            [478, 17, 74, 40],
            t(Visibility),
            Style::Tab(page == Page::Icons),
        );
        f.button(
            ZONE,
            [556, 17, 74, 40],
            t(Zone),
            Style::Tab(page == Page::Area),
        );
        f.button(
            CONFIG,
            [641, 17, 115, 40],
            t(Settings),
            Style::Tab(matches!(
                page,
                Page::Settings | Page::Waves | Page::Colors | Page::Presets | Page::SavePreset
            )),
        );
        match page {
            Page::Home => {
                f.panel([28, 98, 422, 356]);
                f.panel([468, 98, 288, 356]);
                let panel = e.store.active().map(|l| l.panel(e.panel));
                let current = panel.as_ref();
                if e.displays.len() > 1 {
                    f.button(
                        DISPLAY_PICK,
                        [50, 109, 250, 39],
                        e.display_name(e.panel),
                        Style::Select,
                    );
                } else {
                    f.label([50, 114, 260, 34], e.display_name(e.panel), 18, 600, p.ink);
                }
                let profile = current.map(|l| l.title(lang)).unwrap_or("—");
                if let Some(layout) = current {
                    let spec = layout.grid.unwrap_or_default();
                    f.right(
                        [313, 114, 115, 34],
                        lang.icons(layout.icons.len()),
                        14,
                        p.muted,
                    );
                    if e.displays.len() == 2 && e.store.active().is_some_and(|l| l.extra.len() == 1)
                    {
                        let full = e.store.active().unwrap();
                        for (i, area) in previews(e) {
                            let [x, y, w, h] = area;
                            let display = full.panel(i);
                            let s = display.grid.unwrap_or_default();
                            let selected = e.panel == i;
                            if selected {
                                f.fill([x - 4, y - 4, w + 8, h + 8], 14, p.link);
                            }
                            f.colors = e.store.palette(i).colors.map(|c| c.color());
                            f.map(
                                area,
                                s,
                                &display,
                                (i == 0).then(|| s.destination(e.store.corner)),
                                None,
                            );
                            f.colors = e.store.palette(e.panel).colors.map(|c| c.color());
                            let label = if i == 0 {
                                format!("1  ·  {}", t(PrimaryDisplay))
                            } else {
                                "2".into()
                            };
                            f.items.push(Item::Label(
                                [x - 5, y + h + 5, w + 10, 25],
                                label,
                                13,
                                600,
                                if selected { p.link } else { p.muted },
                                DT_CENTER,
                            ));
                        }
                    } else {
                        f.map(
                            previews(e)[0].1,
                            spec,
                            layout,
                            (e.panel == 0).then(|| spec.destination(e.store.corner)),
                            None,
                        );
                    }
                    f.label(
                        [50, 338, 140, 38],
                        format!("{} × {}   ·   {} px", spec.columns, spec.rows, spec.size),
                        14,
                        600,
                        p.ink,
                    );
                    f.right(
                        [186, 338, 242, 38],
                        format!(
                            "{}  {}",
                            t(if layout.pending.is_empty() && layout.moved.is_empty() {
                                SavedAt
                            } else {
                                LastChange
                            }),
                            layout.stamp
                        ),
                        13,
                        p.muted,
                    );
                } else {
                    f.label([50, 212, 345, 60], t(Empty), 15, 500, p.muted);
                }
                f.button(IMPORT, [50, 391, 183, 42], t(Import), Style::Normal);
                f.button(EXPORT, [245, 391, 183, 42], t(Export), Style::Normal);
                f.label([490, 114, 244, 34], t(ActiveProfile), 18, 600, p.ink);
                f.button(PROFILE, [490, 163, 244, 43], profile, Style::Select);
                f.button(
                    NEW,
                    [490, 214, 244, 38],
                    format!("＋  {}", t(NewProfile)),
                    Style::Quiet,
                );
                f.fill([490, 266, 244, 1], 0, p.line);
                f.button(UPDATE, [490, 285, 244, 44], t(Update), Style::Primary);
                f.button(RESTORE, [490, 339, 244, 44], t(Restore), Style::Normal);
                f.button(HISTORY, [490, 393, 244, 40], t(History), Style::Quiet);
            }
            Page::Grid => {
                let spec = e.draft.spec();
                f.panel([28, 98, 728, 356]);
                f.label(
                    [49, 109, 245, 40],
                    if e.displays.len() > 1 {
                        e.display_name(e.panel)
                    } else {
                        t(GridSetup).to_string()
                    },
                    18,
                    650,
                    p.ink,
                );
                f.right([277, 109, 456, 40], t(GridPick), 14, p.muted);
                let (x, y) = e.draft.selected;
                let cells = &e.draft.layout.icons;
                f.map(
                    fit_grid(GRID_BOX, e.displays.get(e.panel)),
                    spec,
                    &e.draft.layout,
                    None,
                    Some((x, y)),
                );
                let label = cells
                    .iter()
                    .find(|(_, cell)| **cell == (x, y))
                    .map(|(id, _)| e.name(id))
                    .unwrap_or(t(EmptyCell));
                f.label(
                    [49, 338, 358, 34],
                    format!("{} · {}   /   {}", x + 1, y + 1, label),
                    14,
                    600,
                    p.ink,
                );
                f.label([49, 386, 154, 42], t(IconSize), 15, 600, p.ink);
                f.button(48, [212, 386, 42, 42], "−", Style::Normal);
                f.items.push(Item::Label(
                    [254, 386, 104, 42],
                    format!("{} px", spec.size),
                    16,
                    600,
                    p.ink,
                    DT_CENTER,
                ));
                f.button(49, [358, 386, 42, 42], "+", Style::Normal);
                for (i, (key, value, max, before, after, remove, a, b)) in [
                    (Column, x, spec.columns, LEFT_OF, 45, 44, LeftOf, RightOf),
                    (Row, y, spec.rows, ABOVE, 47, 46, Above, Below),
                ]
                .into_iter()
                .enumerate()
                {
                    let top = 154 + i as i32 * 104;
                    f.label(
                        [432, top, 301, 30],
                        format!("{}  {} / {}", t(key), value + 1, max),
                        16,
                        600,
                        p.ink,
                    );
                    f.button(before, [432, top + 36, 91, 40], t(a), Style::Normal);
                    f.button(after, [530, top + 36, 91, 40], t(b), Style::Normal);
                    f.button(remove, [628, top + 36, 105, 40], t(Remove), Style::Quiet);
                }
                if e.displays
                    .get(e.panel)
                    .is_none_or(|d| spec.effective_size(d.grid) != Ok(spec.size))
                {
                    f.grid_error = Some(TooDense);
                }
                f.button(CANCEL, [432, 386, 100, 42], t(Cancel), Style::Normal);
                f.button(
                    APPLY,
                    [540, 386, 193, 42],
                    t(Apply),
                    if f.grid_error.is_some() {
                        Style::Disabled
                    } else {
                        Style::Primary
                    },
                );
            }
            Page::Area => {
                use crate::grid::Region;
                f.panel([28, 98, 728, 356]);
                f.label(
                    [49, 109, 190, 40],
                    t(if matches!(e.region, Region::Custom { .. }) {
                        CustomZone
                    } else {
                        ZoneTitle
                    }),
                    19,
                    650,
                    p.ink,
                );
                f.right(
                    [215, 109, 518, 40],
                    t(if e.anchor.is_some() {
                        ZoneEnd
                    } else {
                        ZoneHelp
                    }),
                    14,
                    p.muted,
                );
                if let Some(layout) = e.store.active() {
                    let spec = e.store.spec();
                    let zone = e.region;
                    f.colors = e.store.palette(0).colors.map(|c| c.color());
                    f.map(
                        fit_grid(ZONE_BOX, e.displays.first()),
                        spec,
                        layout,
                        Some(zone),
                        None,
                    );
                    if let Some(((a, b), (c, d))) = zone.bounds(spec) {
                        let w = (a - c).abs() + 1;
                        let h = (b - d).abs() + 1;
                        let n = layout
                            .icons
                            .values()
                            .filter(|&&pos| zone.contains(spec, pos))
                            .count();
                        f.label(
                            [49, 385, 407, 40],
                            format!(
                                "{} × {}     ·     {}  {} / {}",
                                w,
                                h,
                                t(ZoneFree),
                                w * h - n as i32,
                                w * h
                            ),
                            15,
                            600,
                            p.ink,
                        );
                    } else {
                        f.label([49, 385, 407, 40], t(NearbyZone), 15, 600, p.ink);
                    }
                    for (i, (id, label, r)) in [
                        (TOPRIGHT, RightCorner, Region::UpperRight),
                        (CENTER, CenterZone, Region::Center),
                        (NEAR, NearbyZone, Region::Nearby),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        f.button(
                            id,
                            [477, 160 + i as i32 * 52, 256, 42],
                            t(label),
                            Style::Choice(r == zone),
                        );
                    }
                    f.button(
                        WAVES,
                        [477, 320, 256, 44],
                        format!("{}   ›", t(Background)),
                        Style::Quiet,
                    );
                    f.button(CANCEL, [477, 385, 92, 42], t(Cancel), Style::Normal);
                    f.button(
                        APPLY_ZONE,
                        [577, 385, 156, 42],
                        t(ApplyZone),
                        Style::Primary,
                    );
                }
            }
            Page::Waves | Page::Colors => f.wallpaper(e, page == Page::Colors),
            Page::Presets => f.presets(e),
            Page::Icons => {
                f.panel([28, 98, 728, 356]);
                f.label([49, 110, 194, 40], t(IconList), 19, 650, p.ink);
                let layout = e.store.active();
                let hidden = layout.map(|l| &l.hidden);
                f.button(
                    ALL,
                    [244, 111, 101, 37],
                    t(All),
                    Style::Choice(e.filter == IconFilter::All),
                );
                for (id, kind, key, x, w, n) in [
                    (
                        PENDING,
                        IconFilter::Pending,
                        Unsorted,
                        352,
                        107,
                        layout.map_or(0, |l| l.pending.len()),
                    ),
                    (
                        MOVED,
                        IconFilter::Moved,
                        MovedLegend,
                        466,
                        140,
                        layout.map_or(0, |l| l.moved.len()),
                    ),
                    (
                        HIDDEN,
                        IconFilter::Hidden,
                        Hidden,
                        613,
                        120,
                        hidden.map_or(0, |h| h.len()),
                    ),
                ] {
                    f.button(
                        id,
                        [x, 111, w, 37],
                        format!("{} ({})", t(key), n),
                        Style::Choice(e.filter == kind),
                    );
                }
                let ids = e.icon_ids();
                f.label([49, 155, 103, 34], t(SearchIcons), 14, 600, p.muted);
                f.items
                    .push(Item::Box([151, 155, 341, 34], 7, p.bg, p.line));
                if e.query.is_empty() {
                    f.right([423, 155, 59, 34], "Ctrl+F", 13, p.muted);
                } else {
                    f.button(CLEAR_QUERY, [455, 155, 37, 34], "×", Style::Normal);
                }
                if e.filter == IconFilter::Moved && e.query.is_empty() && ids.len() > 1 {
                    f.button(BACK_ALL, [582, 155, 151, 34], t(PutBackAll), Style::Normal);
                } else {
                    f.right([501, 155, 232, 34], lang.icons(ids.len()), 14, p.muted);
                }
                let pages = ids.len().div_ceil(PER_PAGE).max(1);
                let page_no = e.icon_page.min(pages - 1);
                if ids.is_empty() {
                    f.label(
                        [49, 235, 665, 42],
                        t(if !e.query.is_empty() {
                            NoResults
                        } else {
                            match e.filter {
                                IconFilter::Hidden => NoHidden,
                                IconFilter::All => Empty,
                                IconFilter::Pending => NoPending,
                                IconFilter::Moved => EmptyFilter,
                            }
                        }),
                        15,
                        500,
                        p.muted,
                    );
                }
                for (i, id) in ids
                    .iter()
                    .skip(page_no * PER_PAGE)
                    .take(PER_PAGE)
                    .enumerate()
                {
                    let y = 198 + 49 * i as i32;
                    let off = hidden.is_some_and(|h| h.contains_key(*id));
                    f.fill([49, y, 684, 1], 0, p.line);
                    let state = layout.map_or(0, |l| l.state(id));
                    let unsorted = state != 0;
                    f.fill(
                        [51, y + 19, 11, 11],
                        3,
                        if off {
                            p.line
                        } else {
                            let panel = layout
                                .and_then(|l| l.icons.get(*id))
                                .map_or(0, |cell| crate::displays::monitor(*cell));
                            e.store.palette(panel).colors[state].color()
                        },
                    );

                    let multi = e.displays.len() > 1;
                    let info = if off {
                        t(Hidden).to_string()
                    } else if let Some((col, row)) = e.store.active().and_then(|l| l.icons.get(*id))
                    {
                        address((*col, *row), multi)
                    } else {
                        String::new()
                    };
                    if unsorted {
                        let origin = layout.and_then(|l| l.origins.get(*id));
                        let desc = if let Some(o) = origin {
                            format!("{}   →   {}", address(o.cell, multi), info)
                        } else if state == 1 {
                            format!("{}    ·    {}", info, t(OldPosition))
                        } else {
                            format!("{}    ·    {}", t(PendingLegend), info)
                        };
                        f.label(
                            [77, y + 2, if origin.is_some() { 262 } else { 371 }, 24],
                            e.name(id),
                            15,
                            600,
                            p.ink,
                        );
                        f.label([77, y + 25, 371, 21], desc, 13, 500, p.muted);
                        if origin.is_some() {
                            f.button(
                                BACK_FIRST + i as u32,
                                [349, y + 7, 107, 35],
                                t(PutBack),
                                Style::Normal,
                            );
                        }
                        f.button(
                            SORT_FIRST + i as u32,
                            [460, y + 7, 122, 35],
                            t(Sorted),
                            Style::Quiet,
                        );
                    } else {
                        f.label([77, y + 3, 351, 42], e.name(id), 15, 550, p.ink);
                        f.right([430, y + 3, 137, 42], info, 14, p.muted);
                    }
                    f.button(
                        FIRST_ICON + i as u32,
                        [593, y + 7, 140, 35],
                        t(if off { ShowIcon } else { HideIcon }),
                        if off { Style::Primary } else { Style::Normal },
                    );
                }
                f.button(
                    PREV_PAGE,
                    [399, 474, 122, 37],
                    t(PreviousPage),
                    if page_no == 0 {
                        Style::Disabled
                    } else {
                        Style::Normal
                    },
                );
                f.items.push(Item::Label(
                    [521, 474, 93, 37],
                    format!("{} / {}", page_no + 1, pages),
                    14,
                    600,
                    p.muted,
                    DT_CENTER,
                ));
                f.button(
                    NEXT_PAGE,
                    [614, 474, 120, 37],
                    t(NextPage),
                    if page_no + 1 == pages {
                        Style::Disabled
                    } else {
                        Style::Normal
                    },
                );
            }
            Page::Settings => {
                f.panel([28, 98, 728, 356]);
                for (i, (title, help)) in [
                    (LanguageLabel, LanguageHelp),
                    (Appearance, AppearanceHelp),
                    (Protection, ProtectionHelp),
                    (Background, WaveHelp),
                    (Startup, StartupHelp),
                ]
                .into_iter()
                .enumerate()
                {
                    let y = 99 + i as i32 * 71;
                    if i > 0 {
                        f.fill([51, y, 682, 1], 0, p.line);
                    }
                    f.label([52, y + 10, 394, 26], t(title), 16, 600, p.ink);
                    f.label([52, y + 35, 430, 23], t(help), 14, 400, p.muted);
                }
                f.button(
                    CS,
                    [479, 115, 123, 40],
                    "Čeština",
                    Style::Choice(lang == Language::Cs),
                );
                f.button(
                    EN,
                    [610, 115, 123, 40],
                    "English",
                    Style::Choice(lang == Language::En),
                );
                f.button(
                    THEME,
                    [479, 186, 254, 40],
                    t(e.store.theme.label()),
                    Style::Select,
                );
                f.button(
                    WAVES,
                    [479, 328, 254, 40],
                    format!("{}   ›", t(WaveTitle)),
                    Style::Normal,
                );
                for (i, (id, on)) in [(PROTECT, e.store.protect), (STARTUP, e.startup)]
                    .into_iter()
                    .enumerate()
                {
                    f.button(
                        id,
                        [578, 257 + i as i32 * 142, 155, 40],
                        t(if on { On } else { Off }),
                        Style::Switch(on),
                    );
                }
            }
            Page::Create | Page::SavePreset => {
                f.panel([28, 98, 728, 356]);
                f.label(
                    [62, 125, 660, 38],
                    t(if page == Page::SavePreset {
                        NewPreset
                    } else {
                        NewProfile
                    }),
                    23,
                    650,
                    p.ink,
                );
                f.label(
                    [62, 166, 660, 30],
                    t(if page == Page::SavePreset {
                        PresetHelp
                    } else {
                        NewHint
                    }),
                    16,
                    400,
                    p.muted,
                );
                f.label([62, 217, 660, 30], t(ProfileName), 15, 600, p.ink);
                f.button(CANCEL, [360, 366, 164, 44], t(Cancel), Style::Normal);
                f.button(CREATE, [536, 366, 186, 44], t(Create), Style::Primary);
            }
        }
        f.panel([28, 465, 728, 55]);
        let local = page == Page::Grid && (!e.draft_undo.is_empty() || !e.draft_redo.is_empty());
        let (undo, redo) = if local {
            (!e.draft_undo.is_empty(), !e.draft_redo.is_empty())
        } else {
            (!e.store.undo.is_empty(), !e.store.redo.is_empty())
        };
        f.button(
            UNDO,
            [45, 474, 117, 37],
            format!("←  {}", t(Undo)),
            if undo { Style::Normal } else { Style::Disabled },
        );
        f.button(
            REDO,
            [172, 474, 125, 37],
            format!("{}  →", t(Redo)),
            if redo { Style::Normal } else { Style::Disabled },
        );
        if page == Page::Home
            && e.store
                .active()
                .is_some_and(|l| !l.moved.is_empty() || !l.pending.is_empty())
        {
            let l = e.store.active().unwrap();
            for (id, x, w, label, n, color) in [
                (MOVED, 384, 181, MovedLegend, l.moved.len(), f.colors[1]),
                (
                    PENDING,
                    574,
                    159,
                    PendingLegend,
                    l.pending.len(),
                    f.colors[2],
                ),
            ] {
                if n > 0 {
                    f.button(
                        id,
                        [x, 474, w, 37],
                        format!("{} ({})   ›", t(label), n),
                        Style::Swatch(color),
                    );
                }
            }
        } else if page == Page::Settings {
            f.button(
                PRESETS,
                [457, 474, 276, 37],
                format!("{}   ›", t(Presets)),
                Style::Primary,
            );
        } else if page == Page::Waves {
            f.button(
                ZONE,
                [477, 474, 256, 37],
                format!("{}   ›", t(Zone)),
                Style::Quiet,
            );
        } else if page == Page::Presets {
            f.button(
                CANCEL,
                [477, 474, 256, 37],
                format!("←   {}", t(Settings)),
                Style::Quiet,
            );
        } else if page != Page::Icons {
            let s = if page == Page::Grid {
                e.draft.spec()
            } else if page == Page::Colors {
                e.store
                    .active()
                    .and_then(|l| l.spec_at(e.panel))
                    .unwrap_or_default()
            } else {
                e.store.spec()
            };
            let profile = e.store.active().map(|l| l.title(lang)).unwrap_or("—");
            f.right(
                [310, 474, 422, 37],
                if page == Page::Area && e.displays.len() > 1 {
                    t(PrimaryZone).to_string()
                } else if page == Page::Home && e.displays.len() > 1 {
                    format!("{}   ·   {}", profile, t(SetupHintShort))
                } else {
                    format!("{}    ·    {} × {}", profile, s.columns, s.rows)
                },
                15,
                p.muted,
            );
        }
        let status = e.status();
        let dot = if status == Protected {
            if p.dark {
                0x46d5a5
            } else {
                0x078969
            }
        } else {
            0xe69d2c
        };
        f.fill([29, 543, 10, 10], 5, dot);
        f.label([49, 530, 165, 36], t(status), 14, 600, p.ink);
        let hint = if page == Page::Area {
            if e.anchor.is_some() {
                FirstCorner
            } else {
                ZoneHint
            }
        } else if page == Page::Colors {
            PaletteHint
        } else if page == Page::Presets {
            PresetHint
        } else if page == Page::Waves && e.sample > 0 {
            SampleHint
        } else if page == Page::Waves && e.displays.len() > 1 {
            DisplayWaveHint
        } else if page == Page::Waves {
            WaveHint
        } else if page == Page::Icons {
            if e.filter == IconFilter::Moved {
                MovedHint
            } else if !e.query.is_empty() {
                SearchHint
            } else if e.store.active().is_some_and(|l| !l.hidden.is_empty()) {
                HiddenHint
            } else {
                IconHint
            }
        } else if page == Page::Grid {
            if local {
                PreviewHint
            } else {
                GridHint
            }
        } else if e.smaller {
            AutoSize
        } else if page == Page::Settings {
            TrayHint
        } else if page == Page::Home && e.store.protect {
            SetupHint
        } else if e.store.protect {
            Hint
        } else {
            PausedHint
        };
        let message = f
            .grid_error
            .or(e.notice.map(|n| n.0))
            .or(e.issue)
            .unwrap_or(hint);
        f.right([210, 530, 545, 36], t(message), 14, p.muted);
        f
    }
}

fn bgr(c: Color) -> u32 {
    c.swap_bytes() >> 8
}
pub fn px(v: i32, dpi: i32) -> i32 {
    (v * dpi + 48) / 96
}

struct Canvas {
    dc: HDC,
    dpi: i32,
}
impl Canvas {
    unsafe fn draw(&self, item: &Item) {
        let dc = self.dc;
        let a = match item {
            Item::Brand(a) | Item::Box(a, ..) | Item::Label(a, ..) | Item::Bitmap(a, ..) => a,
        };
        let [x, y, w, h] = a.map(|v| px(v, self.dpi));
        let mut r = RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        match item {
            Item::Brand(_) => {
                DrawIconEx(
                    dc,
                    x,
                    y,
                    crate::shell::icon(w),
                    w,
                    h,
                    0,
                    null_mut(),
                    DI_NORMAL,
                );
            }
            Item::Bitmap(_, pixels, bw, bh) => {
                let mut info: BITMAPINFO = zeroed();
                info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                info.bmiHeader.biWidth = *bw;
                info.bmiHeader.biHeight = -*bh;
                info.bmiHeader.biPlanes = 1;
                info.bmiHeader.biBitCount = 32;
                StretchDIBits(
                    dc,
                    x,
                    y,
                    w,
                    h,
                    0,
                    0,
                    *bw,
                    *bh,
                    pixels.as_ptr().cast(),
                    &info,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                );
            }
            Item::Box(_, radius, fill, line) => {
                let brush = GetStockObject(DC_BRUSH);
                let old = SelectObject(dc, brush);
                let pen = SelectObject(dc, GetStockObject(DC_PEN));
                SetDCBrushColor(dc, bgr(*fill));
                SetDCPenColor(dc, bgr(*line));
                let diameter = px(2 * radius, self.dpi);
                if diameter > 0 {
                    RoundRect(dc, x, y, x + w, y + h, diameter, diameter);
                } else {
                    FillRect(dc, &r, brush);
                }
                SelectObject(dc, old);
                SelectObject(dc, pen);
            }
            Item::Label(_, s, size, weight, color, align) => {
                let font = make_font(*size, *weight, self.dpi);
                let old = SelectObject(dc, font);
                SetTextColor(dc, bgr(*color));
                SetBkMode(dc, TRANSPARENT as i32);
                DrawTextW(
                    dc,
                    wide(s).as_ptr(),
                    -1,
                    &mut r,
                    *align | DT_NOPREFIX | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
                );
                SelectObject(dc, old);
                DeleteObject(font);
            }
        }
    }

    unsafe fn button(&self, b: &Button, p: Palette, state: u32) {
        let [_, _, w, h] = b.area;
        let area = [0, 0, w, h];
        let (mut bg, mut border, color) = match b.style {
            Style::Disabled => (p.bg, p.bg, p.muted),
            Style::Primary | Style::Choice(true) => {
                (p.accent, if p.dark { 0x669dd8 } else { p.accent }, 0xffffff)
            }
            Style::Tab(true) if p.dark => (p.tint, p.indicator, p.ink),
            Style::Tab(true) if p.blue => (p.card, p.card, p.link),
            Style::Close | Style::Tab(false) if p.blue => (p.header, p.header, 0xe6f2ff),
            Style::Tab(true) => (p.tint, p.tint, p.link),
            Style::Close | Style::Tab(false) => (p.card, p.card, p.muted),
            Style::Swatch(_) | Style::Select | Style::Normal | Style::Choice(false) => {
                (p.card, p.line, p.ink)
            }
            Style::Quiet | Style::Switch(_) => (p.card, p.card, p.link),
        };
        if state & ODS_SELECTED != 0 {
            bg = if bg == p.accent
                || (p.blue && matches!(b.style, Style::Tab(false) | Style::Close))
            {
                p.pressed
            } else {
                p.tint
            };
        }
        if state & ODS_FOCUS != 0 && state & ODS_NOFOCUSRECT == 0 {
            border = if bg == p.accent || bg == p.header || bg == p.pressed {
                0xffffff
            } else {
                p.link
            };
        }
        let background = if p.blue && matches!(b.style, Style::Tab(_) | Style::Close) {
            p.header
        } else {
            p.card
        };
        self.draw(&Item::Box(area, 0, background, background));
        self.draw(&Item::Box(area, 8, bg, border));
        let (text_area, align) = match b.style {
            Style::Swatch(c) => {
                self.draw(&Item::Box([10, (h - 22) / 2, 22, 22], 5, c, p.line));
                ([34, 0, w - 37, h], DT_CENTER)
            }
            Style::Select => {
                self.draw(&Item::Label(
                    [w - 37, 0, 29, h],
                    "⌄".into(),
                    21,
                    600,
                    p.muted,
                    DT_CENTER,
                ));
                ([14, 0, w - 55, h], DT_LEFT)
            }
            Style::Switch(on) => {
                let track = if on {
                    p.indicator
                } else if p.dark {
                    0x61728a
                } else {
                    p.muted
                };
                let dot = if p.dark && on { p.header } else { 0xffffff };
                self.draw(&Item::Box([w - 46, 8, 46, 24], 12, track, track));
                self.draw(&Item::Box(
                    [w - if on { 21 } else { 43 }, 11, 18, 18],
                    9,
                    dot,
                    dot,
                ));
                ([0, 0, w - 60, h], DT_RIGHT)
            }
            _ => (area, DT_CENTER),
        };
        self.draw(&Item::Label(
            text_area,
            if matches!(b.style, Style::Close) {
                "×".into()
            } else {
                b.caption.clone()
            },
            if matches!(b.style, Style::Close) {
                25
            } else {
                15
            },
            600,
            color,
            align,
        ));
    }
}

unsafe fn make_font(size: i32, weight: i32, scale: i32) -> HFONT {
    CreateFontW(
        -px(size, scale),
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        0,
        0,
        CLEARTYPE_QUALITY as u32,
        0,
        w!("Segoe UI"),
    )
}

pub unsafe fn paint(hwnd: HWND) {
    let mut ps = zeroed();
    let dc = BeginPaint(hwnd, &mut ps);
    FRAME.with_borrow(|cell| {
        if let Some(f) = cell {
            let mem = CreateCompatibleDC(dc);
            let mut rect = zeroed();
            GetClientRect(hwnd, &mut rect);
            let (w, h) = (rect.right.max(1), rect.bottom.max(1));
            let bmp = CreateCompatibleBitmap(dc, w, h);
            let old = SelectObject(mem, bmp);
            let canvas = Canvas {
                dc: mem,
                dpi: f.scale,
            };
            for item in &f.items {
                canvas.draw(item);
            }
            BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old);
            DeleteObject(bmp);
            DeleteDC(mem);
        }
    });
    EndPaint(hwnd, &ps);
}

pub unsafe fn edit_brush(dc: HDC) -> LRESULT {
    FRAME.with_borrow(|cell| {
        let Some(f) = cell else {
            return 0;
        };
        let bg = bgr(f.p.bg);
        SetTextColor(dc, bgr(f.p.ink));
        SetBkColor(dc, bg);
        SetDCBrushColor(dc, bg);
        GetStockObject(DC_BRUSH) as LRESULT
    })
}
pub unsafe fn draw_button(draw: &DRAWITEMSTRUCT) {
    FRAME.with_borrow(|cell| {
        if let Some(f) = cell {
            if let Some(b) = f.buttons.iter().find(|b| b.id == draw.CtlID) {
                Canvas {
                    dc: draw.hDC,
                    dpi: f.scale,
                }
                .button(b, f.p, draw.itemState);
            }
        }
    });
}
unsafe fn present(hwnd: HWND, frame: Frame, title: &str, ids: impl Iterator<Item = u32>) {
    let dpi = frame.scale;
    let dark = frame.p.dark as i32;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
        (&dark as *const i32).cast(),
        4,
    );
    SetWindowTextW(hwnd, wide(title).as_ptr());
    FRAME.with(|cell| {
        cell.replace(Some(frame));
    });
    FRAME.with_borrow(|cell| {
        let f = cell.as_ref().unwrap();
        for id in ids {
            let mut ctl = GetDlgItem(hwnd, id as i32);
            if let Some(b) = f.buttons.iter().find(|b| b.id == id) {
                let [x, y, w, h] = b.area.map(|v| px(v, dpi));
                let label = wide(&b.caption);
                if ctl.is_null() {
                    ctl = CreateWindowExW(
                        0,
                        w!("BUTTON"),
                        label.as_ptr(),
                        WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32,
                        x,
                        y,
                        w,
                        h,
                        hwnd,
                        id as usize as _,
                        null_mut(),
                        std::ptr::null(),
                    );
                } else {
                    MoveWindow(ctl, x, y, w, h, 0);
                    SetWindowTextW(ctl, label.as_ptr());
                }
                windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(
                    ctl,
                    (!matches!(b.style, Style::Disabled)) as i32,
                );
                ShowWindow(ctl, SW_SHOWNA);
                InvalidateRect(ctl, std::ptr::null(), 0);
            } else if !ctl.is_null() {
                ShowWindow(ctl, SW_HIDE);
            }
        }
    });
    InvalidateRect(hwnd, std::ptr::null(), 0);
}

pub unsafe fn refresh_quick(hwnd: HWND, data: crate::quick::Snapshot, scale: i32) {
    use crate::{
        quick::{MINIMAL, WIDTH},
        shell::{OPEN, QUIT},
    };
    let p = Palette::new(data.theme);
    let mut f = Frame {
        scale,
        p,
        grid_error: None,
        colors: [0; 3],
        items: vec![],
        buttons: vec![],
    };
    let t = |key| data.lang.get(key);
    f.fill([0, 0, WIDTH, data.height()], 0, p.card);
    f.fill([0, 0, WIDTH, 74], 0, if p.blue { p.header } else { p.card });
    f.fill([0, 73, WIDTH, 1], 0, p.line);
    f.items.push(Item::Brand([16, 17, 40, 40]));
    f.label(
        [66, 10, 196, 29],
        t(Title),
        19,
        650,
        if p.blue { 0xffffff } else { p.ink },
    );
    f.label(
        [66, 39, 196, 23],
        data.profile,
        14,
        400,
        if p.blue { 0xd4eaff } else { p.muted },
    );
    f.button(CANCEL, [266, 18, 36, 36], t(ClosePanel), Style::Close);
    f.button(UPDATE, [16, 90, 284, 40], t(Update), Style::Primary);
    f.button(RESTORE, [16, 140, 284, 40], t(Restore), Style::Normal);
    f.fill([16, 195, 284, 1], 0, p.line);
    if data.hidden {
        f.button(OPEN, [16, 201, 284, 40], t(OpenApp), Style::Quiet);
        f.button(
            MINIMAL,
            [16, 245, 284, 40],
            t(if data.guard_only {
                ResumeApp
            } else {
                OnlyGuard
            }),
            Style::Normal,
        );
        f.button(QUIT, [16, 289, 284, 40], t(ExitAll), Style::Quiet);
    } else {
        f.button(OPEN, [16, 201, 158, 40], t(OpenApp), Style::Quiet);
        f.button(QUIT, [198, 201, 102, 40], t(Exit), Style::Quiet);
    }
    present(
        hwnd,
        f,
        t(Quick),
        [CANCEL, UPDATE, RESTORE, OPEN, MINIMAL, QUIT].into_iter(),
    );
}

pub unsafe fn refresh(hwnd: HWND, e: &Engine, page: Page, dpi: i32) {
    let frame = Frame::compose(e, page, dpi);
    present(
        hwnd,
        frame,
        e.store.language.get(Title),
        (HOME..EDIT).chain([UPDATE]).chain(GRID..=DISPLAY_PICK),
    );
    let mut search = GetDlgItem(hwnd, SEARCH as i32);
    if page == Page::Icons {
        let [x, y, w, h] = [160, 161, 257, 23].map(|n| px(n, dpi));
        if search.is_null() {
            search = CreateWindowExW(
                0,
                w!("EDIT"),
                wide(&e.query).as_ptr(),
                WS_CHILD | WS_TABSTOP | WS_VISIBLE | ES_AUTOHSCROLL as u32,
                x,
                y,
                w,
                h,
                hwnd,
                SEARCH as usize as _,
                null_mut(),
                std::ptr::null(),
            );
            SendMessageW(search, EM_SETLIMITTEXT, 128, 0);
        }
        let old = SendMessageW(search, WM_GETFONT, 0, 0);
        MoveWindow(search, x, y, w, h, 1);
        SendMessageW(search, WM_SETFONT, make_font(16, 400, dpi) as usize, 1);
        if old != 0 {
            DeleteObject(old as _);
        }
    } else if !search.is_null() {
        let font = SendMessageW(search, WM_GETFONT, 0, 0);
        DestroyWindow(search);
        DeleteObject(font as _);
    }
    let mut edit = GetDlgItem(hwnd, EDIT as i32);
    if matches!(page, Page::Create | Page::SavePreset) {
        let [x, y, w, h] = [62, 256, 660, 38].map(|v| px(v, dpi));
        let new = edit.is_null();
        if new {
            edit = CreateWindowExW(
                WS_EX_CLIENTEDGE,
                w!("EDIT"),
                w!(""),
                WS_CHILD | WS_TABSTOP | WS_VISIBLE | ES_AUTOHSCROLL as u32,
                x,
                y,
                w,
                h,
                hwnd,
                EDIT as usize as _,
                null_mut(),
                std::ptr::null(),
            );
            SendMessageW(edit, EM_SETLIMITTEXT, 48, 0);
        }
        let old = SendMessageW(edit, WM_GETFONT, 0, 0);
        MoveWindow(edit, x, y, w, h, 1);
        SendMessageW(edit, WM_SETFONT, make_font(19, 400, dpi) as usize, 1);
        if old != 0 {
            DeleteObject(old as _);
        }
        if new {
            windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(edit);
        }
    } else if !edit.is_null() {
        let font = SendMessageW(edit, WM_GETFONT, 0, 0);
        DestroyWindow(edit);
        DeleteObject(font as _);
    }
    InvalidateRect(hwnd, std::ptr::null(), 0);
}

#[cfg(test)]
mod palette_tests {
    use super::*;
    fn luminance(c: Color) -> f64 {
        let channel = |shift: u32| {
            let v = ((c >> shift) & 255) as f64 / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }
    fn check(a: Color, b: Color, min: f64) {
        let (x, y) = (luminance(a), luminance(b));
        let ratio = (x.max(y) + 0.05) / (x.min(y) + 0.05);
        assert!(ratio >= min, "{a:06x} on {b:06x} has contrast {ratio}");
    }
    #[test]
    fn follows_system_and_keeps_saved_overrides_readable() {
        assert_eq!(Theme::default(), Theme::System);
        for system in [true, false] {
            for theme in [Theme::System, Theme::Blue, Theme::Light, Theme::Dark] {
                let p = Palette::resolve(theme, system);
                assert_eq!(
                    p.dark,
                    theme == Theme::Dark || (theme == Theme::System && system)
                );
                for bg in [p.card, p.bg, p.tint] {
                    for ink in [p.ink, p.link, p.muted] {
                        check(ink, bg, 4.5);
                    }
                }
                check(0xffffff, p.accent, 4.5);
                check(0xe6f2ff, p.pressed, 4.5);
                check(0xcadfff, p.header, 4.5);
                check(p.indicator, p.tint, 3.0);
            }
        }
    }
}
