use super::located_project::LocatedProject;
use super::program_file::ProgramFile;

#[derive(Clone, Copy)]
pub enum TreeKind {
    Tests,
    ProjectTests,
    Tasks,
}

impl TreeKind {
    const TESTS_ENTRY: &'static str = "<tests>";
    pub const TASKS_ENTRY: &'static str = "<tasks>";

    pub fn stays_inside(self) -> bool {
        matches!(self, Self::Tasks)
    }

    pub fn allows_absent_folder(self) -> bool {
        matches!(self, Self::ProjectTests | Self::Tasks)
    }

    pub fn entry_name(self) -> &'static str {
        match self {
            Self::Tests | Self::ProjectTests => Self::TESTS_ENTRY,
            Self::Tasks => Self::TASKS_ENTRY,
        }
    }

    pub fn shares_source_paths(self) -> bool {
        matches!(self, Self::Tests | Self::ProjectTests)
    }

    pub fn program_file(self, project: &LocatedProject, file: ProgramFile) -> ProgramFile {
        match self {
            Self::Tests | Self::ProjectTests => project.placement().trees().test_file(file),
            Self::Tasks => project.placement().trees().task_file(file),
        }
    }
}
