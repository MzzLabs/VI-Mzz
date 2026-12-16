use std::io;
use std::os::windows::{ffi::OsStrExt, io::AsRawHandle};
use std::path::Path;
use std::process::Child;
use std::sync::Mutex;
use sha2::{Digest, Sha256};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectBasicProcessIdList,
        QueryInformationJobObject,
    },
};

struct Job(HANDLE);
// The handle is owned by the mutex and only used for Win32 job queries.
unsafe impl Send for Job {}

static ACTIVE_JOB: Mutex<Option<Job>> = Mutex::new(None);

impl Drop for Job {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0); }
    }
}

fn open(root: &Path) -> io::Result<Job> {
    let path = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let digest = hex::encode(Sha256::digest(path.to_string_lossy().to_lowercase().as_bytes()));
    let name = format!("Local\\VI-Mzz-Game-{digest}");
    let wide: Vec<_> = std::ffi::OsStr::new(&name).encode_wide().chain(Some(0)).collect();
    let job = unsafe { CreateJobObjectW(std::ptr::null(), wide.as_ptr()) };
    if job.is_null() { Err(io::Error::last_os_error()) } else { Ok(Job(job)) }
}

pub fn track(root: &Path, child: &Child) -> io::Result<()> {
    let job = open(root)?;
    let ok = unsafe { AssignProcessToJobObject(job.0, child.as_raw_handle() as HANDLE) };
    if ok == 0 { return Err(io::Error::last_os_error()); }
    *ACTIVE_JOB.lock().unwrap_or_else(|error| error.into_inner()) = Some(job);
    Ok(())
}

pub fn processes(root: &Path) -> Vec<u32> {
    let Ok(job) = open(root) else { return Vec::new() };
    #[repr(C)]
    struct ProcessList {
        assigned: u32,
        count: u32,
        pids: [usize; 256],
    }
    let mut list = ProcessList { assigned: 0, count: 0, pids: [0; 256] };
    let ok = unsafe {
        QueryInformationJobObject(
            job.0, JobObjectBasicProcessIdList,
            (&mut list as *mut ProcessList).cast(), size_of::<ProcessList>() as u32, std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Vec::new();
    }
    list.pids.iter().take(list.count as usize).map(|&pid| pid as u32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    #[test]
    fn game_job_can_be_reopened_while_a_child_is_alive() {
        let root = std::env::temp_dir().join(format!("vi-mzz-job-test-{}", std::process::id()));
        let mut child = Command::new("cmd.exe").args(["/d", "/c", "ping -n 8 127.0.0.1 >nul"])
            .stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap();
        let enrolled = track(&root, &child);
        let processes = processes(&root);
        let _ = child.kill();
        let _ = child.wait();
        enrolled.unwrap();
        assert!(processes.contains(&child.id()));
    }
}
