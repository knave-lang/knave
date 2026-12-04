use std::fmt;

pub struct MissingSubject<'a> {
    program: &'a str,
    subject: &'a str,
}

impl<'a> MissingSubject<'a> {
    pub fn new(program: &'a str, subject: &'a str) -> Self {
        Self { program, subject }
    }

    pub fn program(&self) -> &'a str {
        self.program
    }

    pub fn describe(&self) -> String {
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
