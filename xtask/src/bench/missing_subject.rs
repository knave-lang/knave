use std::fmt;

use super::growth_finding::GrowthFinding;

pub struct MissingSubject<'a> {
    program: &'a str,
    subject: &'a str,
}

impl<'a> MissingSubject<'a> {
    pub fn new(program: &'a str, subject: &'a str) -> Self {
        Self { program, subject }
    }
}

impl GrowthFinding for MissingSubject<'_> {
    fn program(&self) -> &str {
        self.program
    }

    fn describe(&self) -> String {
        format!("`{}` `{}`: missing after", self.program, self.subject)
    }
}

impl fmt::Display for MissingSubject<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the candidate has no `{}` for `{}`, so its growth cannot be checked",
            self.subject, self.program
        )
    }
}
