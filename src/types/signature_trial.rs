use rustc_hash::FxHashSet;

use super::signature_writer::SignatureWriter;
use super::suggested_scheme::SuggestedScheme;
use crate::core::{BindingId, Item, ItemKind};
use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics};
use crate::expand::Program;
use crate::source::Span;

pub struct SignatureTrial<'a> {
    program: &'a Program,
    reported: FxHashSet<(Option<&'a DiagnosticCode>, Span)>,
}

impl<'a> SignatureTrial<'a> {
    pub fn new(program: &'a Program, reported: &'a Diagnostics) -> Self {
        Self {
            program,
            reported: reported.into_iter().map(Self::place).collect(),
        }
    }

    pub fn adds_an_error(
        &self,
        function: BindingId,
        suggested: &SuggestedScheme,
        errors_of: impl Fn(&Program) -> Diagnostics,
    ) -> bool {
        let errors = errors_of(&self.with_signature(function, suggested));
        (errors.into_iter())
            .filter(|diagnostic| diagnostic.severity().is_error())
            .any(|error| !self.reported.contains(&Self::place(error)))
    }

    fn place(diagnostic: &Diagnostic) -> (Option<&DiagnosticCode>, Span) {
        (diagnostic.code(), diagnostic.primary().span())
    }

    fn with_signature(&self, function: BindingId, suggested: &SuggestedScheme) -> Program {
        let mut program = self.program.clone();
        let defines =
            |item: &Item| matches!(item.kind, ItemKind::Def(defined, _) if defined == function);
        for module in &mut program.modules {
            if let Some(position) = module.items.iter().position(defines) {
                let span = module.items[position].span;
                let written =
                    SignatureWriter::new(suggested, &mut program.bindings, span).written();
                let signature = Item {
                    kind: ItemKind::Signature(function, written),
                    span,
                    hidden: false,
                };
                module.items.insert(position, signature);
            }
        }
        program
    }
}

#[cfg(test)]
mod tests {
    use super::SignatureTrial;
    use crate::core::ItemKind;
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics, Label, Severity};
    use crate::expand::Program;
    use crate::source::{SourceId, Span};
    use crate::types::TypedSource;
    use crate::types::fields::FieldTraitBindings;
    use crate::types::pasted_type::PastedType;
    use crate::types::suggested_scheme::SuggestedScheme;
    use crate::types::ty::{Scheme, Type};

    struct TrialFixture {
        source: TypedSource,
    }

    impl TrialFixture {
        const REPORTED: usize = 3;
        const ELSEWHERE: usize = 8;

        fn new() -> Self {
            Self {
                source: TypedSource::expand("(defn half (x) x) (defn main () (println (half 1)))"),
            }
        }

        fn adds_an_error(&self, errors_of: impl Fn(&Program) -> Diagnostics) -> bool {
            let reported = Self::error(DiagnosticCode::MISMATCHED_TYPES, Self::REPORTED);
            let scheme = Scheme::monomorphic(Type::unit());
            let text = PastedType::new(String::new());
            let suggested = SuggestedScheme::new(scheme, text, &FieldTraitBindings::default());
            SignatureTrial::new(self.source.program(), &reported.into_iter().collect())
                .adds_an_error(self.source.binding_named("half"), &suggested, errors_of)
        }

        fn error(code: DiagnosticCode, start: usize) -> Option<Diagnostic> {
            let span = Span::new(SourceId::new(0), start..start + 1);
            Some(Diagnostic::error(code, "fake", Label::new(span, "here")))
        }

        fn counts_as_added(found: Option<Diagnostic>) -> bool {
            Self::new().adds_an_error(|_| found.clone().into_iter().collect())
        }
    }

    #[test]
    fn a_reported_error_is_not_added() {
        let same = TrialFixture::error(DiagnosticCode::MISMATCHED_TYPES, TrialFixture::REPORTED);
        assert!(!TrialFixture::counts_as_added(same));
    }

    #[test]
    fn an_error_at_another_place_is_added() {
        let moved = TrialFixture::error(DiagnosticCode::MISMATCHED_TYPES, TrialFixture::ELSEWHERE);
        assert!(TrialFixture::counts_as_added(moved));
    }

    #[test]
    fn another_error_at_a_reported_place_is_added() {
        let other = TrialFixture::error(DiagnosticCode::INFINITE_TYPE, TrialFixture::REPORTED);
        assert!(TrialFixture::counts_as_added(other));
    }

    #[test]
    fn a_warning_is_not_added() {
        let warning = TrialFixture::error(DiagnosticCode::INFINITE_TYPE, TrialFixture::ELSEWHERE)
            .map(|error| error.into_severity(Severity::Warning));
        assert!(!TrialFixture::counts_as_added(warning));
    }

    #[test]
    fn the_tried_program_signs_the_function_once() {
        let fixture = TrialFixture::new();
        let half = fixture.source.binding_named("half");
        fixture.adds_an_error(|signed| {
            let items = signed.modules.iter().flat_map(|module| &module.items);
            let signed_functions: Vec<_> = items
                .filter_map(|item| match item.kind {
                    ItemKind::Signature(function, _) if function == half => Some(function),
                    _ => None,
                })
                .collect();
            assert_eq!(signed_functions, vec![half]);
            Diagnostics::default()
        });
    }
}
