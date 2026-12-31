use crate::diagnostic::Diagnostics;
use crate::types::TypedProgram;

#[derive(Default)]
pub(super) struct FailingDefinitions {
    problems: Diagnostics,
}

impl FailingDefinitions {
    pub(super) fn of(typed: &TypedProgram) -> Self {
        Self {
            problems: typed.ownership.constants.problems().clone(),
        }
    }

    pub(super) fn reported_with(
        self,
        checked: Result<TypedProgram, Diagnostics>,
    ) -> Result<TypedProgram, Diagnostics> {
        if self.problems.is_empty() {
            return checked;
        }
        let mut reported = self.problems;
        reported.extend(checked.map_or_else(|errors| errors, |typed| typed.warnings));
        Err(reported)
    }
}
