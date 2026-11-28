//! Projection from `screens::settings::ProfilesSettingsView` to Slint `ProfilesUi`.

use slint::{ComponentHandle, ModelRc, VecModel};

use crate::plumbing::images::Images;
use crate::screens::settings::ProfilesSettingsView;
use crate::{MainWindow, ProfileItem, ProfilesUi};

pub(super) fn apply_profiles(window: &MainWindow, view: &ProfilesSettingsView, _images: &Images) {
    let ui = window.global::<ProfilesUi>();
    let rows: Vec<ProfileItem> = view
        .profiles
        .iter()
        .map(|p| ProfileItem {
            id: p.id.clone().into(),
            name: p.name.clone().into(),
            is_primary: p.is_primary,
            is_active: p.is_active,
            has_pin: p.has_pin,
            has_avatar: false,
            avatar: Default::default(),
        })
        .collect();
    ui.set_profiles(ModelRc::new(VecModel::from(rows)));
    ui.set_active_profile_id(view.active_profile_id.clone().into());
    ui.set_can_add(view.can_add);
    ui.set_at_limit(view.at_limit);

    if let Some(active) = view
        .profiles
        .iter()
        .find(|p| p.id == view.active_profile_id)
    {
        ui.set_active_profile_name(active.name.clone().into());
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
            if current_sel != p.id {
                ui.set_selected_id(p.id.clone().into());
                ui.set_draft_name(p.name.clone().into());
            } else if ui.get_draft_name().is_empty() {
                ui.set_draft_name(p.name.clone().into());
            }
            ui.set_selected_is_primary(p.is_primary);
            ui.set_selected_is_active(p.is_active);
            ui.set_selected_has_pin(p.has_pin);
        }
    }
}
