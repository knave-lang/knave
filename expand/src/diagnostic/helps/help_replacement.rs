use crate::diagnostic::{Diagnostic, Help};

pub struct HelpReplacement(Vec<Help>);

impl HelpReplacement {
    pub fn of_each_different<'h>(helps: impl Iterator<Item = &'h Help>) -> Self {
        let mut different: Vec<Help> = Vec::new();
        for help in helps {
            if !different.contains(help) {
                different.push(help.clone());
            }
        }
        Self(different)
    }

    pub fn applied_to(self, mut diagnostic: Diagnostic) -> Diagnostic {
        if !self.0.is_empty() {
            diagnostic.report.helps = self.0;
        }
        diagnostic
    }
}
