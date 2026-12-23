use rustc_hash::{FxHashMap, FxHashSet};

use super::display::TypeDisplay;
use super::function_uses::UseKind;
use super::literal_default::LiteralDefault;
use super::open_literals::LiteralKind;
use super::open_literals::OpenProgram;
use super::open_literals::OpenScheme;
use super::open_literals::OpenSchemes;
use super::parameter_place::ParameterPlace;
use super::problems::{LiteralDefaultProblems, ResultLiteralDefaultProblems};
use super::result_literal_default::ResultLiteralDefault;
use super::signature_suggestions::LazyLiteralFlow;
use super::signature_suggestions::LiteralTrials;
use super::signature_suggestions::LiteralUses;
use super::signature_suggestions::Refusals;
use super::signature_suggestions::ShownProgram;
use super::signature_suggestions::SignatureAdvice;
use super::signature_suggestions::SuggestedScheme;
use super::signature_suggestions::SuggestedSignature;
use super::signature_suggestions::TypeTrials;
use super::ty::{GenericId, Type};
use super::typed::{TypedDefinition, TypedExprKind, TypedLambda};
use crate::core::{BindingArena, BindingId};
use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics, Help};

#[derive(Clone, Default)]
pub struct LiteralDefaults {
    entries: FxHashMap<ParameterPlace, LiteralDefault>,
    results: FxHashMap<BindingId, ResultLiteralDefault>,
    type_trials: FxHashMap<BindingId, Vec<TypeTrials>>,
    open_schemes: OpenSchemes,
}

impl LiteralDefaults {
    pub fn of(latest: OpenProgram<'_>, unpinned: OpenProgram<'_>, refusals: &Refusals) -> Self {
        let typed = latest.typed();
        let display = TypeDisplay::new(&typed.bindings, &typed.generics)
            .with_projections(typed.declarations.traits().table().projections());
        let program = ShownProgram {
            latest,
            unpinned,
            unpinned_flow: &LazyLiteralFlow::new(unpinned),
            display: &display,
            refusals,
        };
        let signatures: Vec<LiteralSignature<'_>> = (typed.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| LiteralSignature::of(definition, program))
            .collect();
        let mut defaults = Self {
            open_schemes: signatures
                .iter()
                .filter_map(LiteralSignature::open_scheme)
                .collect(),
            ..Self::default()
        };
        for signature in &signatures {
            defaults.collect(signature);
        }
        defaults
    }

    pub fn open_schemes(&self) -> &OpenSchemes {
        &self.open_schemes
    }

    pub fn get(&self, function: BindingId, position: usize) -> Option<&LiteralDefault> {
        self.entries.get(&ParameterPlace { function, position })
    }

    pub fn advice_shown_in(
        &self,
        errors: &Diagnostics,
        bindings: &BindingArena,
    ) -> Vec<(ParameterPlace, &SignatureAdvice)> {
        let helps = Self::helps_of(errors);
        (self.entries.iter())
            .filter(|(place, default)| {
                let help =
                    LiteralDefaultProblems::help(default, bindings.get(place.function).name());
                helps.contains(help.as_str())
            })
            .map(|(place, default)| (*place, &default.advice))
            .collect()
    }

    pub fn type_trials_shown_in(
        &self,
        errors: &Diagnostics,
        bindings: &BindingArena,
    ) -> Vec<&TypeTrials> {
        let parameters =
            (self.advice_shown_in(errors, bindings).into_iter()).map(|(place, _)| place.function);
        let shown: FxHashSet<BindingId> = parameters.chain(self.results_shown_in(errors)).collect();
        (self.type_trials.iter())
            .filter(|(function, _)| shown.contains(function))
            .flat_map(|(_, trials)| trials)
            .collect()
    }

    fn results_shown_in(&self, errors: &Diagnostics) -> impl Iterator<Item = BindingId> {
        let helps = Self::helps_of(errors);
        (self.results.iter())
            .filter(move |(_, default)| {
                helps.contains(ResultLiteralDefaultProblems::help(default).as_str())
            })
            .map(|(function, _)| *function)
    }

    fn helps_of(errors: &Diagnostics) -> FxHashSet<&str> {
        (errors.into_iter())
            .flat_map(|error| error.helps().iter().map(Help::message))
            .collect()
    }

    pub fn defaults_result_of(&self, function: BindingId) -> bool {
        self.results.contains_key(&function)
    }

