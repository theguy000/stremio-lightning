//! Turning an `App` snapshot into Slint window properties.
//!
//! This is the only place in the app that knows both a screen's data and the window it lands in.
//! It decides nothing: every value here was decided by the screen that produced it.

mod board;
mod browse;
mod content_settings;
mod details_player;
mod mods;
mod mods_logs;
pub(crate) mod profile_svg;
mod profiles;
mod search;
mod settings;
pub(crate) mod spotlight;
pub(crate) mod sync;

pub(crate) use content_settings::wheel_content_list;
pub(crate) use details_player::tracks;
pub(crate) use mods_logs::{apply_logs_data, show_mods};
pub(crate) use settings::apply_settings;

use slint::ComponentHandle;

use crate::app::{App, ScreenMask, Snapshot};
use crate::plumbing::images::Images;
use crate::{CalendarUi, DetailsUi, MainWindow};

/// Drains `app`'s pending dirty `ScreenMask` on the UI thread and projects only the changed
/// screen slices onto `window`, cloning only `Arc` handles from `Snapshot`.
pub(crate) fn apply_dirty(window: &MainWindow, app: &App) -> ScreenMask {
    let mask = app.take_dirty();
    if mask.is_empty() {
        return mask;
    }
    let snapshot = app.snapshot();
    apply_mask(window, &snapshot, mask, app.data_dir(), app.images());
    mask
}

pub(crate) fn apply_mask(
    window: &MainWindow,
    snapshot: &Snapshot,
    mask: ScreenMask,
    data_dir: &std::path::Path,
    images: &Images,
) {
    sync::prune_slint_images(images);

    if mask.contains(ScreenMask::BOARD) {
        board::apply_board(window, &snapshot.board, images);
    }
    if mask.contains(ScreenMask::DISCOVER) {
        browse::apply_discover(window, &snapshot.discover, images);
    }
    if mask.contains(ScreenMask::LIBRARY) {
        browse::apply_library(window, &snapshot.library, images);
    }
    if mask.contains(ScreenMask::ADDONS) {
        browse::apply_addons(window, &snapshot.addons, images);
    }
    if mask.contains(ScreenMask::CALENDAR) {
        window
            .global::<CalendarUi>()
            .set_data(browse::calendar_view(&snapshot.calendar, images));
    }
    if mask.contains(ScreenMask::SETTINGS) {
        apply_settings(window, &snapshot.settings, data_dir, images);
        window
            .global::<DetailsUi>()
            .set_wrap_streams(snapshot.settings.wrap_streams);
    }
    if mask.contains(ScreenMask::MODS) {
        show_mods(window, &snapshot.mods);
    } else if mask.contains(ScreenMask::MODS_LOGS) {
        apply_logs_data(window, &snapshot.mods.logs);
    }
    if mask.contains(ScreenMask::PLAYER) {
        details_player::player_view(window, &snapshot.player, images);
    }
    if mask.contains(ScreenMask::DETAILS) {
        details_player::apply_details(
            window,
            &snapshot.details,
            snapshot.settings.wrap_streams,
            images,
        );
    }
    if mask.contains(ScreenMask::SEARCH) {
        search::apply_search(window, &snapshot.search, images);
    }
    if mask.contains(ScreenMask::SEARCH_POPUP) {
        search::apply_search_popup(window, &snapshot.search_popup);
    }
}
