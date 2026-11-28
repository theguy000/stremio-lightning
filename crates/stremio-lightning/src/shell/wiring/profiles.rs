//! Settings -> Manage Profiles callbacks wired to `LocalExtras` and `ProfilesUi`.

use std::path::Path;
use std::sync::atomic::Ordering;

use slint::ComponentHandle;

use super::Wiring;
use crate::plumbing::local_settings::new_uuid;
use crate::plumbing::profile_store::LocalProfileAvatar;
use crate::plumbing::{file_dialog, profile_avatars as avatar_io};
use crate::screens::settings::{profile_avatars, profiles};
use crate::shell::view::profile_svg::{
    avatar_key, evict_local_avatar_cache, parse_avatar_key, resolve_avatar,
};
use crate::{MainWindow, ProfilesUi};

fn clear_profile_form_flags(ui: &ProfilesUi<'_>, add_mode: bool) {
    ui.set_add_mode(add_mode);
    ui.set_delete_confirm(false);
    ui.set_pin_editing(false);
    ui.set_draft_pin("".into());
    ui.set_draft_confirm_pin("".into());
    ui.set_pin_error("".into());
}

impl Wiring {
    pub(super) fn profile_scope(&self) -> (String, String) {
        let view = self.app.settings().view();
        (
            view.profiles.account_key.clone(),
            view.profiles.default_primary_name.clone(),
        )
    }

    fn set_preview_avatar(&self, ui: &ProfilesUi<'_>, avatar: &LocalProfileAvatar) {
        let img = resolve_avatar(avatar, self.app.data_dir(), self.app.images());
        ui.set_selected_has_avatar(img.is_some());
        ui.set_selected_avatar(img.unwrap_or_default());
        ui.set_selected_avatar_key(avatar_key(avatar).into());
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
        clear_profile_form_flags(&ui, false);
        ui.set_selected_id(p.id.clone().into());
        ui.set_draft_name(p.name.clone().into());
        ui.set_selected_is_primary(p.is_primary);
        ui.set_selected_is_active(p.is_active);
        ui.set_selected_has_pin(p.has_pin);
        self.set_preview_avatar(&ui, &p.avatar);
    }

