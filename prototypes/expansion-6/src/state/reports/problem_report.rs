use crate::syntax::Diagnostic;

#[derive(Default)]
pub struct ProblemReport {
    problems: Vec<Diagnostic>,
}

impl ProblemReport {
    pub fn report(&mut self, problem: Diagnostic) {
        self.problems.push(problem);
    }

    pub fn take(&mut self) -> Vec<Diagnostic> {
        std::mem::take(&mut self.problems)
    }
}
