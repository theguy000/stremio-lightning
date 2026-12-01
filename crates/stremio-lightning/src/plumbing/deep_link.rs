//! Launch target and deep-link parsing (`stremio://`, `magnet:`, `.torrent`, local media).

use std::path::PathBuf;

use url::Url;

pub use super::torrent_meta::{parse_torrent_bytes, parse_torrent_file, TorrentMeta};

const MEDIA_EXTENSIONS: &[&str] = &[
    "mp4", "mkv", "avi", "webm", "mov", "m4v", "ts", "m2ts", "flv", "wmv", "mpg", "mpeg", "ogv",
    "3gp", "mp3", "flac", "wav", "ogg", "m4a",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeepLink {
    Addon(String),
    Detail {
        meta_type: String,
        meta_id: String,
        video_id: Option<String>,
    },
    Search(String),
    Magnet {
        info_hash: [u8; 20],
        announce: Vec<String>,
        title: Option<String>,
    },
    TorrentFile(PathBuf),
    LocalMedia(PathBuf),
}

/// Filters CLI arguments (skipping argv[0] and flags like `-psn_...` on macOS).
pub fn collect_cli_targets<I, S>(args: I) -> Vec<String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    args.into_iter()
        .skip(1)
        .map(Into::into)
        .filter(|arg| {
            let trimmed = arg.trim();
            !trimmed.is_empty() && !trimmed.starts_with('-')
        })
        .collect()
}

pub fn parse(raw: &str) -> Option<DeepLink> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("stremio://") {
        return parse_stremio_url(trimmed);
    }
    if lower.starts_with("magnet:") {
        return parse_magnet(trimmed);
    }
    if lower.starts_with("file://") {
        let url = Url::parse(trimmed).ok()?;
        let path = url.to_file_path().ok()?;
        return classify_path(path);
    }
    classify_path(PathBuf::from(trimmed))
}

fn parse_stremio_url(raw: &str) -> Option<DeepLink> {
    let rest = &raw["stremio://".len()..];
    let normalized = format!("https://{rest}");
    let url = Url::parse(&normalized).ok()?;
    let host = url.host_str().unwrap_or("");
    let segments: Vec<String> = url
        .path_segments()
        .map(|s| {
            s.filter(|seg| !seg.is_empty())
                .map(percent_decode)
                .collect()
        })
        .unwrap_or_default();

    if host.eq_ignore_ascii_case("detail") {
        return detail_from_segments(&segments);
    }
    if host.is_empty()
        && segments
            .first()
            .is_some_and(|s| s.eq_ignore_ascii_case("detail"))
    {
        return detail_from_segments(&segments[1..]);
    }
    if host.eq_ignore_ascii_case("search")
        || (host.is_empty()
            && segments
                .first()
                .is_some_and(|s| s.eq_ignore_ascii_case("search")))
    {
        let query = url
            .query_pairs()
            .find(|(k, _)| k == "search" || k == "q")
            .map(|(_, v)| v.into_owned())
            .filter(|q| !q.trim().is_empty())?;
        return Some(DeepLink::Search(query));
    }
    if !host.is_empty() {
        return Some(DeepLink::Addon(raw.to_owned()));
    }
    None
}

fn detail_from_segments(segments: &[String]) -> Option<DeepLink> {
    let meta_type = segments.first()?.clone();
    let meta_id = segments.get(1)?.clone();
    if meta_type.is_empty() || meta_id.is_empty() {
        return None;
    }
    let video_id = segments.get(2).cloned().filter(|v| !v.is_empty());
    Some(DeepLink::Detail {
        meta_type,
        meta_id,
        video_id,
    })
}

fn parse_magnet(raw: &str) -> Option<DeepLink> {
    let url = Url::parse(raw).ok()?;
    let mut info_hash = None;
    let mut announce = Vec::new();
    let mut title = None;
    for (key, value) in url.query_pairs() {
        match key.as_ref() {
            "xt" => {
                if let Some(hash_str) = value
                    .strip_prefix("urn:btih:")
                    .or_else(|| value.strip_prefix("URN:BTIH:"))
                {
                    if let Some(decoded) = decode_btih(hash_str) {
                        info_hash = Some(decoded);
                    }
                }
            }
            "tr" => {
                let tr = value.trim();
                if !tr.is_empty() {
                    announce.push(tr.to_owned());
                }
            }
            "dn" => {
                let dn = value.trim();
                if !dn.is_empty() {
                    title = Some(dn.to_owned());
                }
            }
            _ => {}
        }
    }
    Some(DeepLink::Magnet {
        info_hash: info_hash?,
        announce,
        title,
    })
}

fn classify_path(path: PathBuf) -> Option<DeepLink> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());
    match ext.as_deref() {
        Some("torrent") => Some(DeepLink::TorrentFile(path)),
        Some(ext) if MEDIA_EXTENSIONS.contains(&ext) => Some(DeepLink::LocalMedia(path)),
        _ if path.is_file() => Some(DeepLink::LocalMedia(path)),
        _ => None,
    }
}

fn decode_btih(s: &str) -> Option<[u8; 20]> {
    let s = s.trim();
    if s.len() == 40 {
        let mut out = [0u8; 20];
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
        }
        return Some(out);
    }
    if s.len() == 32 {
        return decode_base32_20(s);
    }
    None
}

fn decode_base32_20(s: &str) -> Option<[u8; 20]> {
    let mut out = [0u8; 20];
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    let mut idx = 0;
    for ch in s.bytes() {
        let val = match ch {
            b'A'..=b'Z' => (ch - b'A') as u32,
            b'a'..=b'z' => (ch - b'a') as u32,
            b'2'..=b'7' => (ch - b'2' + 26) as u32,
            _ => return None,
        };
        buffer = (buffer << 5) | val;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            if idx >= 20 {
                return None;
            }
            out[idx] = ((buffer >> bits) & 0xff) as u8;
            idx += 1;
        }
    }
    (idx == 20).then_some(out)
}

fn percent_decode(input: &str) -> String {
    url::form_urlencoded::parse(format!("v={input}").as_bytes())
        .next()
        .map(|(_, v)| v.into_owned())
        .unwrap_or_else(|| input.to_owned())
}

#[cfg(test)]
#[path = "deep_link_tests.rs"]
mod tests;
