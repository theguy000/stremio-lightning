//! Pure serde data types for local per-account profiles persisted in `<data_dir>/settings.json`.

use std::collections::HashMap;

pub const MAX_PROFILES: usize = 6;
pub const MAX_PROFILE_NAME_LEN: usize = 32;
pub const DEFAULT_AVATAR_SVG_ID: &str = "smile-blue";

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum LocalProfileAvatar {
    ClassicSvg(String),
    Stremio(u8),
    LocalFile(String),
}

impl Default for LocalProfileAvatar {
    fn default() -> Self {
        Self::ClassicSvg(DEFAULT_AVATAR_SVG_ID.to_owned())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LocalProfile {
    pub id: String,
    pub name: String,
    pub is_primary: bool,
    pub avatar: LocalProfileAvatar,
    pub pin_hash: Option<String>,
}

impl Default for LocalProfile {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: "Admin".to_owned(),
            is_primary: false,
            avatar: LocalProfileAvatar::default(),
            pin_hash: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AccountProfiles {
    pub profiles: Vec<LocalProfile>,
    pub active_profile_id: String,
    /// `Some(0)` = On restart, `Some(ms)` = elapsed duration, `None` = Never.
    #[serde(default = "default_lock_timeout")]
    pub pin_lock_timeout_ms: Option<u64>,
    #[serde(default)]
    pub ask_pin_on_startup: bool,
}

impl Default for AccountProfiles {
    fn default() -> Self {
        Self {
            profiles: Vec::new(),
            active_profile_id: String::new(),
            pin_lock_timeout_ms: default_lock_timeout(),
            ask_pin_on_startup: false,
        }
    }
}

fn default_lock_timeout() -> Option<u64> {
    Some(0)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProfilesSettings {
    pub accounts: HashMap<String, AccountProfiles>,
}
