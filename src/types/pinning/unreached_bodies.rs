use super::unreached_functions::UnreachedFunctions;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::source::Span;
use crate::types::graph::DefinitionGraph;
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

    pub(super) fn among(graph: &DefinitionGraph, functions: &UnreachedFunctions) -> Self {
        let unreached =
            (graph.definitions().iter()).filter(|definition| functions.include(definition.binding));
        Self {
            spans: unreached.map(|definition| definition.span).collect(),
        }
    }

    pub fn hold_every_error(&self, diagnostics: &Diagnostics) -> bool {
        let mut others = diagnostics.clone();
        others.retain(|diagnostic| !self.hold_error(diagnostic));
        !others.has_errors()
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

#[cfg(test)]
mod tests {
    use super::UnreachedBodies;
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics, Label};
    use crate::source::{SourceId, SourceMap, Span};

    struct BodyFixture {
        source: SourceId,
    }

    impl BodyFixture {
        fn new() -> Self {
            Self {
                source: SourceMap::default().add("fixture.knv", "(unused) (main)"),
            }
        }

        fn label_in_the_body(&self) -> Label {
            Label::new(Span::new(self.source, 1..7), "here")
        }

        fn label_outside(&self) -> Label {
            Label::new(Span::new(self.source, 10..14), "here")
        }

        fn takes(&self, diagnostic: Diagnostic) -> bool {
            let bodies = UnreachedBodies {
                spans: vec![Span::new(self.source, 0..8)],
            };
            let mut found = Diagnostics::from(diagnostic);
            let taken = bodies.take_errors_from(&mut found);
            assert_ne!(taken.is_empty(), found.is_empty());
            found.is_empty()
        }
    }

    #[test]
    fn an_error_in_an_unreached_body_is_taken() {
        let fixture = BodyFixture::new();
        let label = fixture.label_in_the_body();
        assert!(fixture.takes(Diagnostic::error(
            DiagnosticCode::LENT_LOCAL_BORROW,
            "moved",
            label
        )));
    }

    #[test]
    fn an_error_outside_each_unreached_body_stays() {
        let fixture = BodyFixture::new();
        let label = fixture.label_outside();
        assert!(!fixture.takes(Diagnostic::error(
            DiagnosticCode::LENT_LOCAL_BORROW,
            "moved",
            label
        )));
    }

    #[test]
    fn a_warning_in_an_unreached_body_stays() {
        let fixture = BodyFixture::new();
        let label = fixture.label_in_the_body();
        assert!(!fixture.takes(Diagnostic::warning(
            DiagnosticCode::LENT_LOCAL_BORROW,
            "moved",
            label
        )));
    }
}