    pub(super) fn start_add_profile(&self) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        if !self.app.settings().view().profiles.can_add {
            return;
        }
        let ui = window.global::<ProfilesUi>();
        clear_profile_form_flags(&ui, true);
        ui.set_draft_name("".into());
        ui.set_selected_is_primary(false);
        ui.set_selected_is_active(false);
        ui.set_selected_has_pin(false);
        self.set_preview_avatar(&ui, &LocalProfileAvatar::default());
    }

    pub(super) fn create_profile(&self, raw_name: String) -> bool {
        let (acct, def_name) = self.profile_scope();
        let (avatar, draft_pin, draft_confirm) = self
            .window
            .upgrade()
            .map(|w| {
                let ui = w.global::<ProfilesUi>();
                (
                    parse_avatar_key(ui.get_selected_avatar_key().as_str()),
                    ui.get_draft_pin().to_string(),
                    ui.get_draft_confirm_pin().to_string(),
                )
            })
            .unwrap_or_default();
        let pin_hash =
            match super::profiles_pin::optional_draft_pin_hash(&draft_pin, &draft_confirm) {
                Ok(h) => h,
                Err(msg) => {
                    if let Some(w) = self.window.upgrade() {
                        w.global::<ProfilesUi>().set_pin_error(msg.into());
                    }
                    return false;
                }
            };
        let new_id = new_uuid().unwrap_or_default();
        let created_id = {
            let mut extras = self.app.local_extras();
            match profiles::add_profile(
                &mut extras.profiles,
                &acct,
                &def_name,
                new_id,
                &raw_name,
                avatar,
                pin_hash,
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
        self.request_profile_switch(id);
    }

    pub(super) fn activate_profile_now(&self, id: String) {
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
        let removed_local = {
            let mut extras = self.app.local_extras();
            match profiles::delete_profile(&mut extras.profiles, &acct, &def_name, &id) {
                Ok(removed) => {
                    extras.save(self.app.data_dir());
                    match removed.avatar {
                        LocalProfileAvatar::LocalFile(file) => Some(file),
                        _ => None,
                    }
                }
                Err(msg) => {
                    self.say(msg);
                    return;
                }
            }
        };
        if let Some(file) = removed_local {
            avatar_io::remove_local_avatar(self.app.data_dir(), &file);
            evict_local_avatar_cache(&file);
        }
        if let Some(window) = self.window.upgrade() {
            let ui = window.global::<ProfilesUi>();
            ui.set_delete_confirm(false);
            ui.set_selected_id(profiles::PRIMARY_PROFILE_ID.into());
        }
        self.app.settings().refresh();
        self.select_profile(profiles::PRIMARY_PROFILE_ID.to_owned());
    }

    fn apply_avatar_choice(&self, avatar: LocalProfileAvatar) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let ui = window.global::<ProfilesUi>();
        if ui.get_add_mode() {
            if let LocalProfileAvatar::LocalFile(old) =
                parse_avatar_key(ui.get_selected_avatar_key().as_str())
            {
                if avatar != LocalProfileAvatar::LocalFile(old.clone()) {
                    avatar_io::remove_local_avatar(self.app.data_dir(), &old);
                    evict_local_avatar_cache(&old);
                }
            }
            self.set_preview_avatar(&ui, &avatar);
            return;
        }
        let target_id = ui.get_selected_id().to_string();
        let (acct, def_name) = self.profile_scope();
        let replaced = {
            let mut extras = self.app.local_extras();
            match profile_avatars::set_profile_avatar(
                &mut extras.profiles,
                &acct,
                &def_name,
                &target_id,
                avatar.clone(),
            ) {
                Ok(old) => {
                    extras.save(self.app.data_dir());
                    old
                }
                Err(msg) => {
                    self.say(msg);
                    return;
                }
            }
        };
        if let Some(file) = replaced {
            avatar_io::remove_local_avatar(self.app.data_dir(), &file);
            evict_local_avatar_cache(&file);
        }
        self.set_preview_avatar(&ui, &avatar);
        self.app.settings().refresh();
    }

    pub(super) fn select_svg_avatar(&self, id: String) {
        self.apply_avatar_choice(LocalProfileAvatar::ClassicSvg(id));
    }

    pub(super) fn select_stremio_avatar(&self, index: i32) {
        let Ok(idx) = u8::try_from(index) else {
            return;
        };
        if let Some(url) = profile_avatars::stremio_avatar_url(idx) {
            self.app.viewport().request_image(url);
        }
        self.apply_avatar_choice(LocalProfileAvatar::Stremio(idx));
    }

    pub(super) fn pick_local_avatar(&self) {
        if self.dialog_open.swap(true, Ordering::SeqCst) {
            return;
        }
        let w = self.clone();
        let _ = slint::spawn_local(async move {
            let picked = file_dialog::pick_avatar_image().await;
            w.dialog_open.store(false, Ordering::SeqCst);
            let Some(picked) = picked else {
                return;
            };
            let stem = new_uuid().unwrap_or_else(|| "avatar".to_owned());
            match avatar_io::import_local_avatar(w.app.data_dir(), Path::new(&picked), &stem) {
                Ok(filename) => w.apply_avatar_choice(LocalProfileAvatar::LocalFile(filename)),
                Err(msg) => w.say(&msg),
            }
        });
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
    let w = wiring.clone();
    ui.on_select_svg_avatar(move |id| w.select_svg_avatar(id.to_string()));
    let w = wiring.clone();
    ui.on_select_stremio_avatar(move |idx| w.select_stremio_avatar(idx));
    let w = wiring.clone();
    ui.on_pick_local_avatar(move || w.pick_local_avatar());
}
