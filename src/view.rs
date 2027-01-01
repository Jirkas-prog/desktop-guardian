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
pub const GRID_BOX: [i32; 4] = [49, 154, 358, 184];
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
pub const PLANS: u32 = 113;
pub const PLAN_NEW: u32 = 114;
pub const PLAN_PREV: u32 = 115;
pub const PLAN_NEXT: u32 = 116;
pub const PLAN_DELETE: u32 = 117;
pub const PLAN_WIDE: u32 = 118;
pub const PLAN_TALL: u32 = 119;
pub const PLAN_RATIO: u32 = 120;
pub const PLAN_APPLY: u32 = 121;
pub const RATIO_BASE: u32 = 400;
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
    Templates,
    NewTemplate,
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
fn navigation_and_grid_fit_at_different_aspect_ratios() {
    let mut e = Engine::new(Default::default(), Default::default(), true);
    e.preview_displays();
    e.create_template("Test").unwrap();
    for lang in [Language::Cs, Language::En] {
        e.store.language = lang;
        for (w, h) in [(980, 574), (1520, 826), (1110, 1400), (2340, 870)] {
            let v = crate::viewport::Viewport { scale: 96, w, h };
            let plan = e.template().unwrap();
            let [_, _, width, height] = plan.map(v);
            let (a, b) = plan.aspect();
            assert!((width * b - height * a).abs() <= a.max(b));
            for page in [
                Page::Templates,
                Page::Home,
                Page::Grid,
                Page::Settings,
                Page::Icons,
                Page::Waves,
            ] {
                let mut f = Frame::compose(&e, page, v.scale);
                f.arrange(&e, page, v);
                let mut ids = std::collections::BTreeSet::new();
                for btn in f.buttons {
                    let [x, y, bw, bh] = btn.area;
                    assert!(
                        x >= 0 && y >= 0 && x + bw <= w && y + bh <= h && ids.insert(btn.id),
                        "{}",
                        btn.id
                    );
                }
                assert!(ids.contains(&PLANS));
            }
        }
    }
}
#[test]
fn display_selector_and_maps_fit_both_languages_and_scales() {
    let mut e = Engine::new(Default::default(), Default::default(), true);
    e.preview_displays();
    for language in [Language::Cs, Language::En] {
        e.store.language = language;
        for dpi in [96, 120, 144, 168, 192, 216] {
            let frame = Frame::compose(&e, Page::Home, dpi);
            assert!(frame.buttons.iter().any(|b| b.id == EDIT_SECOND));
            let waves = Frame::compose(&e, Page::Waves, dpi);
            assert!(waves
                .buttons
                .iter()
                .any(|b| b.id == DISPLAY_PICK && b.caption.contains(language.get(Portrait))));
            assert!(waves
                .items
                .iter()
                .any(|item| matches!(item, Item::Bitmap(_, _, w, h) if w<h)));
            let maps = previews(&e);
            let [x, y, w, h] = maps[1].1;
            assert!(maps[0].1[0] + maps[0].1[2] < x);
            let [a, _, bw, _] = side_area(maps[1].1, false);
            assert!(a + bw < side_area(maps[1].1, true)[0]);
            assert!(px(y, dpi) > px(126, dpi));
            assert!(px(x + w, dpi) <= px(756, dpi));
            assert!(px(y + h, dpi) <= px(332, dpi));
        }
    }
}

