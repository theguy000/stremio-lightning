//! Windows taskbar identity (`AppUserModelID`) and immersive dark window frame.

#[cfg(windows)]
use std::cell::Cell;

use winit::event::WindowEvent;
use winit::window::Window;

#[cfg(windows)]
pub(crate) const APP_ID: &str = "io.github.stremio_lightning_app.stremio-lightning";

#[cfg(windows)]
#[derive(Default)]
pub(crate) struct FrameState {
    initialized: Cell<bool>,
    last: Cell<Option<(bool, bool)>>,
}

#[cfg(not(windows))]
#[derive(Default)]
pub(crate) struct FrameState;

impl FrameState {
    #[cfg(windows)]
    pub(crate) fn handle_event(&self, slint_window: &slint::Window, event: &WindowEvent) {
        use i_slint_backend_winit::WinitWindowAccessor;

        if !self.initialized.get()
            && slint_window
                .with_winit_window(|window: &Window| {
                    apply_dark_title_bar(window);
                    self.last
                        .set(Some((window.is_maximized(), window.is_decorated())));
                })
                .is_some()
        {
            self.initialized.set(true);
        }

        match event {
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                let _ = slint_window.with_winit_window(|window: &Window| {
                    if window.is_minimized().unwrap_or(false) {
                        return;
                    }
                    let state = (window.is_maximized(), window.is_decorated());
                    if self.last.get() != Some(state) {
                        self.last.set(Some(state));
                        apply_dark_title_bar(window);
                    }
                });
            }
            WindowEvent::ThemeChanged(_) => {
                let _ = slint_window.with_winit_window(|window: &Window| {
                    self.last
                        .set(Some((window.is_maximized(), window.is_decorated())));
                    apply_dark_title_bar(window);
                });
            }
            _ => {}
        }
    }

    #[cfg(not(windows))]
    pub(crate) fn handle_event(&self, _slint_window: &slint::Window, _event: &WindowEvent) {}
}

/// Registers the AppUserModelID before any window or tray icon is created so the running
/// process groups with Start Menu and Desktop shortcuts stamped by the installer.
#[cfg(windows)]
pub(crate) fn init_app_user_model_id() {
    if let Err(error) = set_app_user_model_id(APP_ID) {
        eprintln!("[windows] {error}");
    }
}

#[cfg(not(windows))]
pub(crate) fn init_app_user_model_id() {}

#[cfg(windows)]
fn set_app_user_model_id(app_id: &str) -> Result<(), String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;

    let wide = HSTRING::from(app_id);
    // SAFETY: `wide` stays alive as a null-terminated UTF-16 buffer for the duration of the call.
    unsafe { SetCurrentProcessExplicitAppUserModelID(PCWSTR(wide.as_ptr())) }
        .map_err(|error| format!("SetCurrentProcessExplicitAppUserModelID failed: {error}"))
}

/// Forces `winit` to initialize the window in dark theme on Windows so Light-mode desktops do
/// not flash a white frame or revert it on `WM_SETTINGCHANGE`.
#[cfg(windows)]
pub(crate) fn configure_windows_backend() {
    if std::env::var_os("SLINT_BACKEND").is_some() {
        return;
    }
    if let Ok(backend) = i_slint_backend_winit::Backend::builder()
        .with_window_attributes_hook(|attrs| attrs.with_theme(Some(winit::window::Theme::Dark)))
        .build()
    {
        let _ = slint::platform::set_platform(Box::new(backend));
    }
}

#[cfg(not(windows))]
pub(crate) fn configure_windows_backend() {}

#[cfg(windows)]
pub(crate) fn apply_dark_title_bar(window: &Window) {
    use windows::Win32::Foundation::HWND;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    if window.theme() != Some(winit::window::Theme::Dark) {
        window.set_theme(Some(winit::window::Theme::Dark));
    }
    if let Ok(handle) = window.window_handle() {
        if let RawWindowHandle::Win32(win32) = handle.as_raw() {
            let hwnd = HWND(win32.hwnd.get() as *mut core::ffi::c_void);
            let _ = set_dark_title_bar_hwnd(hwnd, true);
        }
    }
}

#[cfg(not(windows))]
pub(crate) fn apply_dark_title_bar(_window: &Window) {}

#[cfg(windows)]
fn set_dark_title_bar_hwnd(
    hwnd: windows::Win32::Foundation::HWND,
    dark: bool,
) -> windows::core::Result<()> {
    use core::ffi::c_void;
    use windows::core::BOOL;
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWINDOWATTRIBUTE,
    };

    // Windows 10 builds before 20H1 (18985) used attribute 19 before 20 became documented.
    const DWMWA_USE_IMMERSIVE_DARK_MODE_LEGACY: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(19);

    let value = BOOL::from(dark);
    let size = u32::try_from(std::mem::size_of::<BOOL>()).unwrap_or(4);
    let ptr = (&raw const value).cast::<c_void>();

    // SAFETY: `hwnd` is the window handle and `ptr` points to a stack-allocated `BOOL`.
    let primary = unsafe { DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, ptr, size) };
    if primary.is_ok() {
        return Ok(());
    }
    // SAFETY: Same live `BOOL` buffer passed to pre-20H1 legacy attribute 19.
    unsafe { DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE_LEGACY, ptr, size) }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use windows::core::w;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::GetCurrentProcessExplicitAppUserModelID;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
    };

    const DWM_E_COMPOSITIONDISABLED: i32 = 0x8026_3001_u32 as i32;

    #[test]
    fn sets_process_app_user_model_id() {
        init_app_user_model_id();
        // SAFETY: `GetCurrentProcessExplicitAppUserModelID` allocates a UTF-16 string freed below.
        let pwstr = unsafe { GetCurrentProcessExplicitAppUserModelID() }
            .expect("process AppUserModelID should be readable");
        // SAFETY: `pwstr` is a valid null-terminated UTF-16 string returned by Shell32.
        let actual = unsafe { pwstr.to_string() }.expect("valid UTF-16 AppUserModelID");
        // SAFETY: `pwstr` was allocated by `CoTaskMemAlloc` per Shell32 API contract.
        unsafe { CoTaskMemFree(Some(pwstr.0.cast())) };
        assert_eq!(actual, APP_ID);
    }

    #[test]
    fn dark_title_bar_handles_invalid_and_real_hwnd() {
        assert!(set_dark_title_bar_hwnd(HWND::default(), true).is_err());

        // SAFETY: `"STATIC"` is a built-in window class; omitting `WS_VISIBLE` keeps it hidden.
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("dark-frame-test"),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                120,
                80,
                None,
                None,
                None,
                None,
            )
        }
        .expect("CreateWindowExW should create a hidden test HWND");
        let result = set_dark_title_bar_hwnd(hwnd, true);
        // SAFETY: `hwnd` was created above and is destroyed before returning.
        let _ = unsafe { DestroyWindow(hwnd) };
        if let Err(err) = result {
            assert_eq!(
                err.code().0,
                DWM_E_COMPOSITIONDISABLED,
                "unexpected DwmSetWindowAttribute error: {err}"
            );
        }
    }
}
