use super::escaped_temporaries::EscapedTemporaries;
use super::escaped_temporary::EscapedTemporary;
use super::loan_problems::{LoanProblem, LoanProblems};

#[derive(Default)]
pub struct LoanReport {
    problems: LoanProblems,
    escaped_temporaries: EscapedTemporaries,
}

impl LoanReport {
    pub fn add_problems(&mut self, problems: Vec<LoanProblem>) {
        self.problems.extend(problems);
    }

    pub fn add_escaped_temporaries(&mut self, escaped: Vec<EscapedTemporary>) {
        self.escaped_temporaries.extend(escaped);
    }

    pub fn into_parts(self) -> (LoanProblems, EscapedTemporaries) {
        (self.problems, self.escaped_temporaries)
    }

    pub fn one_problem_per_place(self) -> Self {
        Self {
            problems: self.problems.one_per_place(),
            ..self
        }
    }
}
