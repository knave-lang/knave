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

    pub fn fail(&mut self, status: ExitStatus) {
        self.add(Err(status));
    }

    pub fn within_project(&mut self, roles: ProjectRoles) {
        self.roles = Some(roles);
    }

    pub fn take_roles(&mut self) -> Option<ProjectRoles> {
        self.roles.take()
    }

    pub fn into_results(self) -> Vec<Result<ProjectProgram, ExitStatus>> {
        self.results
    }
}
