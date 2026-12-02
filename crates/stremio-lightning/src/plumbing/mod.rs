//! Plumbing: the outside world. mpv, the streaming server, image downloads, browser links, theme
//! files, skip times and the app's own log records each live behind a couple of functions here.
//!
//! Every module in this folder reports plain values and never Slint types or window
//! properties, so a screen can use it without knowing it exists.

pub mod clipboard;
pub mod deep_link;
pub(crate) mod diagnostics;
pub mod discord;
mod discord_ipc;
pub mod env;
pub mod external_player;
pub mod file_dialog;
pub mod gamepad;
pub mod images;
pub mod links;
pub mod local_settings;
pub mod logs;
pub mod macos_open;
pub(crate) mod oauth;
pub mod pip_settings;
pub mod player;
pub mod profile_avatars;
pub mod profile_store;
pub(crate) mod rotating_log;
pub(crate) mod sanitize;
mod server_child;
pub mod single_instance;
pub mod skip;
pub mod stream_server;
pub mod theme;
pub mod torrent_meta;
pub mod tray;
pub(crate) mod update;
