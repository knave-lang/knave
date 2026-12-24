use std::fs;
use std::mem;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::{OnceLock, RwLock};

use knave::language::Language;

pub struct RunFolder {
    path: PathBuf,
    builds: RwLock<()>,
}

impl RunFolder {
    const ENDED: &str = "ended";

    pub fn of_process() -> &'static Self {
        static OF_PROCESS: OnceLock<RunFolder> = OnceLock::new();
        OF_PROCESS.get_or_init(Self::removed_at_exit)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn kept_during<T>(&self, build: impl FnOnce() -> T) -> T {
        let _running = self
            .builds
            .read()
            .expect("no thread panics while ending the builds");
        build()
    }

    fn removed_at_exit() -> Self {
        let name = format!("{}-stages-{}", Language::NAME, process::id());
        let folder = Self {
            path: std::env::temp_dir().join(name),
            builds: RwLock::new(()),
        };
        folder.remove();
        fs::create_dir_all(&folder.path).expect("the temporary directory is writable");
        let refusal = unsafe { libc::atexit(Self::remove_of_process) };
        assert_eq!(refusal, 0, "the process registers its exit handler");
        folder
    }

    extern "C" fn remove_of_process() {
        let folder = Self::of_process();
        folder.await_running_builds_and_block_later_ones();
        folder.remove();
    }

    fn await_running_builds_and_block_later_ones(&self) {
        mem::forget(self.builds.write());
    }

    fn remove(&self) {
        let out_of_reach_of_unfinished_writers = self.path.with_extension(Self::ENDED);
        let _ = fs::remove_dir_all(&out_of_reach_of_unfinished_writers);
        let _ = fs::rename(&self.path, &out_of_reach_of_unfinished_writers);
        let _ = fs::remove_dir_all(&out_of_reach_of_unfinished_writers);
    }
}
