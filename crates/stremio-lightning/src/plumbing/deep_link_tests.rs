use super::*;

#[test]
fn parses_stremio_addon_and_detail_and_search_links() {
    assert_eq!(
        parse("stremio://v3-cinemeta.strem.io/manifest.json"),
        Some(DeepLink::Addon(
            "stremio://v3-cinemeta.strem.io/manifest.json".to_owned()
        ))
    );
    assert_eq!(
        parse("stremio:///detail/movie/tt0133093"),
        Some(DeepLink::Detail {
            meta_type: "movie".to_owned(),
            meta_id: "tt0133093".to_owned(),
            video_id: None,
        })
    );
    assert_eq!(
        parse("stremio://detail/series/tt0944947/tt0944947%3A1%3A1"),
        Some(DeepLink::Detail {
            meta_type: "series".to_owned(),
            meta_id: "tt0944947".to_owned(),
            video_id: Some("tt0944947:1:1".to_owned()),
        })
    );
    assert_eq!(
        parse("stremio:///search?search=dune"),
        Some(DeepLink::Search("dune".to_owned()))
    );
}

#[test]
fn parses_hex_and_base32_magnet_links() {
    let hex_magnet = "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=Sample+Movie&tr=udp%3A%2F%2Ftracker.example.com%3A80";
    assert_eq!(
        parse(hex_magnet),
        Some(DeepLink::Magnet {
            info_hash: [
                0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab,
                0xcd, 0xef, 0x01, 0x23, 0x45, 0x67
            ],
            announce: vec!["udp://tracker.example.com:80".to_owned()],
            title: Some("Sample Movie".to_owned()),
        })
    );

    // 32-char base32 for 20 zero bytes
    let b32_magnet = "magnet:?xt=urn:btih:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
    assert_eq!(
        parse(b32_magnet),
        Some(DeepLink::Magnet {
            info_hash: [0u8; 20],
            announce: vec![],
            title: None,
        })
    );
}

#[test]
fn parses_torrent_and_local_media_paths_and_cli_args() {
    assert_eq!(
        parse("/tmp/example.torrent"),
        Some(DeepLink::TorrentFile(PathBuf::from("/tmp/example.torrent")))
    );
    assert_eq!(
        parse("/tmp/movie.mkv"),
        Some(DeepLink::LocalMedia(PathBuf::from("/tmp/movie.mkv")))
    );
    assert_eq!(parse("   "), None);

    let targets = collect_cli_targets([
        "stremio-lightning",
        "-psn_0_12345",
        "--flag",
        "stremio:///detail/movie/tt0133093",
        "/tmp/movie.mp4",
    ]);
    assert_eq!(
        targets,
        vec!["stremio:///detail/movie/tt0133093", "/tmp/movie.mp4"]
    );
}

#[test]
fn parses_bencoded_torrent_bytes() {
    let clean = b"d8:announce26:http://tracker.example/ann13:announce-listll26:http://tracker.example/annel27:http://tracker2.example/annee4:infod4:name8:demo.mp4ee";
    let clean_meta = parse_torrent_bytes(clean).expect("valid clean torrent");
    assert_eq!(clean_meta.title.as_deref(), Some("demo.mp4"));
    assert_eq!(
        clean_meta.announce,
        vec![
            "http://tracker.example/ann".to_owned(),
            "http://tracker2.example/ann".to_owned(),
        ]
    );
    assert_ne!(clean_meta.info_hash, [0u8; 20]);
}
