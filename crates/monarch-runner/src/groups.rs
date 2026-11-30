//! The process groups of the processes Monarch starts for tests (TOR-MON-042,
//! 279): each starts in a group of its own, so ending a test ends the
//! processes it started too, and a signal that ends Monarch ends them all.
//!
//! In a group of its own a test is no longer in the terminal's foreground
//! group, so a Ctrl-C would reach Monarch alone; Monarch's handler for SIGINT,
//! SIGTERM, and SIGHUP ends every group still registered, then ends Monarch
//! by the same signal.
//!
//! A group exists before it is registered, between starting its leader and
//! recording it. A signal in that interval must not end Monarch with the
//! group unaccounted for, so starting a process is counted while
//! it is in progress: the handler, seeing one, kills what is registered and
//! leaves ending Monarch to the last start in progress, which kills every
//! group, its own now registered, and ends Monarch by the signal. No process
//! is started once a signal has arrived.

use std::process::{Child, Command};

#[cfg(unix)]
mod imp {
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command};
    use std::sync::Once;
    use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};

    /// One slot for each test that can run at once (`--jobs` is at most
    /// 1024), and the runner that lists a target's tests.
    const SLOTS: usize = 1025;
    static GROUPS: [AtomicI32; SLOTS] = [const { AtomicI32::new(0) }; SLOTS];
    static HANDLERS: Once = Once::new();
    /// Starts in progress: from before the leader is started until its group
    /// is registered.
    static STARTING: AtomicUsize = AtomicUsize::new(0);
    /// The signal that is to end Monarch, once one has arrived.
    static ENDING: AtomicI32 = AtomicI32::new(0);

    /// Starts `command` as the leader of a new group and registers the group,
    /// or returns an error with no process left running.
    pub fn spawn(command: &mut Command) -> std::io::Result<(Child, i32, usize)> {
        HANDLERS.call_once(install);
        STARTING.fetch_add(1, Ordering::SeqCst);
        let started = if ENDING.load(Ordering::SeqCst) != 0 {
            Err(std::io::Error::other(
                "Monarch is ending; no test is started",
            ))
        } else {
            command.process_group(0).spawn().and_then(|mut child| {
                let pid = i32::try_from(child.id()).unwrap_or(0);
                match (pid > 0).then(|| register(pid)).flatten() {
                    Some(slot) => Ok((child, pid, slot)),
                    None => {
                        // not accounted for, so not left running
                        if pid > 0 {
                            kill(pid);
                        }
                        let _ = child.kill();
                        let _ = child.wait();
                        Err(std::io::Error::other(
                            "no slot to register the test's process group",
                        ))
                    }
                }
            })
        };
        let last = STARTING.fetch_sub(1, Ordering::SeqCst) == 1;
        let signal = ENDING.load(Ordering::SeqCst);
        if signal != 0 && last {
            end(signal);
        }
        started
    }

    fn register(pid: i32) -> Option<usize> {
        (0..SLOTS).find(|&i| {
            GROUPS[i]
                .compare_exchange(0, pid, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
        })
    }

    pub fn unregister(slot: usize) {
        GROUPS[slot].store(0, Ordering::SeqCst);
    }

    pub fn kill(pid: i32) {
        // SAFETY: kill has no memory effects; a group already gone is ESRCH.
        unsafe { libc::kill(-pid, libc::SIGKILL) };
    }

    fn kill_registered() {
        for group in &GROUPS {
            let pid = group.load(Ordering::SeqCst);
            if pid > 0 {
                kill(pid);
            }
        }
    }

    /// Kills every registered group and ends Monarch by `signal`.
    fn end(signal: libc::c_int) -> ! {
        kill_registered();
        // SAFETY: signal, pthread_sigmask, raise and _exit are
        // async-signal-safe. In the handler the signal is blocked until the
        // handler returns, so raise alone would leave it pending.
        // Unblocked in this thread, with the default action
        // restored, it ends Monarch at once as it would have.
        unsafe {
            libc::signal(signal, libc::SIG_DFL);
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            libc::sigaddset(&mut set, signal);
            libc::pthread_sigmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
            libc::raise(signal);
            // the default action of SIGINT, SIGTERM and SIGHUP ends the
            // process; were it to return, end it as that signal would
            libc::_exit(128 + signal)
        }
    }

    extern "C" fn on_signal(signal: libc::c_int) {
        // Recorded first, so a start that ends after this sees it.
        ENDING.store(signal, Ordering::SeqCst);
        if STARTING.load(Ordering::SeqCst) == 0 {
            end(signal);
        }
        // A start is in progress: its group may not be registered yet. Kill
        // what is; the last start in progress kills the rest and ends Monarch.
        kill_registered();
    }

    fn install() {
        for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
            // SAFETY: a zeroed sigaction with a handler and an empty mask is
            // valid; on_signal only uses atomics and signal-safe functions.
            unsafe {
                let mut action: libc::sigaction = std::mem::zeroed();
                action.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as usize;
                libc::sigemptyset(&mut action.sa_mask);
                // a signal Monarch's caller ignores stays ignored
                let mut old: libc::sigaction = std::mem::zeroed();
                if libc::sigaction(signal, std::ptr::null(), &mut old) == 0
                    && old.sa_sigaction != libc::SIG_IGN
                {
                    libc::sigaction(signal, &action, std::ptr::null_mut());
                }
            }
        }
    }
}

#[cfg(not(unix))]
mod imp {
    use std::process::{Child, Command};

    pub fn spawn(command: &mut Command) -> std::io::Result<(Child, i32, usize)> {
        command.spawn().map(|c| (c, 0, usize::MAX))
    }
    pub fn unregister(_: usize) {}
    pub fn kill(_: i32) {}
}

/// A started process in a group of its own, registered until it is waited
/// for.
pub(crate) struct Group {
    pid: i32,
    slot: Option<usize>,
}

/// Starts `command` as the leader of a new process group, registered for
/// the signal handler before this returns.
pub(crate) fn spawn(command: &mut Command) -> std::io::Result<(Child, Group)> {
    let (child, pid, slot) = imp::spawn(command)?;
    Ok((
        child,
        Group {
            pid,
            slot: (slot != usize::MAX).then_some(slot),
        },
    ))
}

impl Group {
    /// Ends every process in the group (TOR-MON-042, 279). Called while the
    /// leader has not been waited for, so its identity is not reused.
    pub(crate) fn kill(&self) {
        if self.pid > 0 {
            imp::kill(self.pid);
        }
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        if let Some(slot) = self.slot.take() {
            imp::unregister(slot);
        }
    }
}
