use super::error_explanation::ErrorExplanation;
use super::error_reach::ErrorReach;
use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
use crate::expand::Program;
use crate::types::bounds::BoundLinks;
use crate::types::schemes::SharedDefinitions;
use crate::types::unification::TypeVariables;

pub(in crate::types) struct RoundErrors<'d> {
    reach: ErrorReach<'d>,
    shared: SharedDefinitions<'d>,
}

impl<'d> RoundErrors<'d> {
    pub(in crate::types) fn of(
        diagnostics: &Diagnostics,
        program: &Program,
        shared: SharedDefinitions<'d>,
    ) -> Option<Self> {
        let reach = ErrorReach::of(diagnostics, program, shared.dependencies())?;
        Some(Self { reach, shared })
    }

    pub(in crate::types) fn including(self, failed: &[BindingId]) -> Self {
        Self {
            reach: self.reach.including(failed),
            ..self
        }
    }

    pub(in crate::types) fn explanation<'e>(
        &'e self,
        links: &BoundLinks,
        variables: TypeVariables<'e>,
    ) -> ErrorExplanation<'e> {
        let tied = self.shared.tied_variables(links, variables);
        ErrorExplanation::new(&self.reach, tied, variables)
    }
}
