//! Single-window Picture-in-Picture (PiP) controller (ADR 0005).
//!
//! Reshapes `MainWindow` in place into a compact, borderless, always-on-top frame so libmpv
//! playback never reloads, and restores prior fullscreen/maximized/geometry/tray state on exit.

use std::sync::{Arc, Mutex};

use i_slint_backend_winit::WinitWindowAccessor;
use slint::ComponentHandle;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::window::{Window, WindowLevel};

use crate::app::App;
use crate::plumbing::pip_settings::{
    MonitorRect, PIP_CORNER_MARGIN, PIP_MIN_HEIGHT, PIP_MIN_WIDTH,
};
use crate::shell::{pip_linux, tray};
use crate::{MainWindow, PlayerUi};

const NORMAL_MIN_WIDTH: u32 = 1000;
const NORMAL_MIN_HEIGHT: u32 = 650;

const WAYLAND_PIP_HINT: &str =
    "On Wayland, pin PiP with your desktop or enable 'Prefer X11 for Always-on-Top PiP' in Settings.";

#[derive(Clone, Debug)]
struct PipRestore {
    was_fullscreen: bool,
    was_maximized: bool,
    saved_size: Option<LogicalSize<f64>>,
    saved_pos: Option<PhysicalPosition<i32>>,
    prior_always_on_top: bool,
}

#[derive(Default)]
struct PipInner {
    active: bool,
    transitioning: bool,
    restore: Option<PipRestore>,
    last_pip_size: Option<(u32, u32)>,
    last_pip_pos: Option<(i32, i32)>,
}

#[derive(Clone, Default)]
pub(crate) struct PipController {
    inner: Arc<Mutex<PipInner>>,
}

impl PipController {
    pub(crate) fn is_active(&self) -> bool {
        self.inner.lock().unwrap().active
    }

    /// Toggles PiP for the active player window. Returns an optional one-time hint toast.
    pub(crate) fn toggle(&self, window: &MainWindow, app: &App) -> Option<String> {
        if self.is_active() {
            self.exit(window, app);
            None
        } else {
            self.enter(window, app)
        }
    }

    /// Enters PiP if the Player screen is active. Returns an optional one-time native Wayland hint.
    pub(crate) fn enter(&self, window: &MainWindow, app: &App) -> Option<String> {
        if !window.get_playing() {
            return None;
        }
        {
            let mut st = self.inner.lock().unwrap();
            if st.active {
                return None;
            }
            st.active = true;
            st.transitioning = true;
            st.last_pip_size = None;
            st.last_pip_pos = None;
        }

        let was_fullscreen = window.window().is_fullscreen();
        let prior_always_on_top = tray::always_on_top();
        let mut was_maximized = false;
        let mut saved_size = None;
        let mut saved_pos = None;

        let (pip_w, pip_h, pip_snapshot) = {
            let extras = app.local_extras();
            let (w, h) = extras.pip.resolved_size();
            (w, h, extras.pip.clone())
        };

        let ui = window.global::<PlayerUi>();
        ui.set_menu("".into());
        ui.set_pip(true);

        if was_fullscreen {
            window.window().set_fullscreen(false);
            ui.set_fullscreen(false);
        }

        let mut is_wayland = false;
        let _ = window.window().with_winit_window(|w: &Window| {
            is_wayland = pip_linux::is_wayland_window(w);
            was_maximized = w.is_maximized();
            if !was_fullscreen && !was_maximized {
                let scale = w.scale_factor().max(0.5);
                let inner = w.inner_size();
                if inner.width > 0 && inner.height > 0 {
                    saved_size = Some(inner.to_logical::<f64>(scale));
                }
                saved_pos = w.outer_position().ok();
            }
            if was_maximized {
                w.set_maximized(false);
            }
            w.set_min_inner_size(Some(LogicalSize::new(PIP_MIN_WIDTH, PIP_MIN_HEIGHT)));
            w.set_resizable(true);
            w.set_decorations(false);
            w.set_window_level(WindowLevel::AlwaysOnTop);
            let _ = w.request_inner_size(LogicalSize::new(pip_w, pip_h));

            if !is_wayland {
                if let Some(monitor) = w.current_monitor().or_else(|| w.primary_monitor()) {
                    let scale = w.scale_factor().max(0.5);
                    let m_pos = monitor.position();
                    let m_size = monitor.size();
                    let rect = MonitorRect {
                        x: m_pos.x,
                        y: m_pos.y,
                        width: m_size.width as i32,
                        height: m_size.height as i32,
                    };
                    let phys_w = (f64::from(pip_w) * scale).round() as i32;
                    let phys_h = (f64::from(pip_h) * scale).round() as i32;
                    let margin = (f64::from(PIP_CORNER_MARGIN) * scale).round() as i32;
                    let (px, py) = pip_snapshot.resolved_position((phys_w, phys_h), rect, margin);
                    w.set_outer_position(PhysicalPosition::new(px, py));
                }
            }
        });

        {
            let mut st = self.inner.lock().unwrap();
            st.restore = Some(PipRestore {
                was_fullscreen,
                was_maximized,
                saved_size,
                saved_pos,
                prior_always_on_top,
            });
        }

        // Clear the transition guard on the next event-loop turn so initial enter resize/move
        // events do not overwrite the user's saved PiP geometry.
        let inner_done = self.inner.clone();
        let _ = slint::invoke_from_event_loop(move || {
            inner_done.lock().unwrap().transitioning = false;
        });

        if is_wayland {
            let mut extras = app.local_extras();
            if !extras.pip.wayland_hint_seen {
                extras.pip.wayland_hint_seen = true;
                extras.save(app.data_dir());
                return Some(WAYLAND_PIP_HINT.to_owned());
            }
        }
        None
    }

