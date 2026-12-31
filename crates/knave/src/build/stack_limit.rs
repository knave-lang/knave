use std::process::Command;

pub struct StackLimit;

#[cfg(unix)]
impl StackLimit {
    pub fn raise_to_hard_limit(command: &mut Command) -> &mut Command {
        use std::os::unix::process::CommandExt;
        unsafe {
            command.pre_exec(|| {
                Self::raise_own_to_hard_limit();
                Ok(())
            })
        }
    }

    fn raise_own_to_hard_limit() {
        unsafe {
            let mut limit: libc::rlimit = std::mem::zeroed();
            if libc::getrlimit(libc::RLIMIT_STACK, &mut limit) == 0 {
                limit.rlim_cur = limit.rlim_max;
                libc::setrlimit(libc::RLIMIT_STACK, &limit);
            }
        }
    }
}

#[cfg(not(unix))]
impl StackLimit {
    pub fn raise_to_hard_limit(command: &mut Command) -> &mut Command {
        command
    }
}
