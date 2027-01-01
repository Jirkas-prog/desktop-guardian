pub(super) fn document() -> String {
    use base64::Engine as _;
    include_str!("../ui/index.html")
        .replace("/*CARDS*/", include_str!("../ui/cards.css"))
        .replace("/*BASE*/", include_str!("../ui/cards.js"))
        .replace("/*DASH*/", include_str!("../ui/dashboard.js"))
        .replace(
            "ICON_BYTES",
            &base64::engine::general_purpose::STANDARD
                .encode(include_bytes!("../../docs/guardian.png")),
        )
}
use super::*;
use crate::{
    badge,
    grid::{Cell, GridSpec},
    model::{Icons, Layout},
    templates::RATIOS,
    web,
};
use base64::Engine as _;
use serde_json::{json, Value};
fn badge_for(e: &Engine, key: &str) -> String {
    badge::get(key, || unsafe {
        badge::encode(crate::grid_icons::get(e, key)?.0)
    })
}
fn items(e: &Engine, cells: &Icons) -> Value {
    Value::Array(
        cells
            .iter()
            .map(|(key, pos)| json!([pos, e.name(key), badge_for(e, key)]))
            .collect(),
    )
}
fn surface(e: &Engine, layout: &Layout, tall: bool) -> Value {
    let spec = layout.grid.unwrap_or_default();
    json!({"tall":tall,"spec":spec,"items":items(e,&layout.icons),"zone":spec.destination(e.store.corner).bounds(spec)})
}
fn wallpaper(e: &Engine, edit: bool) -> Option<String> {
    let layout = if e.preview_other {
        e.store
            .other_panel(e.panel, e.portrait(e.panel))
            .ok()?
            .wall_panel(0, &e.live)
    } else {
        e.store.active()?.wall_panel(e.panel, &e.live)
    };
    let palette = if edit {
        e.palette
    } else {
        e.store.palette(e.panel)
    };
    let (a, b) = crate::waves::preview_size(e);
    let w = if a > b { 600 } else { 300 };
    let h = (w * b / a.max(1)).clamp(100, 560);
    let rgb: Vec<_> = crate::waves::preview(e, &layout, palette, w as usize, h as usize, edit)
        .ok()?
        .into_iter()
        .flat_map(|px| [(px >> 16) as u8, (px >> 8) as u8, px as u8])
        .collect();
    let mut buf = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut buf, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.write_header().ok()?.write_image_data(&rgb).ok()?;
    }
    Some(base64::engine::general_purpose::STANDARD.encode(buf))
}
fn snapshot(e: &Engine, p: Page) -> Value {
    let s = &e.store;
    let cs = s.language == Language::Cs;
    let page = match p {
        Page::Home => HOME,
        Page::Settings => CONFIG,
        Page::Grid => GRID,
        Page::Icons => ICONS,
        Page::Area => ZONE,
        Page::Waves => WAVES,
        Page::Colors => COLORS,
        Page::Templates => PLANS,
        Page::Presets => PRESETS,
        Page::Create => NEW,
        Page::SavePreset => NEW_PRESET,
        Page::NewTemplate => PLAN_NEW,
    };
    let nav = match page {
        COLORS => WAVES,
        NEW => HOME,
        NEW_PRESET => PRESETS,
        PLAN_NEW => PLANS,
        _ => page,
    };
    let displays = (0..e.displays.len())
        .map(|i| e.display_name(i))
        .collect::<Vec<_>>();
    let ratios: Vec<_> = e
        .displays
        .iter()
        .map(|d| {
            let [left, top, right, bottom] = d.bounds;
            let w = (right - left).max(1);
            let h = (bottom - top).max(1);
            w.max(h) as f64 / w.min(h) as f64
        })
        .collect();
    let mut d = json!({"cs":cs,"page":page,"nav":nav,"dark":s.theme==Theme::Dark||s.theme==Theme::System&&system_dark(),
 "theme":s.theme as usize,"themes":Theme::ALL.map(|v|s.language.get(v.label())),"protect":s.protect,"startup":e.startup,"waves":s.waves,"panel":e.panel,"displays":displays,"ratios":ratios,
 "summary":s.language.get(e.status()),"notice":e.notice.map(|(t,_)|s.language.get(t))});
    match p {
        Page::Home => {
            if let Some(g) = s.screens.get(RELATIVE) {
                d["profiles"] = json!(g
                    .items
                    .iter()
                    .map(|i| i.title(s.language))
                    .collect::<Vec<_>>());
                d["index"] = json!(g.active);
            }
            if let Some(full) = s.active() {
                d["history"] = json!(s
                    .history
                    .iter()
                    .enumerate()
                    .filter(|(_, (k, l))| k == RELATIVE && l.name == full.name)
                    .map(|(i, (_, l))| (i, &l.stamp))
                    .collect::<Vec<_>>());
                d["panels"]=Value::Array(e.displays.iter().enumerate().map(|(i,display)|{
         let portrait=display.portrait;
         let now=surface(e,&full.panel(i),portrait);
         let other=s.other_panel(i,portrait).ok().map(|l|surface(e,&l,!portrait));
         json!({"primary":display.primary,"tall":portrait,"sides":if portrait{json!([other,now])}else{json!([now,other])}})
        }).collect());
            }
        }
        Page::Grid => {
            d["grid"] = surface(e, &e.draft.layout, e.portrait(e.panel) ^ e.editing_other);
            d["selected"] = json!(e.draft.selected);
            d["fits"] = json!(e.draft_fits());
            d["expanded"] = json!(e.grid_expanded);
        }
        Page::Templates => {
            d["plans"] = json!(s.templates.iter().map(|v| &v.name).collect::<Vec<_>>());
            d["index"] = json!(e.template_index);
            if let Some(plan) = e.template() {
                d["grid"] = surface(e, &plan.layout(), plan.portrait);
                d["selected"] = json!(e.template_cell);
                d["ratio"] = json!(plan.ratio);
                d["ratios"] = json!(RATIOS);
            }
        }
        Page::Area => {
            let spec = e.region_spec;
            let panel = if e.preview_other {
                s.other_panel(0, e.portrait(0)).ok()
            } else {
                s.active().map(|l| l.panel(0))
            };
            d["grid"] = json!({"tall":e.portrait(0)^e.preview_other,"spec":spec,"zone":e.region.bounds(spec),"items":panel.map(|l|items(e,&l.icons)).unwrap_or(json!([]))});
            d["selected"] = json!(e.anchor);
        }
        Page::Icons => {
            let ids = e.icon_ids();
            let page = e.icon_page.min(ids.len().saturating_sub(1) / PER_PAGE);
            d["query"] = json!(e.query);
            d["filter"] = json!(e.filter as usize);
            d["index"] = json!(page);
            d["total"] = json!(ids.len());
            if let Some(l) = s.active() {
                d["items"]=Value::Array(ids.iter().skip(page*PER_PAGE).take(PER_PAGE).map(|&id|json!({"name":e.name(id),"img":badge_for(e,id),"hidden":l.hidden.contains_key(id),"moved":l.moved.contains(id),"pending":l.pending.contains(id)})).collect());
            }
        }
        Page::Waves | Page::Colors => {
            d["palette"] = json!(e.palette);
            d["wall"] = json!(wallpaper(e, p == Page::Colors));
            d["sample"] = json!(e.sample);
            d["tall"] = json!(e.portrait(e.panel) ^ e.preview_other);
        }
        Page::Presets => {
            d["presets"] = json!(s.presets.iter().map(|v| &v.name).collect::<Vec<_>>());
            d["index"] = json!(e.preset);
        }
        _ => {}
    }
    d
}
pub(super) unsafe fn show(hwnd: HWND, e: &Engine, page: Page) -> bool {
    if web::fallback_active() {
        return false;
    }
    if !web::active() {
        web::open(
            hwnd,
            &web::cache("DesktopGuardian"),
            document(),
            web::command,
        )
    }
    if web::ready() {
        crate::view::caption(hwnd, e);
        web::send(snapshot(e, page).to_string())
    }
    true
}
pub(super) unsafe fn release(hwnd: HWND) {
    web::close();
    discard_native(hwnd);
    badge::clear();
}
fn point(s: &str, spec: GridSpec) -> Option<Cell> {
    let (x, y) = s.split_once(',')?;
    let p = (x.parse().ok()?, y.parse().ok()?);
    spec.contains(p).then_some(p)
}
impl Window {
    pub(super) unsafe fn input(&mut self, raw: &str) -> Result<(), Text> {
        let p = self.page;
        let e = &mut self.app;
        let (a, arg) = raw.split_once(':').unwrap_or((raw, ""));
        let number = || arg.parse::<usize>().map_err(|_| Text::Recheck);
        match a {
            "create"
                if matches!(p, Page::NewTemplate | Page::SavePreset | Page::Create)
                    && arg.chars().count() <= 48 =>
            {
                self.create_named(arg.to_owned())?;
            }
            "query" if p == Page::Icons => {
                e.query = arg.chars().take(128).collect();
                e.icon_page = 0;
            }
            "preset" if p == Page::Presets => {
                let i = number()?;
                e.preset = i.checked_sub(1).filter(|n| *n < e.store.presets.len());
            }
            "plan" if p == Page::Templates && number()? < e.store.templates.len() => {
                e.template_index = number()?;
                e.template_cell = (0, 0);
            }
            "edit" if p == Page::Home => {
                let i = number()? / 2;
                if i >= e.displays.len() {
                    return Err(Text::Recheck);
                }
                e.panel = i;
                e.preview_other = false;
                e.palette = e.store.palette(i);
                e.begin_draft();
                e.choose_side(number()? % 2 == 1)?;
                self.page = Page::Grid;
            }
            "region" if p == Page::Area => {
                let (a, b) = arg.split_once(':').ok_or(Text::Recheck)?;
                let start = point(a, e.region_spec).ok_or(Text::Recheck)?;
                let end = point(b, e.region_spec).ok_or(Text::Recheck)?;
                e.anchor = None;
                e.pick_region(start);
                e.pick_region(end);
            }
            "cell" if matches!(p, Page::Grid | Page::Templates | Page::Area) => {
                let (start, end) = arg.split_once(':').unwrap_or((arg, arg));
                let (spec, cells) = match p {
                    Page::Area => {
                        let dest = point(end, e.region_spec).ok_or(Text::Recheck)?;
                        e.pick_region(dest);
                        return Ok(());
                    }
                    Page::Templates => {
                        let t = e.template().ok_or(Text::NoProfile)?;
                        (t.spec, &t.cells)
                    }
                    _ => (e.draft.spec(), &e.draft.layout.icons),
                };
                let from = point(start, spec).ok_or(Text::Recheck)?;
                let dest = point(end, spec).ok_or(Text::Recheck)?;
                let key = cells
                    .iter()
                    .find(|(_, pos)| **pos == from)
                    .map(|(id, _)| id.clone());
                if from != dest {
                    let key = key.ok_or(Text::Missing)?;
                    if p == Page::Templates {
                        e.move_template_icon(&key, dest)?
                    } else {
                        e.move_icon(&key, dest)?
                    }
                } else if p == Page::Templates {
                    e.template_cell = dest
                } else {
                    e.draft.selected = dest
                }
            }
            _ => {
                let id = raw.parse::<u32>().map_err(|_| Text::Recheck)?;
                let allowed = match id {
                    UPDATE | HOME | CONFIG | NEW | RESTORE | CS | EN | PROTECT | ZONE | STARTUP
                    | CANCEL | GRID | IMPORT | EXPORT | UNDO | REDO | ICONS | WAVES | PRESETS
                    | PLANS | GUIDE => true,
                    STEP_FIRST..=ABOVE => matches!(p, Page::Grid | Page::Templates),
                    PLAN_WIDE | PLAN_TALL => matches!(
                        p,
                        Page::Grid | Page::Templates | Page::Waves | Page::Colors | Page::Area
                    ),
                    PLAN_NEW..=PLAN_DELETE | PLAN_APPLY | 400..=406 => p == Page::Templates,
                    APPLY | ZOOM_GRID => p == Page::Grid,
                    ALL..=LAST_ICON
                    | PENDING
                    | MOVED
                    | SORT_FIRST..=SORT_LAST
                    | BACK_FIRST..=BACK_ALL => p == Page::Icons,
                    TOPRIGHT..=APPLY_ZONE => p == Page::Area,
                    TOGGLE_WAVES | SORT_ALL | SAMPLE_FIRST..=SAMPLE_LAST | COLORS => {
                        p == Page::Waves
                    }
                    COLOR_FIRST..=APPLY_COLORS => p == Page::Colors,
                    NEW_PRESET..=DELETE_PRESET => p == Page::Presets,
                    500..=503 => p == Page::Settings,
                    DISPLAY_BASE..PROFILE_BASE => ((id - DISPLAY_BASE) as usize) < e.displays.len(),
                    PROFILE_BASE..HISTORY_BASE => e
                        .store
                        .screens
                        .get(RELATIVE)
                        .is_some_and(|g| ((id - PROFILE_BASE) as usize) < g.items.len()),
                    HISTORY_BASE..PICK => ((id - HISTORY_BASE) as usize) < e.store.history.len(),
                    _ => false,
                };
                if allowed {
                    self.command(id)?
                }
            }
        }
        Ok(())
    }
}
#[cfg(test)]
#[test]
#[ignore = "Requires WebView2"]
fn dashboard_windows() {
    let mut e = Engine::new(Default::default(), Default::default(), true);
    e.preview_displays();
    e.create_template("Test").unwrap();
    e.notice = None;
    e.begin_draft();
    e.begin_region();
    let mut cases = Vec::new();
    for (l, t) in [(Language::Cs, Theme::Dark), (Language::En, Theme::Light)] {
        e.store.language = l;
        e.store.theme = t;
        for p in [
            Page::Home,
            Page::Grid,
            Page::Templates,
            Page::Icons,
            Page::Waves,
            Page::Colors,
            Page::Settings,
            Page::NewTemplate,
            Page::Area,
            Page::Presets,
        ] {
            cases.push(snapshot(&e, p));
        }
    }
    web::tests::check(document(), cases)
}

#[cfg(test)]
#[test]
fn web_edits_are_bounded_and_orientation_specific() {
    let mut w = Window {
        hwnd: null_mut(),
        app: Engine::new(Default::default(), Store::default(), true),
        page: Page::Home,
        tip: String::new(),
    };
    unsafe {
        w.input("edit:1").unwrap();
        assert!(w.app.editing_other);
        let initial = w.app.draft.layout.icons["0-0"];
        assert_eq!(initial, (0, 0));
        w.input("cell:0,0:4,6").unwrap();
        assert_eq!(w.app.draft.layout.icons["0-0"], (4, 6));
        assert!(w.input("cell:4,6:99,0").is_err());
        w.input("118").unwrap();
        assert_eq!(w.app.draft.layout.icons["0-0"], (0, 0));
        w.input("119").unwrap();
        assert_eq!(w.app.draft.layout.icons["0-0"], (4, 6));
        w.page = Page::Area;
        w.app.begin_region();
        w.input("region:1,1:3,2").unwrap();
        assert_eq!(
            w.app.region.bounds(w.app.region_spec),
            Some(((1, 1), (3, 2)))
        );
    }
}
