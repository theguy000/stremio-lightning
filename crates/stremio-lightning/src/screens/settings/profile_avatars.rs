//! Pure Rust avatar catalog (16 original Netflix-style SVGs + 12 official Stremio avatars)
//! and profile avatar update logic.

use crate::plumbing::profile_store::{LocalProfileAvatar, ProfilesSettings};
use crate::screens::settings::profiles::{ensure_account, ProfilesSettingsView};

pub const STREMIO_AVATAR_COUNT: u8 = 12;

pub const CLASSIC_SVGS: &[(&str, &str)] = &[
    ("smile-blue", "Blue Smile"),
    ("smile-red", "Red Smile"),
    ("smile-yellow", "Yellow Smile"),
    ("smile-green", "Green Smile"),
    ("smile-purple", "Purple Smile"),
    ("smile-pink", "Pink Smile"),
    ("smile-teal", "Teal Smile"),
    ("smile-charcoal", "Charcoal Smile"),
];

pub const CHARACTER_SVGS: &[(&str, &str)] = &[
    ("char-robot", "Robot"),
    ("char-penguin", "Penguin"),
    ("char-cat", "Cool Cat"),
    ("char-alien", "Alien"),
    ("char-fox", "Fox"),
    ("char-hero", "Hero"),
    ("char-panda", "Panda"),
    ("char-astronaut", "Astronaut"),
];

pub fn stremio_avatar_url(index: u8) -> Option<String> {
    (index < STREMIO_AVATAR_COUNT)
        .then(|| format!("https://www.stremio.com/images/avatars/avatar-{index}.png"))
}

pub fn all_stremio_avatar_urls() -> impl Iterator<Item = String> {
    (0..STREMIO_AVATAR_COUNT).filter_map(stremio_avatar_url)
}

pub fn is_valid_svg_id(id: &str) -> bool {
    CLASSIC_SVGS.iter().any(|(k, _)| *k == id) || CHARACTER_SVGS.iter().any(|(k, _)| *k == id)
}

/// Updates a profile's avatar and returns the previous managed local filename if one was replaced.
pub fn set_profile_avatar(
    settings: &mut ProfilesSettings,
    account: &str,
    default_name: &str,
    id: &str,
    avatar: LocalProfileAvatar,
) -> Result<Option<String>, &'static str> {
    if let LocalProfileAvatar::ClassicSvg(ref svg_id) = avatar {
        if !is_valid_svg_id(svg_id) {
            return Err("Unknown avatar");
        }
    }
    if let LocalProfileAvatar::Stremio(idx) = avatar {
        if idx >= STREMIO_AVATAR_COUNT {
            return Err("Unknown Stremio avatar");
        }
    }
    let acct = ensure_account(settings, account, default_name);
    let profile = acct
        .profiles
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or("Profile not found")?;
    let replaced_local = match (&profile.avatar, &avatar) {
        (LocalProfileAvatar::LocalFile(old), LocalProfileAvatar::LocalFile(new)) if old == new => {
            None
        }
        (LocalProfileAvatar::LocalFile(old), _) => Some(old.clone()),
        _ => None,
    };
    profile.avatar = avatar;
    Ok(replaced_local)
}

pub fn active_stremio_avatar_url(view: &ProfilesSettingsView) -> Option<String> {
    view.profiles
        .iter()
        .find(|p| p.id == view.active_profile_id)
        .and_then(|p| match p.avatar {
            LocalProfileAvatar::Stremio(idx) => stremio_avatar_url(idx),
            _ => None,
        })
}