    pub fn explain_result_default(
        &self,
        function: Option<BindingId>,
        diagnostic: Diagnostic,
    ) -> Diagnostic {
        let default = function.and_then(|function| self.results.get(&function));
        match default {
            Some(default) if diagnostic.code() == Some(&DiagnosticCode::MISMATCHED_TYPES) => {
                diagnostic
                    .with_note(ResultLiteralDefaultProblems::note(default))
                    .with_help(ResultLiteralDefaultProblems::help(default))
            }
            _ => diagnostic,
        }
    }

    fn collect(&mut self, signature: &LiteralSignature<'_>) {
        let function = signature.definition.binding;
        for (position, default) in signature.parameter_defaults() {
            let place = ParameterPlace { function, position };
            self.entries.insert(place, default);
        }
        if let Some(default) = signature.result_default() {
            self.results.insert(function, default);
        }
        if signature.open_scheme().is_some() {
            let trials = signature.type_trials();
            self.type_trials.insert(function, trials);
        }
    }
}

struct LiteralSignature<'a> {
    definition: &'a TypedDefinition,
    lambda: &'a TypedLambda,
    parameters: &'a [Type],
    result: &'a Type,
    uses: LiteralUses<'a>,
    program: ShownProgram<'a>,
}

impl<'a> LiteralSignature<'a> {
    fn of(definition: &'a TypedDefinition, program: ShownProgram<'a>) -> Option<Self> {
        let TypedExprKind::Fn(lambda) = &definition.value.kind else {
            return None;
        };
        let Type::Function(_, parameters, result) = &definition.scheme.body else {
            return None;
        };
        let entry = program.latest.uses_of(definition.binding)?;
        (!entry.target().is_written()).then_some(Self {
            definition,
            lambda,
            parameters,
            result,
            uses: LiteralUses::new(entry, program),
            program,
        })
    }

    fn open_scheme(&self) -> Option<(BindingId, OpenScheme)> {
        let open = self.suggested_signature().open_scheme()?;
        Some((self.definition.binding, open))
    }

    fn parameter_defaults(&self) -> Vec<(usize, LiteralDefault)> {
        let positions = 0..self.parameters.len();
        positions
            .filter_map(|position| Some((position, self.parameter_default(position)?)))
            .collect()
    }

    fn parameter_default(&self, position: usize) -> Option<LiteralDefault> {
        let (generic, literal) = self.disagreeing_literal(&self.parameters[position])?;
        let binder = self.lambda.params.get(position)?;
        Some(LiteralDefault {
            parameter: self.name_of(binder.binding),
            default: literal.default_type().names().shown().to_string(),
            calls: self.uses.shown_of_kind(generic, UseKind::Call),
            values: self.uses.shown_of_kind(generic, UseKind::Value),
            advice: self.advice(generic, position),
        })
    }

    fn advice(&self, generic: GenericId, position: usize) -> SignatureAdvice {
        let mut signatures = self.untried_signatures(generic, position);
        match signatures.next() {
            Some(shown) => SignatureAdvice::TypeParameter {
                shown,
                narrower: signatures.next().map(Box::new),
            },
            None => SignatureAdvice::OneType(self.suggested_signature().with_one_type()),
        }
    }

    fn untried_signatures(
        &self,
        generic: GenericId,
        position: usize,
    ) -> impl Iterator<Item = SuggestedScheme> {
        let place = ParameterPlace {
            function: self.definition.binding,
            position,
        };
        (self.needs_type_parameter(generic))
            .then(|| self.suggested_signature().with_type_parameters(generic))
            .into_iter()
            .flatten()
            .skip(self.program.refusals.signatures.count_at(place))
    }

    fn needs_type_parameter(&self, generic: GenericId) -> bool {
        self.uses.pass_as_value(generic) || self.uses.pass_type_parameter(generic)
    }

    fn result_default(&self) -> Option<ResultLiteralDefault> {
        let (generic, literal) = self.disagreeing_literal(self.result)?;
        let suggested = self.suggested_signature();
        if suggested.a_parameter_mentions(generic) {
            return None;
        }
        Some(ResultLiteralDefault {
            function: self.name_of(self.definition.binding),
            default: literal.default_type().names().shown().to_string(),
            signature: suggested.with_one_type(),
            use_types: self.uses.shown(generic),
        })
    }

    fn name_of(&self, binding: BindingId) -> String {
        let bindings = &self.program.latest.typed().bindings;
        bindings.get(binding).name().to_string()
    }

    fn suggested_signature(&self) -> SuggestedSignature<'_, 'a> {
        SuggestedSignature::new(self.definition, &self.uses, self.program)
    }

