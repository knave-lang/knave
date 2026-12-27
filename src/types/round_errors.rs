use super::bound_links::BoundLinks;
use super::error_explanation::ErrorExplanation;
use super::error_reach::ErrorReach;
use super::shared_definitions::SharedDefinitions;
use super::type_variables::TypeVariables;
use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
use crate::expand::Program;

pub(super) struct RoundErrors<'d> {
    reach: ErrorReach<'d>,
    shared: SharedDefinitions<'d>,
}

impl<'d> RoundErrors<'d> {
    pub(super) fn of(
        diagnostics: &Diagnostics,
        program: &Program,
        shared: SharedDefinitions<'d>,
    ) -> Option<Self> {
        let reach = ErrorReach::of(diagnostics, program, shared.dependencies())?;
        Some(Self { reach, shared })
    }

    pub(super) fn including(self, failed: &[BindingId]) -> Self {
        Self {
            reach: self.reach.including(failed),
            ..self
        }
    }

    pub(super) fn explanation<'e>(
        &'e self,
        links: &BoundLinks,
        variables: TypeVariables<'e>,
    ) -> ErrorExplanation<'e> {
        let tied = self.shared.tied_variables(links, variables);
        ErrorExplanation::new(&self.reach, tied, variables)
    }
}
