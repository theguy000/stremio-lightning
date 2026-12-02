use std::mem::size_of;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command};

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

pub(super) struct JobObject(pub(super) HANDLE);

// SAFETY: Windows job handles are not thread-affine and can be closed from any thread.
unsafe impl Send for JobObject {}
// SAFETY: `JobObject` only reads its immutable handle and closes it uniquely in `Drop`.
unsafe impl Sync for JobObject {}

impl Drop for JobObject {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` was created by `CreateJobObjectW` and is owned solely by this struct.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }
}

pub(super) fn create_kill_on_close() -> Result<JobObject, String> {
    // SAFETY: Null security attributes and null name create an anonymous private job object.
    let handle = unsafe { CreateJobObjectW(None, None) }
        .map_err(|error| format!("Failed to create Windows job object: {error}"))?;
    let job = JobObject(handle);
    let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: `job.0` is an open job handle and `info` matches `JobObjectExtendedLimitInformation`.
    unsafe {
        SetInformationJobObject(
            job.0,
            JobObjectExtendedLimitInformation,
            (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
    }
    .map_err(|error| format!("Failed to configure Windows job object: {error}"))?;
    Ok(job)
}

pub(super) fn spawn_in_job(command: &mut Command) -> Result<(Child, JobObject), String> {
    let job = create_kill_on_close()?;
    command.creation_flags(CREATE_NO_WINDOW.0);
    let mut child = command
        .spawn()
        .map_err(|error| format!("Failed to spawn streaming server: {error}"))?;
    assign_or_kill(&job, HANDLE(child.as_raw_handle()), &mut child)?;
    Ok((child, job))
}

pub(super) fn assign_or_kill(
    job: &JobObject,
    process: HANDLE,
    child: &mut Child,
) -> Result<(), String> {
    // SAFETY: `job.0` is a valid job handle; the kernel validates `process` and errors if invalid.
    if let Err(error) = unsafe { AssignProcessToJobObject(job.0, process) } {
        let _ = child.kill();
        let _ = child.wait();
        return Err(format!(
            "Failed to attach streaming server to job object: {error}"
        ));
    }
    Ok(())
}
