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
            if Self::is_locked_by_an_owner(&file)? {
                waiting();
                Self::lock(&file)?;
                break;
            }
            thread::sleep(Self::PAUSE_WHILE_CHECKED);
        }
        Ok(Self { _file: file })
    }

    pub fn is_held(path: &Path) -> bool {
        File::open(path)
            .and_then(|file| Self::is_locked_by_an_owner(&file))
            .unwrap_or(false)
    }

    fn is_locked_by_an_owner(file: &File) -> io::Result<bool> {
        let is_shared = Self::try_share(file)?;
        Self::unlock(file)?;
        Ok(!is_shared)
    }

    fn open(path: &Path) -> io::Result<File> {
        OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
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
        match Self::flock(file, operation | libc::LOCK_NB) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn lock(file: &File) -> io::Result<()> {
        Self::flock(file, libc::LOCK_EX)
    }

    fn unlock(file: &File) -> io::Result<()> {
        Self::flock(file, libc::LOCK_UN)
    }

    fn flock(file: &File, operation: libc::c_int) -> io::Result<()> {
        use std::os::fd::AsRawFd;
        if unsafe { libc::flock(file.as_raw_fd(), operation) } == 0 {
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

    fn unlock(_file: &File) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::env;
    use std::fs;
    use std::io;
    use std::iter;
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
        const TIME_FOR_ALL_TO_TAKE_TURNS: Duration = Duration::from_secs(5);
        const WAITERS: usize = 4;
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

        fn is_locked_in_time(events: &Receiver<&'static str>) -> bool {
            iter::from_fn(|| events.recv_timeout(Self::TIME_FOR_ALL_TO_TAKE_TURNS).ok())
                .any(|event| event == Self::LOCKED)
        }
    }

    impl Drop for LockFixture {
        fn drop(&mut self) {
            fs::remove_file(&self.path).ok();
        }
    }

    #[test]
    fn the_lock_file_is_open_for_the_reading_that_a_shared_lock_needs_on_a_network_mount() {
        let fixture = LockFixture::new("readable");
        let file = FileLock::open(&fixture.path).expect("the lock file opens");
        let contents = io::read_to_string(&file).expect("the lock file is readable");
        assert_eq!(contents, "");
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
    fn each_of_several_waiters_gets_the_lock_soon_after_a_check_ends() {
        let fixture = LockFixture::new("crowded");
        let check = FileLock::open(&fixture.path).expect("the lock file opens");
        assert!(FileLock::try_share(&check).expect("the file locks"));
        let waiters = [(); LockFixture::WAITERS].map(|()| fixture.acquire_in_a_thread());
        thread::sleep(LockFixture::TIME_TO_REACH_THE_LOCK);
        assert!(waiters.iter().all(|events| events.try_recv().is_err()));
        drop(check);
        assert!(waiters.iter().all(LockFixture::is_locked_in_time));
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
