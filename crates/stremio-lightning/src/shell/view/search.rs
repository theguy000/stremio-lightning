//! Projects `search::Data` and `search::PopupData` onto the Slint `SearchUi` global.

use std::rc::Rc;

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use super::sync::poster_data;
use crate::plumbing::images::Images;
use crate::screens::search::{self, RowState};
use crate::{CatalogRow, MainWindow, PosterData, SearchUi};

pub(super) fn apply_search(window: &MainWindow, data: &search::Data, images: &Images) {
    let ui = window.global::<SearchUi>();
    ui.set_submitted_query(data.query.clone().into());
    ui.set_has_catalogs(data.has_catalogs);
    let rows: Vec<CatalogRow> = data
        .rows
        .iter()
        .map(|row| match &row.state {
            RowState::Loading => CatalogRow {
                title: row.title.clone().into(),
                shape: row.shape.into(),
                menu: false,
                loading: true,
                error: SharedString::default(),
                can_see_all: false,
                cards: ModelRc::default(),
            },
            RowState::Error(err) => CatalogRow {
                title: row.title.clone().into(),
                shape: row.shape.into(),
                menu: false,
                loading: false,
                error: err.clone().into(),
                can_see_all: true,
                cards: ModelRc::default(),
            },
            RowState::Ready(cards) => {
                let items: Vec<PosterData> = cards.iter().map(|c| poster_data(c, images)).collect();
                CatalogRow {
                    title: row.title.clone().into(),
                    shape: row.shape.into(),
                    menu: false,
                    loading: false,
                    error: SharedString::default(),
                    can_see_all: true,
                    cards: ModelRc::new(VecModel::from(items)),
                }
            }
        })
        .collect();
    ui.set_rows(ModelRc::new(VecModel::from(rows)));
}

pub(super) fn apply_search_popup(window: &MainWindow, popup: &search::PopupData) {
    let ui = window.global::<SearchUi>();
    sync_strings(ui.get_history(), &popup.history, |m| ui.set_history(m));
    sync_strings(ui.get_suggestions(), &popup.suggestions, |m| {
        ui.set_suggestions(m)
    });
}

fn sync_strings(
    existing: ModelRc<SharedString>,
    items: &[String],
    assign: impl FnOnce(ModelRc<SharedString>),
) {
    let same = existing.row_count() == items.len()
        && items
            .iter()
            .enumerate()
            .all(|(i, s)| existing.row_data(i).is_some_and(|v| v.as_str() == s));
    if same {
        return;
    }
    let vec: Vec<SharedString> = items.iter().map(|s| s.clone().into()).collect();
    assign(ModelRc::new(Rc::new(VecModel::from(vec))));
}
