//! Settings -> Manage Profiles avatar selection and local image import wiring.

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use slint::ComponentHandle;

use super::Wiring;
use crate::plumbing::local_settings::new_uuid;
use crate::plumbing::profile_store::LocalProfileAvatar;
use crate::plumbing::{file_dialog, profile_avatars as avatar_io};
use crate::screens::settings::profile_avatars;
use crate::shell::view::profile_svg::{evict_local_avatar_cache, parse_avatar_key};
use crate::ProfilesUi;

impl Wiring {
    pub(super) fn apply_avatar_choice(&self, avatar: LocalProfileAvatar) {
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
        self.refresh_settings_now();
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
}
