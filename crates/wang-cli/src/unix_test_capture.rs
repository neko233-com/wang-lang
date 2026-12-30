//! Bounded capture of a test process owned by this invocation.
//! The process group is created by Command before exec. The leader is
//! not reaped until capture finishes, avoiding PID/PGID reuse if cleanup
//! must signal the exact group. Normal complete exit reaps without signals.
//! This is supervision of trusted tests, not a sandbox.
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

const CLEANUP_GRACE: Duration = Duration::from_secs(1);
const DRAIN_GRACE: Duration = Duration::from_millis(100);
const POLL_INTERVAL: Duration = Duration::from_millis(2);

pub(crate) struct Capture {
    pub status: Option<ExitStatus>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub issues: Vec<String>,
}

fn nonblocking(fd: &impl AsRawFd) -> io::Result<()> {
    let fd = fd.as_raw_fd();
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

// WNOWAIT keeps the leader's PID allocated until the runner is finished
// with its group. Unlike Child::try_wait, this observes without reaping.
fn exited(pid: libc::pid_t) -> io::Result<bool> {
    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    loop {
        let rc = unsafe {
            libc::waitid(libc::P_PID, pid as libc::id_t, &mut info,
                libc::WEXITED | libc::WNOHANG | libc::WNOWAIT)
        };
        if rc == 0 {
            let seen = unsafe { info.si_pid() };
            return match seen {
                0 => Ok(false),
                seen if seen == pid => Ok(true),
                _ => Err(io::Error::other("waitid returned a different test child")),
            };
        }
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::Interrupted { return Err(error); }
    }
}

struct Owner {
    child: Child,
    pid: libc::pid_t,
    cleaned: bool,
}

impl Owner {
    // The group was established by process_group(0) before exec. Recheck
    // that the exact child is still observable and unreaped before using
    // its group ID. Never look up, signal, or scan unrelated processes.
    fn cleanup(&mut self, complete: bool) -> (Option<ExitStatus>, Vec<String>) {
        if self.cleaned { return (None, vec!["test process already cleaned".into()]); }
        self.cleaned = true;
        let mut issues = Vec::new();
        match exited(self.pid) {
            Ok(true) if complete => {},
            Ok(_) => {
                if unsafe { libc::kill(-self.pid, libc::SIGKILL) } < 0 {
                    let error = io::Error::last_os_error();
                    if error.raw_os_error() != Some(libc::ESRCH) {
                        issues.push(format!("cannot stop owned test process group: {error}"));
                        // The child identity is still reserved. Try its own
                        // Child handle, never another PID or group.
                        let _ = self.child.kill();
                    }
                }
            }
            Err(error) => {
                // Cannot establish custody; do not signal a possibly stale
                // numeric group ID.
                issues.push(format!("cannot verify test process ownership: {error}"));
                return (None, issues);
            }
        }
        let started = Instant::now();
        loop {
            match self.child.try_wait() {
                Ok(Some(status)) => return (Some(status), issues),
                Ok(None) if started.elapsed() < CLEANUP_GRACE => std::thread::sleep(POLL_INTERVAL),
                Ok(None) => {
                    issues.push("owned test child did not terminate within cleanup grace".into());
                    return (None, issues);
                }
                Err(error) => {
                    issues.push(format!("cannot reap test child: {error}"));
                    return (None, issues);
                }
            }
        }
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        if !self.cleaned { let _ = self.cleanup(false); }
    }
}

enum ReadState { Idle, Data, End, Overflow }

// One bounded nonblocking read per stream per iteration, so neither stream
// can monopolize the timeout clock or the other stream's capture.
fn read_once(reader: &mut (impl Read + ?Sized), data: &mut Vec<u8>, limit: usize) -> io::Result<ReadState> {
    let mut chunk = [0u8; 8192];
    match reader.read(&mut chunk) {
        Ok(0) => Ok(ReadState::End),
        Ok(n) => {
            let remaining = limit.saturating_sub(data.len());
            data.extend_from_slice(&chunk[..n.min(remaining)]);
            Ok(if n > remaining { ReadState::Overflow } else { ReadState::Data })
        }
        Err(error) if matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) => Ok(ReadState::Idle),
        Err(error) => Err(error),
    }
}

