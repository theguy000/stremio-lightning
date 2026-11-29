//! Startup Search History loading and Board/Search catalog range sync for `AppStore`.

use stremio_core::constants::SEARCH_HISTORY_STORAGE_KEY;
use stremio_core::runtime::msg::{Action, ActionCatalogsWithExtra};
use stremio_core::runtime::{Env, RuntimeAction};
use stremio_core::types::profile::UID;
use stremio_core::types::search_history::SearchHistoryBucket;

use super::store::AppStore;
use super::AppModelField;
use crate::plumbing::env::AppEnv;
use crate::screens::search;

/// Loads persisted Search History for `uid`, ignoring missing/corrupt files or mismatched accounts.
pub(crate) fn load_search_history(tokio: &tokio::runtime::Handle, uid: UID) -> SearchHistoryBucket {
    match tokio.block_on(AppEnv::get_storage::<SearchHistoryBucket>(
        SEARCH_HISTORY_STORAGE_KEY,
    )) {
        Ok(Some(bucket)) if bucket.uid == uid => bucket,
        _ => SearchHistoryBucket::new(uid),
    }
}

impl AppStore {
    pub(crate) fn sync_board_catalogs(&self) {
        let Ok(model) = self.runtime.model() else {
            return;
        };
        let ids: Vec<String> = model
            .ctx
            .profile
            .addons
            .iter()
            .map(|a| a.manifest.id.clone())
            .collect();
        let count = model.board.catalogs.len();
        drop(model);
        let sig = (ids, count);
        let mut known = self.board_catalogs.lock().unwrap();
        if known.as_ref() == Some(&sig) {
            return;
        }
        *known = Some(sig);
        drop(known);
        if count > 0 {
            self.runtime.dispatch(RuntimeAction {
                field: Some(AppModelField::Board),
                action: Action::CatalogsWithExtra(ActionCatalogsWithExtra::LoadRange(
                    0..count.saturating_sub(1),
                )),
            });
        }
    }

    pub(crate) fn sync_search_catalogs(&self) {
        let Ok(model) = self.runtime.model() else {
            return;
        };
        let query = search::active_query(&model);
        let count = model.search.catalogs.len();
        let has_unrequested = model
            .search
            .catalogs
            .iter()
            .any(|cat| cat.first().is_some_and(|p| p.content.is_none()));
        let ids: Vec<String> = model
            .ctx
            .profile
            .addons
            .iter()
            .map(|a| a.manifest.id.clone())
            .collect();
        drop(model);
        if query.is_empty() || count == 0 {
            *self.search_catalogs.lock().unwrap() = None;
            return;
        }
        let sig = (ids, query, count);
        let mut known = self.search_catalogs.lock().unwrap();
        if known.as_ref() == Some(&sig) && !has_unrequested {
            return;
        }
        *known = Some(sig);
        drop(known);
        self.runtime.dispatch(RuntimeAction {
            field: Some(AppModelField::Search),
            action: Action::CatalogsWithExtra(ActionCatalogsWithExtra::LoadRange(
                0..count.saturating_sub(1),
            )),
        });
    }
}
