use process_wrap::std::*;
use std::{
    io,
    process::{Command, ExitStatus, Stdio},
};

#[cfg(windows)]
fn shell(line: &str) -> Command {
    use std::os::windows::process::CommandExt;
    let mut cmd = Command::new("cmd.exe");
    cmd.args(["/d", "/s", "/c"]).raw_arg(format!("\"{line}\""));
    cmd
}

#[cfg(unix)]
fn shell(line: &str) -> Command {
    let mut cmd = Command::new("/bin/sh");
    cmd.args(["-c", line]);
    cmd
}

pub struct Tree(Box<dyn ChildWrapper>);

impl Tree {
    pub fn start(line: &str, server: bool) -> io::Result<Self> {
        let mut cmd = shell(line);
        if server {
            cmd.stdin(Stdio::null());
        }
        let mut wrapped = CommandWrap::from(cmd);
        #[cfg(windows)]
        wrapped.wrap(JobObject).wrap(KillOnDrop);
        #[cfg(unix)]
        wrapped.wrap(ProcessGroup::leader());
        wrapped.spawn().map(Self)
    }

    pub fn status(&mut self) -> io::Result<Option<ExitStatus>> {
        // Observe the shell itself. A background descendant must not delay its exit.
        #[cfg(windows)]
        let leader = self.0.inner_mut().inner_mut(); // KillOnDrop -> JobObject -> Child
        #[cfg(unix)]
        let leader = self.0.inner_mut(); // ProcessGroup -> Child
        leader.try_wait()
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        // Always target the whole group, including when status() reaped its leader.
        if let Err(e) = self.0.kill() {
            #[cfg(unix)]
            if e.raw_os_error() == Some(3) {
                return;
            } // ESRCH: group already gone
            eprintln!("[servetill] cleanup failed: {e}");
        }
    }
}
