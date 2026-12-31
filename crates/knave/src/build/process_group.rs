use std::process::{Child, Command};

#[derive(Clone, Copy)]
pub struct ProcessGroup {
    #[cfg(unix)]
    leader: libc::pid_t,
}

impl ProcessGroup {
    #[cfg(unix)]
    pub fn lead_new(command: &mut Command) -> &mut Command {
        use std::os::unix::process::CommandExt;
        command.process_group(0)
    }

    #[cfg(not(unix))]
    pub fn lead_new(command: &mut Command) -> &mut Command {
        command
    }

    #[cfg(unix)]
    pub fn led_by(child: &Child) -> Self {
        Self {
            leader: libc::pid_t::try_from(child.id()).expect("a process id fits a `pid_t`"),
        }
    }

    #[cfg(not(unix))]
    pub fn led_by(_child: &Child) -> Self {
        Self {}
    }
}

#[cfg(unix)]
impl ProcessGroup {
    pub fn with_leader(leader: libc::pid_t) -> Self {
        Self { leader }
    }

    pub fn leader(self) -> libc::pid_t {
        self.leader
    }

    pub fn kill(self) {
        unsafe { libc::killpg(self.leader, libc::SIGKILL) };
    }
}
