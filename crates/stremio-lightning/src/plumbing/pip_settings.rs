//! Persistent Picture-in-Picture geometry and Linux Wayland X11 preference.

pub const PIP_DEFAULT_WIDTH: u32 = 480;
pub const PIP_DEFAULT_HEIGHT: u32 = 270;
pub const PIP_MIN_WIDTH: u32 = 320;
pub const PIP_MIN_HEIGHT: u32 = 180;
pub const PIP_MAX_WIDTH: u32 = 960;
pub const PIP_MAX_HEIGHT: u32 = 540;
pub const PIP_CORNER_MARGIN: i32 = 24;

pub fn is_valid_pip_size(width: u32, height: u32) -> bool {
    width >= PIP_MIN_WIDTH
        && height >= PIP_MIN_HEIGHT
        && width <= PIP_MAX_WIDTH
        && height <= PIP_MAX_HEIGHT
}

/// Monitor work area rectangle in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonitorRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Picture-in-Picture settings persisted in `<data_dir>/settings.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PipSettings {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub prefer_x11_for_pip: bool,
    pub wayland_hint_seen: bool,
}

impl PipSettings {
    /// Returns the remembered PiP logical size, recovering oversized values back to default.
    pub fn resolved_size(&self) -> (u32, u32) {
        if self.width.is_some_and(|w| w > PIP_MAX_WIDTH)
            || self.height.is_some_and(|h| h > PIP_MAX_HEIGHT)
        {
            return (PIP_DEFAULT_WIDTH, PIP_DEFAULT_HEIGHT);
        }
        let width = self
            .width
            .map(|w| w.max(PIP_MIN_WIDTH))
            .unwrap_or(PIP_DEFAULT_WIDTH);
        let height = self
            .height
            .map(|h| h.max(PIP_MIN_HEIGHT))
            .unwrap_or(PIP_DEFAULT_HEIGHT);
        (width, height)
    }

    /// Resolves physical outer position on `monitor`, defaulting to bottom-right with `margin`
    /// and clamping saved coordinates so PiP never opens off-screen.
    pub fn resolved_position(
        &self,
        physical_size: (i32, i32),
        monitor: MonitorRect,
        margin: i32,
    ) -> (i32, i32) {
        let (w, h) = (physical_size.0.max(1), physical_size.1.max(1));
        let max_x = monitor.x + (monitor.width - w).max(0);
        let max_y = monitor.y + (monitor.height - h).max(0);
        match (self.x, self.y) {
            (Some(x), Some(y)) => (x.clamp(monitor.x, max_x), y.clamp(monitor.y, max_y)),
            _ => {
                let x = (monitor.x + monitor.width - w - margin).clamp(monitor.x, max_x);
                let y = (monitor.y + monitor.height - h - margin).clamp(monitor.y, max_y);
                (x, y)
            }
        }
    }

    /// Saves the last active PiP logical size and optional physical position when within PiP bounds.
    pub fn record_geometry(&mut self, width: u32, height: u32, pos: Option<(i32, i32)>) {
        if !is_valid_pip_size(width, height) {
            return;
        }
        self.width = Some(width);
        self.height = Some(height);
        if let Some((x, y)) = pos {
            self.x = Some(x);
            self.y = Some(y);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: MonitorRect = MonitorRect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };

    #[test]
    fn default_size_and_bottom_right_placement() {
        let pip = PipSettings::default();
        assert_eq!(pip.resolved_size(), (480, 270));
        assert_eq!(pip.resolved_position((480, 270), SCREEN, 24), (1416, 786));
    }

    #[test]
    fn undersized_values_clamp_to_minimum() {
        let pip = PipSettings {
            width: Some(120),
            height: Some(80),
            ..Default::default()
        };
        assert_eq!(pip.resolved_size(), (320, 180));
    }

    #[test]
    fn offscreen_saved_position_clamps_inside_monitor() {
        let pip = PipSettings {
            x: Some(3200),
            y: Some(-500),
            ..Default::default()
        };
        assert_eq!(pip.resolved_position((480, 270), SCREEN, 24), (1440, 0));
    }

    #[test]
    fn record_geometry_ignores_minimized_dimensions() {
        let mut pip = PipSettings::default();
        pip.record_geometry(640, 360, Some((100, 200)));
        pip.record_geometry(0, 0, None);
        assert_eq!(pip.resolved_size(), (640, 360));
        assert_eq!((pip.x, pip.y), (Some(100), Some(200)));
    }

    #[test]
    fn oversized_geometry_is_ignored_and_corrupted_saved_size_resets() {
        let mut pip = PipSettings::default();
        pip.record_geometry(640, 360, Some((100, 200)));
        pip.record_geometry(1328, 717, Some((296, 189)));
        assert_eq!(pip.resolved_size(), (640, 360));
        assert_eq!((pip.x, pip.y), (Some(100), Some(200)));

        let corrupted = PipSettings {
            width: Some(1328),
            height: Some(717),
            ..Default::default()
        };
        assert_eq!(corrupted.resolved_size(), (480, 270));
    }

    #[test]
    fn camel_case_json_round_trip() {
        let pip = PipSettings {
            width: Some(520),
            height: Some(292),
            x: Some(1200),
            y: Some(700),
            prefer_x11_for_pip: true,
            wayland_hint_seen: true,
        };
        let json = serde_json::to_string(&pip).unwrap();
        assert!(json.contains(r#""preferX11ForPip":true"#));
        assert!(json.contains(r#""waylandHintSeen":true"#));
        let parsed: PipSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, pip);
    }
}
