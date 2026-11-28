//! Headless unit tests for Search runtime isolation, Search History, LocalSearch, and projections.

use std::collections::HashMap;

use chrono::{Duration, Utc};
use serde_json::json;
use stremio_core::constants::SEARCH_EXTRA_NAME;
use stremio_core::models::catalogs_with_extra::Selected as CatalogsSelected;
use stremio_core::models::common::{Loadable, ResourceError, ResourceLoadable};
use stremio_core::models::local_search::Searchable;
use stremio_core::runtime::msg::{Action, ActionLoad};
use stremio_core::runtime::RuntimeAction;
use stremio_core::types::addon::{Descriptor, ExtraValue, ResourcePath, ResourceRequest};
use stremio_core::types::profile::Profile;
use stremio_core::types::resource::MetaItemPreview;
use stremio_core::types::search_history::SearchHistoryBucket;
use url::Url;

use super::{actions, data_with_extras, popup_data, RowState, MAX_HISTORY, MAX_SUGGESTIONS};
use crate::app::{build, AppModelField};
use crate::plumbing::local_settings::{CatalogKey, LocalExtras};
use crate::screens::settings::content::catalog_item_id;

fn searchable_addon(url: &str, id: &str, name: &str, cat_id: &str, kind: &str) -> Descriptor {
    serde_json::from_value(json!({
        "transportUrl": url,
        "manifest": {
            "id": id,
            "version": "1.0.0",
            "name": name,
            "types": [kind],
            "resources": ["catalog"],
            "catalogs": [{
                "id": cat_id,
                "type": kind,
                "name": name,
                "extra": [{ "name": SEARCH_EXTRA_NAME, "isRequired": false }]
            }]
        }
    }))
    .unwrap()
}

fn preview(id: &str, name: &str, shape: &str) -> MetaItemPreview {
    serde_json::from_value(json!({
        "id": id,
        "type": "movie",
        "name": name,
        "poster": format!("https://img.example/{id}.jpg"),
        "posterShape": shape
    }))
    .unwrap()
}

fn searchable(id: &str, name: &str) -> Searchable {
    Searchable {
        id: id.into(),
        name: name.into(),
        r#type: "movie".into(),
        poster: None,
        imdb_rating: None,
        popularity: None,
        release_info: None,
    }
}

#[test]
fn board_and_search_actions_are_strictly_isolated() {
    let profile = Profile {
        addons: vec![searchable_addon(
            "https://a.example/manifest.json",
            "addon.a",
            "Alpha",
            "top",
            "movie",
        )],
        ..Default::default()
    };
    let (runtime, _events) = build::runtime(profile);

    runtime.dispatch(RuntimeAction {
        field: Some(AppModelField::Board),
        action: Action::Load(ActionLoad::CatalogsWithExtra(CatalogsSelected {
            r#type: None,
            extra: vec![],
        })),
    });
    assert_eq!(
        actions::submit(&runtime, "  matrix  ").as_deref(),
        Some("matrix")
    );

    {
        let model = runtime.model().unwrap();
        assert_eq!(model.board.selected.as_ref().unwrap().extra, vec![]);
        assert_eq!(
            model.search.selected.as_ref().unwrap().extra,
            vec![ExtraValue {
                name: SEARCH_EXTRA_NAME.into(),
                value: "matrix".into(),
            }]
        );
        assert!(model.ctx.search_history.items.contains_key("matrix"));
    }

    actions::unload(&runtime);
    let model = runtime.model().unwrap();
    assert!(model.search.selected.is_none());
    assert!(model.search.catalogs.is_empty());
    assert!(model.board.selected.is_some());
    assert_eq!(model.board.catalogs.len(), 1);
}

#[test]
fn blank_and_magnet_submits_do_not_pollute_search_or_history() {
    let (runtime, _events) = build::runtime(Profile::default());
    assert_eq!(actions::submit(&runtime, "   "), None);
    assert_eq!(
        actions::submit(
            &runtime,
            "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567"
        ),
        None
    );
    let model = runtime.model().unwrap();
    assert!(model.search.selected.is_none());
    assert!(model.ctx.search_history.items.is_empty());
}

