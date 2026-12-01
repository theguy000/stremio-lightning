//! Headless UI integration tests for Picture-in-Picture (PiP) state, shortcuts, auto-exit,
//! and the Linux X11 PiP preference toggle.

use std::path::PathBuf;

use slint::platform::{Key, WindowEvent};
use slint::ComponentHandle;
use stremio_lightning::plumbing::local_settings::LocalExtras;
use stremio_lightning::{PlayerUi, SettingsUi};

fn temp_dir(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "stremio-lightning-pip-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temp data_dir");
    folder
}

fn tap_key(window: &stremio_lightning::MainWindow, text: slint::SharedString) {
    window
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text });
}

#[test]
fn pip_toggles_only_while_playing_and_exits_on_escape_and_player_back() {
    i_slint_backend_testing::init_integration_test_with_mock_time();
    let data_dir = temp_dir("lifecycle");
    let booted = stremio_lightning::boot(data_dir.clone()).expect("app boots");
    let player_ui = booted.window.global::<PlayerUi>();

    // Cannot enter PiP when the Player screen is not open.
    assert!(!booted.window.get_playing());
    player_ui.invoke_toggle_pip();
    assert!(!player_ui.get_pip());

    // Enter Player screen, open a menu, and toggle PiP on.
    booted.window.set_playing(true);
    player_ui.set_menu("audio".into());
    player_ui.invoke_toggle_pip();
    assert!(player_ui.get_pip());
    assert_eq!(player_ui.get_menu().as_str(), "");

    // Escape while in PiP exits PiP back to the normal Player without closing playback.
    tap_key(&booted.window, Key::Escape.into());
    assert!(!player_ui.get_pip());
    assert!(booted.window.get_playing());

    // Pressing `p` enters PiP; menu hotkeys stay ignored in PiP; pressing `p` again exits PiP.
    tap_key(&booted.window, "p".into());
    assert!(player_ui.get_pip());
    for key in ["s", "a", "r"] {
        tap_key(&booted.window, key.into());
        assert_eq!(player_ui.get_menu().as_str(), "");
    }
    tap_key(&booted.window, "p".into());
    assert!(!player_ui.get_pip());

    // Leaving the Player screen auto-exits PiP.
    player_ui.invoke_toggle_pip();
    assert!(player_ui.get_pip());
    player_ui.invoke_back();
    assert!(!player_ui.get_pip());
    assert!(!booted.window.get_playing());

    // Linux X11 PiP preference persists to settings.json and tracks restart-needed state.
    let settings_ui = booted.window.global::<SettingsUi>();
    assert!(!settings_ui.get_pip_x11_restart_needed());
    settings_ui.invoke_set_prefer_x11_for_pip(true);
    assert!(settings_ui.get_pip_x11_restart_needed());
    assert!(LocalExtras::load(&data_dir).pip.prefer_x11_for_pip);

    // Reverting to the startup value clears the restart-needed prompt.
    settings_ui.invoke_set_prefer_x11_for_pip(false);
    assert!(!settings_ui.get_pip_x11_restart_needed());
    assert!(!LocalExtras::load(&data_dir).pip.prefer_x11_for_pip);

    drop(booted);
    let _ = std::fs::remove_dir_all(&data_dir);
}
