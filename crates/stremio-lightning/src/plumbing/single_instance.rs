//! Single-instance lock and deep-link IPC forwarding (Windows named mutex + pipe, Unix domain socket).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

#[cfg(target_os = "windows")]
#[path = "single_instance_win.rs"]
mod win;

#[derive(Serialize, Deserialize)]
struct ForwardPayload {
    targets: Vec<String>,
}

type Handler = Arc<dyn Fn(Vec<String>) + Send + Sync>;

pub(super) struct Dispatcher {
    handler: Mutex<Option<Handler>>,
    pending: Mutex<Vec<Vec<String>>>,
}

impl Dispatcher {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            handler: Mutex::new(None),
            pending: Mutex::new(Vec::new()),
        })
    }

    pub(super) fn deliver(&self, targets: Vec<String>) {
        if let Some(handler) = self.handler.lock().unwrap().clone() {
            handler(targets);
        } else {
            self.pending.lock().unwrap().push(targets);
        }
    }

    fn set_handler(&self, handler: Handler) {
        *self.handler.lock().unwrap() = Some(handler.clone());
        let queued = std::mem::take(&mut *self.pending.lock().unwrap());
        for batch in queued {
            handler(batch);
        }
    }
}

pub enum SingleInstance {
    Primary(InstanceGuard),
    Secondary,
}

pub struct InstanceGuard {
    dispatcher: Arc<Dispatcher>,
    shutdown: Arc<AtomicBool>,
    #[cfg(target_os = "windows")]
    platform: win::WinGuard,
    #[cfg(unix)]
    platform: unix::UnixGuard,
}

impl SingleInstance {
    /// Acquires the single-instance lock for `data_dir`. If another instance owns it, forwards
    /// `targets` to that instance and returns `SingleInstance::Secondary`.
    pub fn acquire(data_dir: &Path, targets: &[String]) -> Result<Self, String> {
        let key = instance_key(data_dir);
        let dispatcher = Dispatcher::new();
        let shutdown = Arc::new(AtomicBool::new(false));
        #[cfg(target_os = "windows")]
        {
            match win::acquire(&key, targets, dispatcher.clone(), shutdown.clone())? {
                Some(platform) => Ok(Self::Primary(InstanceGuard {
                    dispatcher,
                    shutdown,
                    platform,
                })),
                None => Ok(Self::Secondary),
            }
        }
        #[cfg(unix)]
        {
            match unix::acquire(
                data_dir,
                &key,
                targets,
                dispatcher.clone(),
                shutdown.clone(),
            )? {
                Some(platform) => Ok(Self::Primary(InstanceGuard {
                    dispatcher,
                    shutdown,
                    platform,
                })),
                None => Ok(Self::Secondary),
            }
        }
    }
}

impl InstanceGuard {
    pub fn set_handler(&self, on_targets: impl Fn(Vec<String>) + Send + Sync + 'static) {
        self.dispatcher.set_handler(Arc::new(on_targets));
    }
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        self.platform.cleanup();
    }
}

fn instance_key(data_dir: &Path) -> String {
    let mut hasher = DefaultHasher::new();
    data_dir.to_string_lossy().hash(&mut hasher);
    format!("stremio-lightning-{:016x}", hasher.finish())
}

pub(super) fn encode_payload(targets: &[String]) -> Vec<u8> {
    let mut bytes = serde_json::to_vec(&ForwardPayload {
        targets: targets.to_vec(),
    })
    .unwrap_or_else(|_| b"{\"targets\":[]}".to_vec());
    bytes.push(b'\n');
    bytes
}

pub(super) fn decode_payload(line: &str) -> Vec<String> {
    serde_json::from_str::<ForwardPayload>(line.trim())
        .map(|p| p.targets)
        .unwrap_or_default()
}

#[cfg(unix)]
mod unix {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    use super::{decode_payload, encode_payload, Dispatcher};

    pub(super) struct UnixGuard {
        socket_path: PathBuf,
    }

    impl UnixGuard {
        pub(super) fn cleanup(&mut self) {
            let _ = UnixStream::connect(&self.socket_path);
            let _ = std::fs::remove_file(&self.socket_path);
        }
    }

    fn socket_path(data_dir: &Path, key: &str) -> PathBuf {
        let candidate = data_dir.join("instance.sock");
        // Unix domain socket paths are limited to ~104 bytes on macOS / 108 on Linux.
        if candidate.to_string_lossy().len() < 96 {
            candidate
        } else {
            std::env::temp_dir().join(format!("{key}.sock"))
        }
    }

    pub(super) fn acquire(
        data_dir: &Path,
        key: &str,
        targets: &[String],
        dispatcher: Arc<Dispatcher>,
        shutdown: Arc<AtomicBool>,
    ) -> Result<Option<UnixGuard>, String> {
        let _ = std::fs::create_dir_all(data_dir);
        let path = socket_path(data_dir, key);

        if let Ok(mut stream) = UnixStream::connect(&path) {
            let _ = stream.write_all(&encode_payload(targets));
            let _ = stream.flush();
            return Ok(None);
        }

        let _ = std::fs::remove_file(&path);
        let listener = match UnixListener::bind(&path) {
            Ok(listener) => listener,
            Err(_) => {
                if let Ok(mut stream) = UnixStream::connect(&path) {
                    let _ = stream.write_all(&encode_payload(targets));
                    let _ = stream.flush();
                    return Ok(None);
                }
                return Err(format!(
                    "failed to bind single-instance socket at {}",
                    path.display()
                ));
            }
        };

        std::thread::Builder::new()
            .name("single-instance-sock".into())
            .spawn(move || {
                for incoming in listener.incoming() {
                    if shutdown.load(Ordering::SeqCst) {
                        break;
                    }
                    if let Ok(stream) = incoming {
                        let mut reader = BufReader::new(stream);
                        let mut line = String::new();
                        if reader.read_line(&mut line).is_ok() && !line.trim().is_empty() {
                            dispatcher.deliver(decode_payload(&line));
                        }
                    }
                }
            })
            .map_err(|e| format!("failed to spawn single-instance thread: {e}"))?;

        Ok(Some(UnixGuard { socket_path: path }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn primary_lock_forwards_targets_from_secondary() {
        let dir =
            std::env::temp_dir().join(format!("stremio-lightning-si-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);

        let guard = match SingleInstance::acquire(&dir, &[]).expect("primary acquire") {
            SingleInstance::Primary(g) => g,
            SingleInstance::Secondary => panic!("expected primary instance"),
        };

        let (tx, rx) = mpsc::channel();
        guard.set_handler(move |targets| {
            let _ = tx.send(targets);
        });

        let second =
            SingleInstance::acquire(&dir, &["stremio:///detail/movie/tt0133093".to_owned()])
                .expect("secondary acquire");
        assert!(matches!(second, SingleInstance::Secondary));

        let received = rx
            .recv_timeout(Duration::from_secs(3))
            .expect("primary should receive forwarded targets");
        assert_eq!(received, vec!["stremio:///detail/movie/tt0133093"]);

        drop(guard);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
