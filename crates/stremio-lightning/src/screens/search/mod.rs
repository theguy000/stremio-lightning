//! Search screen & Search Bar popup projections (zero Slint, pure Rust).
//! Based on stremio-web src/routes/Search and HorizontalNavBar/SearchBar.

pub mod actions;

use std::collections::HashSet;

use stremio_core::constants::SEARCH_EXTRA_NAME;
use stremio_core::models::common::{Loadable, ResourceError};
use stremio_core::types::addon::ResourceRequest;
use stremio_core::types::resource::MetaItemPreview;

use super::settings::content::{catalog_key, catalog_rank, custom_catalog_title};
use super::{card_of, catalog_title, library_state, shape_of, Card};
use crate::plumbing::local_settings::LocalExtras;
use crate::AppModel;

pub const MAX_HISTORY: usize = 8;
pub const MAX_SUGGESTIONS: usize = 5;
pub const CATALOG_PREVIEW_SIZE: usize = 10;

/// Returns true when the input looks like a magnet URI (suppressed from suggestions and history).
pub fn is_magnet_query(input: &str) -> bool {
    let lower = input.trim().to_ascii_lowercase();
    lower.starts_with("magnet:?") || lower == "magnet:"
}

#[derive(Clone, Debug, PartialEq)]
pub enum RowState {
    Loading,
    Ready(Vec<Card>),
    Error(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub title: String,
    pub shape: &'static str,
    pub state: RowState,
    pub request: ResourceRequest,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    pub query: String,
    pub has_catalogs: bool,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PopupData {
    pub history: Vec<String>,
    pub suggestions: Vec<String>,
}

pub fn data(model: &AppModel) -> Data {
    data_with_extras(model, &LocalExtras::default())
}

/// Projects Search results honoring `Settings -> Content -> Search` order, visibility, and renames.
pub fn data_with_extras(model: &AppModel, extras: &LocalExtras) -> Data {
    let query = active_query(model);
    if query.is_empty() {
        return Data::default();
    }
    let has_catalogs = !model.search.catalogs.is_empty();
    let mut ranked: Vec<(usize, Row)> = Vec::new();
    for catalog in &model.search.catalogs {
        let Some(page) = catalog.first() else {
            continue;
        };
        let key = catalog_key(&page.request);
        if extras.content.hidden_search_catalogs.contains(&key) {
            continue;
        }
        let rank = catalog_rank(&extras.content.search_order, &key);
        let title = custom_catalog_title(&extras.content, "search", &key)
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| catalog_title(model, &page.request));
        let row = match &page.content {
            None | Some(Loadable::Loading) => Some(Row {
                title,
                shape: "poster",
                state: RowState::Loading,
                request: page.request.clone(),
            }),
            Some(Loadable::Err(ResourceError::EmptyContent)) => None,
            Some(Loadable::Err(err)) => Some(Row {
                title,
                shape: "poster",
                state: RowState::Error(err.to_string()),
                request: page.request.clone(),
            }),
            Some(Loadable::Ready(items)) => {
                let unique = dedup_preview(items);
                if unique.is_empty() {
                    None
                } else {
                    let shape = shape_of(unique.iter().copied());
                    let cards = unique
                        .into_iter()
                        .map(|item| {
                            let mut card = card_of(item);
                            card.watched = library_state(model, &item.id).1;
                            card
                        })
                        .collect();
                    Some(Row {
                        title,
                        shape,
                        state: RowState::Ready(cards),
                        request: page.request.clone(),
                    })
                }
            }
        };
        if let Some(row) = row {
            ranked.push((rank, row));
        }
    }
    ranked.sort_by_key(|(rank, _)| *rank);
    Data {
        query,
        has_catalogs,
        rows: ranked.into_iter().map(|(_, row)| row).collect(),
    }
}

/// Projects Search History (newest-first, max 8) and LocalSearch suggestions (deduped, max 5).
pub fn popup_data(model: &AppModel, input: &str) -> PopupData {
    let mut history_pairs: Vec<(&String, &chrono::DateTime<chrono::Utc>)> =
        model.ctx.search_history.items.iter().collect();
    history_pairs.sort_by(|(a_q, a_t), (b_q, b_t)| b_t.cmp(a_t).then_with(|| a_q.cmp(b_q)));
    let history = history_pairs
        .into_iter()
        .filter(|(q, _)| !q.trim().is_empty())
        .take(MAX_HISTORY)
        .map(|(q, _)| q.clone())
        .collect();

    let suggestions = if input.trim().is_empty() || is_magnet_query(input) {
        Vec::new()
    } else {
        let mut seen = HashSet::new();
        model
            .local_search
            .search_results
            .iter()
            .filter_map(|item| {
                let name = item.name.trim();
                (!name.is_empty() && seen.insert(name)).then(|| name.to_owned())
            })
            .take(MAX_SUGGESTIONS)
            .collect()
    };

    PopupData {
        history,
        suggestions,
    }
}

pub fn card_images(data: &Data) -> impl Iterator<Item = String> + '_ {
    data.rows
        .iter()
        .flat_map(|row| match &row.state {
            RowState::Ready(cards) => cards.as_slice(),
            RowState::Loading | RowState::Error(_) => &[],
        })
        .filter_map(|card| card.poster.clone())
}

pub(crate) fn active_query(model: &AppModel) -> String {
    model
        .search
        .selected
        .as_ref()
        .and_then(|sel| {
            sel.extra
                .iter()
                .find(|ev| ev.name == SEARCH_EXTRA_NAME)
                .map(|ev| ev.value.trim().to_owned())
        })
        .unwrap_or_default()
}

fn dedup_preview(items: &[MetaItemPreview]) -> Vec<&MetaItemPreview> {
    let mut seen = HashSet::new();
    items
        .iter()
        .filter(|item| seen.insert(item.id.as_str()))
        .take(CATALOG_PREVIEW_SIZE)
        .collect()
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
