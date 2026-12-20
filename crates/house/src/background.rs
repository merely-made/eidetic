use std::fs::File;
use std::io;
use std::process::{Command, Stdio};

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

    const STANDARD: [u32; 3] = [-10_i32 as u32, -11_i32 as u32, -12_i32 as u32];
    const INHERIT: u32 = 1;
    const FLAGS: u32 = 0x0800_0000 | 0x0000_0200;

    pub fn detach(cmd: &mut Command) {
        for which in STANDARD {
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

    pub fn detach(cmd: &mut Command) {
        cmd.process_group(0);
    }
}
