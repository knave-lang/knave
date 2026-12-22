use super::change::Change;
use super::growth_finding::GrowthFinding;
use super::growth_tolerance::GrowthTolerance;

pub struct GrowthChange<'a> {
    program: &'a str,
    subject: &'a str,
    change: Change,
}

impl<'a> GrowthChange<'a> {
    pub fn new(program: &'a str, subject: &'a str, change: Change) -> Self {
        Self {
            program,
            subject,
            change,
        }
    }

    pub fn location(&self) -> (&'a str, &'a str) {
        (self.program, self.subject)
    }

    pub fn exceeds(&self, tolerance: &GrowthTolerance, program_total: Option<u64>) -> bool {
        tolerance.is_exceeded_by(&self.change, program_total)
    }
}

impl GrowthFinding for GrowthChange<'_> {
    fn program(&self) -> &str {
        self.program
    }

    fn describe(&self) -> String {
        let [before, after] = self.change.counts();
        format!(
            "`{}` `{}`: {before} to {after} ({})",
            self.program,
            self.subject,
            self.change.percent()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_its_program_subject_counts_and_percentage() {
        let rise = GrowthChange::new("warehouse", "check", Change::new(1_000, 1_011));
        assert_eq!(
            rise.describe(),
            "`warehouse` `check`: 1,000 to 1,011 (+1.10%)"
        );
    }
}
