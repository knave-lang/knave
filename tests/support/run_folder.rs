use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::OnceLock;
use std::time::Duration;

use knave::language::Language;

use super::build_gate::BuildGate;

pub struct RunFolder {
    path: PathBuf,
    builds: BuildGate,
}

impl RunFolder {
    pub const LONGEST_WAIT_FOR_RUNNING_BUILDS: Duration = Duration::from_secs(10);
    const ENDED: &str = "ended";

    pub fn of_process() -> &'static Self {
        static OF_PROCESS: OnceLock<RunFolder> = OnceLock::new();
        OF_PROCESS.get_or_init(Self::removed_at_exit)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn kept_during<T>(&self, build: impl FnOnce() -> T) -> T {
        self.builds.admit(build)
    }

    fn removed_at_exit() -> Self {
        let name = format!("{}-stages-{}", Language::NAME, process::id());
        let folder = Self {
            path: std::env::temp_dir().join(name),
            builds: BuildGate::open(),
        };
        folder.remove();
        fs::create_dir_all(&folder.path).expect("the temporary directory is writable");
        let refusal = unsafe { libc::atexit(Self::remove_of_process) };
        assert_eq!(refusal, 0, "the process registers its exit handler");
        folder
    }

    extern "C" fn remove_of_process() {
        let folder = Self::of_process();
        folder
            .builds
            .block_later_builds_and_await_running_ones(Self::LONGEST_WAIT_FOR_RUNNING_BUILDS);
        folder.remove();
    }

    fn remove(&self) {
        let out_of_reach_of_unfinished_writers = self.path.with_extension(Self::ENDED);
        let _ = fs::remove_dir_all(&out_of_reach_of_unfinished_writers);
        let _ = fs::rename(&self.path, &out_of_reach_of_unfinished_writers);
        let _ = fs::remove_dir_all(&out_of_reach_of_unfinished_writers);
    }
}
