use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::source::Span;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::typed::TypedProgram;

pub struct UnreachedBodies {
    spans: Vec<Span>,
}

impl UnreachedBodies {
    pub fn of(program: &TypedProgram) -> Self {
        let unreached = (ProgramDefinitions::new(program).iter()).filter(|definition| {
            program
                .ownership
                .reach
                .unreached
                .include(definition.binding)
        });
        Self {
            spans: unreached.map(|definition| definition.span).collect(),
        }
    }

    pub fn take_errors_from(&self, diagnostics: &mut Diagnostics) -> Diagnostics {
        let mut taken = diagnostics.clone();
        taken.retain(|diagnostic| self.hold_error(diagnostic));
        diagnostics.retain(|diagnostic| !self.hold_error(diagnostic));
        taken
    }

    fn hold_error(&self, diagnostic: &Diagnostic) -> bool {
        let place = diagnostic.primary().span();
        diagnostic.severity().is_error() && self.spans.iter().any(|body| body.contains(place))
    }
}
