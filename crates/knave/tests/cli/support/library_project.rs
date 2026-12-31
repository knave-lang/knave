use std::fs;
use std::path::{Path, PathBuf};

use knave::language::Language;

use crate::support::sandbox::Sandbox;
use crate::support::shelf_library::SHELF_PROJECT;

pub struct LibraryProject;

impl LibraryProject {
    const SOURCE: &str = "lib.rs";
    pub const START_UP_CALL: &str = "restore_default_sigpipe();";

    pub fn of(test_name: &str, library: &str) -> Sandbox {
        Sandbox::admitted(test_name)
            .with_file(&Language::project_file_name(), SHELF_PROJECT)
            .with_file("src/lib.knv", library)
    }

    fn build_directory(root: &Path, project: &str) -> PathBuf {
        root.join("target").join(Language::NAME).join(project)
    }

    fn file_stem(project: &str) -> String {
        format!("lib{}", project.replace('-', "_"))
    }

    fn crate_directory(root: &Path, project: &str) -> PathBuf {
        Self::build_directory(root, project).join(Self::file_stem(project))
    }

    pub fn built_library(root: &Path, project: &str) -> PathBuf {
        Self::build_directory(root, project).join(format!("{}.rlib", Self::file_stem(project)))
    }

    pub fn assert_holds_only_the_panic_message(sandbox: &Sandbox) {
        sandbox.compiler(&["build"]).assert_exit_code(0);
        assert!(Self::built_library(&sandbox.directory, "shelf").is_file());
        let emitted = Self::emitted_library(&sandbox.directory, "shelf");
        assert_eq!(emitted.matches("fn panic_message(").count(), 1, "{emitted}");
        assert!(!emitted.contains("panic_hook"), "{emitted}");
        assert!(!emitted.contains("PanicReport"), "{emitted}");
    }

    pub fn emitted_library(root: &Path, project: &str) -> String {
        fs::read_to_string(Self::crate_directory(root, project).join(Self::SOURCE))
            .expect("the library build writes its Rust")
    }
}
