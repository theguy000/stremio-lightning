//! Projection from `screens::settings::ProfilesSettingsView` to Slint `ProfilesUi`.

use std::path::Path;

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use super::profile_svg::{avatar_key, resolve_avatar, svg_image};
use super::sync::{select_input_data, slint_image};
use crate::plumbing::images::Images;
use crate::screens::settings::profile_avatars::{
    stremio_avatar_url, CHARACTER_SVGS, CLASSIC_SVGS, STREMIO_AVATAR_COUNT,
};
use crate::screens::settings::{profile_pin, ProfilesSettingsView};
use crate::{AvatarOption, MainWindow, ProfileItem, ProfilesUi};

fn build_svg_options(items: &[(&str, &str)]) -> ModelRc<AvatarOption> {
    let rows: Vec<AvatarOption> = items
        .iter()
        .map(|(id, label)| {
            let img = svg_image(id);
            AvatarOption {
                id: (*id).into(),
                label: (*label).into(),
                key: format!("svg:{id}").into(),
                stremio_index: -1,
                has_image: img.is_some(),
                image: img.unwrap_or_default(),
            }
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn build_stremio_options(range: std::ops::Range<u8>, images: &Images) -> ModelRc<AvatarOption> {
    let rows: Vec<AvatarOption> = range
        .map(|idx| {
            let url = stremio_avatar_url(idx);
            let img = slint_image(images, &url);
            AvatarOption {
                id: format!("stremio-{idx}").into(),
                label: format!("Stremio {}", idx + 1).into(),
                key: format!("stremio:{idx}").into(),
                stremio_index: idx as i32,
                has_image: img.is_some(),
                image: img.unwrap_or_default(),
            }
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

pub(super) fn apply_profiles(
    window: &MainWindow,
    view: &ProfilesSettingsView,
    data_dir: &Path,
    images: &Images,
) {
    let ui = window.global::<ProfilesUi>();
    let rows: Vec<ProfileItem> = view
        .profiles
        .iter()
        .map(|p| {
            let img = resolve_avatar(&p.avatar, data_dir, images);
            ProfileItem {
                id: p.id.clone().into(),
                name: p.name.clone().into(),
                is_primary: p.is_primary,
                is_active: p.is_active,
                has_pin: p.has_pin,
                has_avatar: img.is_some(),
                avatar: img.unwrap_or_default(),
            }
        })
        .collect();
    ui.set_profiles(ModelRc::new(VecModel::from(rows)));
    ui.set_active_profile_id(view.active_profile_id.clone().into());
    ui.set_can_add(view.can_add);
    ui.set_at_limit(view.at_limit);
    ui.set_lock_timeout(select_input_data(&profile_pin::lock_timeout_menu(
        view.pin_lock_timeout_ms,
    )));
    ui.set_ask_pin_on_startup(view.ask_pin_on_startup);

    if ui.get_classic_avatars().row_count() == 0 {
        ui.set_classic_avatars(build_svg_options(CLASSIC_SVGS));
        ui.set_character_avatars(build_svg_options(CHARACTER_SVGS));
    }
    ui.set_stremio_avatars_row1(build_stremio_options(0..8, images));
    ui.set_stremio_avatars_row2(build_stremio_options(8..STREMIO_AVATAR_COUNT, images));

    if let Some(active) = view
        .profiles
        .iter()
        .find(|p| p.id == view.active_profile_id)
    {
        let img = resolve_avatar(&active.avatar, data_dir, images);
        ui.set_active_profile_name(active.name.clone().into());
        ui.set_active_has_avatar(img.is_some());
        ui.set_active_avatar(img.unwrap_or_default());
    }

    let account_changed = ui.get_account_key().as_str() != view.account_key;
    if account_changed {
        ui.set_account_key(view.account_key.clone().into());
    }
    if !ui.get_add_mode() {
        let current_sel = ui.get_selected_id().to_string();
        let chosen = view
            .profiles
            .iter()
            .find(|p| p.id == current_sel)
            .or_else(|| view.profiles.iter().find(|p| p.is_active))
            .or_else(|| view.profiles.first());
        if let Some(p) = chosen {
            if account_changed || current_sel != p.id {
                ui.set_selected_id(p.id.clone().into());
                ui.set_draft_name(p.name.clone().into());
            } else if ui.get_draft_name().is_empty() {
                ui.set_draft_name(p.name.clone().into());
            }
            let img = resolve_avatar(&p.avatar, data_dir, images);
            ui.set_selected_is_primary(p.is_primary);
            ui.set_selected_is_active(p.is_active);
            ui.set_selected_has_pin(p.has_pin);
            ui.set_selected_has_avatar(img.is_some());
            ui.set_selected_avatar(img.unwrap_or_default());
            ui.set_selected_avatar_key(avatar_key(&p.avatar).into());
        }
    }
}
