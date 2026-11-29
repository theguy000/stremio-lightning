//! Core dispatch actions for the Search bar, Search popup, and Search Results screen.

use stremio_core::constants::SEARCH_EXTRA_NAME;
use stremio_core::models::catalog_with_filters::Selected as CatalogSelected;
use stremio_core::models::catalogs_with_extra::Selected as SearchSelected;
use stremio_core::models::common::Loadable;
use stremio_core::runtime::msg::{
    Action, ActionCatalogsWithExtra, ActionCtx, ActionLoad, ActionSearch,
};
use stremio_core::runtime::RuntimeAction;
use stremio_core::types::addon::{ExtraValue, ResourceRequest};

use super::{is_magnet_query, MAX_SUGGESTIONS};
use crate::app::{AppModelField, AppRuntime};

/// Dispatches a search query scoped strictly to `AppModelField::Search` and starts loading its
/// planned catalog range. Returns the trimmed query, or `None` if ignored (blank or magnet URI).
pub fn submit(runtime: &AppRuntime, raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || is_magnet_query(trimmed) {
        return None;
    }
    runtime.dispatch(RuntimeAction {
        field: Some(AppModelField::Search),
        action: Action::Load(ActionLoad::CatalogsWithExtra(SearchSelected {
            r#type: None,
            extra: vec![ExtraValue {
                name: SEARCH_EXTRA_NAME.to_owned(),
                value: trimmed.to_owned(),
            }],
        })),
    });
    let count = runtime
        .model()
        .map(|m| m.search.catalogs.len())
        .unwrap_or(0);
    if count > 0 {
        runtime.dispatch(RuntimeAction {
            field: Some(AppModelField::Search),
            action: Action::CatalogsWithExtra(ActionCatalogsWithExtra::LoadRange(
                0..count.saturating_sub(1),
            )),
        });
    }
    Some(trimmed.to_owned())
}

/// Clears active Search results without affecting Board catalogs.
pub fn unload(runtime: &AppRuntime) {
    runtime.dispatch(RuntimeAction {
        field: Some(AppModelField::Search),
        action: Action::Unload,
    });
}

/// Fetches Cinemeta's local fuzzy autocomplete feed.
pub fn load_local_search(runtime: &AppRuntime) {
    runtime.dispatch(RuntimeAction {
        field: Some(AppModelField::LocalSearch),
        action: Action::Load(ActionLoad::LocalSearch),
    });
}

/// Ensures the local autocomplete feed has been requested (retrying only if never loaded or failed).
pub fn ensure_local_search_loaded(runtime: &AppRuntime) {
    let should_load = runtime
        .model()
        .is_ok_and(|m| matches!(m.local_search.latest_records, None | Some(Loadable::Err(_))));
    if should_load {
        load_local_search(runtime);
    }
}

/// Queries the in-memory `LocalSearch` fuzzy index for up to `MAX_SUGGESTIONS` titles.
pub fn query_local_search(runtime: &AppRuntime, raw: &str) {
    let trimmed = raw.trim();
    if trimmed.is_empty() || is_magnet_query(trimmed) {
        return;
    }
    runtime.dispatch(RuntimeAction {
        field: Some(AppModelField::LocalSearch),
        action: Action::Search(ActionSearch::Search {
            search_query: trimmed.to_owned(),
            max_results: MAX_SUGGESTIONS,
        }),
    });
}

/// Clears saved Search History in `Ctx` (persisted via core storage).
pub fn clear_history(runtime: &AppRuntime) {
    runtime.dispatch(RuntimeAction {
        field: Some(AppModelField::Ctx),
        action: Action::Ctx(ActionCtx::ClearSearchHistory),
    });
}

/// Opens a Search catalog row's full paginated results in Discover, preserving the `search` extra.
pub fn see_all(runtime: &AppRuntime, request: ResourceRequest) {
    runtime.dispatch(RuntimeAction {
        field: Some(AppModelField::Discover),
        action: Action::Load(ActionLoad::CatalogWithFilters(Some(CatalogSelected {
            request,
        }))),
    });
}
