mod accepted_programs;
pub mod counter_gate;
mod growth_gate;
mod growth_subjects;
pub mod instruction_gate;

use super::growth_change::GrowthChange;
use super::growth_finding::GrowthFinding;
use super::growth_tolerance::GrowthTolerance;
use super::missing_subject::MissingSubject;
use crate::failure::TaskFailure;

pub struct GrowthPolicy {
    every_subject: &'static str,
    risen_subjects: &'static str,
    accepted_findings: &'static str,
    tolerance: GrowthTolerance,
    trailer: &'static str,
    option: &'static str,
    missing_rule: MissingRule,
}

enum MissingRule {
    Fails,
    AcceptedByTrailer,
}

impl GrowthPolicy {
    pub const COUNTERS: Self = Self {
        every_subject: "gated counter",
        risen_subjects: "these counters",
        accepted_findings: "its rises",
        tolerance: GrowthTolerance::of_subject(1),
        trailer: "Counters-Accepted:",
        option: "counters-accepted",
        missing_rule: MissingRule::Fails,
    };

    pub const INSTRUCTIONS: Self = Self {
        every_subject: "stage of any program",
        risen_subjects: "these stages' instruction counts",
        accepted_findings: "its rises, its missing stages and the whole program when unmeasured",
        tolerance: GrowthTolerance::of_subject_with_smallest_share(1, 1),
        trailer: "Instructions-Accepted:",
        option: "instructions-accepted",
        missing_rule: MissingRule::AcceptedByTrailer,
    };

    pub fn tolerance(&self) -> &GrowthTolerance {
        &self.tolerance
    }

    pub fn trailer(&self) -> &'static str {
        self.trailer
    }

    pub const fn option(&self) -> &'static str {
        self.option
    }

    pub fn option_help(&self) -> String {
        format!(
            "A program that the pull request's `{}` trailers name, so that the check accepts {}",
            self.trailer, self.accepted_findings
        )
    }

    pub fn command_about(&self) -> String {
        let rise = format!(
            "Fail when a {} rose more than {}",
            self.every_subject, self.tolerance
        );
        let acceptance = format!(
            "unless `--{}` names its program, as `{}` trailers do",
            self.option, self.trailer
        );
        match self.missing_rule {
            MissingRule::Fails => format!(
                "{rise}, {acceptance}, or when a program of the candidate lost a {}, which no \
                 option accepts",
                self.every_subject
            ),
            MissingRule::AcceptedByTrailer => {
                format!("{rise}, or is missing from the candidate, {acceptance}")
            }
        }
    }

    fn trailer_accepts_missing(&self) -> bool {
        matches!(self.missing_rule, MissingRule::AcceptedByTrailer)
    }

    fn rises_among<'a>(&self, changes: Vec<GrowthChange<'a>>) -> Vec<GrowthChange<'a>> {
        changes
            .into_iter()
            .filter(|change| change.exceeds(&self.tolerance))
            .collect()
    }

    fn verdict(
        &self,
        unaccepted_missing: &[&MissingSubject],
        unaccepted_rises: &[&GrowthChange],
    ) -> Result<String, TaskFailure> {
        if !unaccepted_missing.is_empty() {
            return Err(self.missing_failure(unaccepted_missing));
        }
        match unaccepted_rises.is_empty() {
            true => Ok(self.pass_line()),
            false => Err(self.rise_failure(unaccepted_rises)),
        }
    }

    fn missing_failure(&self, unaccepted: &[&MissingSubject]) -> TaskFailure {
        let lines: Vec<String> = unaccepted
            .iter()
            .map(|missing| self.missing_line(missing))
            .collect();
        TaskFailure::new(lines.join("\n"))
    }

    fn missing_line(&self, missing: &MissingSubject) -> String {
        match self.missing_rule {
            MissingRule::Fails => missing.to_string(),
            MissingRule::AcceptedByTrailer => format!(
                "{missing}, and no `{}` trailer names the program",
                self.trailer
            ),
        }
    }

    fn pass_line(&self) -> String {
        format!(
            "No {} rose more than {} outside the programs that `{}` trailers name.\n",
            self.every_subject, self.tolerance, self.trailer
        )
    }

    fn rise_failure(&self, unaccepted: &[&GrowthChange]) -> TaskFailure {
        let list: String = unaccepted
            .iter()
            .map(|rise| format!("\n- {}", rise.describe()))
            .collect();
        TaskFailure::new(format!(
            "{} rose more than {}, and no `{}` trailer names their program:{list}",
            self.risen_subjects, self.tolerance, self.trailer
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_option_and_the_trailer_that_accept_a_rise() {
        assert_eq!(
            GrowthPolicy::COUNTERS.command_about(),
            "Fail when a gated counter rose more than 1%, unless `--counters-accepted` names its \
             program, as `Counters-Accepted:` trailers do, or when a program of the candidate lost \
             a gated counter, which no option accepts"
        );
    }

    #[test]
    fn states_both_bounds_of_the_instruction_tolerance() {
        assert_eq!(
            GrowthPolicy::INSTRUCTIONS.command_about(),
            "Fail when a stage of any program rose more than 1% and by more than 0.01% of the \
             program's instructions, or is missing from the candidate, unless \
             `--instructions-accepted` names its program, as `Instructions-Accepted:` trailers do"
        );
    }
}
