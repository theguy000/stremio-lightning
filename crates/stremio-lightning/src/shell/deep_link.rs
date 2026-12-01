//! Shell adapter for focusing the window and opening deep links / launch targets.

use std::path::Path;

use slint::ComponentHandle;
use stremio_core::models::player::Selected as PlayerSelected;
use stremio_core::runtime::msg::{Action, ActionLoad};
use stremio_core::runtime::RuntimeAction;
use stremio_core::types::resource::{Stream, StreamSource};
use url::Url;

use crate::plumbing::deep_link::{self, DeepLink};
use crate::plumbing::logs;
use crate::screens::{addons, details, search};
use crate::shell::tray;
use crate::shell::wiring::Wiring;
use crate::{MainWindow, SearchUi, Section};

pub(crate) fn handle_targets(window: &MainWindow, wiring: &Wiring, targets: &[String]) {
    tray::focus_window(window);
    for raw in targets {
        let Some(target) = deep_link::parse(raw) else {
            wiring.app.logs().record(
                logs::Source::App,
                "DeepLink",
                logs::Level::Warn,
                &format!("ignored unrecognized launch target: {raw}"),
            );
            continue;
        };
        dispatch_one(window, wiring, target);
    }
}

fn dispatch_one(window: &MainWindow, wiring: &Wiring, target: DeepLink) {
    match target {
        DeepLink::Addon(url) => {
            window.set_section(Section::Addons);
            if let Err(err) = addons::open_details(wiring.app.runtime(), &url) {
                wiring.app.logs().record(
                    logs::Source::App,
                    "DeepLink",
                    logs::Level::Warn,
                    &format!("addon deep link failed: {err}"),
                );
            }
        }
        DeepLink::Detail {
            meta_type,
            meta_id,
            video_id,
        } => {
            wiring.open_item(meta_id, meta_type, String::new());
            if let Some(vid) = video_id {
                wiring.app.details().set_picked(Some(vid.clone()));
                details::pick(wiring.app.runtime(), &vid);
            }
        }
        DeepLink::Search(query) => {
            window.set_section(Section::Search);
            window.global::<SearchUi>().set_query(query.clone().into());
            wiring.app.search().set_input(query.clone());
            let _ = search::actions::submit(wiring.app.runtime(), &query);
        }
        DeepLink::Magnet {
            info_hash,
            announce,
            title,
        } => {
            open_torrent(wiring, info_hash, announce, title);
        }
        DeepLink::TorrentFile(path) => match deep_link::parse_torrent_file(&path) {
            Ok(meta) => open_torrent(wiring, meta.info_hash, meta.announce, meta.title),
            Err(err) => {
                wiring.app.logs().record(
                    logs::Source::App,
                    "DeepLink",
                    logs::Level::Warn,
                    &format!("failed to open torrent file {}: {err}", path.display()),
                );
            }
        },
        DeepLink::LocalMedia(path) => open_local_media(wiring, &path),
    }
}

fn open_torrent(
    wiring: &Wiring,
    info_hash: [u8; 20],
    announce: Vec<String>,
    title: Option<String>,
) {
    let stream = Stream {
        source: StreamSource::Torrent {
            info_hash,
            file_idx: None,
            announce,
            file_must_include: vec![],
        },
        name: title,
        description: None,
        thumbnail: None,
        subtitles: vec![],
        behavior_hints: Default::default(),
    };
    dispatch_player(wiring, stream);
}

fn open_local_media(wiring: &Wiring, path: &Path) {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let Ok(url) = Url::from_file_path(&abs) else {
        wiring.app.logs().record(
            logs::Source::App,
            "DeepLink",
            logs::Level::Warn,
            &format!(
                "could not convert local media path to URL: {}",
                abs.display()
            ),
        );
        return;
    };
    let name = abs
        .file_name()
        .and_then(|n| n.to_str())
        .map(ToOwned::to_owned);
    let stream = Stream {
        source: StreamSource::Url { url },
        name,
        description: None,
        thumbnail: None,
        subtitles: vec![],
        behavior_hints: Default::default(),
    };
    dispatch_player(wiring, stream);
}

fn dispatch_player(wiring: &Wiring, stream: Stream) {
    let selected = PlayerSelected {
        stream,
        stream_request: None,
        meta_request: None,
        subtitles_path: None,
    };
    wiring.app.runtime().dispatch(RuntimeAction {
        field: None,
        action: Action::Load(ActionLoad::Player(Box::new(selected))),
    });
}