#[test]
fn popup_sorts_history_caps_at_eight_dedups_suggestions_and_clears_history() {
    let profile = Profile::default();
    let now = Utc::now();
    let mut items = HashMap::new();
    for i in 0..10 {
        items.insert(format!("query-{i:02}"), now + Duration::seconds(i));
    }
    let history = SearchHistoryBucket {
        uid: profile.uid(),
        items,
    };
    let (runtime, _events) = build::runtime_with_history(profile, history);

    let mut model = runtime.model().unwrap().clone();
    model.local_search.search_results = vec![
        searchable("tt1", "Dune"),
        searchable("tt2", "Dune"),
        searchable("tt3", "Dune: Part Two"),
        searchable("tt4", "Dunkirk"),
        searchable("tt5", "Dungeons & Dragons"),
        searchable("tt6", "Dummy"),
        searchable("tt7", "Dust"),
    ];

    let blank = popup_data(&model, "  ");
    assert_eq!(blank.history.len(), MAX_HISTORY);
    assert_eq!(blank.history[0], "query-09");
    assert_eq!(blank.history[7], "query-02");
    assert!(blank.suggestions.is_empty());

    let magnet = popup_data(&model, "magnet:?xt=urn:btih:abc");
    assert!(magnet.suggestions.is_empty());

    let typed = popup_data(&model, "du");
    assert_eq!(typed.suggestions.len(), MAX_SUGGESTIONS);
    assert_eq!(
        typed.suggestions,
        vec![
            "Dune",
            "Dune: Part Two",
            "Dunkirk",
            "Dungeons & Dragons",
            "Dummy",
        ]
    );

    actions::clear_history(&runtime);
    let cleared = popup_data(&runtime.model().unwrap(), "");
    assert!(cleared.history.is_empty());

    let foreign = SearchHistoryBucket {
        uid: serde_json::from_value(json!("other-user")).unwrap(),
        items: HashMap::from([("secret".into(), now)]),
    };
    let (rt_foreign, _ev) = build::runtime_with_history(Profile::default(), foreign);
    assert!(popup_data(&rt_foreign.model().unwrap(), "")
        .history
        .is_empty());
}

#[test]
fn search_projection_handles_states_dedup_and_content_settings() {
    let url_a = "https://a.example/manifest.json";
    let url_b = "https://b.example/manifest.json";
    let url_c = "https://c.example/manifest.json";
    let profile = Profile {
        addons: vec![
            searchable_addon(url_a, "a", "First", "c1", "movie"),
            searchable_addon(url_b, "b", "Second", "c2", "series"),
            searchable_addon(url_c, "c", "Third", "c3", "movie"),
        ],
        ..Default::default()
    };
    let (runtime, _events) = build::runtime(profile);
    let mut model = runtime.model().unwrap().clone();
    model.search.selected = Some(CatalogsSelected {
        r#type: None,
        extra: vec![ExtraValue {
            name: SEARCH_EXTRA_NAME.into(),
            value: "dune".into(),
        }],
    });
    let mk_req = |u: &str, k: &str, id: &str| ResourceRequest {
        base: Url::parse(u).unwrap(),
        path: ResourcePath {
            resource: "catalog".into(),
            r#type: k.into(),
            id: id.into(),
            extra: vec![ExtraValue {
                name: SEARCH_EXTRA_NAME.into(),
                value: "dune".into(),
            }],
        },
    };
    let mut many = vec![preview("tt0", "Dup", "landscape")];
    many.push(preview("tt0", "Dup Again", "poster"));
    for i in 1..=12 {
        many.push(preview(&format!("tt{i}"), &format!("Movie {i}"), "poster"));
    }
    model.search.catalogs = vec![
        vec![ResourceLoadable {
            request: mk_req(url_a, "movie", "c1"),
            content: Some(Loadable::Ready(many)),
        }],
        vec![ResourceLoadable {
            request: mk_req(url_b, "series", "c2"),
            content: Some(Loadable::Err(ResourceError::EmptyContent)),
        }],
        vec![ResourceLoadable {
            request: mk_req(url_c, "movie", "c3"),
            content: Some(Loadable::Err(ResourceError::UnexpectedResponse(
                "addon offline".into(),
            ))),
        }],
    ];

    let mut extras = LocalExtras::default();
    let key_a = CatalogKey {
        transport_url: url_a.into(),
        r#type: "movie".into(),
        id: "c1".into(),
    };
    let key_c = CatalogKey {
        transport_url: url_c.into(),
        r#type: "movie".into(),
        id: "c3".into(),
    };
    extras.content.search_order = vec![key_c.clone(), key_a.clone()];
    extras
        .content
        .custom_titles
        .insert(catalog_item_id("search", &key_a), "My Movies".into());

    let out = data_with_extras(&model, &extras);
    assert_eq!(out.query, "dune");
    assert!(out.has_catalogs);
    assert_eq!(out.rows.len(), 2);
    assert_eq!(out.rows[0].title, "Third - Movie");
    assert!(matches!(&out.rows[0].state, RowState::Error(e) if e.contains("addon offline")));
    assert_eq!(out.rows[1].title, "My Movies");
    assert_eq!(out.rows[1].shape, "landscape");
    match &out.rows[1].state {
        RowState::Ready(cards) => {
            assert_eq!(cards.len(), 10);
            assert_eq!(cards[0].id, "tt0");
            assert_eq!(cards[1].id, "tt1");
        }
        other => panic!("expected Ready row, got {other:?}"),
    }

    extras.content.hidden_search_catalogs.push(key_a);
    let hidden_out = data_with_extras(&model, &extras);
    assert_eq!(hidden_out.rows.len(), 1);
    assert_eq!(hidden_out.rows[0].title, "Third - Movie");
}
