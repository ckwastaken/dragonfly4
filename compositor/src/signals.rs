use std::os::fd::{BorrowedFd, FromRawFd, OwnedFd, RawFd};
use std::sync::atomic::{AtomicI32, Ordering};

/// Write end of the self-pipe written to by the POSIX signal handler.
static SIGNAL_PIPE_WR: AtomicI32 = AtomicI32::new(-1);

extern "C" fn handle_termination_signal(sig: libc::c_int) {
    let fd = SIGNAL_PIPE_WR.load(Ordering::Relaxed);
    if fd >= 0 {
        let byte = (sig & 0xff) as u8;
        // Async-signal-safe write to non-blocking pipe.
        let _ = unsafe { libc::write(fd, (&raw const byte).cast(), 1) };
    }
}

/// Installs non-blocking `SIGINT` and `SIGTERM` handlers backed by a self-pipe.
///
/// The returned `SignalPipe` holds the write end open until drop; register
/// `read_fd` with `wlr::Runtime::add_fd` so the Wayland event loop wakes cleanly
/// when the user presses Ctrl+C or sends SIGTERM (critical for clean VT restore
/// in DRM mode).
pub struct SignalPipe {
    write_fd: OwnedFd,
}

impl SignalPipe {
    pub fn install() -> Result<(Self, OwnedFd), String> {
        let mut fds = [0 as RawFd; 2];
        if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
            return Err("failed to create signal pipe".to_string());
        }

        for fd in fds {
            unsafe {
                let flags = libc::fcntl(fd, libc::F_GETFL);
                libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
                let fd_flags = libc::fcntl(fd, libc::F_GETFD);
                libc::fcntl(fd, libc::F_SETFD, fd_flags | libc::FD_CLOEXEC);
            }
        }

        let read_fd = unsafe { OwnedFd::from_raw_fd(fds[0]) };
        let write_fd = unsafe { OwnedFd::from_raw_fd(fds[1]) };

        SIGNAL_PIPE_WR.store(fds[1], Ordering::SeqCst);

        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = handle_termination_signal as *const () as usize;
            action.sa_flags = libc::SA_RESTART;
            libc::sigemptyset(&raw mut action.sa_mask);

            for sig in [libc::SIGINT, libc::SIGTERM] {
                if libc::sigaction(sig, &raw const action, std::ptr::null_mut()) != 0 {
                    SIGNAL_PIPE_WR.store(-1, Ordering::SeqCst);
                    return Err(format!("failed to register signal handler for {sig}"));
                }
            }
        }

        Ok((Self { write_fd }, read_fd))
    }

    /// Drain bytes from the read end of the self-pipe inside `FdHandler::fd_ready`.
    pub fn drain(fd: BorrowedFd<'_>) -> Option<i32> {
        use std::os::fd::AsRawFd;
        let mut buf = [0u8; 32];
        let mut last = None;
        loop {
            let n = unsafe { libc::read(fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
            if n > 0 {
                last = Some(buf[(n as usize) - 1] as i32);
            } else {
                break;
            }
        }
        last
    }
}

impl Drop for SignalPipe {
    fn drop(&mut self) {
        SIGNAL_PIPE_WR.store(-1, Ordering::SeqCst);
        let _ = &self.write_fd;
    }
}
