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
use crate::plumbing::pip_settings::{is_valid_pip_size, PIP_MIN_HEIGHT, PIP_MIN_WIDTH};
use crate::shell::pip_drag::{apply_exit_bounds, apply_pip_bounds, PipDrag, PipRestore};
use crate::shell::{pip_linux, tray};
use crate::{MainWindow, PlayerUi};

const WAYLAND_PIP_HINT: &str =
    "On Wayland, pin PiP with your desktop or enable 'Prefer X11 for Always-on-Top PiP' in Settings.";

#[derive(Default)]
struct PipInner {
    active: bool,
    transition_gen: u64,
    transitioning: bool,
    restore: Option<PipRestore>,
    settling_restore: Option<PipRestore>,
    last_pip_size: Option<(u32, u32)>,
    last_pip_pos: Option<(i32, i32)>,
}

#[derive(Clone, Default)]
pub(crate) struct PipController {
    inner: Arc<Mutex<PipInner>>,
    drag: Arc<PipDrag>,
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

    /// Enters PiP if the Player screen is active with a loaded stream.
    pub(crate) fn enter(&self, window: &MainWindow, app: &App) -> Option<String> {
        let ui = window.global::<PlayerUi>();
        if !window.get_playing() || !ui.get_loaded() || !ui.get_error().is_empty() {
            return None;
        }
        let (gen, reused_restore) = {
            let mut st = self.inner.lock().unwrap();
            if st.active {
                return None;
            }
            st.active = true;
            st.transitioning = true;
            st.transition_gen = st.transition_gen.wrapping_add(1);
            st.last_pip_size = None;
            st.last_pip_pos = None;
            (st.transition_gen, st.settling_restore.take())
        };

        let (pip_w, pip_h, pip_snapshot) = {
            let extras = app.local_extras();
            let (w, h) = extras.pip.resolved_size();
            (w, h, extras.pip.clone())
        };

        ui.set_menu("".into());
        ui.set_pip(true);

        let was_fullscreen = window.window().is_fullscreen();
        if was_fullscreen {
            window.window().set_fullscreen(false);
            ui.set_fullscreen(false);
        }

        let prior_always_on_top = tray::always_on_top();
        let mut was_maximized = false;
        let mut saved_size = None;
        let mut saved_pos = None;
        let mut is_wayland = false;

        let _ = window.window().with_winit_window(|w: &Window| {
            is_wayland = pip_linux::is_wayland_window(w);
            was_maximized = w.is_maximized();
            if reused_restore.is_none() && !was_fullscreen && !was_maximized {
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
            apply_pip_bounds(w, pip_w, pip_h, &pip_snapshot, is_wayland);
        });

        self.inner.lock().unwrap().restore = Some(reused_restore.unwrap_or(PipRestore {
            was_fullscreen,
            was_maximized,
            saved_size,
            saved_pos,
            prior_always_on_top,
        }));

        let inner_done = self.inner.clone();
        let weak = window.as_weak();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(win) = weak.upgrade() {
                let st = inner_done.lock().unwrap();
                if st.active && st.transition_gen == gen {
                    drop(st);
                    let _ = win.window().with_winit_window(|w: &Window| {
                        apply_pip_bounds(w, pip_w, pip_h, &pip_snapshot, is_wayland);
                    });
                }
            }
            let mut st = inner_done.lock().unwrap();
            if st.active && st.transition_gen == gen {
                st.transitioning = false;
            }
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
        self.drag.end();
        let (gen, was_transitioning, restore, last_size, last_pos) = {
            let mut st = self.inner.lock().unwrap();
            if !st.active {
                return;
            }
            let was_transitioning = st.transitioning;
            st.active = false;
            st.transitioning = true;
            st.transition_gen = st.transition_gen.wrapping_add(1);
            (
                st.transition_gen,
                was_transitioning,
                st.restore.take(),
                st.last_pip_size.take(),
                st.last_pip_pos.take(),
            )
        };

        let mut measured_size = last_size;
        let mut measured_pos = last_pos;
        if !was_transitioning {
            let _ = window.window().with_winit_window(|w: &Window| {
                if w.is_minimized().unwrap_or(false) {
                    return;
                }
                let scale = w.scale_factor().max(0.5);
                let inner = w.inner_size();
                if inner.width > 0 && inner.height > 0 {
                    let logical = inner.to_logical::<f64>(scale);
                    let (lw, lh) = (logical.width.round() as u32, logical.height.round() as u32);
                    if is_valid_pip_size(lw, lh) {
                        measured_size = Some((lw, lh));
                        if !pip_linux::is_wayland_window(w) {
                            if let Ok(pos) = w.outer_position() {
                                measured_pos = Some((pos.x, pos.y));
                            }
                        }
                    }
                }
            });
        }

        if let Some((w, h)) = measured_size.filter(|&(w, h)| is_valid_pip_size(w, h)) {
            let mut extras = app.local_extras();
            extras.pip.record_geometry(w, h, measured_pos);
            extras.save(app.data_dir());
        }

        let restore = restore.unwrap_or(PipRestore {
            was_fullscreen: false,
            was_maximized: false,
            saved_size: None,
            saved_pos: None,
            prior_always_on_top: tray::always_on_top(),
        });
        {
            let mut st = self.inner.lock().unwrap();
            if !st.active && st.transition_gen == gen {
                st.settling_restore = Some(restore.clone());
            }
        }

        window.global::<PlayerUi>().set_pip(false);
        apply_exit_bounds(window, &restore, true);

        let inner_done = self.inner.clone();
        let weak = window.as_weak();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(win) = weak.upgrade() {
                let st = inner_done.lock().unwrap();
                if !st.active && st.transition_gen == gen {
                    drop(st);
                    apply_exit_bounds(&win, &restore, false);
                }
            }
            let mut st = inner_done.lock().unwrap();
            if !st.active && st.transition_gen == gen {
                st.transitioning = false;
                st.settling_restore = None;
            }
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
        if is_valid_pip_size(w, h) {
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

    /// Starts dragging the PiP window (non-blocking on Windows, native drag elsewhere).
    pub(crate) fn start_drag(&self, window: &MainWindow) {
        if self.is_active() {
            self.drag.start(window.window());
        }
    }

    pub(crate) fn update_drag(&self, slint_window: &slint::Window) {
        if self.is_active() {
            self.drag.update(slint_window);
        }
    }

    pub(crate) fn end_drag(&self) {
        self.drag.end();
    }
}
