//! Linux Wayland/XWayland backend selection for Picture-in-Picture and clean app relaunch.

use std::path::Path;

use winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};

use crate::plumbing::stream_server::Supervisor;

/// Selects the X11 backend before Slint initializes when the user opted in on Linux and an X11 /
/// XWayland display is available. Falls back cleanly to native Wayland if X11 cannot initialize.
#[cfg(target_os = "linux")]
pub(crate) fn configure_linux_backend(data_dir: &Path) {
    if std::env::var_os("SLINT_BACKEND").is_some() {
        return;
    }
    let has_display = std::env::var_os("DISPLAY").is_some_and(|v| !v.is_empty());
    if !has_display {
        return;
    }
    if !crate::plumbing::local_settings::LocalExtras::load(data_dir)
        .pip
        .prefer_x11_for_pip
    {
        return;
    }
    let mut builder = winit::event_loop::EventLoop::with_user_event();
    winit::platform::x11::EventLoopBuilderExtX11::with_x11(&mut builder);
    if let Ok(backend) = i_slint_backend_winit::Backend::builder()
        .with_event_loop_builder(builder)
        .build()
    {
        let _ = slint::platform::set_platform(Box::new(backend));
    }
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn configure_linux_backend(_data_dir: &Path) {}

/// Returns true when the live winit window is attached to a native Wayland display.
pub(crate) fn is_wayland_window(window: &winit::window::Window) -> bool {
    window
        .display_handle()
        .ok()
        .is_some_and(|handle| matches!(handle.as_raw(), RawDisplayHandle::Wayland(_)))
}

/// Stops the managed stream server, launches a fresh copy of this executable, and quits the loop.
pub(crate) fn restart_app(server: &Supervisor) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("Could not locate executable: {e}"))?;
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let _ = server.stop();
    if let Err(e) = std::process::Command::new(exe).args(args).spawn() {
        let _ = server.start();
        return Err(format!("Could not restart app: {e}"));
    }
    crate::shell::tray::clear_for_restart();
    let _ = slint::quit_event_loop();
    Ok(())
}
