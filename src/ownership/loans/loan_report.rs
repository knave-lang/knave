use super::escaped_temporaries::EscapedTemporaries;
use super::loan_problems::LoanProblems;

#[derive(Default)]
pub struct LoanReport {
    pub problems: LoanProblems,
    pub escaped_temporaries: EscapedTemporaries,
}

impl LoanReport {
    pub fn one_problem_per_place(self) -> Self {
        Self {
            problems: self.problems.one_per_place(),
            ..self
        }
    }
}
