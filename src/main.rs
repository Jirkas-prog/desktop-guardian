#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod badge;
mod desktop;
mod displays;
mod docking;
mod engine;
mod grid;
mod grid_icons;
mod i18n;
mod model;
mod pairs;
mod quick;
mod settings;
mod shell;
mod storage;
mod style;
mod templates;
mod view;
mod viewport;
mod waves;
mod web;
mod window;

use model::Store;
use std::path::PathBuf;
use windows::Win32::System::Com::*;
use windows_sys::Win32::UI::HiDpi::*;

fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
            return;
        }
    }
    run();
    unsafe {
        CoUninitialize();
    }
}

fn run() {
    let Some(base) = std::env::var_os("LOCALAPPDATA") else {
        return;
    };
    let dir = PathBuf::from(base).join("StrazcePlochy");
    let arg = std::env::args().nth(1).unwrap_or_default();
    if arg == "--probe" {
        let mut store = Store::load(&dir).expect("Cannot read layouts");
        let d = desktop::Desktop::read().expect("Cannot read desktop");
        println!(
            "{} displays/layout keys, {} versions, {} icons, {} auto={}",
            store.screens.len(),
            store.history.len(),
            d.icons.len(),
            d.key,
            d.auto
        );
        println!("Work area {:?}, snap={}", d.grid, d.snap);
        store
            .select_setup(&d.displays, &d.key, &d.icons)
            .expect("Cannot map desktop");
        let s = store.spec();
        let l = store.active().unwrap();
        println!(
            "Primary: {} pending, {} moved",
            l.panel(0).pending.len(),
            l.panel(0).moved.len()
        );
        let mut visible = d.icons.clone();
        visible.retain(|id, _| !l.hidden.contains_key(id));
        let mut p = l
            .plan(&d.displays, &visible, grid::Mode::Restore, store.corner)
            .expect("Cannot plan the current grid");
        for (index, display) in d.displays.iter().enumerate() {
            let g = display.grid;
            let panel = l.panel(index);
            let spec = panel.grid.unwrap();
            println!(
                "Monitor {}: portrait={} work={}x{} at {},{} grid={}x{}, {} icons",
                index + 1,
                display.portrait,
                g.width,
                g.height,
                g.left,
                g.top,
                spec.columns,
                spec.rows,
                panel.icons.len()
            );
        }
        if let Err(err) = waves::probe(&dir, &d.displays, l, &visible, &store.settings(false)) {
            println!("Background probe: {err:?}");
        }
        d.park(&l.hidden, &mut p.moves);
        println!(
            "Grid {} x {}, size {}, native={}, {} saved icons, {} hidden, {} pending moves, {} matches",
            s.columns,
            s.rows,
            s.size,
            s.native(d.grid),
            l.icons.len(),
            l.hidden.len(),
            p.moves.len(),
            d.icons
                .keys()
                .filter(|id| l.icons.contains_key(*id))
                .count()
        );
        return;
    }
    unsafe { window::run(dir, &arg) }
}