pub(crate) fn capture(mut command: Command, budget: Duration, limit: usize) -> io::Result<Capture> {
    command.process_group(0).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let child = command.spawn()?;
    // On supported Unix hosts child IDs are positive pid_t. Do not
    // issue group signals for an invalid or parent-group ID.
    let pid = libc::pid_t::try_from(child.id()).map_err(|_| io::Error::other("test child ID overflow"))?;
    if pid <= 0 || pid == unsafe { libc::getpgrp() } {
        return Err(io::Error::other("invalid owned test child group"));
    }
    let group = unsafe { libc::getpgid(pid) };
    if group != pid {
        // A fast-exiting leader may already have exited; process_group(0)
        // established its group before exec, and waitid confirms custody.
        if group != -1 || io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
            || !exited(pid)? {
            let mut child = child;
            let _ = child.kill();
            let _ = child.try_wait();
            return Err(io::Error::other("test child group not established"));
        }
    }
    let mut owner = Owner { child, pid, cleaned: false };
    let started = Instant::now();
    let mut stdout = owner.child.stdout.take().ok_or_else(|| io::Error::other("missing test stdout"))?;
    let mut stderr = owner.child.stderr.take().ok_or_else(|| io::Error::other("missing test stderr"))?;
    nonblocking(&stdout)?;
    nonblocking(&stderr)?;
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let (mut out_done, mut err_done) = (false, false);
    let mut root_exit = None;
    let mut issues = Vec::new();
    loop {
        let mut progressed = false;
        for (stream, data, done, label) in [
            (&mut stdout as &mut dyn Read, &mut out, &mut out_done, "stdout"),
            (&mut stderr as &mut dyn Read, &mut err, &mut err_done, "stderr"),
        ] {
            if *done { continue; }
            match read_once(stream, data, limit) {
                Ok(ReadState::End) => *done = true,
                Ok(ReadState::Data) => progressed = true,
                Ok(ReadState::Idle) => {}
                Ok(ReadState::Overflow) => issues.push(format!("test {label} output limit exceeded")),
                Err(error) => issues.push(format!("test {label} capture: {error}")),
            }
        }
        if !issues.is_empty() { break; }
        if root_exit.is_none() {
            match exited(pid) {
                Ok(true) => root_exit = Some(Instant::now()),
                Ok(false) => {}
                Err(error) => { issues.push(format!("cannot observe test child: {error}")); break; }
            }
        }
        if root_exit.is_some() && out_done && err_done { break; }
        if started.elapsed() >= budget {
            issues.push("test execution timed out".into());
            break;
        }
        if root_exit.is_some_and(|when| when.elapsed() >= DRAIN_GRACE) {
            issues.push("test child exited before output streams closed".into());
            break;
        }
        if !progressed { std::thread::sleep(POLL_INTERVAL); }
    }
    // Only a successful observed leader exit AND both stream EOFs are
    // complete. Abnormal/incomplete capture still requires group cleanup.
    // A normal completed trusted test need not receive a group signal.
    let complete = root_exit.is_some() && out_done && err_done && issues.is_empty();
    drop(stdout);
    drop(stderr);
    let (status, cleanup_issues) = owner.cleanup(complete);
    issues.extend(cleanup_issues);
    Ok(Capture { status, stdout: out, stderr: err, issues })
}

#[cfg(test)]
mod tests {
    use super::*;

    // The fixture invokes only this same test binary with a private mode.
    // Short sleeps and 2 KiB output intentionally bound the test itself.
    #[test]
    fn owned_test_child_fixture() {
        match std::env::var("WANG_TEST_CAPTURE_FIXTURE").ok().as_deref() {
            Some("sleep") => std::thread::sleep(Duration::from_millis(400)),
            Some("output") => print!("{}", "x".repeat(2048)),
            Some("descendant") => {
                let mut child = fixture("sleep");
                child.stdout(Stdio::inherit()).stderr(Stdio::inherit());
                let _ = child.spawn().unwrap();
            }
            Some("ok") => println!("fixture-ok"),
            _ => {}
        }
    }

    fn fixture(mode: &str) -> Command {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.args(["--exact", "unix_test_capture::tests::owned_test_child_fixture", "--nocapture"])
            .env("WANG_TEST_CAPTURE_FIXTURE", mode);
        command
    }

    #[test]
    fn owned_capture_bounds_timeout_output_and_descendant_pipe() {
        let normal = capture(fixture("ok"), Duration::from_secs(2), 1024).unwrap();
        assert!(normal.issues.is_empty(), "{:?}", normal.issues);
        assert!(normal.status.unwrap().success());
        assert!(String::from_utf8_lossy(&normal.stdout).contains("fixture-ok"));
        let sleepy = capture(fixture("sleep"), Duration::from_millis(30), 1024).unwrap();
        assert!(sleepy.issues.iter().any(|x| x.contains("timed out")), "{:?}", sleepy.issues);
        let noisy = capture(fixture("output"), Duration::from_secs(2), 512).unwrap();
        assert!(noisy.stdout.len() <= 512);
        assert!(noisy.issues.iter().any(|x| x.contains("output limit")), "{:?}", noisy.issues);
        let descendant = capture(fixture("descendant"), Duration::from_secs(2), 1024).unwrap();
        assert!(descendant.issues.iter().any(|x| x.contains("output streams closed")), "{:?}", descendant.issues);
    }
}
