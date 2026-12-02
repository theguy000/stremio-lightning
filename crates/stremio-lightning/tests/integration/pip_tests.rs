//! Headless UI integration tests for Picture-in-Picture (PiP) state, shortcuts, auto-exit,
//! and the Linux X11 PiP preference toggle.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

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

    // Cannot enter PiP before the stream finishes loading or while an error is shown.
    booted.window.set_playing(true);
    assert!(!player_ui.get_loaded());
    player_ui.invoke_toggle_pip();
    assert!(!player_ui.get_pip());
    tap_key(&booted.window, "p".into());
    assert!(!player_ui.get_pip());

    player_ui.set_loaded(true);
    player_ui.set_error("broken".into());
    player_ui.invoke_toggle_pip();
    assert!(!player_ui.get_pip());
    player_ui.set_error("".into());

    // Open a menu and toggle PiP on once loaded.
    player_ui.set_menu("audio".into());
    player_ui.invoke_toggle_pip();
    assert!(player_ui.get_pip());
    assert_eq!(player_ui.get_menu().as_str(), "");

    // Escape while in PiP exits PiP back to the normal Player without closing playback.
    tap_key(&booted.window, Key::Escape.into());
    assert!(!player_ui.get_pip());
    assert!(booted.window.get_playing());

    // Rapid `p` toggles stay consistent and never corrupt remembered PiP geometry.
    for _ in 0..10 {
        tap_key(&booted.window, "p".into());
    }
    assert!(!player_ui.get_pip());
    assert!(booted.window.get_playing());
    assert_eq!(LocalExtras::load(&data_dir).pip.resolved_size(), (480, 270));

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

    // Non-PiP hotkeys stay blocked in PiP while audio and seek controls keep working.
    let blocked = Rc::new(Cell::new(0usize));
    let allowed = Rc::new(Cell::new(0usize));
    let bump_b = |c: &Rc<Cell<usize>>| {
        let c = c.clone();
        move || c.set(c.get() + 1)
    };
    let bump_b_f = |c: &Rc<Cell<usize>>| {
        let c = c.clone();
        move |_: f32| c.set(c.get() + 1)
    };
    let bump_b_i = |c: &Rc<Cell<usize>>| {
        let c = c.clone();
        move |_: i32| c.set(c.get() + 1)
    };
    player_ui.on_toggle_fullscreen(bump_b(&blocked));
    player_ui.on_set_speed(bump_b_f(&blocked));
    player_ui.on_cycle_scale(bump_b(&blocked));
    player_ui.on_toggle_subtitles(bump_b(&blocked));
    player_ui.on_step_subtitles_size(bump_b_i(&blocked));
    player_ui.on_step_subtitles_offset(bump_b_i(&blocked));
    player_ui.on_play_next(bump_b(&blocked));
    player_ui.on_toggle_muted({
        let c = allowed.clone();
        move || c.set(c.get() + 1)
    });
    player_ui.on_set_volume(bump_b_f(&allowed));
    player_ui.on_seek_by(bump_b_f(&allowed));

    booted.window.set_playing(true);
    player_ui.set_loaded(true);
    player_ui.set_has_next(true);
    player_ui.set_has_episodes(true);
    player_ui.set_pip(true);

    for ch in [
        "s", "a", "r", "i", "f", "[", "]", "v", "c", "-", "=", "g", "h",
    ] {
        tap_key(&booted.window, ch.into());
    }
    tap_key(&booted.window, Key::F11.into());
    booted
        .window
        .window()
        .dispatch_event(WindowEvent::KeyPressed {
            text: Key::Shift.into(),
        });
    tap_key(&booted.window, "n".into());
    booted
        .window
        .window()
        .dispatch_event(WindowEvent::KeyReleased {
            text: Key::Shift.into(),
        });
    assert_eq!(blocked.get(), 0);
    assert_eq!(player_ui.get_menu().as_str(), "");

    tap_key(&booted.window, "m".into());
    for key in [
        Key::UpArrow,
        Key::DownArrow,
        Key::LeftArrow,
        Key::RightArrow,
    ] {
        tap_key(&booted.window, key.into());
    }
    assert_eq!(allowed.get(), 5);

    player_ui.set_pip(false);
    for ch in ["]", "v", "c", "-", "g", "f"] {
        tap_key(&booted.window, ch.into());
    }
    booted
        .window
        .window()
        .dispatch_event(WindowEvent::KeyPressed {
            text: Key::Shift.into(),
        });
    tap_key(&booted.window, "n".into());
    booted
        .window
        .window()
        .dispatch_event(WindowEvent::KeyReleased {
            text: Key::Shift.into(),
        });
    assert_eq!(blocked.get(), 7);

    drop(booted);
    let _ = std::fs::remove_dir_all(&data_dir);
}
