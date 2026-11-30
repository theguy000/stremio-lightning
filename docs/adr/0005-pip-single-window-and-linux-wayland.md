# Single-window Picture-in-Picture and Linux Wayland strategy

## Context

Picture-in-Picture (PiP) lets a viewer shrink playback into a compact, borderless, always-on-top frame while using other applications. Two platform constraints shape the design:

1. Playback renders directly into the `MainWindow` OpenGL context through libmpv. Spawning a second OS window for PiP would require sharing or rebuilding the GL context across windows, risking stream reloads and platform-specific context failures.
2. Linux Wayland compositors (including GNOME Mutter) intentionally ignore application requests for always-on-top and programmatic window placement. Standard Wayland PiP protocols (`xdg-pip` / `xx-pip-v1`) are not yet widely shipped across compositors or `winit`.

## Decision

1. **Single-window reshape**: Entering PiP reshapes the existing `MainWindow` in place (borderless, resizable down to 320x180, always-on-top where supported, and displaying a minimal hover-only PiP overlay) while snapshotting prior fullscreen, maximized, normal geometry, and tray Always on Top state. Exiting PiP restores the snapshot.
2. **Native Wayland default with opt-in XWayland**: Linux launches on native Wayland by default so fractional scaling stays sharp. While in PiP, the window sets a predictable `[PiP]` title tag (for KDE, Hyprland, or Sway auto-pin rules) and shows a one-time hint on native Wayland. Linux Settings exposes a **Prefer X11 for Always-on-Top PiP** toggle (`preferX11ForPip` in `settings.json`) with a **Restart now** action; when enabled and `DISPLAY` is present, the next launch selects the X11 backend (XWayland on Wayland sessions) so `_NET_WM_STATE_ABOVE` pins PiP automatically, falling back to native Wayland if `DISPLAY` is unavailable. The Flatpak manifest uses `--socket=x11` so the opt-in toggle works inside Flatpak as well.

## Considered Options

- **Second floating OS window**: Allows browsing the library while watching, but adds cross-window OpenGL/libmpv context migration complexity and reload risk. Rejected in favor of instant, zero-reload playback.
- **`wlr-layer-shell` on Wayland**: Does not work on GNOME Mutter, breaks standard pointer window dragging, and requires recreating the Wayland surface. Rejected.
- **Defaulting Linux to XWayland**: Gives automatic always-on-top out of the box, but degrades fractional scaling on GNOME setups where users may never use PiP. Rejected as default in favor of an explicit opt-in toggle.

## Consequences

- Switching into and out of PiP is instant and never interrupts video playback, at the cost of not browsing the library while in PiP.
- Windows, macOS, and Linux X11/XWayland get automatic always-on-top and saved bottom-right corner placement; native Wayland gets compact borderless resize and drag, plus a clear path to automatic always-on-top via the opt-in X11 toggle or compositor window rules.
- When `xdg-pip` lands across GNOME, KDE, and `winit`, native Wayland can adopt it without changing the single-window PiP state machine or UI.
