use std::cell::{OnceCell, RefCell};

use rustc_hash::{FxHashMap, FxHashSet};

use super::error_place::ErrorPlace;
use super::signature_judge::SignatureJudge;
use super::signature_writer::SignatureWriter;
use super::suggested_scheme::SuggestedScheme;
use crate::core::{BindingArena, BindingId, Item, ItemKind};
use crate::diagnostic::Diagnostics;
use crate::expand::Program;
use crate::types::check_mode::CheckMode;
use crate::types::open_literals::OpenSchemes;

type TriedSignature = (BindingId, String);

pub struct SignatureTrial<'a> {
    program: &'a Program,
    errors: &'a Diagnostics,
    errors_of: &'a dyn Fn(&Program, CheckMode) -> Diagnostics,
    helped: FxHashSet<BindingId>,
    open_schemes: OpenSchemes,
    held_by_every_trial: OnceCell<FxHashSet<ErrorPlace>>,
    tried: RefCell<FxHashMap<TriedSignature, bool>>,
}

impl SignatureJudge for SignatureTrial<'_> {
    fn refuses(&self, function: BindingId, suggested: &SuggestedScheme) -> bool {
        if !self.helped.contains(&function) {
            return false;
        }
        let tried = (function, suggested.to_string());
        if let Some(refused) = self.tried.borrow().get(&tried) {
            return *refused;
        }
        let refused = self.adds_an_error(function, suggested);
        self.tried.borrow_mut().insert(tried, refused);
        refused
    }
}

impl<'a> SignatureTrial<'a> {
    pub fn new(
        program: &'a Program,
        errors: &'a Diagnostics,
        errors_of: &'a dyn Fn(&Program, CheckMode) -> Diagnostics,
    ) -> Self {
        Self {
            program,
            errors,
            errors_of,
            helped: FxHashSet::default(),
            open_schemes: OpenSchemes::default(),
            held_by_every_trial: OnceCell::new(),
            tried: RefCell::default(),
        }
    }

    pub(in crate::types) fn helping(
        self,
        helped: FxHashSet<BindingId>,
        open_schemes: OpenSchemes,
    ) -> Self {
        Self {
            helped,
            open_schemes,
            ..self
        }
    }

    pub(in crate::types) fn errors(&self) -> &'a Diagnostics {
        self.errors
    }

    pub(in crate::types) fn bindings(&self) -> &'a BindingArena {
        &self.program.bindings
    }

    fn adds_an_error(&self, function: BindingId, suggested: &SuggestedScheme) -> bool {
        let signed = self.with_signature(function, suggested);
        let mut found = self.places_in(&signed, CheckMode::WithoutRefusedCalls);
        self.leave_out(&mut found, |trial| {
            trial.errors_beside_refused_calls().clone()
        });
        self.leave_out(&mut found, |trial| trial.errors_without_calls_of(function));
        !found.is_empty()
    }

    fn leave_out(
        &self,
        found: &mut FxHashSet<ErrorPlace>,
        held: impl Fn(&Self) -> FxHashSet<ErrorPlace>,
    ) {
        if !found.is_empty() {
            let held = held(self);
            found.retain(|place| !held.contains(place));
        }
    }

    fn errors_beside_refused_calls(&self) -> &FxHashSet<ErrorPlace> {
        self.held_by_every_trial.get_or_init(|| {
            let mut held = ErrorPlace::all_in(self.errors);
            held.extend(self.places_in(self.program, CheckMode::WithoutRefusedCalls));
            held
        })
    }

    fn errors_without_calls_of(&self, function: BindingId) -> FxHashSet<ErrorPlace> {
        let open_calls = CheckMode::OpenCalls(self.open_schemes.only(function));
        self.places_in(self.program, open_calls)
    }

    fn places_in(&self, program: &Program, mode: CheckMode) -> FxHashSet<ErrorPlace> {
        ErrorPlace::all_in(&(self.errors_of)(program, mode))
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
    use rustc_hash::FxHashSet;

    use super::SignatureTrial;
    use crate::core::ItemKind;
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics, Label, Severity};
    use crate::expand::Program;
    use crate::source::{SourceId, Span};
    use crate::types::TypedSource;
    use crate::types::check_mode::CheckMode;
    use crate::types::fields::FieldTraitBindings;
    use crate::types::open_literals::OpenSchemes;
    use crate::types::pasted_type::PastedType;
    use crate::types::signature_suggestions::{SignatureJudge, SuggestedScheme};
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

        fn adds_an_error(&self, errors_of: impl Fn(&Program, CheckMode) -> Diagnostics) -> bool {
            let reported = Self::error(DiagnosticCode::MISMATCHED_TYPES, Self::REPORTED);
            let scheme = Scheme::monomorphic(Type::unit());
            let text = PastedType::new(String::new());
            let suggested = SuggestedScheme::new(scheme, text, &FieldTraitBindings::default());
            let reported = reported.into_iter().collect();
            let half = self.source.binding_named("half");
            let trial = SignatureTrial::new(self.source.program(), &reported, &errors_of)
                .helping(FxHashSet::from_iter([half]), OpenSchemes::default());
            trial.refuses(half, &suggested)
        }

        fn error(code: DiagnosticCode, start: usize) -> Option<Diagnostic> {
            let span = Span::new(SourceId::new(0), start..start + 1);
            Some(Diagnostic::error(code, "fake", Label::new(span, "here")))
        }

        fn counts_as_added(found: Option<Diagnostic>) -> bool {
            Self::found_beside_hidden(found, None)
        }

        fn found_beside_hidden(found: Option<Diagnostic>, hidden: Option<Diagnostic>) -> bool {
            Self::new().adds_an_error(|program, _| {
                let errors = if Self::is_signed(program) {
                    &found
                } else {
                    &hidden
                };
                errors.clone().into_iter().collect()
            })
        }

        fn is_signed(program: &Program) -> bool {
            (program.modules.iter().flat_map(|module| &module.items)).any(|item| {
                matches!(item.kind, ItemKind::Signature(function, _)
                    if program.bindings.get(function).name() == "half")
            })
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
    fn an_error_that_the_program_hides_is_not_added() {
        let hidden = TrialFixture::error(DiagnosticCode::MISMATCHED_TYPES, TrialFixture::ELSEWHERE);
        assert!(!TrialFixture::found_beside_hidden(hidden.clone(), hidden));
    }

    #[test]
    fn a_hidden_error_does_not_excuse_another() {
        let hidden = TrialFixture::error(DiagnosticCode::MISMATCHED_TYPES, TrialFixture::ELSEWHERE);
        let other = TrialFixture::error(DiagnosticCode::INFINITE_TYPE, TrialFixture::ELSEWHERE);
        assert!(TrialFixture::found_beside_hidden(other, hidden));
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
        fixture.adds_an_error(|signed, _| {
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
