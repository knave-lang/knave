use super::exit_status::ExitStatus;
use super::project_program::{ProgramRefusal, ProjectProgram};
use super::project_roles::ProjectRoles;
use super::walked_files::WalkedFiles;

#[derive(Default)]
pub struct LoadedPrograms {
    results: Vec<Result<ProjectProgram, ProgramRefusal>>,
    roles: Option<ProjectRoles>,
    walked: Option<WalkedFiles>,
}

impl LoadedPrograms {
    pub fn add(&mut self, loaded: Result<ProjectProgram, ProgramRefusal>) {
        self.results.push(loaded);
    }

    pub fn require(&mut self, passed: Result<(), ExitStatus>) {
        self.results
            .extend(passed.err().map(|status| Err(status.into())));
    }

    pub fn keep_roles(&mut self, roles: ProjectRoles) {
        self.roles = Some(roles);
    }

    pub fn take_roles(&mut self) -> Option<ProjectRoles> {
        self.roles.take()
    }

    pub fn keep_walked_files(&mut self, walked: WalkedFiles) {
        self.walked = Some(walked);
    }

    pub fn take_walked_files(&mut self) -> Option<WalkedFiles> {
        self.walked.take()
    }

    pub fn passing<Passed>(
        self,
        mut check: impl FnMut(Result<ProjectProgram, ProgramRefusal>) -> Result<Passed, ExitStatus>,
    ) -> (Vec<Passed>, Option<ExitStatus>) {
        let mut first_failure = None;
        let mut passed = Vec::new();
        for result in self.results {
            match check(result) {
                Ok(program) => passed.push(program),
                Err(status) => {
                    first_failure.get_or_insert(status);
                }
            }
        }
        (passed, first_failure)
    }
}
