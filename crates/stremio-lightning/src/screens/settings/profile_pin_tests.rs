use super::profile_pin::{
    hash_pin_with_salt, is_valid_pin, lock_timeout_at, lock_timeout_menu, remove_profile_pin,
    requires_pin_unlock, requires_startup_pin, set_ask_pin_on_startup, set_lock_timeout,
    set_profile_pin, sha256, verify_pin, LOCK_TIMEOUT_OPTIONS,
};
use super::profiles::{project, PRIMARY_PROFILE_ID};
use crate::plumbing::profile_store::ProfilesSettings;

#[test]
fn sha256_matches_nist_abc_vector() {
    let digest = sha256(b"abc");
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(
        hex,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn validates_salted_pin_hashing_and_rejects_mismatch_or_bad_input() {
    assert!(is_valid_pin("0429"));
    assert!(!is_valid_pin("123"));
    assert!(!is_valid_pin("12345"));
    assert!(!is_valid_pin("12ab"));

    let salt = [7u8; 16];
    let hashed = hash_pin_with_salt("2580", salt).unwrap();
    assert!(!hashed.contains("2580"));
    assert!(verify_pin("2580", &hashed));
    assert!(!verify_pin("2581", &hashed));
    assert!(!verify_pin("abcd", &hashed));

    let mut settings = ProfilesSettings::default();
    assert_eq!(
        set_profile_pin(
            &mut settings,
            "guest",
            "Admin",
            PRIMARY_PROFILE_ID,
            "1234",
            "1235",
            salt,
        ),
        Err("PINs do not match")
    );

    set_profile_pin(
        &mut settings,
        "guest",
        "Admin",
        PRIMARY_PROFILE_ID,
        "1234",
        "1234",
        salt,
    )
    .unwrap();
    assert!(project(&settings, "", "", false).profiles[0].has_pin);

    remove_profile_pin(&mut settings, "guest", "Admin", PRIMARY_PROFILE_ID).unwrap();
    assert!(!project(&settings, "", "", false).profiles[0].has_pin);
}

#[test]
fn lock_timeout_options_and_expiry_rules_match_stremio() {
    assert_eq!(LOCK_TIMEOUT_OPTIONS.len(), 8);
    assert_eq!(lock_timeout_at(0), Some(Some(0)));
    assert_eq!(lock_timeout_at(1), Some(Some(300_000)));
    assert_eq!(lock_timeout_at(7), Some(None));
    assert_eq!(lock_timeout_at(8), None);

    let menu = lock_timeout_menu(Some(900_000));
    assert_eq!(menu.title, "15 minutes");
    assert_eq!(menu.selected, 3);

    let mut settings = ProfilesSettings::default();
    assert_eq!(
        project(&settings, "", "", false).pin_lock_timeout_ms,
        Some(0)
    );
    set_lock_timeout(&mut settings, "guest", "Admin", Some(300_000));
    assert_eq!(
        project(&settings, "", "", false).pin_lock_timeout_ms,
        Some(300_000)
    );

    assert!(!requires_pin_unlock(false, Some(0), None));
    assert!(requires_pin_unlock(true, Some(0), None));
    assert!(requires_pin_unlock(true, None, None));
    assert!(!requires_pin_unlock(true, Some(0), Some(999_999)));
    assert!(!requires_pin_unlock(true, None, Some(999_999)));
    assert!(!requires_pin_unlock(true, Some(300_000), Some(299_999)));
    assert!(requires_pin_unlock(true, Some(300_000), Some(300_000)));

    assert!(!project(&settings, "", "", false).ask_pin_on_startup);
    set_ask_pin_on_startup(&mut settings, "guest", "Admin", true);
    assert!(project(&settings, "", "", false).ask_pin_on_startup);
    assert!(!requires_startup_pin(false, true));
    assert!(!requires_startup_pin(true, false));
    assert!(requires_startup_pin(true, true));
}
