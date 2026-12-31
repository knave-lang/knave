use crate::expand::Expander;
use crate::expand::problem_mark::ProblemMark;
use crate::expand::problem_report::ReportMark;

pub(in crate::expand) struct ProblemsBeforeTrial {
    problems: ReportMark,
    recovered: ProblemMark,
    declared_definitions: usize,
}

impl ProblemsBeforeTrial {
    pub(in crate::expand) fn of(expander: &Expander<'_>) -> Self {
        Self {
            problems: expander.problems.mark(),
            recovered: expander.recovered.mark(),
            declared_definitions: expander.failed.declared.len(),
        }
    }

    pub(in crate::expand) fn restore(self, expander: &mut Expander<'_>) {
        expander.problems.roll_back(self.problems);
        expander.recovered.roll_back(self.recovered);
        expander.failed.declared.truncate(self.declared_definitions);
    }
}
