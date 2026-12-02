//! Windows taskbar identity (`AppUserModelID`) and Stremio dark window frame.

#[cfg(windows)]
use std::cell::Cell;

use winit::event::WindowEvent;
use winit::window::Window;

#[cfg(windows)]
pub(crate) const APP_ID: &str = "io.github.stremio_lightning_app.stremio-lightning";

#[cfg(windows)]
const fn colorref(red: u8, green: u8, blue: u8) -> windows::Win32::Foundation::COLORREF {
    windows::Win32::Foundation::COLORREF(
        (red as u32) | ((green as u32) << 8) | ((blue as u32) << 16),
    )
}

// Matches Stremio Desktop (`stremio-shell-ng`) Windows title bar styling (`#15122b` / `#ffffff`).
#[cfg(windows)]
const STREMIO_CAPTION_COLOR: windows::Win32::Foundation::COLORREF = colorref(0x15, 0x12, 0x2b);
#[cfg(windows)]
const WHITE_TEXT_COLOR: windows::Win32::Foundation::COLORREF = colorref(0xff, 0xff, 0xff);

#[cfg(windows)]
#[derive(Clone, Copy, PartialEq, Eq)]
struct FrameFlags {
    maximized: bool,
    decorated: bool,
    fullscreen: bool,
}

#[cfg(windows)]
impl FrameFlags {
    fn of(window: &Window) -> Self {
        Self {
            maximized: window.is_maximized(),
            decorated: window.is_decorated(),
            fullscreen: window.fullscreen().is_some(),
        }
    }
}

#[cfg(windows)]
#[derive(Default)]
pub(crate) struct FrameState {
    flags: Cell<Option<FrameFlags>>,
}

#[cfg(not(windows))]
#[derive(Default)]
pub(crate) struct FrameState;

impl FrameState {
    #[cfg(windows)]
    fn sync(&self, window: &Window) {
        apply_dark_title_bar(window);
        self.flags.set(Some(FrameFlags::of(window)));
    }

    #[cfg(windows)]
    pub(crate) fn handle_event(&self, slint_window: &slint::Window, event: &WindowEvent) {
        use i_slint_backend_winit::WinitWindowAccessor;

        if self.flags.get().is_none() {
            let _ = slint_window.with_winit_window(|window: &Window| self.sync(window));
        }

        match event {
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                let _ = slint_window.with_winit_window(|window: &Window| {
                    if window.is_minimized().unwrap_or(false) {
                        return;
                    }
                    let next = FrameFlags::of(window);
                    if self.flags.get() != Some(next) {
                        self.sync(window);
                    }
                });
            }
            WindowEvent::ThemeChanged(_) => {
                let _ = slint_window.with_winit_window(|window: &Window| self.sync(window));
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
            let _ = set_dark_title_bar_hwnd(hwnd);
        }
    }
}

#[cfg(not(windows))]
pub(crate) fn apply_dark_title_bar(_window: &Window) {}

#[cfg(windows)]
fn set_dark_title_bar_hwnd(hwnd: windows::Win32::Foundation::HWND) -> windows::core::Result<()> {
    use core::ffi::c_void;
    use windows::core::BOOL;
    use windows::Win32::Foundation::COLORREF;
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
        DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWINDOWATTRIBUTE,
    };

    // Windows 10 builds before 20H1 (18985) used attribute 19 before 20 became documented.
    const DWMWA_USE_IMMERSIVE_DARK_MODE_LEGACY: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(19);

    let dark = BOOL::from(true);
    let bool_size = u32::try_from(std::mem::size_of::<BOOL>()).unwrap_or(4);
    let dark_ptr = (&raw const dark).cast::<c_void>();

    // SAFETY: `hwnd` is the window handle and `dark_ptr` points to a stack-allocated `BOOL`.
    let primary =
        unsafe { DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, dark_ptr, bool_size) };
    if primary.is_err() {
        // SAFETY: Same live `BOOL` buffer passed to pre-20H1 legacy attribute 19.
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE_LEGACY,
                dark_ptr,
                bool_size,
            )?;
        }
    }

    let caption = STREMIO_CAPTION_COLOR;
    let text = WHITE_TEXT_COLOR;
    let color_size = u32::try_from(std::mem::size_of::<COLORREF>()).unwrap_or(4);
    // Custom caption colors require Windows 11 (22000+); ignore unsupported-attribute errors on Windows 10.
    // SAFETY: Stack-allocated `COLORREF` locals remain valid for the duration of each call.
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            (&raw const caption).cast::<c_void>(),
            color_size,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TEXT_COLOR,
            (&raw const text).cast::<c_void>(),
            color_size,
        );
    }
    Ok(())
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
    fn stremio_caption_colors_use_windows_colorref_order() {
        assert_eq!(STREMIO_CAPTION_COLOR.0, 0x002B_1215);
        assert_eq!(WHITE_TEXT_COLOR.0, 0x00FF_FFFF);
    }

    #[test]
    fn dark_title_bar_handles_invalid_and_real_hwnd() {
        assert!(set_dark_title_bar_hwnd(HWND::default()).is_err());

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
        let result = set_dark_title_bar_hwnd(hwnd);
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
