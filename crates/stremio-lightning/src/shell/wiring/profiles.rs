//! Settings -> Manage Profiles callbacks wired to `LocalExtras` and `ProfilesUi`.

use slint::ComponentHandle;

use super::Wiring;
use crate::plumbing::local_settings::new_uuid;
use crate::plumbing::profile_store::LocalProfileAvatar;
use crate::screens::settings::profiles;
use crate::{MainWindow, ProfilesUi};

impl Wiring {
    fn profile_scope(&self) -> (String, String) {
        let view = self.app.settings().view();
        (
            view.profiles.account_key.clone(),
            view.profiles.default_primary_name.clone(),
        )
    }

    pub(super) fn select_profile(&self, id: String) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let view = self.app.settings().view();
        let Some(p) = view.profiles.profiles.iter().find(|p| p.id == id) else {
            return;
        };
        let ui = window.global::<ProfilesUi>();
        ui.set_add_mode(false);
        ui.set_delete_confirm(false);
        ui.set_selected_id(p.id.clone().into());
        ui.set_draft_name(p.name.clone().into());
        ui.set_selected_is_primary(p.is_primary);
        ui.set_selected_is_active(p.is_active);
        ui.set_selected_has_pin(p.has_pin);
    }

    pub(super) fn start_add_profile(&self) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        if !self.app.settings().view().profiles.can_add {
            return;
        }
        let ui = window.global::<ProfilesUi>();
        ui.set_add_mode(true);
        ui.set_delete_confirm(false);
        ui.set_draft_name("".into());
        ui.set_selected_is_primary(false);
        ui.set_selected_is_active(false);
        ui.set_selected_has_pin(false);
    }

    pub(super) fn create_profile(&self, raw_name: String) -> bool {
        let (acct, def_name) = self.profile_scope();
        let new_id = new_uuid().unwrap_or_default();
        let created_id = {
            let mut extras = self.app.local_extras();
            match profiles::add_profile(
                &mut extras.profiles,
                &acct,
                &def_name,
                new_id,
                &raw_name,
                LocalProfileAvatar::default(),
                None,
            ) {
                Ok(id) => {
                    extras.save(self.app.data_dir());
                    id
                }
                Err(msg) => {
                    self.say(msg);
                    return false;
                }
            }
        };
        self.app.settings().refresh();
        if let Some(window) = self.window.upgrade() {
            let ui = window.global::<ProfilesUi>();
            ui.set_add_mode(false);
            ui.set_selected_id(created_id.clone().into());
        }
        self.select_profile(created_id);
        true
    }

    pub(super) fn rename_profile(&self, id: String, raw_name: String) {
        let (acct, def_name) = self.profile_scope();
        {
            let mut extras = self.app.local_extras();
            if let Err(msg) =
                profiles::rename_profile(&mut extras.profiles, &acct, &def_name, &id, &raw_name)
            {
                self.say(msg);
                return;
            }
            extras.save(self.app.data_dir());
        }
        self.app.settings().refresh();
        self.say("Profile saved");
    }

    pub(super) fn switch_profile(&self, id: String) {
        let (acct, def_name) = self.profile_scope();
        {
            let mut extras = self.app.local_extras();
            if let Err(msg) =
                profiles::set_active_profile(&mut extras.profiles, &acct, &def_name, &id)
            {
                self.say(msg);
                return;
            }
            extras.save(self.app.data_dir());
        }
        self.app.settings().refresh();
        self.select_profile(id);
    }

    pub(super) fn delete_profile(&self, id: String) {
        let (acct, def_name) = self.profile_scope();
        {
            let mut extras = self.app.local_extras();
            if let Err(msg) = profiles::delete_profile(&mut extras.profiles, &acct, &def_name, &id)
            {
                self.say(msg);
                return;
            }
            extras.save(self.app.data_dir());
        }
        if let Some(window) = self.window.upgrade() {
            let ui = window.global::<ProfilesUi>();
            ui.set_delete_confirm(false);
            ui.set_selected_id(profiles::PRIMARY_PROFILE_ID.into());
        }
        self.app.settings().refresh();
        self.select_profile(profiles::PRIMARY_PROFILE_ID.to_owned());
    }
}

pub(super) fn wire(window: &MainWindow, wiring: &Wiring) {
    let ui = window.global::<ProfilesUi>();
    let w = wiring.clone();
    ui.on_select_profile(move |id| w.select_profile(id.to_string()));
    let w = wiring.clone();
    ui.on_start_add(move || w.start_add_profile());
    let w = wiring.clone();
    ui.on_create_profile(move |name| w.create_profile(name.to_string()));
    let w = wiring.clone();
    ui.on_rename_profile(move |id, name| w.rename_profile(id.to_string(), name.to_string()));
    let w = wiring.clone();
    ui.on_switch_profile(move |id| w.switch_profile(id.to_string()));
    let w = wiring.clone();
    ui.on_delete_profile(move |id| w.delete_profile(id.to_string()));
}
