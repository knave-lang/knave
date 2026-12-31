use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use crate::cli::program_file::ProgramFile;
use crate::cli::temporary_directory::TemporaryDirectory;

pub struct LinkedFolder {
    directory: TemporaryDirectory,
}

impl LinkedFolder {
    const FOLDER: &'static str = "real";
    const LINK: &'static str = "link";

    pub fn new() -> Self {
        let directory = TemporaryDirectory::create().expect("a scratch directory is created");
        let linked = Self { directory };
        fs::create_dir(linked.folder()).expect("the scratch directory is writable");
        symlink(linked.folder(), linked.link()).expect("the scratch directory links a folder");
        linked
    }

    pub fn folder(&self) -> PathBuf {
        self.path().join(Self::FOLDER)
    }

    pub fn link(&self) -> PathBuf {
        self.path().join(Self::LINK)
    }

    pub fn canonical(&self) -> PathBuf {
        ProgramFile::canonical(&self.folder()).expect("the folder exists")
    }

    fn path(&self) -> &Path {
        self.directory.path()
    }
}
