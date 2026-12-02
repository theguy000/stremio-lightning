#[cfg(windows)]
mod windows_tests {
    use super::super::*;
    use std::mem::size_of;
    use std::os::windows::io::AsRawHandle;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use windows::core::BOOL;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::JobObjects::{
        IsProcessInJob, JobObjectExtendedLimitInformation, QueryInformationJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
    };

    const CHILD_ENV: &str = "STREMIO_LIGHTNING_SERVER_CHILD_TEST_SLEEP";
    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    struct OwnedHandle(HANDLE);

    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: `self.0` was opened by `OpenProcess` and is closed once here.
                let _ = unsafe { CloseHandle(self.0) };
            }
        }
    }

    fn temp_log_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let seq = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "stremio-lightning-server-child-{}-{nanos}-{seq}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sleeper_command() -> Command {
        let exe = std::env::current_exe().unwrap();
        let module = module_path!().split_once("::").map_or("", |(_, rest)| rest);
        let filter = format!("{module}::job_test_child_sleeper");
        let mut command = Command::new(exe);
        command
            .arg("--exact")
            .arg(filter)
            .arg("--nocapture")
            .env(CHILD_ENV, "1")
            .stdin(Stdio::null());
        command
    }

    fn open_sync_handle(pid: u32) -> OwnedHandle {
        // SAFETY: `OpenProcess` returns a new `SYNCHRONIZE` handle for the live child PID.
        let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }
            .expect("OpenProcess should open live child");
        OwnedHandle(handle)
    }

    #[test]
    fn job_test_child_sleeper() {
        if std::env::var_os(CHILD_ENV).is_some() {
            println!("child-ready");
            std::thread::sleep(Duration::from_secs(30));
        }
    }

    #[test]
    fn spawns_child_in_kill_on_close_job_and_terminates_on_drop() {
        let dir = temp_log_dir();
        let mut command = sleeper_command();
        let managed = ManagedChild::spawn(
            &mut command,
            dir.join("stdout.log"),
            dir.join("stderr.log"),
            Arc::new(Logs::new()),
        )
        .expect("ManagedChild::spawn should succeed");

        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        // SAFETY: `managed._job.0` is an open job handle and `info` matches `JobObjectExtendedLimitInformation`.
        unsafe {
            QueryInformationJobObject(
                Some(managed._job.0),
                JobObjectExtendedLimitInformation,
                (&mut info as *mut JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                None,
            )
        }
        .expect("QueryInformationJobObject should succeed");
        assert!(info
            .BasicLimitInformation
            .LimitFlags
            .contains(JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE));

        let mut in_job = BOOL::default();
        // SAFETY: Both `child` and `job` handles are live before `managed` is dropped.
        unsafe {
            IsProcessInJob(
                HANDLE(managed.child.as_raw_handle()),
                Some(managed._job.0),
                &mut in_job,
            )
        }
        .expect("IsProcessInJob should succeed");
        assert!(in_job.as_bool(), "child must belong to the job object");

        let mut managed = managed;
        assert_eq!(
            managed.has_exited(),
            Ok(false),
            "child should still be running before drop"
        );
        let proc_handle = open_sync_handle(managed.child.id());
        drop(managed);

        // SAFETY: `proc_handle.0` is a valid `SYNCHRONIZE` handle to the spawned child.
        let wait_result = unsafe { WaitForSingleObject(proc_handle.0, 5_000) };
        assert_eq!(
            wait_result, WAIT_OBJECT_0,
            "dropping ManagedChild must close the job handle and terminate the child"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stop_exits_cleanly_and_assign_failure_kills_child() {
        let dir = temp_log_dir();
        let mut command = sleeper_command();
        let mut managed = ManagedChild::spawn(
            &mut command,
            dir.join("stdout.log"),
            dir.join("stderr.log"),
            Arc::new(Logs::new()),
        )
        .expect("ManagedChild::spawn should succeed");

        managed.stop().expect("stop should terminate child");
        assert_eq!(managed.has_exited(), Ok(true));
        drop(managed);

        let mut raw_child = sleeper_command()
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("raw sleeper child should spawn");
        assert!(
            raw_child.try_wait().unwrap().is_none(),
            "raw sleeper child should still be running before job failure"
        );
        let proc_handle = open_sync_handle(raw_child.id());
        let job = win::create_kill_on_close().expect("job creation should succeed");

        let err = win::assign_or_kill(&job, HANDLE::default(), &mut raw_child)
            .expect_err("assigning an invalid process handle must fail");
        assert!(err.contains("job object"));

        // SAFETY: `proc_handle.0` is a valid `SYNCHRONIZE` handle for `raw_child`.
        let wait_result = unsafe { WaitForSingleObject(proc_handle.0, 5_000) };
        assert_eq!(
            wait_result, WAIT_OBJECT_0,
            "assignment failure cleanup must kill and wait on the child"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
