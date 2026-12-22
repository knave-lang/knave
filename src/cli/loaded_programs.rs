use super::exit_status::ExitStatus;
use super::project_program::ProjectProgram;
use super::project_roles::ProjectRoles;

#[derive(Default)]
pub struct LoadedPrograms {
    results: Vec<Result<ProjectProgram, ExitStatus>>,
    roles: Option<ProjectRoles>,
}

impl LoadedPrograms {
    pub fn add(&mut self, loaded: Result<ProjectProgram, ExitStatus>) {
        self.results.push(loaded);
    }

    pub fn require(&mut self, passed: Result<(), ExitStatus>) {
        self.results.extend(passed.err().map(Err));
    }

    pub fn within_project(&mut self, roles: ProjectRoles) {
        self.roles = Some(roles);
    }

    pub fn take_roles(&mut self) -> Option<ProjectRoles> {
        self.roles.take()
    }

    pub fn passing<Passed>(
        self,
        mut check: impl FnMut(ProjectProgram) -> Result<Passed, ExitStatus>,
    ) -> (Vec<Passed>, Option<ExitStatus>) {
        let mut first_failure = None;
        let mut passed = Vec::new();
        for result in self.results {
            match result.and_then(&mut check) {
                Ok(program) => passed.push(program),
                Err(status) => {
                    first_failure.get_or_insert(status);
                }
            }
        }
        (passed, first_failure)
    }
}