    /// Exits PiP if active, persists PiP geometry, and restores the prior window state.
    pub(crate) fn exit(&self, window: &MainWindow, app: &App) {
        let (restore, last_size, last_pos) = {
            let mut st = self.inner.lock().unwrap();
            if !st.active {
                return;
            }
            st.active = false;
            st.transitioning = true;
            (
                st.restore.take(),
                st.last_pip_size.take(),
                st.last_pip_pos.take(),
            )
        };

        let mut measured_size = last_size;
        let mut measured_pos = last_pos;
        let _ = window.window().with_winit_window(|w: &Window| {
            let scale = w.scale_factor().max(0.5);
            let inner = w.inner_size();
            if inner.width > 0 && inner.height > 0 {
                let logical = inner.to_logical::<f64>(scale);
                measured_size = Some((
                    logical.width.round() as u32,
                    logical.height.round() as u32,
                ));
            }
            if !pip_linux::is_wayland_window(w) {
                if let Ok(pos) = w.outer_position() {
                    measured_pos = Some((pos.x, pos.y));
                }
            }
        });

        if let Some((w, h)) = measured_size {
            let mut extras = app.local_extras();
            extras.pip.record_geometry(w, h, measured_pos);
            extras.save(app.data_dir());
        }

        let ui = window.global::<PlayerUi>();
        ui.set_pip(false);

        let restore = restore.unwrap_or(PipRestore {
            was_fullscreen: false,
            was_maximized: false,
            saved_size: None,
            saved_pos: None,
            prior_always_on_top: tray::always_on_top(),
        });

        let _ = window.window().with_winit_window(|w: &Window| {
            w.set_window_level(if restore.prior_always_on_top {
                WindowLevel::AlwaysOnTop
            } else {
                WindowLevel::Normal
            });
            w.set_decorations(true);
            w.set_min_inner_size(Some(LogicalSize::new(NORMAL_MIN_WIDTH, NORMAL_MIN_HEIGHT)));

            let fallback = LogicalSize::new(1328.0, 717.0);
            let _ = w.request_inner_size(restore.saved_size.unwrap_or(fallback));
            if !restore.was_fullscreen && !restore.was_maximized {
                if !pip_linux::is_wayland_window(w) {
                    if let Some(pos) = restore.saved_pos {
                        w.set_outer_position(pos);
                    }
                }
            } else if restore.was_maximized && !restore.was_fullscreen {
                w.set_maximized(true);
            }
        });

        if restore.was_fullscreen {
            window.window().set_fullscreen(true);
            ui.set_fullscreen(window.window().is_fullscreen());
        }

        let inner_done = self.inner.clone();
        let _ = slint::invoke_from_event_loop(move || {
            inner_done.lock().unwrap().transitioning = false;
        });
    }

    pub(crate) fn on_window_resized(&self, size: PhysicalSize<u32>, scale: f64) {
        if size.width == 0 || size.height == 0 {
            return;
        }
        let mut st = self.inner.lock().unwrap();
        if !st.active || st.transitioning {
            return;
        }
        let logical = size.to_logical::<f64>(scale.max(0.5));
        let (w, h) = (logical.width.round() as u32, logical.height.round() as u32);
        if w >= PIP_MIN_WIDTH && h >= PIP_MIN_HEIGHT {
            st.last_pip_size = Some((w, h));
        }
    }

    pub(crate) fn on_window_moved(&self, pos: PhysicalPosition<i32>) {
        let mut st = self.inner.lock().unwrap();
        if !st.active || st.transitioning {
            return;
        }
        st.last_pip_pos = Some((pos.x, pos.y));
    }

    /// Starts a native OS window drag when PiP is active.
    pub(crate) fn start_drag(&self, window: &MainWindow) {
        if !self.is_active() {
            return;
        }
        let _ = window.window().with_winit_window(|w: &Window| {
            let _ = w.drag_window();
        });
    }
}
