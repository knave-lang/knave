use std::fmt;

use super::growth_finding::GrowthFinding;

pub struct MissingSubject<'a> {
    program: &'a str,
    extent: MissingExtent<'a>,
}

enum MissingExtent<'a> {
    Subject(&'a str),
    WholeProgram,
}

impl<'a> MissingSubject<'a> {
    pub fn new(program: &'a str, subject: &'a str) -> Self {
        Self {
            program,
            extent: MissingExtent::Subject(subject),
        }
    }

    pub fn whole_program(program: &'a str) -> Self {
        Self {
            program,
            extent: MissingExtent::WholeProgram,
        }
    }
}

impl GrowthFinding for MissingSubject<'_> {
    fn program(&self) -> &str {
        self.program
    }

    fn describe(&self) -> String {
        match self.extent {
            MissingExtent::Subject(subject) => {
                format!("`{}` `{subject}`: missing after", self.program)
            }
            MissingExtent::WholeProgram => format!("`{}` was not measured after", self.program),
        }
    }
}

impl fmt::Display for MissingSubject<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.extent {
            MissingExtent::Subject(subject) => {
                write!(
                    formatter,
                    "the candidate has no `{subject}` for `{}`",
                    self.program
                )?;
            }
            MissingExtent::WholeProgram => {
                write!(
                    formatter,
                    "the candidate did not measure `{}`",
                    self.program
                )?;
            }
        }
        write!(formatter, ", so its growth cannot be checked")
    }
}
