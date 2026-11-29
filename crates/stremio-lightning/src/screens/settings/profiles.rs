//! Pure Rust local profile CRUD, invariants, and view projection for Settings -> Manage Profiles.

use crate::plumbing::profile_store::{
    AccountProfiles, LocalProfile, LocalProfileAvatar, ProfilesSettings, MAX_PROFILES,
    MAX_PROFILE_NAME_LEN,
};

pub const PRIMARY_PROFILE_ID: &str = "primary";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileEntryView {
    pub id: String,
    pub name: String,
    pub is_primary: bool,
    pub is_active: bool,
    pub has_pin: bool,
    pub avatar: LocalProfileAvatar,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfilesSettingsView {
    pub account_key: String,
    pub default_primary_name: String,
    pub profiles: Vec<ProfileEntryView>,
    pub active_profile_id: String,
    pub can_add: bool,
    pub at_limit: bool,
    pub pin_lock_timeout_ms: Option<u64>,
    pub ask_pin_on_startup: bool,
}

pub fn account_key(user_id: &str, logged_in: bool) -> String {
    if logged_in && !user_id.trim().is_empty() {
        user_id.trim().to_owned()
    } else {
        "guest".to_owned()
    }
}

pub fn default_primary_name(user_email: &str, logged_in: bool) -> String {
    if logged_in {
        if let Some(local) = user_email.split('@').next() {
            let trimmed = local.trim();
            if !trimmed.is_empty() {
                return truncate_name(trimmed);
            }
        }
    }
    "Admin".to_owned()
}

pub fn normalize_name(raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Profile name cannot be empty");
    }
    Ok(truncate_name(trimmed))
}

fn truncate_name(s: &str) -> String {
    s.chars().take(MAX_PROFILE_NAME_LEN).collect()
}

pub fn ensure_account<'a>(
    settings: &'a mut ProfilesSettings,
    account: &str,
    default_name: &str,
) -> &'a mut AccountProfiles {
    let entry = settings.accounts.entry(account.to_owned()).or_default();
    if entry.profiles.is_empty() {
        let name = normalize_name(default_name).unwrap_or_else(|_| "Admin".to_owned());
        entry.profiles.push(LocalProfile {
            id: PRIMARY_PROFILE_ID.to_owned(),
            name,
            is_primary: true,
            avatar: LocalProfileAvatar::default(),
            pin_hash: None,
        });
    } else if !entry.profiles.iter().any(|p| p.is_primary) {
        entry.profiles[0].is_primary = true;
    }
    let active_valid = entry
        .profiles
        .iter()
        .any(|p| p.id == entry.active_profile_id);
    if !active_valid {
        entry.active_profile_id = primary_id(&entry.profiles);
    }
    entry
}

fn primary_id(profiles: &[LocalProfile]) -> String {
    profiles
        .iter()
        .find(|p| p.is_primary)
        .or_else(|| profiles.first())
        .map(|p| p.id.clone())
        .unwrap_or_else(|| PRIMARY_PROFILE_ID.to_owned())
}

pub fn add_profile(
    settings: &mut ProfilesSettings,
    account: &str,
    default_name: &str,
    id: String,
    raw_name: &str,
    avatar: LocalProfileAvatar,
    pin_hash: Option<String>,
) -> Result<String, &'static str> {
    let name = normalize_name(raw_name)?;
    let acct = ensure_account(settings, account, default_name);
    if acct.profiles.len() >= MAX_PROFILES {
        return Err("You have reached your limit of 6 profiles. Delete one to add another.");
    }
    let id = if id.trim().is_empty() || acct.profiles.iter().any(|p| p.id == id) {
        (1usize..)
            .map(|n| format!("profile-{n}"))
            .find(|cand| !acct.profiles.iter().any(|p| p.id == *cand))
            .unwrap()
    } else {
        id
    };
    acct.profiles.push(LocalProfile {
        id: id.clone(),
        name,
        is_primary: false,
        avatar,
        pin_hash,
    });
    Ok(id)
}

pub fn rename_profile(
    settings: &mut ProfilesSettings,
    account: &str,
    default_name: &str,
    id: &str,
    raw_name: &str,
) -> Result<(), &'static str> {
    let name = normalize_name(raw_name)?;
    let acct = ensure_account(settings, account, default_name);
    let profile = acct
        .profiles
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or("Profile not found")?;
    profile.name = name;
    Ok(())
}

pub fn set_active_profile(
    settings: &mut ProfilesSettings,
    account: &str,
    default_name: &str,
    id: &str,
) -> Result<(), &'static str> {
    let acct = ensure_account(settings, account, default_name);
    if !acct.profiles.iter().any(|p| p.id == id) {
        return Err("Profile not found");
    }
    acct.active_profile_id = id.to_owned();
    Ok(())
}

pub fn delete_profile(
    settings: &mut ProfilesSettings,
    account: &str,
    default_name: &str,
    id: &str,
) -> Result<LocalProfile, &'static str> {
    let acct = ensure_account(settings, account, default_name);
    let idx = acct
        .profiles
        .iter()
        .position(|p| p.id == id)
        .ok_or("Profile not found")?;
    if acct.profiles[idx].is_primary {
        return Err("Primary profile cannot be deleted");
    }
    let removed = acct.profiles.remove(idx);
    if acct.active_profile_id == removed.id {
        acct.active_profile_id = primary_id(&acct.profiles);
    }
    Ok(removed)
}

pub fn project(
    settings: &ProfilesSettings,
    user_id: &str,
    user_email: &str,
    logged_in: bool,
) -> ProfilesSettingsView {
    let key = account_key(user_id, logged_in);
    let default_name = default_primary_name(user_email, logged_in);
    let mut cloned = settings.clone();
    let acct = ensure_account(&mut cloned, &key, &default_name);
    let active_id = acct.active_profile_id.clone();
    let profiles: Vec<ProfileEntryView> = acct
        .profiles
        .iter()
        .map(|p| ProfileEntryView {
            id: p.id.clone(),
            name: p.name.clone(),
            is_primary: p.is_primary,
            is_active: p.id == active_id,
            has_pin: p.pin_hash.is_some(),
            avatar: p.avatar.clone(),
        })
        .collect();
    let at_limit = profiles.len() >= MAX_PROFILES;
    ProfilesSettingsView {
        account_key: key,
        default_primary_name: default_name,
        profiles,
        active_profile_id: active_id,
        can_add: !at_limit,
        at_limit,
        pin_lock_timeout_ms: acct.pin_lock_timeout_ms,
        ask_pin_on_startup: acct.ask_pin_on_startup,
    }
}
