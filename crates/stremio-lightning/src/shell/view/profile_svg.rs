//! Bundled original Netflix-style SVG loader and uniform `LocalProfileAvatar -> slint::Image` resolver.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

use super::sync::slint_image;
use crate::plumbing::images::Images;
use crate::plumbing::profile_avatars;
use crate::plumbing::profile_store::LocalProfileAvatar;
use crate::screens::settings::profile_avatars::{self as screen_avatars, stremio_avatar_url};

thread_local! {
    static LOCAL_CACHE: RefCell<HashMap<String, Image>> = RefCell::new(HashMap::new());
}

pub(crate) fn svg_bytes(id: &str) -> Option<&'static [u8]> {
    match id {
        "smile-blue" => Some(include_bytes!("../../../ui/avatars/smile-blue.svg")),
        "smile-red" => Some(include_bytes!("../../../ui/avatars/smile-red.svg")),
        "smile-yellow" => Some(include_bytes!("../../../ui/avatars/smile-yellow.svg")),
        "smile-green" => Some(include_bytes!("../../../ui/avatars/smile-green.svg")),
        "smile-purple" => Some(include_bytes!("../../../ui/avatars/smile-purple.svg")),
        "smile-pink" => Some(include_bytes!("../../../ui/avatars/smile-pink.svg")),
        "smile-teal" => Some(include_bytes!("../../../ui/avatars/smile-teal.svg")),
        "smile-charcoal" => Some(include_bytes!("../../../ui/avatars/smile-charcoal.svg")),
        "char-robot" => Some(include_bytes!("../../../ui/avatars/char-robot.svg")),
        "char-penguin" => Some(include_bytes!("../../../ui/avatars/char-penguin.svg")),
        "char-cat" => Some(include_bytes!("../../../ui/avatars/char-cat.svg")),
        "char-alien" => Some(include_bytes!("../../../ui/avatars/char-alien.svg")),
        "char-fox" => Some(include_bytes!("../../../ui/avatars/char-fox.svg")),
        "char-hero" => Some(include_bytes!("../../../ui/avatars/char-hero.svg")),
        "char-panda" => Some(include_bytes!("../../../ui/avatars/char-panda.svg")),
        "char-astronaut" => Some(include_bytes!("../../../ui/avatars/char-astronaut.svg")),
        _ => None,
    }
}

pub(crate) fn svg_image(id: &str) -> Option<Image> {
    let bytes = svg_bytes(id)?;
    Image::load_from_svg_data(bytes).ok()
}

pub(crate) fn evict_local_avatar_cache(filename: &str) {
    LOCAL_CACHE.with(|c| {
        c.borrow_mut()
            .retain(|k, _| !k.ends_with(&format!(":{filename}")));
    });
}

pub(crate) fn resolve_avatar(
    avatar: &LocalProfileAvatar,
    data_dir: &Path,
    images: &Images,
) -> Option<Image> {
    match avatar {
        LocalProfileAvatar::ClassicSvg(id) => svg_image(id),
        LocalProfileAvatar::Stremio(idx) => {
            let url = stremio_avatar_url(*idx);
            slint_image(images, &url)
        }
        LocalProfileAvatar::LocalFile(filename) => {
            let key = format!("{}:{filename}", data_dir.display());
            if let Some(img) = LOCAL_CACHE.with(|c| c.borrow().get(&key).cloned()) {
                return Some(img);
            }
            let (w, h, pixels) = profile_avatars::load_local_avatar(data_dir, filename)?;
            let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&pixels, w, h);
            let img = Image::from_rgba8(buf);
            LOCAL_CACHE.with(|c| {
                c.borrow_mut().insert(key, img.clone());
            });
            Some(img)
        }
    }
}

pub(crate) fn avatar_key(avatar: &LocalProfileAvatar) -> String {
    match avatar {
        LocalProfileAvatar::ClassicSvg(id) => format!("svg:{id}"),
        LocalProfileAvatar::Stremio(idx) => format!("stremio:{idx}"),
        LocalProfileAvatar::LocalFile(file) => format!("local:{file}"),
    }
}

pub(crate) fn parse_avatar_key(key: &str) -> LocalProfileAvatar {
    if let Some(id) = key.strip_prefix("svg:") {
        if screen_avatars::is_valid_svg_id(id) {
            return LocalProfileAvatar::ClassicSvg(id.to_owned());
        }
    } else if let Some(raw) = key.strip_prefix("stremio:") {
        if let Ok(idx) = raw.parse::<u8>() {
            if idx < screen_avatars::STREMIO_AVATAR_COUNT {
                return LocalProfileAvatar::Stremio(idx);
            }
        }
    } else if let Some(file) = key.strip_prefix("local:") {
        if !file.is_empty() {
            return LocalProfileAvatar::LocalFile(file.to_owned());
        }
    }
    LocalProfileAvatar::default()
}
