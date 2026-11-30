//! Player Picture-in-Picture callbacks and Linux X11 PiP preference wiring.

use slint::ComponentHandle;

use super::Wiring;
use crate::{MainWindow, PlayerUi, SettingsUi};

impl Wiring {
    pub(crate) fn player_toggle_pip(&self) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        if let Some(hint) = self.pip.toggle(&window, &self.app) {
            self.say(&hint);
        }
    }

    pub(crate) fn player_exit_pip(&self) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        self.pip.exit(&window, &self.app);
    }

    pub(crate) fn player_start_pip_drag(&self) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        self.pip.start_drag(&window);
    }

    pub(crate) fn set_prefer_x11_for_pip(&self, enabled: bool) {
        {
            let mut extras = self.app.local_extras();
            extras.pip.prefer_x11_for_pip = enabled;
            extras.save(self.app.data_dir());
        }
        let _ = self.app.settings().refresh();
        if let Some(window) = self.window.upgrade() {
            window
                .global::<SettingsUi>()
                .set_pip_x11_restart_needed(enabled != self.startup_prefer_x11_for_pip);
        }
    }

    pub(crate) fn restart_app(&self) {
        if let Err(err) = crate::shell::pip_linux::restart_app(&self.server) {
            self.say(&err);
        }
    }
}

pub(super) fn wire(window: &MainWindow, wiring: &Wiring) {
    let player_ui = window.global::<PlayerUi>();
    let w = wiring.clone();
    player_ui.on_toggle_pip(move || w.player_toggle_pip());
    let w = wiring.clone();
    player_ui.on_exit_pip(move || w.player_exit_pip());
    let w = wiring.clone();
    player_ui.on_start_pip_drag(move || w.player_start_pip_drag());

    let settings_ui = window.global::<SettingsUi>();
    let w = wiring.clone();
    settings_ui.on_set_prefer_x11_for_pip(move |enabled| w.set_prefer_x11_for_pip(enabled));
    let w = wiring.clone();
    settings_ui.on_restart_app(move || w.restart_app());
}
