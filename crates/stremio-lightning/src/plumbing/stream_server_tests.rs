use super::*;

#[derive(Default, Clone)]
struct FakeSpawner {
    spawned: Arc<Mutex<Vec<CommandSpec>>>,
    stopped: Arc<Mutex<Vec<usize>>>,
    exited: Arc<Mutex<bool>>,
}

struct FakeChild {
    id: usize,
    stopped: Arc<Mutex<Vec<usize>>>,
    exited: bool,
}

impl ProcessChild for FakeChild {
    fn stop(&mut self) -> Result<(), String> {
        self.stopped.lock().unwrap().push(self.id);
        self.exited = true;
        Ok(())
    }
    fn has_exited(&mut self) -> Result<bool, String> {
        Ok(self.exited)
    }
}

impl ProcessSpawner for FakeSpawner {
    type Child = FakeChild;
    fn spawn(&self, spec: CommandSpec) -> Result<Self::Child, String> {
        let mut list = self.spawned.lock().unwrap();
        list.push(spec);
        Ok(FakeChild {
            id: list.len(),
            stopped: self.stopped.clone(),
            exited: *self.exited.lock().unwrap(),
        })
    }
}

#[test]
fn spec_places_bundle_resources_first_on_path() {
    let bundle = Path::new("bundle");
    let s = spec(bundle, Path::new("data"));
    let resources = bundle.join("resources");
    assert_eq!(s.program.parent(), Some(resources.as_path()));
    let path = s.env.get("PATH").expect("PATH is set");
    assert_eq!(std::env::split_paths(path).next(), Some(resources));
    assert_eq!(s.stdout_log.parent(), Some(Path::new("data/logs")));
}

#[test]
fn start_once_reap_exited_and_stop_on_drop() {
    let spawner = FakeSpawner::default();
    {
        let sup = Supervised::new(spawner.clone(), spec(Path::new("b"), Path::new("d")));
        sup.start().unwrap();
        sup.start().unwrap();
        assert!(sup.is_running());
        assert_eq!(spawner.spawned.lock().unwrap().len(), 1);
        sup.stop().unwrap();
        assert!(!sup.is_running());
        *spawner.exited.lock().unwrap() = true;
        sup.start().unwrap();
        assert!(!sup.is_running());
        *spawner.exited.lock().unwrap() = false;
        sup.start().unwrap();
    }
    assert_eq!(*spawner.stopped.lock().unwrap(), vec![1, 3]);
}

#[test]
fn resolves_macos_app_bundle_resources_dir() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let app = std::env::temp_dir().join(format!(
        "stremio-lightning-bundle-test-{}-{nanos}.app",
        std::process::id()
    ));
    let macos_dir = app.join("Contents/MacOS");
    let resources_dir = app.join("Contents/Resources");
    std::fs::create_dir_all(&macos_dir).unwrap();
    std::fs::create_dir_all(&resources_dir).unwrap();

    let exe = macos_dir.join("stremio-lightning");
    assert_eq!(resolve_bundle_dir(None, Some(&exe), None), resources_dir);
    assert_eq!(
        resolve_bundle_dir(Some(PathBuf::from("/custom")), Some(&exe), None),
        PathBuf::from("/custom")
    );
    assert_eq!(
        resolve_bundle_dir(None, Some(Path::new("/usr/bin/stremio-lightning")), None),
        PathBuf::from("/usr/bin")
    );

    let _ = std::fs::remove_dir_all(&app);
}

#[test]
fn dev_fallback_used_only_when_exe_dir_lacks_resources() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "stremio-lightning-dev-bundle-test-{}-{nanos}",
        std::process::id()
    ));
    let exe_dir = root.join("target/debug");
    let manifest_dir = root.join("crates/stremio-lightning");
    std::fs::create_dir_all(&exe_dir).unwrap();
    std::fs::create_dir_all(manifest_dir.join("resources")).unwrap();

    let exe = exe_dir.join("stremio-lightning");
    assert_eq!(
        resolve_bundle_dir(None, Some(&exe), Some(&manifest_dir)),
        manifest_dir
    );
    assert_eq!(resolve_bundle_dir(None, Some(&exe), None), exe_dir);

    std::fs::create_dir_all(exe_dir.join("resources")).unwrap();
    assert_eq!(
        resolve_bundle_dir(None, Some(&exe), Some(&manifest_dir)),
        exe_dir
    );

    let _ = std::fs::remove_dir_all(&root);
}
