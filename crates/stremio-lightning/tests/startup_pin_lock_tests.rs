//! Headless UI test for "Ask for PIN on startup for the current profile".

use std::path::PathBuf;

use slint::ComponentHandle;
use stremio_lightning::plumbing::local_settings::LocalExtras;
use stremio_lightning::screens::settings::profile_pin::{set_ask_pin_on_startup, set_profile_pin};
use stremio_lightning::ProfilesUi;

fn temp_dir(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "stremio-lightning-startup-pin-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temp data_dir");
    folder
}

#[test]
fn startup_pin_lock_blocks_until_correct_pin_is_entered() {
    i_slint_backend_testing::init_integration_test_with_mock_time();
    let data_dir = temp_dir("boot");

    let mut extras = LocalExtras::default();
    set_profile_pin(
        &mut extras.profiles,
        "guest",
        "Admin",
        "primary",
        "1357",
        "1357",
        [7u8; 16],
    )
    .expect("seed primary PIN");
    set_ask_pin_on_startup(&mut extras.profiles, "guest", "Admin", true);
    extras.save(&data_dir);

    let booted = stremio_lightning::boot(data_dir.clone()).expect("app boots");
    let p_ui = booted.window.global::<ProfilesUi>();
    assert!(p_ui.get_ask_pin_on_startup());
    assert!(p_ui.get_pin_modal_open());
    assert!(p_ui.get_pin_modal_blocking());

    p_ui.invoke_cancel_pin_unlock();
    assert!(p_ui.get_pin_modal_open());

    assert_eq!(p_ui.invoke_sanitize_pin("12a3456".into()).as_str(), "1234");
    p_ui.invoke_submit_pin_unlock("0000".into());
    assert!(p_ui.get_pin_modal_open());
    assert_eq!(p_ui.get_pin_modal_error().as_str(), "Incorrect PIN");

    p_ui.invoke_submit_pin_unlock("1357".into());
    assert!(!p_ui.get_pin_modal_open());
    assert!(!p_ui.get_pin_modal_blocking());

    drop(booted);
    let _ = std::fs::remove_dir_all(&data_dir);
}
