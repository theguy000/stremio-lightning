//! Settings -> Manage Profiles PIN lock, timeout, and unlock modal wiring.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use slint::ComponentHandle;

use super::Wiring;
use crate::plumbing::local_settings::new_uuid;
use crate::plumbing::profile_store::LocalProfileAvatar;
use crate::plumbing::{file_dialog, profile_avatars as avatar_io};
use crate::screens::settings::{profile_pin, profiles};
use crate::shell::view::profile_svg::resolve_avatar;
use crate::{MainWindow, ProfilesUi};

fn unlock_map() -> &'static Mutex<HashMap<String, Instant>> {
    static UNLOCKED: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();
    UNLOCKED.get_or_init(|| Mutex::new(HashMap::new()))
}

fn unlock_key(account: &str, profile_id: &str) -> String {
    format!("{account}:{profile_id}")
}

pub(super) fn mark_unlocked(account: &str, profile_id: &str) {
    unlock_map()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(unlock_key(account, profile_id), Instant::now());
}

pub(super) fn forget_unlock(account: &str, profile_id: &str) {
    unlock_map()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&unlock_key(account, profile_id));
}

fn unlocked_elapsed_ms(account: &str, profile_id: &str) -> Option<u128> {
    unlock_map()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&unlock_key(account, profile_id))
        .map(|at| at.elapsed().as_millis())
}

pub(super) fn generate_pin_salt() -> Result<[u8; 16], &'static str> {
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt).map_err(|_| "Could not generate random PIN salt")?;
    Ok(salt)
}

pub(super) fn optional_draft_pin_hash(
    pin: &str,
    confirm: &str,
) -> Result<Option<String>, &'static str> {
    if pin.is_empty() && confirm.is_empty() {
        return Ok(None);
    }
    if !profile_pin::is_valid_pin(pin) || !profile_pin::is_valid_pin(confirm) {
        return Err("PIN must be a 4-digit code");
    }
    if pin != confirm {
        return Err("PINs do not match");
    }
    let salt = generate_pin_salt()?;
    profile_pin::hash_pin_with_salt(pin, salt).map(Some)
}

impl Wiring {
    pub(super) fn refresh_settings_now(&self) {
        self.app.settings().refresh();
        if let Some(window) = self.window.upgrade() {
            let mask = crate::shell::view::apply_dirty(&window, &self.app);
            if mask.contains(crate::app::ScreenMask::SETTINGS) {
                self.sync_live_settings();
            }
        }
    }

    pub(super) fn save_pin(&self, id: String, pin: String, confirm: String) -> bool {
        let (acct, def_name) = self.profile_scope();
        let salt = match generate_pin_salt() {
            Ok(s) => s,
            Err(msg) => {
                self.say(msg);
                return false;
            }
        };
        let res = {
            let mut extras = self.app.local_extras();
            let r = profile_pin::set_profile_pin(
                &mut extras.profiles,
                &acct,
                &def_name,
                &id,
                &pin,
                &confirm,
                salt,
            );
            if r.is_ok() {
                extras.save(self.app.data_dir());
            }
            r
        };
        let Some(window) = self.window.upgrade() else {
            return res.is_ok();
        };
        let ui = window.global::<ProfilesUi>();
        match res {
            Ok(()) => {
                ui.set_draft_pin("".into());
                ui.set_draft_confirm_pin("".into());
                ui.set_pin_error("".into());
                ui.set_pin_editing(false);
                forget_unlock(&acct, &id);
                self.refresh_settings_now();
                self.say("PIN saved");
                true
            }
            Err(msg) => {
                ui.set_pin_error(msg.into());
                ui.set_draft_pin("".into());
                ui.set_draft_confirm_pin("".into());
                false
            }
        }
    }

    pub(super) fn remove_pin(&self, id: String) {
        let (acct, def_name) = self.profile_scope();
        {
            let mut extras = self.app.local_extras();
            if let Err(msg) =
                profile_pin::remove_profile_pin(&mut extras.profiles, &acct, &def_name, &id)
            {
                self.say(msg);
                return;
            }
            extras.save(self.app.data_dir());
        }
        forget_unlock(&acct, &id);
        if let Some(window) = self.window.upgrade() {
            let ui = window.global::<ProfilesUi>();
            ui.set_pin_editing(false);
            ui.set_pin_error("".into());
        }
        self.refresh_settings_now();
        self.say("PIN removed");
    }

