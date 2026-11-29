//! Consolidated integration test binary so Cargo links one executable instead of ten.

#[path = "../support/mod.rs"]
mod support;

#[path = "../auth_e2e/mod.rs"]
mod auth_e2e;

mod addons_market_tests;
mod calendar_tests;
mod continue_watching_tests;
mod library_actions_tests;
mod library_tests;
mod navigation_lifecycle_empirical_tests;
mod screen_data_tests;
mod search_discover_tests;
mod ui_shape_tests;
