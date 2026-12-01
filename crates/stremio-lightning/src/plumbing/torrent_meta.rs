//! Minimal bencode `.torrent` parser extracting `info_hash`, trackers, and display name.

use std::path::Path;

use sha1::{Digest, Sha1};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TorrentMeta {
    pub info_hash: [u8; 20],
    pub announce: Vec<String>,
    pub title: Option<String>,
}

pub fn parse_torrent_file(path: &Path) -> Result<TorrentMeta, String> {
    let bytes =
        std::fs::read(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    parse_torrent_bytes(&bytes)
}

/// Extracts the SHA-1 `info_hash`, tracker list, and display name from a bencoded `.torrent` file.
pub fn parse_torrent_bytes(bytes: &[u8]) -> Result<TorrentMeta, String> {
    if bytes.first() != Some(&b'd') {
        return Err("torrent file does not start with a bencoded dictionary".to_owned());
    }
    let mut pos = 1;
    let mut info_hash = None;
    let mut announce = Vec::new();
    let mut title = None;

    while pos < bytes.len() && bytes[pos] != b'e' {
        let key = read_bencode_bytes(bytes, &mut pos)?;
        let val_start = pos;
        let val_end = skip_bencode_value(bytes, pos)?;
        let val_slice = &bytes[val_start..val_end];
        match key {
            b"info" => {
                let digest = Sha1::digest(val_slice);
                let mut hash = [0u8; 20];
                hash.copy_from_slice(&digest);
                info_hash = Some(hash);
                title = extract_info_name(val_slice);
            }
            b"announce" => {
                if let Ok(s) = decode_bencode_string(val_slice) {
                    if !s.is_empty() && !announce.contains(&s) {
                        announce.push(s);
                    }
                }
            }
            b"announce-list" => {
                collect_announce_list(val_slice, &mut announce);
            }
            _ => {}
        }
        pos = val_end;
    }

    Ok(TorrentMeta {
        info_hash: info_hash
            .ok_or_else(|| "torrent file is missing an info dictionary".to_owned())?,
        announce,
        title,
    })
}

fn read_bencode_bytes<'a>(data: &'a [u8], pos: &mut usize) -> Result<&'a [u8], String> {
    let colon = data[*pos..]
        .iter()
        .position(|&b| b == b':')
        .ok_or_else(|| "malformed bencode string length".to_owned())?;
    let len_str = std::str::from_utf8(&data[*pos..*pos + colon])
        .map_err(|_| "invalid bencode string length".to_owned())?;
    let len: usize = len_str
        .parse()
        .map_err(|_| "invalid bencode string length".to_owned())?;
    let start = *pos + colon + 1;
    let end = start
        .checked_add(len)
        .filter(|&e| e <= data.len())
        .ok_or_else(|| "truncated bencode string".to_owned())?;
    *pos = end;
    Ok(&data[start..end])
}

fn decode_bencode_string(slice: &[u8]) -> Result<String, String> {
    let mut pos = 0;
    let raw = read_bencode_bytes(slice, &mut pos)?;
    Ok(String::from_utf8_lossy(raw).into_owned())
}

fn skip_bencode_value(data: &[u8], mut pos: usize) -> Result<usize, String> {
    let &tag = data
        .get(pos)
        .ok_or_else(|| "unexpected end of bencode data".to_owned())?;
    match tag {
        b'i' => {
            let end = data[pos + 1..]
                .iter()
                .position(|&b| b == b'e')
                .ok_or_else(|| "unterminated bencode integer".to_owned())?;
            Ok(pos + 1 + end + 1)
        }
        b'l' => {
            pos += 1;
            while pos < data.len() && data[pos] != b'e' {
                pos = skip_bencode_value(data, pos)?;
            }
            if data.get(pos) != Some(&b'e') {
                return Err("unterminated bencode list".to_owned());
            }
            Ok(pos + 1)
        }
        b'd' => {
            pos += 1;
            while pos < data.len() && data[pos] != b'e' {
                let _ = read_bencode_bytes(data, &mut pos)?;
                pos = skip_bencode_value(data, pos)?;
            }
            if data.get(pos) != Some(&b'e') {
                return Err("unterminated bencode dict".to_owned());
            }
            Ok(pos + 1)
        }
        b'0'..=b'9' => {
            let _ = read_bencode_bytes(data, &mut pos)?;
            Ok(pos)
        }
        _ => Err("unexpected bencode tag".to_owned()),
    }
}

fn extract_info_name(info_slice: &[u8]) -> Option<String> {
    if info_slice.first() != Some(&b'd') {
        return None;
    }
    let mut pos = 1;
    while pos < info_slice.len() && info_slice[pos] != b'e' {
        let key = read_bencode_bytes(info_slice, &mut pos).ok()?;
        let val_start = pos;
        let val_end = skip_bencode_value(info_slice, pos).ok()?;
        if key == b"name" {
            return decode_bencode_string(&info_slice[val_start..val_end]).ok();
        }
        pos = val_end;
    }
    None
}

fn collect_announce_list(slice: &[u8], out: &mut Vec<String>) {
    if slice.first() != Some(&b'l') {
        return;
    }
    let mut pos = 1;
    while pos < slice.len() && slice[pos] != b'e' {
        if slice[pos] == b'l' {
            pos += 1;
            while pos < slice.len() && slice[pos] != b'e' {
                if let Ok(raw) = read_bencode_bytes(slice, &mut pos) {
                    let s = String::from_utf8_lossy(raw).into_owned();
                    if !s.is_empty() && !out.contains(&s) {
                        out.push(s);
                    }
                } else {
                    return;
                }
            }
            pos = pos.saturating_add(1);
        } else if let Ok(next) = skip_bencode_value(slice, pos) {
            pos = next;
        } else {
            return;
        }
    }
}
