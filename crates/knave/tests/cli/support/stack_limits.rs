use std::io;
use std::os::unix::process::CommandExt;
use std::process::Command;

#[derive(Clone, Copy)]
pub struct StackLimits {
    soft: libc::rlim_t,
    hard: libc::rlim_t,
}

impl StackLimits {
    pub const MEBIBYTE: libc::rlim_t = 1024 * 1024;
    #[cfg(target_os = "linux")]
    pub const GIBIBYTE: libc::rlim_t = 1024 * Self::MEBIBYTE;
    const DEFAULT_SOFT: libc::rlim_t = 8 * Self::MEBIBYTE;
    #[cfg(target_os = "linux")]
    pub const SHORT: Self = Self::fixed_at(Self::MEBIBYTE);
    #[cfg(target_os = "linux")]
    pub const DEFAULT_WITHOUT_ROOM: Self = Self::fixed_at(Self::DEFAULT_SOFT);
    #[cfg(target_os = "linux")]
    pub const LARGE: Self = Self::fixed_at(Self::GIBIBYTE);

    #[cfg(target_os = "linux")]
    const fn fixed_at(bytes: libc::rlim_t) -> Self {
        Self {
            soft: bytes,
            hard: bytes,
        }
    }

    pub const fn default_below(hard: libc::rlim_t) -> Self {
        Self {
            soft: Self::DEFAULT_SOFT,
            hard,
        }
    }

    pub fn imposed_on(self, command: &mut Command) -> &mut Command {
        unsafe { command.pre_exec(move || self.impose()) }
    }

    fn impose(self) -> io::Result<()> {
        let limit = libc::rlimit {
            rlim_cur: self.soft,
            rlim_max: self.hard,
        };
        match unsafe { libc::setrlimit(libc::RLIMIT_STACK, &limit) } {
            0 => Ok(()),
            _ => Err(io::Error::last_os_error()),
        }
    }
}
