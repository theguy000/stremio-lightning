use super::*;
use stremio_core::types::library::LibraryItem;
use stremio_core::types::resource::{Stream, StreamSource};

#[test]
fn torrent_and_plain_url_resolution_and_season_index() {
    let server = url::Url::parse("http://127.0.0.1:11470/").unwrap();
    let torrent = Stream {
        source: StreamSource::Torrent {
            info_hash: [0xab; 20],
            file_idx: None,
            announce: vec![],
            file_must_include: vec![],
        },
        name: None,
        description: None,
        thumbnail: None,
        subtitles: vec![],
        behavior_hints: Default::default(),
    };
    let urls = StreamUrls::new(torrent.convert(Some(&server)).unwrap(), Some(&server));
    let parsed = url::Url::parse(&address(&urls).unwrap()).unwrap();
    assert_eq!(
        (parsed.host_str(), parsed.port()),
        (Some("127.0.0.1"), Some(11470))
    );
    assert_eq!(parsed.path(), format!("/{}/-1", "ab".repeat(20)));

    let plain = Stream {
        source: StreamSource::Url {
            url: url::Url::parse("https://example.com/movie.mp4").unwrap(),
        },
        name: None,
        description: None,
        thumbnail: None,
        subtitles: vec![],
        behavior_hints: Default::default(),
    };
    let urls = StreamUrls::new(plain.convert(Some(&server)).unwrap(), Some(&server));
    assert_eq!(
        address(&urls).as_deref(),
        Some("https://example.com/movie.mp4")
    );

    let seasons = vec![
        Season {
            number: 0,
            label: "Special".into(),
        },
        Season {
            number: 1,
            label: "Season 1".into(),
        },
    ];
    assert_eq!(season_index(&seasons, None, 1), 1);
    assert_eq!(season_index(&seasons, Some(0), 0), 0);
    assert_eq!(season_index(&seasons, Some(9), 1), 1);
}

fn library_item_with_state(video_id: Option<&str>, time_offset: u64, duration: u64) -> LibraryItem {
    serde_json::from_value(serde_json::json!({
        "_id": "tt35538033",
        "name": "Resident Evil",
        "type": "movie",
        "removed": false,
        "temp": false,
        "_mtime": "2026-11-29T07:37:09Z",
        "state": {
            "timeWatched": 0,
            "timeOffset": time_offset,
            "overallTimeWatched": 0,
            "timesWatched": 0,
            "flaggedWatched": 0,
            "duration": duration,
            "video_id": video_id,
        }
    }))
    .expect("library item")
}

#[test]
fn resume_at_seconds_converts_millis_and_guards_bounds() {
    let item = library_item_with_state(Some("tt35538033"), 17_017, 5_629_632);
    assert_eq!(
        actions::resume_at_seconds(Some(&item), Some("tt35538033")),
        17.017
    );
    assert_eq!(actions::resume_at_seconds(Some(&item), Some("other")), 0.0);
    assert_eq!(
        actions::resume_at_seconds(
            Some(&library_item_with_state(None, 17_017, 5_629_632)),
            None
        ),
        0.0
    );

    let sentinel = library_item_with_state(Some("tt1:1:2"), 1, 1_440_000);
    assert_eq!(
        actions::resume_at_seconds(Some(&sentinel), Some("tt1:1:2")),
        0.0
    );

    let past_end = library_item_with_state(Some("tt1"), 5_630_000, 5_629_632);
    assert_eq!(
        actions::resume_at_seconds(Some(&past_end), Some("tt1")),
        0.0
    );

    let unknown_duration = library_item_with_state(Some("tt1"), 15_000, 0);
    assert_eq!(
        actions::resume_at_seconds(Some(&unknown_duration), Some("tt1")),
        15.0
    );
}
