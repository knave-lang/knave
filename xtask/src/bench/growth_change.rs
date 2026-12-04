use super::change::Change;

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

    pub fn program(&self) -> &'a str {
        self.program
    }

    pub fn subject(&self) -> &'a str {
        self.subject
    }

    pub fn exceeds(&self, tolerance_percent: u64) -> bool {
        self.change.rises_more_than_percent(tolerance_percent)
    }

    pub fn describe(&self) -> String {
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
