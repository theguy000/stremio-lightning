//! End-to-end headless UI tests for Settings -> Manage Profiles.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Model};
use stremio_lightning::{MainWindow, ProfilesUi, Section, SettingsUi};

mod support;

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
fn manage_profiles_crud_limit_search_and_header_scope_work_in_window() {
    i_slint_backend_testing::init_integration_test_with_mock_time();
    let data_dir = temp_dir("crud");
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

    // Create 5 more profiles via ProfilesUi callbacks to reach the 6-profile limit.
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

    // Rename Member 2, switch to it, then delete it and verify active profile falls back to primary.
    let second_id = p_ui.get_profiles().row_data(1).unwrap().id.to_string();
    p_ui.invoke_select_profile(second_id.clone().into());
    p_ui.invoke_rename_profile(second_id.clone().into(), "Kids".into());
    p_ui.invoke_switch_profile(second_id.clone().into());
    ui_driver::pump(Duration::from_millis(60));

    assert_eq!(p_ui.get_active_profile_id().as_str(), second_id);
    assert_eq!(p_ui.get_active_profile_name().as_str(), "Kids");

    // Live Settings search indexes profile names and Manage Profiles.
    settings_ui.invoke_search_changed("kids".into());
    ui_driver::pump(Duration::from_millis(40));
    let hits = settings_ui.get_search_results();
    assert!(
        (0..hits.row_count()).any(|r| hits.row_data(r).is_some_and(|h| h.label == "Kids")),
        "Settings search must index profile name 'Kids'"
    );
    settings_ui.invoke_search_changed("".into());

    // Delete active non-primary profile -> falls back to primary.
    p_ui.invoke_delete_profile(second_id.into());
    ui_driver::pump(Duration::from_millis(60));
    assert_eq!(p_ui.get_profiles().row_count(), 5);
    assert_eq!(p_ui.get_active_profile_id().as_str(), "primary");
    assert!(p_ui.get_can_add());

    let _ = std::fs::remove_dir_all(&data_dir);
}