#[test]
fn paired_cards_zoom_and_wallpaper_keep_monitor_geometry() {
    let mut e = Engine::new(Default::default(), Default::default(), true);
    e.preview_displays();
    let v = crate::viewport::Viewport {
        scale: 96,
        w: 1700,
        h: 780,
    };
    let mut frame = Frame::compose(&e, Page::Home, v.scale);
    frame.arrange(&e, Page::Home, v);
    let shapes: Vec<_> = frame
        .items
        .iter()
        .filter_map(|item| {
            if let Item::Bitmap([_, _, w, h], ..) = item {
                Some(w > h)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(shapes, [true, false, true, false]);
    for portrait in [false, true] {
        e.choose_side(portrait).unwrap();
        e.grid_expanded = false;
        let small = editor_area(&e, Page::Grid, v).unwrap();
        e.grid_expanded = true;
        let big = editor_area(&e, Page::Grid, v).unwrap();
        assert_eq!(big[3] > big[2], portrait);
        assert!(big[3] > small[3]);
        let s = e.draft.spec();
        assert_eq!(cell_at(big, s, (big[0] + 10, big[1] + 9)), Some((0, 0)));
        assert_eq!(
            cell_at(big, s, (big[0] + big[2] - 11, big[1] + big[3] - 10)),
            Some((s.columns - 1, s.rows - 1))
        );
        assert!(cell_at(big, s, (big[0], big[1])).is_none());
        e.preview_other = e.portrait(e.panel) != portrait;
        for page in [Page::Waves, Page::Colors] {
            let mut f = Frame::compose(&e, page, v.scale);
            f.arrange(&e, page, v);
            let [_, _, w, h] = f
                .items
                .iter()
                .find_map(|i| {
                    if let Item::Bitmap(a, ..) = i {
                        Some(*a)
                    } else {
                        None
                    }
                })
                .unwrap();
            let (mw, mh) = crate::waves::preview_size(&e);
            assert!((w * mh - h * mw).abs() < 3 * mw.max(mh));
        }
    }
}

// Use the very same rectangles for drawing and hit testing.
pub const EDIT_MONITOR: u32 = 122;
pub const EDIT_SECOND: u32 = 123;
pub const LAYOUTS_CARD: u32 = 124;
pub const ZONE_CARD: u32 = 125;
pub const WALL_CARD: u32 = 126;
pub const GUIDE: u32 = 127;
pub const GO_WAVES: u32 = 128;
pub const GO_ZONE: u32 = 129;
pub const GO_PRESETS: u32 = 130;
pub const ZOOM_GRID: u32 = 131;

fn sections(e: &Engine, page: Page) -> [(u32, &'static str, &'static str, bool); 9] {
    let t = |key| e.store.language.get(key);
    let cs = e.store.language == Language::Cs;
    [
        (
            HOME,
            t(Overview),
            "\u{e80f}",
            matches!(page, Page::Home | Page::Create),
        ),
        (GRID, t(GridTitle), "\u{e80a}", page == Page::Grid),
        (ICONS, t(Visibility), "\u{e7b3}", page == Page::Icons),
        (ZONE, t(ZoneTitle), "\u{e707}", page == Page::Area),
        (
            WAVES,
            if cs { "Pozadí" } else { "Wallpaper" },
            "\u{e91b}",
            matches!(page, Page::Waves | Page::Colors),
        ),
        (
            PLANS,
            t(Templates),
            "\u{e81e}",
            matches!(page, Page::Templates | Page::NewTemplate),
        ),
        (
            PRESETS,
            t(Presets),
            "\u{e8b7}",
            matches!(page, Page::Presets | Page::SavePreset),
        ),
        (CONFIG, t(Settings), "\u{e713}", page == Page::Settings),
        (
            GUIDE,
            if cs { "Nápověda" } else { "Help" },
            "\u{e897}",
            false,
        ),
    ]
}
pub fn commands(e: &Engine) -> Vec<(String, u32)> {
    let mut list: Vec<_> = sections(e, Page::Home)
        .map(|(id, s, _, _)| (s.to_string(), id))
        .into();
    for (text, id) in [
        (WaveTitle, WAVES),
        (GridSetup, GRID),
        (Zone, ZONE),
        (Startup, CONFIG),
        (Import, HOME),
        (Export, HOME),
        (NewProfile, PLANS),
        (History, HOME),
    ] {
        list.push((e.store.language.get(text).into(), id));
    }
    for (i, p) in e.store.templates.iter().enumerate() {
        list.push((
            format!("{} · {}", e.store.language.get(Templates), p.name),
            TEMPLATE_RESULT + i as u32,
        ));
    }
    list
}
pub const TEMPLATE_RESULT: u32 = 300_000;

pub fn preview_slots(e: &Engine) -> std::ops::Range<usize> {
    let count = e.displays.len().max(1);
    let start = (e.panel / 2 * 2).min(count - 1);
    start..(start + 2).min(count)
}
pub fn previews(e: &Engine) -> Vec<(usize, Area)> {
    preview_slots(e)
        .map(|i| {
            let [x, y, w, h] = card_area(e, i);
            (i, [x + 12, y + 46, w - 24, h - 56])
        })
        .collect()
}
fn card_area(e: &Engine, index: usize) -> Area {
    let single = preview_slots(e).len() == 1;
    [
        28 + 372 * (index - preview_slots(e).start) as i32,
        84,
        if single { 728 } else { 356 },
        242,
    ]
}
pub fn side_area(area: Area, portrait: bool) -> Area {
    let [x, y, w, h] = area;
    let split = w * 60 / 100;
    if portrait {
        [x + split + 4, y, w - split - 4, h]
    } else {
        [x, y, split - 4, h]
    }
}
fn aspect_box([x, y, w, h]: Area, ratio: f64) -> Area {
    let mw = w.min((h as f64 * ratio).round() as i32).max(22);
    let mh = h.min((mw as f64 / ratio).round() as i32).max(20);
    [x + (w - mw) / 2, y + (h - mh) / 2, mw, mh]
}
fn display_ratio(e: &Engine, index: usize, portrait: bool) -> f64 {
    let wide = e
        .displays
        .get(index)
        .map(|d| {
            let g = d.grid;
            g.width.max(g.height) as f64 / g.width.min(g.height).max(1) as f64
        })
        .unwrap_or(16. / 9.)
        .clamp(1., 3.6);
    if portrait {
        1. / wide
    } else {
        wide
    }
}
pub fn editor_area(e: &Engine, page: Page, v: crate::viewport::Viewport) -> Option<Area> {
    match page {
        Page::Templates => Some(e.template()?.map(v)),
        Page::Grid => Some(aspect_box(
            v.area(if e.grid_expanded {
                [42, 123, 700, 270]
            } else {
                GRID_BOX
            }),
            display_ratio(e, e.panel, e.portrait(e.panel) ^ e.editing_other),
        )),
        Page::Area => Some(aspect_box(
            v.area(ZONE_BOX),
            display_ratio(e, 0, e.portrait(0) ^ e.preview_other),
        )),
        _ => None,
    }
}
pub fn cell_at(
    [x, y, w, h]: Area,
    s: crate::grid::GridSpec,
    (a, b): (i32, i32),
) -> Option<crate::grid::Cell> {
    let dx = a - x - 10;
    let dy = b - y - 9;
    if (0..w - 20).contains(&dx) && (0..h - 18).contains(&dy) {
        Some((dx * s.columns / (w - 20), dy * s.rows / (h - 18)))
    } else {
        None
    }
}

// The map is schematic. Cache the decoration independently of live icon positions.
fn waves() -> Vec<u32> {
    static WAVES_MAP: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();
    WAVES_MAP
        .get_or_init(|| {
            let mut pixels = vec![0; 384 * 160];
            for x in 0..384 {
                let t = x as f64 / 384.;
                for y in 0..160 {
                    let v = ((1. - y as f64 / 160.) * 26. + t * 22.) as u32;
                    pixels[y * 384 + x] = 0x0b2548 + v * 0x000102;
                }
                for i in 0..18 {
                    let y =
                        (58. + (t * 7. + i as f64 * 0.09).sin() * 32. + i as f64 * 2.7) as usize;
                    pixels[y * 384 + x] = 0x12528a + i * 0x020304;
                }
            }
            pixels
        })
        .clone()
}

impl Frame {
    fn overview(&mut self, e: &Engine) {
        use crate::grid::Region;
        let p = self.p;
        let l = e.store.language;
        let cs = l == Language::Cs;
        let t = |k| l.get(k);
        self.label([28, 9, 355, 36], t(Overview), 25, 650, p.ink);
        self.label(
            [28, 45, 366, 24],
            if cs {
                "Rozmístění ikon na připojených monitorech"
            } else {
                "Icons on your connected displays"
            },
            14,
            400,
            p.muted,
        );
        self.button(RESTORE, [406, 18, 142, 40], t(Restore), Style::Normal);
        self.button(UPDATE, [558, 18, 198, 40], t(Update), Style::Primary);
        let full = e.store.active();
        for (index, area) in previews(e) {
            let [x, y, w, h] = card_area(e, index);
            let on = index == e.panel;
            self.panel([x, y, w, h]);
            if on {
                self.fill([x + 8, y, w - 16, 2], 1, p.link);
            }
            self.label(
                [x + 15, y + 6, 30, 35],
                if index == 0 { "\u{e7f8}" } else { "\u{e7f4}" },
                19,
                ICON_FONT,
                p.link,
            );
            let name = format!("{} {}", t(Monitor), index + 1);
            if on && e.displays.len() > 2 {
                self.button(
                    DISPLAY_PICK,
                    [x + 42, y + 5, w - 244, 35],
                    name,
                    Style::Select,
                );
            } else {
                self.label([x + 44, y + 6, w - 240, 35], name, 16, 650, p.ink);
            }
            self.right(
                [x + w - 193, y + 5, 91, 36],
                if index == 0 {
                    t(PrimaryDisplay)
                } else if cs {
                    "Rozšíření"
                } else {
                    "Extended"
                },
                13,
                p.link,
            );
            self.button(
                EDIT_MONITOR + (index - preview_slots(e).start) as u32,
                [x + w - 94, y + 6, 82, 33],
                if cs { "Upravit" } else { "Edit grid" },
                Style::Normal,
            );
            let current = e.portrait(index);
            for portrait in [false, true] {
                let [a, b, c, h] = side_area(area, portrait);
                let active = portrait == current;
                self.items.push(Item::Box(
                    [a, b, c, h],
                    8,
                    if active { p.tint } else { p.bg },
                    if active { p.indicator } else { p.line },
                ));
                let label = if portrait { t(Portrait) } else { t(Landscape) };
                self.items.push(Item::Label(
                    [a + 3, b + h - 49, c - 6, 23],
                    if active {
                        format!("●  {label}")
                    } else {
                        label.into()
                    },
                    14,
                    600,
                    if active { p.link } else { p.ink },
                    DT_CENTER,
                ));
            }
        }
        let zone = match e.store.spec().destination(e.store.corner) {
            Region::Custom { .. } => CustomZone,
            Region::UpperRight => RightCorner,
            Region::Center => CenterZone,
            Region::Nearby => NearbyZone,
        };
        for (i, (id, name, hint, glyph)) in [
            (
                LAYOUTS_CARD,
                if cs { "Rozložení" } else { "Layouts" },
                t(Templates),
                "\u{e81e}",
            ),
            (ZONE_CARD, t(ZoneTitle), t(zone), "\u{e707}"),
            (
                WALL_CARD,
                if cs { "Pozadí" } else { "Wallpaper" },
                t(WaveTitle),
                "\u{e91b}",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            self.button(
                id,
                [28 + 246 * i as i32, 338, 236, 64],
                name,
                Style::Tile(glyph, hint),
            );
        }
        self.button(
            PROFILE,
            [28, 414, 244, 39],
            full.map(|l| l.title(e.store.language))
                .unwrap_or(t(ActiveProfile)),
            Style::Select,
        );
        self.button(HISTORY, [283, 414, 118, 39], t(History), Style::Normal);
        self.button(IMPORT, [412, 414, 166, 39], t(Import), Style::Normal);
        self.button(EXPORT, [590, 414, 166, 39], t(Export), Style::Normal);
    }

    fn home_maps(&mut self, e: &Engine, v: crate::viewport::Viewport) {
        let Some(full) = e.store.active() else { return };
        for (index, area) in previews(e) {
            if index > full.extra.len() {
                continue;
            }
            let current = e.portrait(index);
            for portrait in [false, true] {
                let [a, b, c, h] = side_area(area, portrait);
                let layout = if current == portrait {
                    full.panel(index)
                } else {
                    match e.store.other_panel(index, current) {
                        Ok(layout) => layout,
                        Err(err) => {
                            self.grid_error = Some(err);
                            continue;
                        }
                    }
                };
                let spec = layout.grid.unwrap_or_default();
                let bounds = aspect_box(
                    v.area([a + 8, b + 7, c - 16, h - 59]),
                    display_ratio(e, index, portrait),
                );
                self.colors = e.store.palette(index).colors.map(|c| c.color());
                let start = self.items.len();
                self.map(
                    e,
                    bounds,
                    spec,
                    &layout,
                    (index == 0).then(|| spec.destination(e.store.corner)),
                    None,
                );
                self.items[start] = Item::Bitmap(bounds, waves(), 384, 160);
                self.items.push(Item::Label(
                    v.area([a + 1, b + h - 27, c - 2, 23]),
                    format!(
                        "{} × {}  ·  {}",
                        spec.columns,
                        spec.rows,
                        e.store.language.icons(layout.icons.len())
                    ),
                    12,
                    500,
                    self.p.muted,
                    DT_CENTER,
                ));
            }
        }
    }
    fn side_buttons(&mut self, e: &Engine, portrait: bool, area: Area) {
        let [x, y, w, h] = area;
        let l = e.store.language;
        let half = (w - 8) / 2;
        self.button(
            PLAN_WIDE,
            [x, y, half, h],
            l.get(Landscape),
            Style::Choice(!portrait),
        );
        self.button(
            PLAN_TALL,
            [x + half + 8, y, half, h],
            l.get(Portrait),
            Style::Choice(portrait),
        );
    }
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
                indicator: 0x91caff,
                bg: 0x0b0e13,
                card: 0x141922,
                ink: 0xf0f4fc,
                muted: 0xa6b0c1,
                line: 0x28313f,
                accent: 0x1865ca,
                tint: 0x1b2c41,
                link: 0x91caff,
                dark,
            }
        } else {
            Self {
                blue: theme != Theme::Light,
                header: 0x0e459c,
                pressed: 0x104ca4,
                indicator: 0x155fd2,
                bg: if theme == Theme::Blue {
                    0xe9f2ff
                } else {
                    0xf3f6fb
                },
                card: 0xffffff,
                ink: 0x12223f,
                muted: 0x4f627d,
                line: 0xd6dfea,
                accent: 0x1865ca,
                tint: 0xe5effe,
                link: 0x0d59b5,
                dark,
            }
        }
    }
}

enum Item {
    Shortcut(Area, std::rc::Rc<crate::grid_icons::Glyph>),
    Brand(Area),
    Bitmap(Area, Vec<u32>, i32, i32),
    Box(Area, i32, Color, Color),
    Label(Area, String, i32, i32, Color, u32),
}
#[derive(Clone, Copy)]
enum Style {
    Tile(&'static str, &'static str),
    Nav(bool, &'static str),
    Find,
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

pub fn release_grid_icons() {
    crate::grid_icons::clear();
    FRAME.with_borrow_mut(|frame| {
        if let Some(frame) = frame {
            frame.items.retain(|i| !matches!(i, Item::Shortcut(..)));
        }
    });
}
impl Frame {
    fn panel(&mut self, area: Area) {
        self.items
            .push(Item::Box(area, 10, self.p.card, self.p.line));
        self.fill(
            [area[0] + 8, area[1], area[2] - 16, 2],
            1,
            if self.p.dark {
                self.p.tint
            } else {
                self.p.line
            },
        );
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
        e: &Engine,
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
        let pitch = (iw / cols).min(ih / rows);
        let side = (pitch - if pitch < 10 { 1 } else { 2 }).clamp(2, 34);
        let dragging = e.drag.as_ref().filter(|_| selection.is_some());
        // Draw the dragged shortcut last so it stays visible over the swap target.
        let mut tile = |id: &str, (col, row): (i32, i32)| {
            if !spec.contains((col, row)) {
                return;
            }
            let (u, v) = point(col, row);
            let area = [u - side / 2, v - side / 2, side, side];
            let state = layout.state(id);
            if side < 7 {
                let color = if state == 0 {
                    0x9fe5ff
                } else {
                    self.colors[state]
                };
                self.fill(area, 1, color);
                return;
            }
            if let Some(glyph) = crate::grid_icons::get(e, id) {
                self.items.push(Item::Shortcut(area, glyph));
            } else {
                let name = e.name(id);
                let shade = name
                    .bytes()
                    .fold(0usize, |x, b| x.wrapping_mul(31).wrapping_add(b as usize))
                    % 6;
                let bg = [0x2393ef, 0x087ca3, 0x315eae, 0x7047b5, 0x16865d, 0x203659][shade];
                self.fill(area, (side / 4).max(1), bg);
                if side >= 9 {
                    let symbol = if e.preview {
                        Some(match name {
                            "Calendar" => "\u{e787}",
                            "Camera" => "\u{e722}",
                            "Documents" => "\u{e8a5}",
                            "Gallery" | "Photos" => "\u{eb9f}",
                            "Mail" => "\u{e715}",
                            "Maps" => "\u{e707}",
                            "Music" => "\u{e8d6}",
                            "Design" | "Paint" => "\u{e790}",
                            "Tasks" => "\u{e73e}",
                            "Downloads" => "\u{e896}",
                            "Finances" => "\u{e8c7}",
                            "Projects" => "\u{e8b7}",
                            _ => [
                                "\u{e8a5}", "\u{e70f}", "\u{e8b7}", "\u{e946}", "\u{e734}",
                                "\u{e8fd}",
                            ][shade],
                        })
                    } else {
                        None
                    };
                    let text = symbol
                        .map(str::to_owned)
                        .unwrap_or_else(|| name.chars().take(1).collect());
                    self.items.push(Item::Label(
                        area,
                        text,
                        side * 3 / 4,
                        if symbol.is_some() { ICON_FONT } else { 600 },
                        0xffffff,
                        DT_CENTER,
                    ));
                }
            }
            if state != 0 && side >= 6 {
                let marker = (side / 2).clamp(4, 10);
                self.fill(
                    [
                        u + side / 2 - marker + 1,
                        v + side / 2 - marker + 1,
                        marker,
                        marker,
                    ],
                    marker,
                    self.colors[state],
                );
            }
        };
        for (id, &cell) in cells {
            if dragging.is_none_or(|(drag, _)| id != drag) {
                tile(id, cell);
            }
        }
        if let (Some((id, _)), Some(cell)) = (dragging, selection) {
            tile(id, cell);
        }
    }

    fn wallpaper(&mut self, e: &Engine, edit: bool) {
        let t = |key| e.store.language.get(key);
        let p = self.p;
        self.panel([28, 98, 728, 356]);
        self.side_buttons(
            e,
            e.portrait(e.panel) ^ e.preview_other,
            [49, 109, if edit { 282 } else { 407 }, 37],
        );
        let Some(l) = e.store.active().and_then(|l| {
            if e.preview_other {
                e.store
                    .other_panel(e.panel, e.portrait(e.panel))
                    .ok()
                    .map(|panel| panel.wall_panel(0, &e.live))
            } else {
                Some(l.wall_panel(e.panel, &e.live))
            }
        }) else {
            return;
        };
        let monitor_label = if e.preview_other {
            format!(
                "{} {}/{}  ·  {}",
                t(Monitor),
                e.panel + 1,
                e.displays.len(),
                t(WavePreview)
            )
        } else {
            e.display_name(e.panel)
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
        match crate::waves::preview(e, &l, palette, w as usize, h as usize, edit) {
            Ok(pixels) => self.items.push(Item::Bitmap(area, pixels, w, h)),
            Err(err) => {
                self.grid_error = Some(err);
                self.fill(area, 9, p.bg);
            }
        }
        let labels = [SortedLegend, MovedLegend, PendingLegend];
        if edit {
            if e.displays.len() > 1 {
                self.label([352, 110, 196, 40], monitor_label, 14, 600, p.link);
            }
            self.right([400, 18, 351, 40], t(Demo), 14, p.link);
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
                [400, 18, 351, 40],
                t(if e.sample > 0 { Demo } else { WavePreview }),
                14,
                p.link,
            );
            if e.displays.len() > 1 {
                self.button(
                    DISPLAY_PICK,
                    [477, 107, 256, 40],
                    monitor_label,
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
    fn templates(&mut self, e: &Engine) {
        let t = |key| e.store.language.get(key);
        let p = self.p;
        self.panel([28, 98, 728, 356]);
        self.button(PLAN_NEW, [576, 111, 157, 39], t(NewProfile), Style::Primary);
        let Some(plan) = e.template() else {
            self.label([50, 116, 505, 42], t(Templates), 23, 650, p.ink);
            self.label([50, 195, 676, 42], t(PlanIntro), 19, 600, p.ink);
            self.label([50, 244, 676, 42], t(PlanSeed), 15, 400, p.muted);
            return;
        };
        let n = e.store.templates.len();
        self.button(
            PLAN_PREV,
            [49, 111, 42, 39],
            "‹",
            if n > 1 {
                Style::Normal
            } else {
                Style::Disabled
            },
        );
        self.label(
            [104, 110, 299, 40],
            format!("{} / {}   {}", e.template_index + 1, n, plan.name),
            17,
            650,
            p.ink,
        );
        self.button(
            PLAN_NEXT,
            [408, 111, 42, 39],
            "›",
            if n > 1 {
                Style::Normal
            } else {
                Style::Disabled
            },
        );
        self.button(PLAN_DELETE, [458, 111, 108, 39], t(Remove), Style::Quiet);

        let (x, y) = e.template_cell;
        let icon = plan
            .cells
            .iter()
            .find(|(_, v)| **v == (x, y))
            .map(|(k, _)| e.name(k))
            .unwrap_or(t(EmptyCell));
        self.label(
            [49, 384, 355, 33],
            format!("{} × {}   ·   {}", x + 1, y + 1, icon),
            15,
            600,
            p.ink,
        );
        self.label(
            [49, 415, 362, 26],
            t(if e.template_move.is_some() {
                PlanMove
            } else {
                PlanCell
            }),
            14,
            400,
            p.muted,
        );
        self.side_buttons(e, plan.portrait, [49, 163, 360, 37]);
        self.label(
            [427, 164, 309, 38],
            format!(
                "{} × {}  ·  {}",
                plan.spec.columns,
                plan.spec.rows,
                e.store.language.icons(plan.cells.len())
            ),
            16,
            600,
            p.link,
        );
        let (a, b) = plan.aspect();
        self.label([427, 211, 154, 38], t(PlanRatio), 15, 600, p.ink);
        self.button(
            PLAN_RATIO,
            [583, 211, 150, 38],
            format!("{} : {}", a, b),
            Style::Select,
        );
        for (i, (key, value, dec, inc)) in [
            (Column, plan.spec.columns, 44, 45),
            (Row, plan.spec.rows, 46, 47),
            (IconSize, plan.spec.size, 48, 49),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 258 + i as i32 * 44;
            self.label([427, y, 150, 36], t(key), 15, 600, p.ink);
            self.button(dec, [583, y, 42, 36], "−", Style::Normal);
            self.items.push(Item::Label(
                [625, y, 66, 36],
                value.to_string(),
                16,
                600,
                p.ink,
                DT_CENTER,
            ));
            self.button(inc, [691, y, 42, 36], "+", Style::Normal);
        }
        let matches = e.displays.get(e.panel).is_some();
        self.button(
            DISPLAY_PICK,
            [427, 397, 306, 39],
            e.display_name(e.panel),
            Style::Select,
        );
        self.panel([28, 465, 728, 55]);
        self.label(
            [47, 474, 473, 37],
            t(if matches { PlanHelp } else { PlanMismatch }),
            14,
            500,
            p.muted,
        );
        self.button(
            PLAN_APPLY,
            [529, 474, 204, 37],
            t(PlanApply),
            if matches {
                Style::Primary
            } else {
                Style::Disabled
            },
        );
    }

    fn arrange(&mut self, e: &Engine, page: Page, v: crate::viewport::Viewport) {
        let l = e.store.language;
        for item in &mut self.items {
            match item {
                Item::Brand(r) => {
                    *r = [18, 18, 38, 38];
                }
                Item::Bitmap(r, _, width, height) => {
                    // Preview pixels describe the monitor, not the shape of the window.
                    *r = aspect_box(v.area(*r), f64::from(*width) / f64::from((*height).max(1)));
                }
                Item::Shortcut(r, ..) | Item::Label(r, ..) | Item::Box(r, ..) => {
                    *r = v.area(*r);
                }
            }
        }
        for b in &mut self.buttons {
            b.area = v.control(b.area);
        }
        if let Some(bounds) = editor_area(e, page, v) {
            if page == Page::Grid {
                self.map(
                    e,
                    bounds,
                    e.draft.spec(),
                    &e.draft.layout,
                    None,
                    Some(e.draft.selected),
                );
            } else if page == Page::Area {
                if let Some(panel) = e.store.active().and_then(|l| {
                    if e.preview_other {
                        e.store.other_panel(0, e.portrait(0)).ok()
                    } else {
                        Some(l.panel(0))
                    }
                }) {
                    self.map(e, bounds, e.region_spec, &panel, Some(e.region), None);
                }
            }
        }
        if page == Page::Templates {
            if let Some(plan) = e.template() {
                self.map(
                    e,
                    plan.map(v),
                    plan.spec,
                    &plan.layout(),
                    None,
                    Some(e.template_cell),
                );
            }
        }
        if page == Page::Home {
            self.home_maps(e, v);
        }
        self.chrome(
            v,
            l.get(Title),
            if l == Language::Cs {
                "Hledat funkce a profily"
            } else {
                "Search tools and profiles"
            },
            l.get(e.status()),
            e.status() == Protected,
            &sections(e, page),
        );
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
        match page {
            Page::Templates => {
                f.templates(e);
                f.right(
                    [28, 529, 728, 38],
                    t(e.notice.map(|n| n.0).unwrap_or(PlanIntro)),
                    14,
                    p.muted,
                );
                return f;
            }
            Page::Home => f.overview(e),
            Page::Grid => {
                let spec = e.draft.spec();
                let large = e.grid_expanded;
                let cs = lang == Language::Cs;
                f.button(
                    ZOOM_GRID,
                    [128, 20, 147, 38],
                    match (large, cs) {
                        (false, true) => "Zvětšit náhled",
                        (true, true) => "Zmenšit náhled",
                        (false, false) => "Enlarge grid",
                        (true, false) => "Shrink grid",
                    },
                    Style::Normal,
                );
                let top = if large { 80 } else { 109 };
                f.panel([28, top - 11, 728, 465 - top]);
                f.side_buttons(e, e.portrait(e.panel) ^ e.editing_other, [49, top, 358, 37]);
                let state = if e.editing_other {
                    if lang == Language::Cs {
                        "Připravené"
                    } else {
                        "Saved for rotation"
                    }
                } else if lang == Language::Cs {
                    "Aktivní"
                } else {
                    "Active"
                };
                f.label(
                    [432, top, 301, 37],
                    format!(
                        "{} {}   ·   {} × {}   ·   {}",
                        t(Monitor),
                        e.panel + 1,
                        spec.columns,
                        spec.rows,
                        state
                    ),
                    16,
                    600,
                    p.link,
                );
                f.right([303, 19, 453, 42], t(GridPick), 14, p.muted);
                let (x, y) = e.draft.selected;
                let cells = &e.draft.layout.icons;

                let label = e
                    .drag
                    .as_ref()
                    .map(|(id, _)| e.name(id))
                    .or_else(|| {
                        cells
                            .iter()
                            .find(|(_, cell)| **cell == (x, y))
                            .map(|(id, _)| e.name(id))
                    })
                    .unwrap_or(t(EmptyCell));
                f.label(
                    [49, if large { 403 } else { 338 }, 358, 34],
                    format!("{} · {}   /   {}", x + 1, y + 1, label),
                    14,
                    600,
                    p.ink,
                );
                if !large {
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
                }
                if !e.draft_fits() {
                    f.grid_error = Some(TooDense);
                }
                let y = if large { 398 } else { 386 };
                f.button(CANCEL, [432, y, 100, 42], t(Cancel), Style::Normal);
                f.button(
                    APPLY,
                    [540, y, 193, 42],
                    if e.editing_other {
                        if lang == Language::Cs {
                            "Uložit rozložení"
                        } else {
                            "Save layout"
                        }
                    } else {
                        t(Apply)
                    },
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
                f.side_buttons(e, e.portrait(0) ^ e.preview_other, [49, 109, 407, 37]);
                f.label(
                    [477, 106, 254, 39],
                    t(if matches!(e.region, Region::Custom { .. }) {
                        CustomZone
                    } else {
                        ZoneTitle
                    }),
                    16,
                    600,
                    p.ink,
                );
                f.right(
                    [240, 19, 516, 42],
                    t(if e.anchor.is_some() {
                        ZoneEnd
                    } else {
                        ZoneHelp
                    }),
                    14,
                    p.muted,
                );
                if let Some(layout) = e.store.active().and_then(|l| {
                    if e.preview_other {
                        e.store.other_panel(0, e.portrait(0)).ok()
                    } else {
                        Some(l.panel(0))
                    }
                }) {
                    let spec = e.region_spec;
                    let zone = e.region;
                    f.colors = e.store.palette(0).colors.map(|c| c.color());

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
                        GO_WAVES,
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
                    GO_WAVES,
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
            Page::Create | Page::SavePreset | Page::NewTemplate => {
                f.panel([28, 98, 728, 356]);
                f.label(
                    [62, 125, 660, 38],
                    t(if page == Page::NewTemplate {
                        PlanName
                    } else if page == Page::SavePreset {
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
                    t(if page == Page::NewTemplate {
                        PlanSeed
                    } else if page == Page::SavePreset {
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
        let local = page == Page::Grid && (e.editing_other || e.draft_history_available());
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
                GO_PRESETS,
                [457, 474, 276, 37],
                format!("{}   ›", t(Presets)),
                Style::Primary,
            );
        } else if page == Page::Waves {
            f.button(
                GO_ZONE,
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
        if let Some(current) = e.store.active().filter(|l| !l.stamp.is_empty()) {
            let key = if current.pending.is_empty() && current.moved.is_empty() {
                SavedAt
            } else {
                LastChange
            };
            f.label(
                [28, 531, 245, 34],
                format!("{}  {}", t(key), current.stamp),
                13,
                500,
                p.muted,
            );
        }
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
        f.right([280, 530, 476, 36], t(message), 14, p.muted);
        f
    }
}

pub const FIND: u32 = 151;
const ICON_FONT: i32 = -1;
pub fn view_dark() -> bool {
    FRAME.with_borrow(|cell| cell.as_ref().is_some_and(|f| f.p.dark))
}
impl Palette {
    fn rail(self) -> Color {
        if self.dark {
            0x10141a
        } else {
            self.card
        }
    }
}

// Let the OS track hover on native controls. No polling timer.
unsafe fn hint(hwnd: HWND, ctl: HWND, label: &[u16], created: bool) {
    let mut tips = GetPropW(hwnd, w!("RailTips")) as HWND;
    if tips.is_null() {
        tips = CreateWindowExW(
            WS_EX_TOPMOST,
            w!("tooltips_class32"),
            std::ptr::null(),
            WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX,
            0,
            0,
            0,
            0,
            hwnd,
            null_mut(),
            null_mut(),
            std::ptr::null(),
        );
        if tips.is_null() {
            return;
        }
        SetPropW(hwnd, w!("RailTips"), tips);
    }
    let mut info: TTTOOLINFOW = zeroed();
    info.cbSize = std::mem::size_of::<TTTOOLINFOW>() as u32;
    info.hwnd = hwnd;
    info.uId = ctl as usize;
    info.uFlags = TTF_IDISHWND | TTF_SUBCLASS;
    info.lpszText = label.as_ptr().cast_mut();
    SendMessageW(
        tips,
        if created {
            TTM_ADDTOOLW
        } else {
            TTM_UPDATETIPTEXTW
        },
        0,
        &info as *const _ as isize,
    );
}

impl Frame {
    fn chrome(
        &mut self,
        v: crate::viewport::Viewport,
        title: &str,
        placeholder: &str,
        status: &str,
        ok: bool,
        tabs: &[(u32, &str, &'static str, bool)],
    ) {
        use crate::viewport::{NAV, TOP};
        let p = self.p;
        self.fill([0, 0, NAV, v.h + 1], 0, p.rail());
        self.fill([NAV - 1, 0, 1, v.h], 0, p.line);
        self.fill([NAV, 0, v.w - NAV + 2, TOP], 0, p.rail());
        self.fill([0, TOP - 1, v.w, 1], 0, p.line);
        self.items.push(Item::Brand([18, 13, 36, 36]));
        let (first, second) = title.split_once(' ').unwrap_or((title, ""));
        let start = match first {
            "Strážce" => 68,
            "Desktop" => 76,
            _ => 0,
        };
        if start > 0 {
            self.label([NAV + 19, 0, start, TOP], first, 18, 650, p.ink);
            self.label([NAV + 19 + start, 0, 122, TOP], second, 18, 650, p.link);
        } else {
            self.label([NAV + 19, 0, 204, TOP], title, 18, 650, p.ink);
        }
        let sx = NAV + 222;
        let end = v.w - 208;
        self.button(
            FIND,
            [sx, 11, (end - sx).min(760), 40],
            placeholder,
            Style::Find,
        );
        self.fill(
            [end + 23, 27, 9, 9],
            5,
            if ok {
                if p.dark {
                    0x51dfb1
                } else {
                    0x008468
                }
            } else {
                0xe69d2c
            },
        );
        self.label([end + 43, 0, 155, TOP], status, 14, 500, p.muted);
        for (i, &(id, label, glyph, selected)) in tabs.iter().enumerate() {
            let y = if i >= tabs.len() - 2 {
                v.h - 108 + (i + 2 - tabs.len()) as i32 * 48
            } else {
                TOP + 14 + i as i32 * 48 + if i >= 5 { 16 } else { 0 }
            };
            if i == 5 {
                self.fill([16, y - 11, 40, 1], 0, p.line);
            }
            self.button(id, [11, y, 50, 42], label, Style::Nav(selected, glyph));
            if selected && id != HOME {
                self.label(
                    [v.x(28), TOP + 3, v.w - NAV - 60, v.y(74) - TOP],
                    label,
                    25,
                    650,
                    p.ink,
                );
            }
        }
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
            Item::Shortcut(a, ..)
            | Item::Brand(a)
            | Item::Box(a, ..)
            | Item::Label(a, ..)
            | Item::Bitmap(a, ..) => a,
        };
        let [x, y, w, h] = a.map(|v| px(v, self.dpi));
        let mut r = RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        match item {
            Item::Shortcut(_, icon) => {
                DrawIconEx(dc, x, y, icon.0, w, h, 0, null_mut(), DI_NORMAL);
            }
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
                let old_mode = SetStretchBltMode(dc, HALFTONE);
                SetBrushOrgEx(dc, 0, 0, null_mut());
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
                SetStretchBltMode(dc, old_mode);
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
        if let Style::Tile(glyph, hint) = b.style {
            self.draw(&Item::Box(area, 0, p.bg, p.bg));
            self.draw(&Item::Box(
                area,
                10,
                if state & ODS_SELECTED != 0 {
                    p.tint
                } else {
                    p.card
                },
                if state & ODS_FOCUS != 0 {
                    p.link
                } else {
                    p.line
                },
            ));
            self.draw(&Item::Box([14, h / 2 - 18, 36, 36], 9, p.tint, p.tint));
            self.draw(&Item::Label(
                [14, 0, 36, h],
                glyph.into(),
                18,
                ICON_FONT,
                p.link,
                DT_CENTER,
            ));
            self.draw(&Item::Label(
                [62, h / 2 - 23, w - 92, 24],
                b.caption.clone(),
                16,
                600,
                p.ink,
                DT_LEFT,
            ));
            self.draw(&Item::Label(
                [62, h / 2, w - 92, 22],
                hint.into(),
                13,
                400,
                p.muted,
                DT_LEFT,
            ));
            self.draw(&Item::Label(
                [w - 34, 0, 26, h],
                "›".into(),
                21,
                500,
                p.muted,
                DT_CENTER,
            ));
            return;
        }
        let focus = state & ODS_FOCUS != 0 && state & ODS_NOFOCUSRECT == 0;
        let rail = p.rail();
        if let Style::Nav(on, glyph) = b.style {
            let fill = if on || state & ODS_SELECTED != 0 {
                p.tint
            } else {
                rail
            };
            self.draw(&Item::Box(area, 0, rail, rail));
            self.draw(&Item::Box(
                area,
                10,
                fill,
                if focus { p.link } else { fill },
            ));
            if on {
                self.draw(&Item::Box([0, 8, 3, h - 16], 2, p.indicator, p.indicator));
            }
            self.draw(&Item::Label(
                area,
                glyph.into(),
                20,
                ICON_FONT,
                if on { p.link } else { p.muted },
                DT_CENTER,
            ));
            return;
        }
        if matches!(b.style, Style::Find) {
            let fill = if p.dark { 0x1b222e } else { 0xedf2f8 };
            self.draw(&Item::Box(area, 0, rail, rail));
            self.draw(&Item::Box(
                area,
                h / 2,
                fill,
                if focus { p.link } else { fill },
            ));
            self.draw(&Item::Label(
                [1, 0, 40, h],
                "\u{e721}".into(),
                16,
                ICON_FONT,
                p.muted,
                DT_CENTER,
            ));
            self.draw(&Item::Label(
                [40, 0, w - 110, h],
                b.caption.clone(),
                14,
                400,
                p.muted,
                DT_LEFT,
            ));
            self.draw(&Item::Label(
                [w - 68, 0, 56, h],
                "Ctrl K".into(),
                12,
                600,
                p.muted,
                DT_CENTER,
            ));
            return;
        }
        let (mut bg, mut border, color) = match b.style {
            Style::Disabled => (p.bg, p.bg, p.muted),
            Style::Primary | Style::Choice(true) => (p.accent, p.accent, 0xffffff),
            Style::Tile(..) | Style::Nav(..) | Style::Find => unreachable!(),
            Style::Close if p.blue => (p.header, p.header, 0xe6f2ff),
            Style::Close => (p.card, p.card, p.muted),
            Style::Swatch(_) | Style::Select | Style::Normal | Style::Choice(false) => {
                (p.card, p.line, p.ink)
            }
            Style::Quiet | Style::Switch(_) => (p.card, p.card, p.link),
        };
        if state & ODS_SELECTED != 0 {
            bg = if bg == p.accent || (p.blue && matches!(b.style, Style::Close)) {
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
        let background = if p.blue && matches!(b.style, Style::Close) {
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
        if weight == ICON_FONT { 400 } else { weight },
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        0,
        0,
        CLEARTYPE_QUALITY as u32,
        0,
        if weight == ICON_FONT {
            w!("Segoe MDL2 Assets")
        } else {
            w!("Segoe UI")
        },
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
pub unsafe fn caption(hwnd: HWND, e: &Engine) {
    let p = Palette::new(e.store.theme);
    set_caption(hwnd, &p, e.store.language.get(Title));
}
unsafe fn set_caption(hwnd: HWND, p: &Palette, title: &str) {
    let dark = p.dark as i32;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
        (&dark as *const i32).cast(),
        4,
    );
    let caption = bgr(p.rail());
    for attr in [DWMWA_CAPTION_COLOR, DWMWA_BORDER_COLOR] {
        DwmSetWindowAttribute(hwnd, attr as u32, (&caption as *const u32).cast(), 4);
    }
    SetWindowTextW(hwnd, wide(title).as_ptr());
}
unsafe fn present(hwnd: HWND, frame: Frame, title: &str, ids: impl Iterator<Item = u32>) {
    let dpi = frame.scale;
    set_caption(hwnd, &frame.p, title);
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
                let created = ctl.is_null();
                if created {
                    ctl = CreateWindowExW(
                        0,
                        w!("BUTTON"),
                        label.as_ptr(),
                        WS_CHILD | WS_CLIPSIBLINGS | WS_TABSTOP | BS_OWNERDRAW as u32,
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
                if matches!(b.style, Style::Nav(..)) {
                    hint(hwnd, ctl, &label, created);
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

fn native_buttons() -> impl Iterator<Item = u32> {
    (HOME..EDIT)
        .chain([UPDATE])
        .chain(GRID..=PLAN_APPLY)
        .chain(122..=132)
        .chain([FIND])
}

// Hiding a parent preserves its child windows and their WS_VISIBLE bits.
// Retire only controls owned by the fallback before the next WebView opens.
pub unsafe fn discard_native(hwnd: HWND) {
    if FRAME.take().is_none() {
        return;
    }
    let tips = RemovePropW(hwnd, w!("RailTips")) as HWND;
    if !tips.is_null() {
        DestroyWindow(tips);
    }
    for id in native_buttons() {
        let ctl = GetDlgItem(hwnd, id as i32);
        if !ctl.is_null() {
            DestroyWindow(ctl);
        }
    }
    for id in [SEARCH, EDIT] {
        let field = GetDlgItem(hwnd, id as i32);
        if !field.is_null() {
            let font = SendMessageW(field, WM_GETFONT, 0, 0);
            DestroyWindow(field);
            if font != 0 {
                DeleteObject(font as _);
            }
        }
    }
}

pub unsafe fn refresh(hwnd: HWND, e: &Engine, page: Page, dpi: i32) {
    // Closed, including a queued display or resize event, is not fallback.
    if !crate::web::fallback_active() {
        return;
    }
    let viewport = crate::viewport::Viewport::read(hwnd, dpi);
    let dpi = viewport.scale;
    let mut frame = Frame::compose(e, page, dpi);
    frame.arrange(e, page, viewport);
    present(hwnd, frame, e.store.language.get(Title), native_buttons());
    let mut search = GetDlgItem(hwnd, SEARCH as i32);
    if page == Page::Icons {
        let [x, y, w, h] = viewport.control([160, 161, 257, 23]).map(|n| px(n, dpi));
        if search.is_null() {
            search = CreateWindowExW(
                0,
                w!("EDIT"),
                wide(&e.query).as_ptr(),
                WS_CHILD | WS_CLIPSIBLINGS | WS_TABSTOP | WS_VISIBLE | ES_AUTOHSCROLL as u32,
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
    if matches!(page, Page::Create | Page::SavePreset | Page::NewTemplate) {
        let [x, y, w, h] = viewport.control([62, 256, 660, 38]).map(|v| px(v, dpi));
        let new = edit.is_null();
        if new {
            edit = CreateWindowExW(
                WS_EX_CLIENTEDGE,
                w!("EDIT"),
                w!(""),
                WS_CHILD | WS_CLIPSIBLINGS | WS_TABSTOP | WS_VISIBLE | ES_AUTOHSCROLL as u32,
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
