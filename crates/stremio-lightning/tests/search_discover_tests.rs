use serde_json::json;
use stremio_core::constants::SEARCH_EXTRA_NAME;
use stremio_core::models::catalog_with_filters::Selected as DiscoverSelected;
use stremio_core::models::common::{Loadable, ResourceLoadable};
use stremio_core::types::addon::{Descriptor, ExtraValue, ResourcePath, ResourceRequest};
use stremio_core::types::profile::Profile;
use stremio_core::types::resource::MetaItemPreview;
use stremio_lightning::app::build;
use stremio_lightning::plumbing::local_settings::{CatalogKey, LocalExtras};
use stremio_lightning::screens::discover;
use url::Url;

#[test]
fn discover_see_all_exempts_search_extra_from_hidden() {
    let url = "https://a.example/manifest.json";
    let addon: Descriptor = serde_json::from_value(json!({
        "transportUrl": url,
        "manifest": {
            "id": "a", "version": "1.0.0", "name": "Alpha",
            "types": ["movie"], "resources": ["catalog"],
            "catalogs": [{ "id": "c1", "type": "movie", "name": "Alpha", "extra": [{ "name": SEARCH_EXTRA_NAME, "isRequired": false }] }]
        }
    })).unwrap();
    let profile = Profile {
        addons: vec![addon],
        ..Default::default()
    };
    let (runtime, _events) = build::runtime(profile);
    let mut model = runtime.model().unwrap().clone();
    let req = ResourceRequest {
        base: Url::parse(url).unwrap(),
        path: ResourcePath {
            resource: "catalog".into(),
            r#type: "movie".into(),
            id: "c1".into(),
            extra: vec![ExtraValue {
                name: SEARCH_EXTRA_NAME.into(),
                value: "dune".into(),
            }],
        },
    };
    let preview: MetaItemPreview = serde_json::from_value(json!({
        "id": "tt1", "type": "movie", "name": "Dune", "posterShape": "poster"
    }))
    .unwrap();
    model.discover.selected = Some(DiscoverSelected {
        request: req.clone(),
    });
    model.discover.catalog = vec![ResourceLoadable {
        request: req,
        content: Some(Loadable::Ready(vec![preview])),
    }];
    let mut extras = LocalExtras::default();
    extras.content.hidden_discover_catalogs.push(CatalogKey {
        transport_url: url.into(),
        r#type: "movie".into(),
        id: "c1".into(),
    });
    let out = discover::data_with_extras(&model, &extras);
    assert_eq!(out.cards.len(), 1);
    assert!(discover::fallback_request_if_hidden(&model, &extras.content).is_none());
}
