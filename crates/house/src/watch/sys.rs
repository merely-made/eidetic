use std::io;
use std::process::{Child, Command, ExitStatus};

pub use imp::{Tree, free_bytes};

pub fn parse_df(out: &str) -> Option<u64> {
    let line = out.lines().nth(1)?;
    let blocks: u64 = line.split_whitespace().nth(3)?.parse().ok()?;
    blocks.checked_mul(1024)
}

impl Tree {
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.child.try_wait()
    }

    pub fn wait(&mut self) -> io::Result<ExitStatus> {
        self.child.wait()
    }
}

#[cfg(windows)]
mod imp {
    use super::{Child, Command, io};
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;
    use std::ptr;

    type Handle = *mut c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(dir: *const u16, caller: *mut u64, total: *mut u64, free: *mut u64) -> i32;
        fn CreateJobObjectW(attributes: *const c_void, name: *const u16) -> Handle;
        fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
        fn TerminateJobObject(job: Handle, exit_code: u32) -> i32;
        fn SetInformationJobObject(job: Handle, class: i32, info: *const c_void, length: u32) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
    }

    const EXTENDED_LIMITS: i32 = 9;
    const KILL_ON_JOB_CLOSE: u32 = 0x2000;

    #[repr(C)]
    #[derive(Default)]
    struct BasicLimits {
        per_process_user_time: i64,
        per_job_user_time: i64,
        limit_flags: u32,
        minimum_working_set: usize,
        maximum_working_set: usize,
        active_process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct ExtendedLimits {
        basic: BasicLimits,
        io: [u64; 6],
        process_memory_limit: usize,
        job_memory_limit: usize,
        peak_process_memory: usize,
        peak_job_memory: usize,
    }

    pub fn free_bytes(dir: &Path) -> Option<u64> {
        let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut caller = 0u64;
        let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &raw mut caller, ptr::null_mut(), ptr::null_mut()) };
        (ok != 0).then_some(caller)
    }

    pub struct Tree {
        pub(super) child: Child,
        job: Handle,
    }

    impl Tree {
        pub fn spawn(cmd: &mut Command) -> io::Result<Tree> {
            let job = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
            if job.is_null() {
                return Err(io::Error::last_os_error());
            }
            let mut limits = ExtendedLimits::default();
            limits.basic.limit_flags = KILL_ON_JOB_CLOSE;
            let set = unsafe {
                SetInformationJobObject(
                    job,
                    EXTENDED_LIMITS,
                    (&raw const limits).cast(),
                    u32::try_from(std::mem::size_of::<ExtendedLimits>()).unwrap_or(u32::MAX),
                )
            };
            if set == 0 {
                let e = io::Error::last_os_error();
                close(job);
                return Err(e);
            }
            let mut child = match cmd.spawn() {
                Ok(child) => child,
                Err(e) => {
                    close(job);
                    return Err(e);
                }
            };
            if unsafe { AssignProcessToJobObject(job, child.as_raw_handle()) } == 0 {
                let e = io::Error::last_os_error();
                let _ = child.kill();
                let _ = child.wait();
                close(job);
                return Err(e);
            }
            Ok(Tree { child, job })
        }

        pub fn stop(&mut self) -> io::Result<()> {
            if unsafe { TerminateJobObject(self.job, 1) } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            close(self.job);
        }
    }

    fn close(job: Handle) {
        unsafe { CloseHandle(job) };
    }
}

#[cfg(unix)]
mod imp {
    use super::{Child, Command, io, parse_df};
    use std::os::unix::process::CommandExt;
    use std::path::Path;
    use std::process::Stdio;

    unsafe extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }

    const SIGKILL: i32 = 9;
    const ESRCH: i32 = 3;

    pub fn free_bytes(dir: &Path) -> Option<u64> {
        let out = Command::new("df").arg("-Pk").arg(dir).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
        out.status.success().then(|| parse_df(&String::from_utf8_lossy(&out.stdout))).flatten()
    }

    pub struct Tree {
        pub(super) child: Child,
    }

    impl Tree {
        pub fn spawn(cmd: &mut Command) -> io::Result<Tree> {
            Ok(Tree { child: cmd.process_group(0).spawn()? })
        }

        pub fn stop(&mut self) -> io::Result<()> {
            let pgid = i32::try_from(self.child.id()).map_err(io::Error::other)?;
            if unsafe { kill(-pgid, SIGKILL) } == 0 {
                return Ok(());
            }
            let e = io::Error::last_os_error();
            if e.raw_os_error() == Some(ESRCH) { Ok(()) } else { Err(e) }
        }
    }
}