    pub(super) fn select_lock_timeout(&self, index: i32) {
        let Ok(idx) = usize::try_from(index) else {
            return;
        };
        let Some(timeout_ms) = profile_pin::lock_timeout_at(idx) else {
            return;
        };
        let (acct, def_name) = self.profile_scope();
        {
            let mut extras = self.app.local_extras();
            profile_pin::set_lock_timeout(&mut extras.profiles, &acct, &def_name, timeout_ms);
            extras.save(self.app.data_dir());
        }
        self.refresh_settings_now();
    }

    pub(super) fn request_profile_switch(&self, id: String) {
        let view = self.app.settings().view();
        let Some(target) = view.profiles.profiles.iter().find(|p| p.id == id) else {
            return;
        };
        let acct = view.profiles.account_key.as_str();
        let needs_pin = profile_pin::requires_pin_unlock(
            target.has_pin,
            view.profiles.pin_lock_timeout_ms,
            unlocked_elapsed_ms(acct, &id),
        );
        if !needs_pin {
            self.activate_profile_now(id);
            return;
        }
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let img = resolve_avatar(&target.avatar, self.app.data_dir(), self.app.images());
        let ui = window.global::<ProfilesUi>();
        ui.set_pin_modal_target_id(target.id.clone().into());
        ui.set_pin_modal_name(target.name.clone().into());
        ui.set_pin_modal_has_avatar(img.is_some());
        ui.set_pin_modal_avatar(img.unwrap_or_default());
        ui.set_pin_modal_input("".into());
        ui.set_pin_modal_error("".into());
        ui.set_pin_modal_open(true);
    }

    pub(super) fn submit_pin_unlock(&self, entered: String) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let ui = window.global::<ProfilesUi>();
        let target_id = ui.get_pin_modal_target_id().to_string();
        let (acct, def_name) = self.profile_scope();
        let verified = {
            let mut extras = self.app.local_extras();
            let account = profiles::ensure_account(&mut extras.profiles, &acct, &def_name);
            account
                .profiles
                .iter()
                .find(|p| p.id == target_id)
                .and_then(|p| p.pin_hash.as_deref())
                .is_some_and(|stored| profile_pin::verify_pin(&entered, stored))
        };
        if verified {
            mark_unlocked(&acct, &target_id);
            ui.set_pin_modal_open(false);
            ui.set_pin_modal_input("".into());
            ui.set_pin_modal_error("".into());
            self.activate_profile_now(target_id);
        } else {
            ui.set_pin_modal_input("".into());
            ui.set_pin_modal_error("Incorrect PIN".into());
        }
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
            let data_dir = w.app.data_dir().to_path_buf();
            let picked_path = PathBuf::from(picked);
            let (tx, rx) = futures::channel::oneshot::channel();
            std::thread::spawn(move || {
                let _ = tx.send(avatar_io::import_local_avatar(
                    &data_dir,
                    &picked_path,
                    &stem,
                ));
            });
            let res = rx
                .await
                .unwrap_or_else(|_| Err("Could not process selected image".to_owned()));
            match res {
                Ok(filename) => w.apply_avatar_choice(LocalProfileAvatar::LocalFile(filename)),
                Err(msg) => w.say(&msg),
            }
        });
    }

    pub(super) fn cancel_pin_unlock(&self) {
        if let Some(window) = self.window.upgrade() {
            let ui = window.global::<ProfilesUi>();
            ui.set_pin_modal_open(false);
            ui.set_pin_modal_input("".into());
            ui.set_pin_modal_error("".into());
        }
    }
}

pub(super) fn wire(window: &MainWindow, wiring: &Wiring) {
    let ui = window.global::<ProfilesUi>();
    let w = wiring.clone();
    ui.on_save_pin(move |id, pin, confirm| {
        w.save_pin(id.to_string(), pin.to_string(), confirm.to_string())
    });
    let w = wiring.clone();
    ui.on_remove_pin(move |id| w.remove_pin(id.to_string()));
    let w = wiring.clone();
    ui.on_select_lock_timeout(move |idx| w.select_lock_timeout(idx));
    let w = wiring.clone();
    ui.on_submit_pin_unlock(move |pin| w.submit_pin_unlock(pin.to_string()));
    let w = wiring.clone();
    ui.on_cancel_pin_unlock(move || w.cancel_pin_unlock());
}
