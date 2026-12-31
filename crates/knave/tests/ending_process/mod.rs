use std::process::Child;
use std::thread;
use std::time::{Duration, Instant};

pub struct EndingProcess {
    id: libc::pid_t,
    _child: Option<Child>,
}

impl EndingProcess {
    const PATIENCE: Duration = Duration::from_secs(5);
    const POLL: Duration = Duration::from_millis(20);

    pub fn spawned(child: Child) -> Self {
        Self {
            id: libc::pid_t::try_from(child.id()).expect("a process id fits a `pid_t`"),
            _child: Some(child),
        }
    }

    pub fn with_id(id: libc::pid_t) -> Self {
        Self { id, _child: None }
    }

    pub fn id(&self) -> libc::pid_t {
        self.id
    }

    pub fn ends_soon(&self) -> bool {
        let deadline = Instant::now() + Self::PATIENCE;
        while Instant::now() < deadline {
            if self.has_ended() {
                return true;
            }
            thread::sleep(Self::POLL);
        }
        false
    }

    fn has_ended(&self) -> bool {
        let reaped = unsafe { libc::waitpid(self.id, std::ptr::null_mut(), libc::WNOHANG) };
        reaped == self.id || unsafe { libc::kill(self.id, 0) } != 0
    }
}
