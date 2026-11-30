//! The local streaming server: where its files live, how it is supervised, and what state it is
//! in once started. Reports plain `State` values; Settings owns the wording.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

use super::logs::Logs;
use super::server_child::ManagedChild;

pub(crate) const ADDRESS: &str = "127.0.0.1:11470";

/// What the server is doing. `PortTaken` is normal when another Stremio instance already holds the
/// port: our child exits because it cannot bind, and the app uses the running server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum State {
    NotStarted(String),
    Ready,
    PortTaken,
    NotAnswering,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CommandSpec {
    pub(crate) program: PathBuf,
    pub(crate) args: Vec<PathBuf>,
    pub(crate) env: BTreeMap<String, String>,
    pub(crate) stdout_log: PathBuf,
    pub(crate) stderr_log: PathBuf,
}

trait ProcessChild: Send + 'static {
    fn stop(&mut self) -> Result<(), String>;
    fn has_exited(&mut self) -> Result<bool, String>;
}

impl ProcessChild for ManagedChild {
    fn stop(&mut self) -> Result<(), String> {
        ManagedChild::stop(self)
    }

    fn has_exited(&mut self) -> Result<bool, String> {
        ManagedChild::has_exited(self)
    }
}

trait ProcessSpawner: Send + Sync + 'static {
    type Child: ProcessChild;
    fn spawn(&self, spec: CommandSpec) -> Result<Self::Child, String>;
}

struct RealSpawner {
    logs: Arc<Logs>,
}

impl ProcessSpawner for RealSpawner {
    type Child = ManagedChild;

    fn spawn(&self, spec: CommandSpec) -> Result<Self::Child, String> {
        let mut command = Command::new(&spec.program);
        command.args(&spec.args).envs(&spec.env);
        ManagedChild::spawn(
            &mut command,
            spec.stdout_log,
            spec.stderr_log,
            self.logs.clone(),
        )
    }
}

pub(crate) struct Supervisor {
    inner: Supervised<RealSpawner>,
}

impl Supervisor {
    pub(crate) fn new(bundle: &Path, data_dir: &Path, logs: Arc<Logs>) -> Self {
        Self {
            inner: Supervised::new(RealSpawner { logs }, spec(bundle, data_dir)),
        }
    }

    pub(crate) fn start(&self) -> Result<(), String> {
        self.inner.start()
    }

    pub(crate) fn stop(&self) -> Result<(), String> {
        self.inner.stop()
    }

    pub(crate) fn is_running(&self) -> bool {
        self.inner.is_running()
    }
}

struct Supervised<P: ProcessSpawner> {
    spawner: P,
    child: Mutex<Option<P::Child>>,
    spec: CommandSpec,
}

impl<P: ProcessSpawner> Supervised<P> {
    fn new(spawner: P, spec: CommandSpec) -> Self {
        Self {
            spawner,
            child: Mutex::new(None),
            spec,
        }
    }

    fn start(&self) -> Result<(), String> {
        let mut child = self.child.lock().map_err(|e| e.to_string())?;
        if let Some(existing) = child.as_mut() {
            if existing.has_exited()? {
                *child = None;
            } else {
                return Ok(());
            }
        }
        *child = Some(self.spawner.spawn(self.spec.clone())?);
        Ok(())
    }

    fn stop(&self) -> Result<(), String> {
        let mut child = self.child.lock().map_err(|e| e.to_string())?;
        if let Some(mut existing) = child.take() {
            existing.stop()?;
        }
        Ok(())
    }

    fn is_running(&self) -> bool {
        let Ok(mut child) = self.child.lock() else {
            return false;
        };
        if let Some(existing) = child.as_mut() {
            if existing.has_exited().unwrap_or(true) {
                *child = None;
                return false;
            }
            return true;
        }
        false
    }
}

impl<P: ProcessSpawner> Drop for Supervised<P> {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

/// The folder holding `resources/`: `STREMIO_LIGHTNING_BUNDLE_DIR` when set, `Contents/Resources`
/// when running inside a macOS `.app` bundle, the executable's own folder, or in debug builds
/// `CARGO_MANIFEST_DIR` when `resources/` is not present beside the executable.
pub(crate) fn bundle_dir() -> PathBuf {
    let env_override = std::env::var_os("STREMIO_LIGHTNING_BUNDLE_DIR").map(PathBuf::from);
    let exe = std::env::current_exe().ok();
    #[cfg(debug_assertions)]
    let dev_fallback = Some(Path::new(env!("CARGO_MANIFEST_DIR")));
    #[cfg(not(debug_assertions))]
    let dev_fallback: Option<&Path> = None;
    resolve_bundle_dir(env_override, exe.as_deref(), dev_fallback)
}

fn resolve_bundle_dir(
    env_override: Option<PathBuf>,
    exe: Option<&Path>,
    dev_fallback: Option<&Path>,
) -> PathBuf {
    if let Some(dir) = env_override {
        return dir;
    }
    let Some(exe_dir) = exe.and_then(Path::parent) else {
        return PathBuf::new();
    };
    if exe_dir.file_name() == Some(std::ffi::OsStr::new("MacOS")) {
        if let Some(contents) = exe_dir.parent() {
            if contents.file_name() == Some(std::ffi::OsStr::new("Contents")) {
                let resources = contents.join("Resources");
                if resources.is_dir() {
                    return resources;
                }
            }
        }
    }
    if !exe_dir.join("resources").is_dir() {
        if let Some(fallback) = dev_fallback {
            if fallback.join("resources").is_dir() {
                return fallback.to_path_buf();
            }
        }
    }
    exe_dir.to_path_buf()
}

/// The stream server and its ffmpeg live in `<bundle>/resources`.
pub(crate) fn spec(bundle: &Path, data_dir: &Path) -> CommandSpec {
    let resources = bundle.join("resources");
    let program = resources.join(if cfg!(windows) {
        "stream-server.exe"
    } else {
        "stream-server"
    });
    let mut search = vec![resources];
    search.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    let path = std::env::join_paths(search)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let logs = data_dir.join("logs");
    CommandSpec {
        program,
        args: if cfg!(windows) {
            vec![PathBuf::from("--no-tray")]
        } else {
            Vec::new()
        },
        env: [("PATH".to_owned(), path)].into(),
        stdout_log: logs.join("stremio-server.stdout.log"),
        stderr_log: logs.join("stremio-server.stderr.log"),
    }
}

/// Waits for something to answer on the server port and reports which state landed.
pub(crate) async fn wait_until_answering(
    server: &Supervisor,
    started: Result<(), String>,
) -> State {
    let Err(error) = started else {
        let mut answering = false;
        for _ in 0..60 {
            if tokio::net::TcpStream::connect(ADDRESS).await.is_ok() {
                answering = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }
        // Give a child that cannot bind the port time to exit before judging.
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        return match (answering, server.is_running()) {
            (true, true) => State::Ready,
            (true, false) => State::PortTaken,
            (false, _) => State::NotAnswering,
        };
    };
    State::NotStarted(error)
}

#[cfg(test)]
#[path = "stream_server_tests.rs"]
mod tests;
