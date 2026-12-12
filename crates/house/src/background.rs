// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! A child that outlives the hook that started it and holds nothing of the
//! hook's: a runner reading the hook's output pipe sees it close on time.

use std::fs::File;
use std::io;
use std::process::{Command, Stdio};

/// Starts `cmd` without waiting, its stdout and stderr going to `log`.
///
/// # Errors
/// The log handle could not be shared or the program could not start.
pub fn start(cmd: &mut Command, log: File) -> io::Result<()> {
    cmd.stdin(Stdio::null()).stdout(log.try_clone()?).stderr(log);
    imp::detach(cmd);
    cmd.spawn().map(drop)
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    type Handle = *mut c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(which: u32) -> Handle;
        fn SetHandleInformation(handle: Handle, mask: u32, flags: u32) -> i32;
    }

    /// `STD_INPUT_HANDLE`, `STD_OUTPUT_HANDLE` and `STD_ERROR_HANDLE`.
    const STANDARD: [u32; 3] = [-10_i32 as u32, -11_i32 as u32, -12_i32 as u32];
    /// `HANDLE_FLAG_INHERIT`.
    const INHERIT: u32 = 1;
    /// `CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP`.
    const FLAGS: u32 = 0x0800_0000 | 0x0000_0200;

    /// A spawn passes on every inheritable handle, so redirecting the child's
    /// output is not enough: this process's own pipes are marked private.
    pub fn detach(cmd: &mut Command) {
        for which in STANDARD {
            // SAFETY: the handle is this process's own, and a null or invalid
            // one only makes the second call return 0.
            unsafe {
                SetHandleInformation(GetStdHandle(which), INHERIT, 0);
            }
        }
        cmd.creation_flags(FLAGS);
    }
}

#[cfg(unix)]
mod imp {
    use std::os::unix::process::CommandExt;
    use std::process::Command;

    /// Its own process group, so a signal to the hook's group misses it.
    pub fn detach(cmd: &mut Command) {
        cmd.process_group(0);
    }
}
