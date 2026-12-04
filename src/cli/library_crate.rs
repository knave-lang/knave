use std::path::{Path, PathBuf};

use super::build_options::BuildOptions;
use super::build_routes::BuildRoutes;
use super::built_crate::BuiltCrate;
use super::crate_name::CrateName;
use super::exit_status::ExitStatus;
use super::located_project::LocatedProject;
use super::program_file::ProgramFile;
use super::rustc_route::RustcRoute;
use super::terminal::Terminal;
use crate::ownership::EnforcedOwnership;

pub struct LibraryCrate<'l> {
    project: &'l LocatedProject,
    root: ProgramFile,
    options: &'l BuildOptions,
}

impl<'l> LibraryCrate<'l> {
    const FILE_PREFIX: &'static str = "lib";
    const FILE_EXTENSION: &'static str = "rlib";

    pub fn new(project: &'l LocatedProject, root: ProgramFile, options: &'l BuildOptions) -> Self {
        Self {
            project,
            root,
            options,
        }
    }

    pub fn build(&self, terminal: &mut Terminal) -> Result<(), ExitStatus> {
        let program = terminal.check_file::<EnforcedOwnership>(&self.root)?;
        let emitted = terminal.emission()?.emit_library(&program)?;
        let crate_name = CrateName::of(Path::new(self.project.name()));
        let directory = self.directory(&crate_name);
        let output = self.output(&crate_name);
        let route = BuildRoutes::default().preferring_cargo(
            self.project.crates().cargo_target(
                BuiltCrate::Library,
                directory.clone(),
                output.clone(),
            ),
            RustcRoute::library(directory, &crate_name, &output),
        );
        terminal
            .crate_build()
            .compile(&emitted, route.as_ref(), self.options.profile)
    }

    fn output(&self, crate_name: &CrateName) -> PathBuf {
        let file_name = format!("{}.{}", Self::file_stem(crate_name), Self::FILE_EXTENSION);
        self.options
            .output
            .clone()
            .unwrap_or_else(|| self.project.crates().build_directory().join(file_name))
    }

    fn directory(&self, crate_name: &CrateName) -> PathBuf {
        self.project
            .crates()
            .build_directory()
            .join(Self::file_stem(crate_name))
    }

    fn file_stem(crate_name: &CrateName) -> String {
        format!("{}{}", Self::FILE_PREFIX, crate_name.as_str())
    }
}
