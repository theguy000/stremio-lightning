use super::profile_avatars::{
    active_stremio_avatar_url, all_stremio_avatar_urls, is_valid_svg_id, set_profile_avatar,
    stremio_avatar_url, CHARACTER_SVGS, CLASSIC_SVGS,
};
use super::profiles::{
    account_key, add_profile, default_primary_name, delete_profile, project, rename_profile,
    set_active_profile, PRIMARY_PROFILE_ID,
};
use super::search::{search, search_with_profiles};
use crate::plumbing::local_settings::LocalExtras;
use crate::plumbing::profile_store::{LocalProfileAvatar, ProfilesSettings, MAX_PROFILES};

#[test]
fn bootstraps_primary_admin_profile_and_scopes_by_account() {
    let settings = ProfilesSettings::default();

    let guest = project(&settings, "", "", false);
    assert_eq!(guest.account_key, "guest");
    assert_eq!(guest.profiles.len(), 1);
    assert_eq!(guest.profiles[0].id, PRIMARY_PROFILE_ID);
    assert_eq!(guest.profiles[0].name, "Admin");
    assert!(guest.profiles[0].is_primary);
    assert!(guest.profiles[0].is_active);
    assert!(guest.can_add);
    assert!(!guest.at_limit);

    let signed_in = project(&settings, "u-42", "alice@example.com", true);
    assert_eq!(signed_in.account_key, "u-42");
    assert_eq!(signed_in.profiles[0].name, "alice");
}

#[test]
fn add_rename_switch_and_delete_profiles_enforce_invariants() {
    let mut settings = ProfilesSettings::default();
    let acct = account_key("u-1", true);
    let def = default_primary_name("owner@example.com", true);

    assert!(add_profile(
        &mut settings,
        &acct,
        &def,
        "p2".into(),
        "   ",
        LocalProfileAvatar::default(),
        None,
    )
    .is_err());

    let p2 = add_profile(
        &mut settings,
        &acct,
        &def,
        "p2".into(),
        "  Kids  ",
        LocalProfileAvatar::Stremio(3),
        None,
    )
    .unwrap();
    assert_eq!(p2, "p2");

    rename_profile(&mut settings, &acct, &def, &p2, "Family").unwrap();
    set_active_profile(&mut settings, &acct, &def, &p2).unwrap();

    let view = project(&settings, "u-1", "owner@example.com", true);
    assert_eq!(view.profiles.len(), 2);
    assert_eq!(view.active_profile_id, "p2");
    assert_eq!(view.profiles[1].name, "Family");
    assert!(view.profiles[1].is_active);

    assert!(delete_profile(&mut settings, &acct, &def, PRIMARY_PROFILE_ID).is_err());

    let removed = delete_profile(&mut settings, &acct, &def, &p2).unwrap();
    assert_eq!(removed.id, "p2");

    let after = project(&settings, "u-1", "owner@example.com", true);
    assert_eq!(after.profiles.len(), 1);
    assert_eq!(after.active_profile_id, PRIMARY_PROFILE_ID);
}

#[test]
fn enforces_six_profile_limit() {
    let mut settings = ProfilesSettings::default();
    for i in 2..=MAX_PROFILES {
        add_profile(
            &mut settings,
            "guest",
            "Admin",
            format!("p{i}"),
            &format!("User {i}"),
            LocalProfileAvatar::default(),
            None,
        )
        .unwrap();
    }
    let full = project(&settings, "", "", false);
    assert_eq!(full.profiles.len(), MAX_PROFILES);
    assert!(full.at_limit);
    assert!(!full.can_add);

    assert!(add_profile(
        &mut settings,
        "guest",
        "Admin",
        "p7".into(),
        "Seventh",
        LocalProfileAvatar::default(),
        None,
    )
    .is_err());
}

#[test]
fn local_profiles_round_trip_through_settings_json() {
    let dir = std::env::temp_dir().join(format!("stremio-profiles-rt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);

    let mut extras = LocalExtras::default();
    add_profile(
        &mut extras.profiles,
        "guest",
        "Admin",
        "kid-1".into(),
        "Maya",
        LocalProfileAvatar::ClassicSvg("smile-red".into()),
        None,
    )
    .unwrap();
    set_active_profile(&mut extras.profiles, "guest", "Admin", "kid-1").unwrap();
    extras.save(&dir);

    let loaded = LocalExtras::load(&dir);
    let view = project(&loaded.profiles, "", "", false);
    assert_eq!(view.profiles.len(), 2);
    assert_eq!(view.active_profile_id, "kid-1");
    assert_eq!(view.profiles[1].name, "Maya");
    assert_eq!(
        view.profiles[1].avatar,
        LocalProfileAvatar::ClassicSvg("smile-red".into())
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_search_indexes_manage_profiles_and_profile_names() {
    let hits = search("manage prof", false, false);
    assert!(hits
        .iter()
        .any(|h| h.page == "profiles" && h.row.is_empty()));

    let pin_hits = search("security pin", false, false);
    assert!(pin_hits
        .iter()
        .any(|h| h.page == "profiles" && h.row == "pin"));

    let named = search_with_profiles("maya", false, false, &[("kid-1".into(), "Maya".into())]);
    assert!(named
        .iter()
        .any(|h| h.page == "profiles" && h.row == "profile:kid-1" && h.label == "Maya"));
}

#[test]
fn avatar_catalog_and_update_return_replaced_local_file() {
    assert_eq!(CLASSIC_SVGS.len(), 8);
    assert_eq!(CHARACTER_SVGS.len(), 8);
    assert_eq!(all_stremio_avatar_urls().count(), 12);
    assert!(is_valid_svg_id("smile-blue"));
    assert!(is_valid_svg_id("char-robot"));
    assert!(!is_valid_svg_id("not-real"));
    assert_eq!(
        stremio_avatar_url(0).as_deref(),
        Some("https://www.stremio.com/images/avatars/avatar-0.png")
    );
    assert!(stremio_avatar_url(12).is_none());

    let mut settings = ProfilesSettings::default();
    assert!(set_profile_avatar(
        &mut settings,
        "guest",
        "Admin",
        PRIMARY_PROFILE_ID,
        LocalProfileAvatar::ClassicSvg("unknown".into()),
    )
    .is_err());

    let replaced_none = set_profile_avatar(
        &mut settings,
        "guest",
        "Admin",
        PRIMARY_PROFILE_ID,
        LocalProfileAvatar::LocalFile("custom-1.png".into()),
    )
    .unwrap();
    assert!(replaced_none.is_none());

    let replaced_old = set_profile_avatar(
        &mut settings,
        "guest",
        "Admin",
        PRIMARY_PROFILE_ID,
        LocalProfileAvatar::Stremio(5),
    )
    .unwrap();
    assert_eq!(replaced_old.as_deref(), Some("custom-1.png"));

    let view = project(&settings, "", "", false);
    assert_eq!(
        active_stremio_avatar_url(&view).as_deref(),
        Some("https://www.stremio.com/images/avatars/avatar-5.png")
    );
}
