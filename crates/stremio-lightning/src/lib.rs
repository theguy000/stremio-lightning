//! The Stremio client, as a library.
//!
//! Four layers, kept strictly apart (ADR 0002):
//! - `screens`: pure functions from app state to plain descriptions of what a screen shows.
//! - `plumbing`: mpv, streaming server, image cache, OAuth, AniSkip, themes, and log recorder.
//! - `app`: deep, Slint-free `Arc<App>` owning core runtime, `Snapshot`, and `AppNotice` push.
//! - `shell`: sole Slint/winit/mpv adapter; decides nothing.

use std::sync::Arc;

pub use plumbing::env::AppEnv;

pub use stremio_ui::*;

pub mod app;
pub mod plumbing;
pub mod screens;
pub(crate) mod shell;
pub(crate) use app::{AppModel, AppRuntime};

pub use plumbing::links;
pub use plumbing::theme as themes;
pub use screens::auth;

fn app_data_dir() -> Option<std::path::PathBuf> {
    let base = dirs::data_dir()?;
    let current = base.join("stremio-lightning");
    let previous = base.join("stremio-lightning-native");
    if !current.exists() && previous.exists() {
        let _ = std::fs::rename(&previous, &current);
    }
    Some(current)
}

/// The booted application before its event loop runs: the desktop window attached to a real
/// `Arc<App>`, core runtime, Tokio runtime, and log recorder.
pub struct Booted {
    pub window: MainWindow,
    pub runtime: Arc<AppRuntime>,
    pub tokio: tokio::runtime::Runtime,
    pub logs: Arc<plumbing::logs::Logs>,
    pub app: Arc<app::App>,
    shell_id: u64,
}

impl Booted {
    pub fn open_targets(&self, targets: &[String]) {
        shell::dispatch_deep_links(self.shell_id, &self.window, targets);
    }
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    use slint::ComponentHandle;

    let data_dir = app_data_dir().ok_or("no data directory")?;
    let cli_targets = plumbing::deep_link::collect_cli_targets(std::env::args());
    let guard = match plumbing::single_instance::SingleInstance::acquire(&data_dir, &cli_targets) {
        Ok(plumbing::single_instance::SingleInstance::Primary(guard)) => Some(guard),
        Ok(plumbing::single_instance::SingleInstance::Secondary) => return Ok(()),
        Err(err) => {
            eprintln!("[single-instance] {err}");
            None
        }
    };
    shell::windows_frame::init_app_user_model_id();
    shell::pip_linux::configure_linux_backend(&data_dir);
    shell::windows_frame::configure_windows_backend();
    plumbing::macos_open::install();
    let booted = boot(data_dir)?;
    let shell_id = booted.shell_id;
    let weak = booted.window.as_weak();
    let forward = move |targets: Vec<String>| {
        let _ = weak.upgrade_in_event_loop(move |window| {
            shell::dispatch_deep_links(shell_id, &window, &targets);
        });
    };
    if let Some(ref g) = guard {
        g.set_handler(forward.clone());
    }
    plumbing::macos_open::set_handler(forward);

    booted.window.show()?;
    if !cli_targets.is_empty() {
        let weak_init = booted.window.as_weak();
        let _ = weak_init.upgrade_in_event_loop(move |window| {
            shell::dispatch_deep_links(shell_id, &window, &cli_targets);
        });
    }
    let _guard = guard;
    slint::run_event_loop_until_quit()?;
    Ok(())
}

/// Starts the full client against an isolated `data_dir` without entering the GUI event loop.
pub fn boot(data_dir: std::path::PathBuf) -> Result<Booted, Box<dyn std::error::Error>> {
    let tokio = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let app = app::App::start(data_dir, tokio.handle())?;
    let window = MainWindow::new()?;
    let shell_id = shell::attach(&window, app.clone(), tokio.handle().clone());
    app.load_initial();

    Ok(Booted {
        window,
        runtime: app.runtime().clone(),
        tokio,
        logs: app.logs().clone(),
        app,
        shell_id,
    })
}
