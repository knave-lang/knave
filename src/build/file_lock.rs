use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;
use std::thread;
use std::time::Duration;

pub struct FileLock {
    _file: File,
}

impl FileLock {
    const PAUSE_WHILE_CHECKED: Duration = Duration::from_millis(1);

    pub fn acquire(path: &Path, waiting: impl FnOnce()) -> io::Result<Self> {
        let file = Self::open(path)?;
        while !Self::try_lock(&file)? {
            if Self::is_locked_by_an_owner(&file) {
                waiting();
                Self::lock(&file)?;
                break;
            }
            thread::sleep(Self::PAUSE_WHILE_CHECKED);
        }
        Ok(Self { _file: file })
    }

    pub fn is_held(path: &Path) -> bool {
        File::open(path).is_ok_and(|file| Self::is_locked_by_an_owner(&file))
    }

    fn is_locked_by_an_owner(file: &File) -> bool {
        matches!(Self::try_share(file), Ok(false))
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
    pub fn try_acquire(path: &Path) -> io::Result<Option<Self>> {
        let file = Self::open(path)?;
        let locked = Self::try_lock(&file)?;
        Ok(locked.then_some(Self { _file: file }))
    }

    fn try_lock(file: &File) -> io::Result<bool> {
        Self::try_flock(file, libc::LOCK_EX)
    }

    fn try_share(file: &File) -> io::Result<bool> {
        Self::try_flock(file, libc::LOCK_SH)
    }

    fn try_flock(file: &File, operation: libc::c_int) -> io::Result<bool> {
        use std::os::fd::AsRawFd;
        if unsafe { libc::flock(file.as_raw_fd(), operation | libc::LOCK_NB) } == 0 {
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
    pub fn try_acquire(_path: &Path) -> io::Result<Option<Self>> {
        Ok(None)
    }

    fn try_lock(_file: &File) -> io::Result<bool> {
        Ok(true)
    }

    fn try_share(_file: &File) -> io::Result<bool> {
        Ok(true)
    }

    fn lock(_file: &File) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::env;
    use std::fs;
    use std::path::PathBuf;
    use std::process;
    use std::sync::mpsc::{self, Receiver};
    use std::thread;
    use std::time::Duration;

    use super::FileLock;

    struct LockFixture {
        path: PathBuf,
    }

    impl LockFixture {
        const TIME_TO_REACH_THE_LOCK: Duration = Duration::from_millis(100);
        const TIME_TO_GIVE_UP: Duration = Duration::from_secs(20);
        const WAITS: &str = "waits";
        const LOCKED: &str = "locked";

        fn new(test_name: &str) -> Self {
            let path = env::temp_dir().join(format!("file-lock-{}-{test_name}", process::id()));
            Self { path }
        }

        fn acquire_in_a_thread(&self) -> Receiver<&'static str> {
            let (sender, events) = mpsc::channel();
            let path = self.path.clone();
            thread::spawn(move || {
                let lock = FileLock::acquire(&path, || sender.send(Self::WAITS).unwrap_or(()));
                sender.send(Self::LOCKED).map(|()| lock).ok()
            });
            events
        }
    }

    impl Drop for LockFixture {
        fn drop(&mut self) {
            fs::remove_file(&self.path).ok();
        }
    }

    #[test]
    fn a_lock_that_only_a_check_holds_gives_no_note_about_waiting() {
        let fixture = LockFixture::new("checked");
        let check = FileLock::open(&fixture.path).expect("the lock file opens");
        assert!(FileLock::try_share(&check).expect("the file locks"));
        let events = fixture.acquire_in_a_thread();
        let early = events.recv_timeout(LockFixture::TIME_TO_REACH_THE_LOCK);
        assert!(early.is_err(), "{early:?}");
        drop(check);
        let event = events.recv_timeout(LockFixture::TIME_TO_GIVE_UP);
        assert_eq!(event, Ok(LockFixture::LOCKED));
    }

    #[test]
    fn a_lock_that_another_owner_holds_gives_a_note_about_waiting() {
        let fixture = LockFixture::new("owned");
        let owner = FileLock::try_acquire(&fixture.path).expect("the lock file opens");
        assert!(owner.is_some());
        assert!(FileLock::is_held(&fixture.path));
        let events = fixture.acquire_in_a_thread();
        let event = events.recv_timeout(LockFixture::TIME_TO_GIVE_UP);
        assert_eq!(event, Ok(LockFixture::WAITS));
        drop(owner);
        let event = events.recv_timeout(LockFixture::TIME_TO_GIVE_UP);
        assert_eq!(event, Ok(LockFixture::LOCKED));
    }
}
