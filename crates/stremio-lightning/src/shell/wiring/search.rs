//! Wires `SearchUi` callbacks (submit, clear, history, suggestions, See All, popup lifecycle).

use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, Timer, TimerMode};

use super::Wiring;
use crate::screens::search::actions;
use crate::{MainWindow, SearchUi, Section};

pub(super) fn wire(window: &MainWindow, wiring: &Wiring) {
    let ui = window.global::<SearchUi>();
    let debounce = Rc::new(Timer::default());

    {
        let wiring = wiring.clone();
        let weak = window.as_weak();
        let debounce = debounce.clone();
        ui.on_query_changed(move |text| {
            let query = text.to_string();
            wiring.app.search().set_input(query.clone());
            let Some(window) = weak.upgrade() else { return };
            let ui = window.global::<SearchUi>();
            ui.set_popup_open(true);
            actions::ensure_local_search_loaded(wiring.app.runtime());
            debounce.stop();
            let trimmed = query.trim().to_owned();
            if !trimmed.is_empty() {
                let runtime = wiring.app.runtime().clone();
                debounce.start(
                    TimerMode::SingleShot,
                    Duration::from_millis(250),
                    move || {
                        actions::query_local_search(&runtime, &trimmed);
                    },
                );
            }
        });
    }

    {
        let wiring = wiring.clone();
        let weak = window.as_weak();
        let debounce = debounce.clone();
        ui.on_submit(move |text| {
            debounce.stop();
            run_search(&weak, &wiring, text.as_str());
        });
    }

    {
        let wiring = wiring.clone();
        let weak = window.as_weak();
        let debounce = debounce.clone();
        ui.on_pick_history(move |text| {
            debounce.stop();
            run_search(&weak, &wiring, text.as_str());
        });
    }

    {
        let wiring = wiring.clone();
        let weak = window.as_weak();
        let debounce = debounce.clone();
        ui.on_pick_suggestion(move |text| {
            debounce.stop();
            run_search(&weak, &wiring, text.as_str());
        });
    }

    {
        let wiring = wiring.clone();
        let weak = window.as_weak();
        let debounce = debounce.clone();
        ui.on_clear_query(move || {
            debounce.stop();
            wiring.app.search().set_input(String::new());
            actions::unload(wiring.app.runtime());
            if let Some(window) = weak.upgrade() {
                let ui = window.global::<SearchUi>();
                ui.set_query("".into());
                ui.set_popup_open(true);
                window.set_search_scroll(0.0);
                window.set_section(Section::Search);
                wiring.section_changed();
            }
        });
    }

    {
        let wiring = wiring.clone();
        let weak = window.as_weak();
        ui.on_focus_bar(move || {
            actions::ensure_local_search_loaded(wiring.app.runtime());
            if let Some(window) = weak.upgrade() {
                let ui = window.global::<SearchUi>();
                if window.get_section() != Section::Search {
                    window.set_details_open(false);
                    window.set_section(Section::Search);
                    wiring.section_changed();
                }
                ui.set_popup_open(true);
            }
        });
    }

    {
        let weak = window.as_weak();
        ui.on_dismiss_popup(move || {
            if let Some(window) = weak.upgrade() {
                let ui = window.global::<SearchUi>();
                ui.set_popup_open(false);
                ui.set_blur_search_seq(ui.get_blur_search_seq().wrapping_add(1));
            }
        });
    }

    {
        let wiring = wiring.clone();
        let weak = window.as_weak();
        ui.on_clear_history(move || {
            actions::clear_history(wiring.app.runtime());
            if let Some(window) = weak.upgrade() {
                let ui = window.global::<SearchUi>();
                if slint::Model::row_count(&ui.get_suggestions()) == 0 {
                    ui.set_popup_open(false);
                }
            }
        });
    }

    {
        let wiring = wiring.clone();
        let weak = window.as_weak();
        ui.on_see_all_row(move |index| {
            let Ok(idx) = usize::try_from(index) else {
                return;
            };
            let request = wiring
                .app
                .search()
                .view()
                .rows
                .get(idx)
                .map(|row| row.request.clone());
            let Some(request) = request else { return };
            actions::see_all(wiring.app.runtime(), request);
            if let Some(window) = weak.upgrade() {
                window.global::<SearchUi>().set_popup_open(false);
                window.set_discover_scroll(0.0);
                wiring.app.viewport().set_discover_selected(0);
                window.set_section(Section::Discover);
                wiring.section_changed();
            }
        });
    }
}

fn run_search(weak: &slint::Weak<MainWindow>, wiring: &Wiring, raw: &str) {
    let Some(trimmed) = actions::submit(wiring.app.runtime(), raw) else {
        return;
    };
    wiring.app.search().set_input(trimmed.clone());
    if let Some(window) = weak.upgrade() {
        let ui = window.global::<SearchUi>();
        if ui.get_query().as_str() != trimmed {
            ui.set_query(trimmed.into());
        }
        ui.set_popup_open(false);
        ui.set_blur_search_seq(ui.get_blur_search_seq().wrapping_add(1));
        window.set_details_open(false);
        window.set_search_scroll(0.0);
        window.set_section(Section::Search);
        wiring.section_changed();
    }
}
