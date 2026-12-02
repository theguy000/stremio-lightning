//! End-to-end headless UI tests for Settings -> Manage Profiles.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Model};
use stremio_lightning::{MainWindow, ProfilesUi, Section, SettingsUi};

use crate::support;

use support::ui_driver;

fn temp_dir(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "stremio-lightning-profiles-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temp data_dir");
    folder
}

fn click(window: &MainWindow, label: &str) {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut found = None;
    while found.is_none() && Instant::now() < deadline {
        ui_driver::pump(Duration::from_millis(40));
        found = ui_driver::find(window, label);
    }
    let handle = found.unwrap_or_else(|| {
        panic!(
            "missing element '{label}'; visible labels: {:?}",
            ui_driver::labels(window)
        )
    });
    handle.mock_single_click(slint::platform::PointerEventButton::Left);
    ui_driver::pump(Duration::from_millis(60));
}

#[test]
fn manage_profiles_crud_limit_search_and_avatars_work_in_window() {
    i_slint_backend_testing::init_integration_test_with_mock_time();
    let data_dir = temp_dir("e2e");
    let src_img = data_dir.join("picked.png");
    image::RgbaImage::from_pixel(300, 300, image::Rgba([220, 40, 80, 255]))
        .save(&src_img)
        .expect("write fixture png");

    let booted = stremio_lightning::boot(data_dir.clone()).expect("app boots");
    let window = &booted.window;
    window
        .window()
        .set_size(slint::LogicalSize::new(1328.0, 960.0));
    ui_driver::pump_for(window);

    window.set_section(Section::Settings);
    ui_driver::pump(Duration::from_millis(80));
    click(window, "Manage Profiles");

    let settings_ui = window.global::<SettingsUi>();
    assert_eq!(settings_ui.get_active_page().as_str(), "profiles");
    assert!(
        ui_driver::find(window, "Applies to this account locally").is_some(),
        "Manage Profiles header must show local scope subtext"
    );

    let p_ui = window.global::<ProfilesUi>();
    assert_eq!(p_ui.get_profiles().row_count(), 1);
    assert_eq!(p_ui.get_active_profile_name().as_str(), "Admin");
    assert!(p_ui.get_can_add());

    // Avatar catalog: 8 Classics + 8 Characters + 12 Stremio official avatars.
    assert_eq!(p_ui.get_classic_avatars().row_count(), 8);
    assert_eq!(p_ui.get_character_avatars().row_count(), 8);
    assert_eq!(p_ui.get_stremio_avatars_row1().row_count(), 8);
    assert_eq!(p_ui.get_stremio_avatars_row2().row_count(), 4);
    assert_eq!(p_ui.get_lock_timeout().title.as_str(), "On restart");
    assert!(p_ui.get_active_has_avatar());
    assert!(p_ui.get_selected_has_avatar());

    // Select a bundled character SVG, then import a local PNG via the file dialog spy, then replace it.
    p_ui.invoke_select_svg_avatar("char-robot".into());
    ui_driver::pump(Duration::from_millis(60));
    assert_eq!(p_ui.get_selected_avatar_key().as_str(), "svg:char-robot");

    let picked_path = src_img.clone();
    stremio_lightning::plumbing::file_dialog::watch_file(Some(Box::new(move |_, _| {
        Some(picked_path.clone())
    })));
    p_ui.invoke_pick_local_avatar();
    for _ in 0..50 {
        ui_driver::pump(Duration::from_millis(20));
        if p_ui.get_selected_avatar_key().starts_with("local:") {
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    stremio_lightning::plumbing::file_dialog::watch_file(None);

    let key_after = p_ui.get_selected_avatar_key().to_string();
    assert!(
        key_after.starts_with("local:"),
        "expected local avatar key, got {key_after}"
    );
    let stored_file = key_after.trim_start_matches("local:");
    assert!(data_dir.join("avatars").join(stored_file).exists());

    p_ui.invoke_select_svg_avatar("smile-red".into());
    ui_driver::pump(Duration::from_millis(60));
    assert!(!data_dir.join("avatars").join(stored_file).exists());

    // Create 5 more profiles to hit the 6-profile limit.
    for i in 2..=6 {
        p_ui.invoke_start_add();
        ui_driver::pump(Duration::from_millis(40));
        assert!(p_ui.get_add_mode());
        assert!(p_ui.invoke_create_profile(format!("Member {i}").into()));
        ui_driver::pump(Duration::from_millis(60));
    }

    assert_eq!(p_ui.get_profiles().row_count(), 6);
    assert!(!p_ui.get_can_add());
    assert!(p_ui.get_at_limit());
    assert!(
        ui_driver::find(
            window,
            "You have reached your limit of 6 profiles. Delete one to add another."
        )
        .is_some(),
        "limit message must be visible when 6 profiles exist"
    );

    // Rename Member 2, switch to it, check Settings search, then delete and verify fallback to primary.
    let second_id = p_ui.get_profiles().row_data(1).unwrap().id.to_string();
    p_ui.invoke_select_profile(second_id.clone().into());
    p_ui.invoke_rename_profile(second_id.clone().into(), "Kids".into());
    p_ui.invoke_switch_profile(second_id.clone().into());
    ui_driver::pump(Duration::from_millis(60));

    assert_eq!(p_ui.get_active_profile_id().as_str(), second_id);
    assert_eq!(p_ui.get_active_profile_name().as_str(), "Kids");

    settings_ui.invoke_search_changed("kids".into());
    ui_driver::pump(Duration::from_millis(40));
    let hits = settings_ui.get_search_results();
    assert!(
        (0..hits.row_count()).any(|r| hits.row_data(r).is_some_and(|h| h.label == "Kids")),
        "Settings search must index profile name 'Kids'"
    );
    settings_ui.invoke_search_changed("".into());

    // Set a 4-digit PIN on Kids: mismatch rejected, matching PIN saved, lock timeout updated.
    assert!(!p_ui.invoke_save_pin(second_id.clone().into(), "1234".into(), "4321".into()));
    assert_eq!(p_ui.get_pin_error().as_str(), "PINs do not match");
    assert!(p_ui.invoke_save_pin(second_id.clone().into(), "2468".into(), "2468".into()));
    ui_driver::pump(Duration::from_millis(60));
    assert!(p_ui.get_selected_has_pin());

    p_ui.invoke_select_lock_timeout(2);
    ui_driver::pump(Duration::from_millis(40));
    assert_eq!(p_ui.get_lock_timeout().title.as_str(), "10 minutes");

    assert!(!p_ui.get_ask_pin_on_startup());
    p_ui.invoke_toggle_ask_pin_on_startup(true);
    ui_driver::pump(Duration::from_millis(40));
    assert!(p_ui.get_ask_pin_on_startup());

    // Switch back to primary, then switch to PIN-locked Kids -> opens PIN unlock modal.
    p_ui.invoke_switch_profile("primary".into());
    ui_driver::pump(Duration::from_millis(60));
    assert_eq!(p_ui.get_active_profile_id().as_str(), "primary");

    p_ui.invoke_switch_profile(second_id.clone().into());
    ui_driver::pump(Duration::from_millis(60));
    assert!(p_ui.get_pin_modal_open());
    assert_eq!(p_ui.get_pin_modal_name().as_str(), "Kids");
    assert!(p_ui.get_pin_modal_has_avatar());

    // Wrong PIN shows "Incorrect PIN" and keeps primary active.
    p_ui.invoke_submit_pin_unlock("9999".into());
    ui_driver::pump(Duration::from_millis(40));
    assert!(p_ui.get_pin_modal_open());
    assert_eq!(p_ui.get_pin_modal_error().as_str(), "Incorrect PIN");
    assert_eq!(p_ui.get_active_profile_id().as_str(), "primary");

    // Correct PIN closes modal and switches active profile to Kids.
    p_ui.invoke_submit_pin_unlock("2468".into());
    ui_driver::pump(Duration::from_millis(60));
    assert!(!p_ui.get_pin_modal_open());
    assert_eq!(p_ui.get_active_profile_id().as_str(), second_id);

    // Remove PIN and then delete Kids -> active profile falls back to primary.
    p_ui.invoke_remove_pin(second_id.clone().into());
    ui_driver::pump(Duration::from_millis(60));
    assert!(!p_ui.get_selected_has_pin());

    p_ui.invoke_delete_profile(second_id.into());
    ui_driver::pump(Duration::from_millis(60));
    assert_eq!(p_ui.get_profiles().row_count(), 5);
    assert_eq!(p_ui.get_active_profile_id().as_str(), "primary");
    assert!(p_ui.get_can_add());

    let _ = std::fs::remove_dir_all(&data_dir);
}