    fn type_trials(&self) -> Vec<TypeTrials> {
        LiteralTrials::new(self.definition, &self.uses, self.program).of_each_literal()
    }

    fn disagreeing_literal(&self, position: &Type) -> Option<(GenericId, LiteralKind)> {
        let Type::Generic(generic) = position else {
            return None;
        };
        let literal = self.program.latest.literal_kind(*generic)?;
        (self.uses.disagree(*generic)).then_some((*generic, literal))
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::LiteralDefaults;
    use crate::core::{BindingArena, BindingId, PrimitiveType};
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
    use crate::source::{SourceId, Span};
    use crate::types::display::TypeDisplay;
    use crate::types::pasted_type::PastedType;
    use crate::types::result_literal_default::ResultLiteralDefault;
    use crate::types::signature_suggestions::{LiteralPlace, TypeTrials};
    use crate::types::type_paster::TypePaster;
    use crate::types::{GenericId, GenericParam, Type};

    struct ResultDefaultFixture {
        defaults: LiteralDefaults,
    }

    impl ResultDefaultFixture {
        const ZERO: BindingId = BindingId::from_index(1);
        const COUNT_UP: BindingId = BindingId::from_index(2);

        fn new() -> Self {
            let bindings = BindingArena::default();
            let generics: FxHashMap<GenericId, GenericParam> = FxHashMap::default();
            let display = TypeDisplay::new(&bindings, &generics);
            let int = TypePaster::paste(&display, &Type::Primitive(PrimitiveType::I64));
            let narrow = TypePaster::paste(&display, &Type::Primitive(PrimitiveType::I32));
            let mut defaults = LiteralDefaults::default();
            let zero = ResultLiteralDefault {
                function: "zero".to_string(),
                default: "int".to_string(),
                use_types: vec![int.clone(), narrow],
                signature: PastedType::function(&[], &int),
            };
            defaults.results.insert(Self::ZERO, zero);
            let place = LiteralPlace {
                function: Self::ZERO,
                type_parameter: 0,
            };
            let trials = vec![TypeTrials::new(place, Vec::new())];
            defaults.type_trials.insert(Self::ZERO, trials);
            Self { defaults }
        }

        fn shows_trials_for(&self, error: Diagnostic) -> bool {
            let errors = [error].into_iter().collect();
            let shown = (self.defaults).type_trials_shown_in(&errors, &BindingArena::default());
            !shown.is_empty()
        }

        fn explained(&self, result_of: Option<BindingId>, code: DiagnosticCode) -> Diagnostic {
            let span = Span::new(SourceId::new(0), 0..1);
            let diagnostic = Diagnostic::error(code, "fake", Label::new(span, "here"));
            self.defaults.explain_result_default(result_of, diagnostic)
        }
    }

    #[test]
    fn a_mismatch_of_a_defaulted_result_gets_the_help() {
        let fixture = ResultDefaultFixture::new();
        let zero = Some(ResultDefaultFixture::ZERO);
        let explained = fixture.explained(zero, DiagnosticCode::MISMATCHED_TYPES);
        assert_eq!(explained.helps().len(), 1);
    }

    #[test]
    fn a_mismatch_of_a_result_with_no_default_gets_no_help() {
        let fixture = ResultDefaultFixture::new();
        let count_up = Some(ResultDefaultFixture::COUNT_UP);
        let explained = fixture.explained(count_up, DiagnosticCode::MISMATCHED_TYPES);
        assert!(explained.helps().is_empty());
    }

    #[test]
    fn another_error_of_a_defaulted_result_gets_no_help() {
        let fixture = ResultDefaultFixture::new();
        let zero = Some(ResultDefaultFixture::ZERO);
        let explained = fixture.explained(zero, DiagnosticCode::INFINITE_TYPE);
        assert!(explained.helps().is_empty());
    }

    #[test]
    fn an_error_with_the_help_of_a_result_shows_its_type_trials() {
        let fixture = ResultDefaultFixture::new();
        let zero = Some(ResultDefaultFixture::ZERO);
        let explained = fixture.explained(zero, DiagnosticCode::MISMATCHED_TYPES);
        assert!(fixture.shows_trials_for(explained));
    }

    #[test]
    fn an_error_without_the_help_of_a_result_shows_no_type_trials() {
        let fixture = ResultDefaultFixture::new();
        let unexplained = fixture.explained(None, DiagnosticCode::MISMATCHED_TYPES);
        assert!(!fixture.shows_trials_for(unexplained));
    }
}
