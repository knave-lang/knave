use std::fmt::Display;

use crate::failure::TaskFailure;

pub trait KnownProblem: Display {
    type Problem: Display;

    fn covers(&self, problem: &Self::Problem) -> bool;
}

pub struct VerdictWording {
    pub new_problems: String,
    pub stale_entries: String,
    pub pass_line: String,
}

pub struct KnownProblemsVerdict<'a, Known: KnownProblem> {
    problems: Vec<&'a Known::Problem>,
    known: &'a [Known],
    wording: VerdictWording,
}

impl<'a, Known: KnownProblem> KnownProblemsVerdict<'a, Known> {
    pub fn new(
        problems: Vec<&'a Known::Problem>,
        known: &'a [Known],
        wording: VerdictWording,
    ) -> Self {
        Self {
            problems,
            known,
            wording,
        }
    }

    pub fn check(self) -> Result<String, TaskFailure> {
        let failures: Vec<String> = [self.new_problems(), self.stale_entries()]
            .into_iter()
            .flatten()
            .collect();
        match failures.is_empty() {
            true => Ok(self.wording.pass_line),
            false => Err(TaskFailure::new(failures.join("\n\n"))),
        }
    }

    fn new_problems(&self) -> Option<String> {
        let unknown = self
            .problems
            .iter()
            .filter(|problem| !self.known.iter().any(|known| known.covers(problem)));
        Self::listed(&self.wording.new_problems, unknown)
    }

    fn stale_entries(&self) -> Option<String> {
        let stale = self
            .known
            .iter()
            .filter(|known| !self.problems.iter().any(|problem| known.covers(problem)));
        Self::listed(&self.wording.stale_entries, stale)
    }

    fn listed(heading: &str, items: impl Iterator<Item = impl Display>) -> Option<String> {
        let list: String = items.map(|item| format!("\n- {item}")).collect();
        (!list.is_empty()).then(|| format!("{heading}{list}"))
    }
}
