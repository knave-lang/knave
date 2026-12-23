use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;

pub struct FileLock {
    _file: File,
}

impl FileLock {
    pub fn acquire(path: &Path, waiting: impl FnOnce()) -> io::Result<Self> {
        let file = Self::open(path)?;
        if !Self::try_lock(&file)? {
            waiting();
            Self::lock(&file)?;
        }
        Ok(Self { _file: file })
    }

    pub fn try_acquire(path: &Path) -> io::Result<Option<Self>> {
        let file = Self::open(path)?;
        let locked = Self::try_lock(&file)?;
        Ok(locked.then_some(Self { _file: file }))
    }

    pub fn is_held(path: &Path) -> bool {
        File::open(path).is_ok_and(|file| matches!(Self::try_lock(&file), Ok(false)))
    }

    fn open(path: &Path) -> io::Result<File> {
        OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)
    }
}

#[cfg(unix)]
impl FileLock {
    fn try_lock(file: &File) -> io::Result<bool> {
        use std::os::fd::AsRawFd;
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            return Ok(true);
        }
        let error = io::Error::last_os_error();
        match error.kind() {
            io::ErrorKind::WouldBlock => Ok(false),
            _ => Err(error),
        }
    }

    fn lock(file: &File) -> io::Result<()> {
        use std::os::fd::AsRawFd;
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } == 0 {
            return Ok(());
        }
        Err(io::Error::last_os_error())
    }
}

#[cfg(not(unix))]
impl FileLock {
    fn try_lock(_file: &File) -> io::Result<bool> {
        Ok(true)
    }

    fn lock(_file: &File) -> io::Result<()> {
        Ok(())
    }
}
