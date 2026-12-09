use super::located_project::LocatedProject;
use super::program_file::ProgramFile;

#[derive(Clone, Copy)]
pub enum TreeKind {
    NamedTests,
    DefaultProjectTests,
    Tasks,
}

impl TreeKind {
    const TESTS_ENTRY: &'static str = "<tests>";
    pub const TASKS_ENTRY: &'static str = "<tasks>";

    pub fn stays_inside(self) -> bool {
        matches!(self, Self::Tasks)
    }

    pub fn allows_absent_folder(self) -> bool {
        matches!(self, Self::DefaultProjectTests | Self::Tasks)
    }

    pub fn entry_name(self) -> &'static str {
        match self {
            Self::NamedTests | Self::DefaultProjectTests => Self::TESTS_ENTRY,
            Self::Tasks => Self::TASKS_ENTRY,
        }
    }

    pub fn shares_source_paths(self) -> bool {
        matches!(self, Self::NamedTests | Self::DefaultProjectTests)
    }

    pub fn program_file(self, project: &LocatedProject, file: ProgramFile) -> ProgramFile {
        match self {
            Self::NamedTests | Self::DefaultProjectTests => {
                project.placement().trees().test_file(file)
            }
            Self::Tasks => project.placement().trees().task_file(file),
        }
    }
}
