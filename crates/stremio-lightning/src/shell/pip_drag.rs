//! Platform-appropriate Picture-in-Picture window drag.
//!
//! On Windows, `winit::Window::drag_window()` enters Win32's modal `WM_SYSCOMMAND` move loop,
//! which stalls Slint's OpenGL render loop and freezes video while audio keeps playing. Tracking
//! global screen cursor coordinates via `GetCursorPos` + `set_outer_position` keeps rendering live.

use std::sync::Mutex;

use i_slint_backend_winit::WinitWindowAccessor;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::window::Window;

use crate::plumbing::pip_settings::{MonitorRect, PipSettings, PIP_CORNER_MARGIN};

pub(crate) fn apply_pip_bounds(
    w: &Window,
    pip_w: u32,
    pip_h: u32,
    pip_snapshot: &PipSettings,
    is_wayland: bool,
) {
    let _ = w.request_inner_size(LogicalSize::new(pip_w, pip_h));
    if is_wayland {
        return;
    }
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

#[derive(Default)]
pub(crate) struct PipDrag {
    offset: Mutex<Option<(i32, i32)>>,
}

impl PipDrag {
    #[cfg(target_os = "windows")]
    pub(crate) fn start(&self, slint_window: &slint::Window) {
        let Some((cx, cy)) = cursor_pos_px() else {
            return;
        };
        let _ = slint_window.with_winit_window(|w: &Window| {
            if let Ok(pos) = w.outer_position() {
                *self.offset.lock().unwrap() = Some((cx - pos.x, cy - pos.y));
            }
        });
    }

    #[cfg(not(target_os = "windows"))]
    pub(crate) fn start(&self, slint_window: &slint::Window) {
        let _ = slint_window.with_winit_window(|w: &Window| {
            let _ = w.drag_window();
        });
    }

    #[cfg(target_os = "windows")]
    pub(crate) fn update(&self, slint_window: &slint::Window) {
        let Some((ox, oy)) = *self.offset.lock().unwrap() else {
            return;
        };
        let Some((cx, cy)) = cursor_pos_px() else {
            return;
        };
        let _ = slint_window.with_winit_window(|w: &Window| {
            w.set_outer_position(PhysicalPosition::new(cx - ox, cy - oy));
        });
    }

    #[cfg(not(target_os = "windows"))]
    pub(crate) fn update(&self, _slint_window: &slint::Window) {}

    pub(crate) fn end(&self) {
        *self.offset.lock().unwrap() = None;
    }
}

#[cfg(target_os = "windows")]
fn cursor_pos_px() -> Option<(i32, i32)> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

    let mut pt = POINT::default();
    // SAFETY: `pt` is a valid out-pointer to a stack-allocated `POINT`.
    unsafe { GetCursorPos(&mut pt).ok()? };
    Some((pt.x, pt.y))
}
