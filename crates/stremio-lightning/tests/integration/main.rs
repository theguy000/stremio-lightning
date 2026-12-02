//! Consolidated integration test binary so Cargo links one executable instead of many.

#[path = "../support/mod.rs"]
mod support;

#[path = "../auth_e2e/mod.rs"]
mod auth_e2e;

mod addons_live_ui;
mod addons_market_tests;
mod calendar_tests;
mod continue_watching_tests;
mod library_actions_tests;
mod library_tests;
mod manage_profiles_tests;
mod native_mods_logs;
mod native_mods_shell;
mod navigation_lifecycle_empirical_tests;
mod pip_tests;
mod screen_data_tests;
mod search_discover_tests;
mod startup_pin_lock_tests;
mod ui_shape_tests;
#[cfg(windows)]
mod windows_exe_metadata_tests;
