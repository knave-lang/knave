use std::fs;
use std::time::{Duration, Instant};

use super::run_folder::RunFolder;
use super::scratch_folder::ScratchFolder;

pub struct RebuiltFolder {
    folder: ScratchFolder,
}

impl RebuiltFolder {
    const FILES_THAT_SLOW_A_DELETION: usize = 10_000;

    pub fn slow_to_delete() -> Self {
        let folder = ScratchFolder::named("rebuilt");
        for file in 0..Self::FILES_THAT_SLOW_A_DELETION {
            fs::write(folder.path().join(file.to_string()), "").expect("the folder is writable");
        }
        Self { folder }
    }

    pub fn rebuild_for(&self, time: Duration) {
        let first_build = Instant::now();
        while first_build.elapsed() < time {
            let _ = RunFolder::of_process().kept_during(|| fs::create_dir_all(self.folder.path()));
        }
    }
}
