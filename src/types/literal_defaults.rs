use rustc_hash::{FxBuildHasher, FxHashMap};

use super::display::TypeDisplay;
use super::function_uses::UseKind;
use super::literal_default::LiteralDefault;
use super::literal_uses::LiteralUses;
use super::pinning::InstantiationReport;
use super::problems::ResultLiteralDefaultProblems;
use super::result_literal_default::ResultLiteralDefault;
use super::shown_program::ShownProgram;
use super::signature_advice::SignatureAdvice;
use super::suggested_signature::SuggestedSignature;
use super::ty::{GenericId, Type};
use super::typed::{TypedDefinition, TypedExprKind, TypedLambda, TypedProgram};
use super::unifier::LiteralKind;
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, DiagnosticCode};

#[derive(Clone, Default)]
pub struct LiteralDefaults {
    entries: FxHashMap<(BindingId, usize), LiteralDefault>,
    results: FxHashMap<BindingId, ResultLiteralDefault>,
}

impl LiteralDefaults {
    pub fn of(report: &InstantiationReport, typed: &TypedProgram) -> Self {
        let display = TypeDisplay::new(&typed.bindings, &typed.generics)
            .with_projections(typed.declarations.traits().table().projections());
        let program = ProgramUses {
            report,
            program: ShownProgram {
                typed,
                display: &display,
            },
        };
        let mut defaults = Self::default();
        for definition in typed.modules.iter().flat_map(|module| &module.definitions) {
            if let Some(signature) = program.signature(definition) {
                defaults.collect(&signature);
            }
        }
        defaults
    }

    pub fn none() -> &'static LiteralDefaults {
        static NONE: LiteralDefaults = LiteralDefaults {
            entries: FxHashMap::with_hasher(FxBuildHasher),
            results: FxHashMap::with_hasher(FxBuildHasher),
        };
        &NONE
    }

    pub fn get(&self, binding: BindingId, position: usize) -> Option<&LiteralDefault> {
        self.entries.get(&(binding, position))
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
        let binding = signature.definition.binding;
        for (position, default) in signature.parameter_defaults() {
            self.entries.insert((binding, position), default);
        }
        if let Some(default) = signature.result_default() {
            self.results.insert(binding, default);
        }
    }
}

struct ProgramUses<'a> {
    report: &'a InstantiationReport,
    program: ShownProgram<'a>,
}

impl<'a> ProgramUses<'a> {
    fn signature(&self, definition: &'a TypedDefinition) -> Option<LiteralSignature<'a>> {
        let TypedExprKind::Fn(lambda) = &definition.value.kind else {
            return None;
        };
        let Type::Function(_, parameters, result) = &definition.scheme.body else {
            return None;
        };
        let entry = self.report.uses_of(definition.binding)?;
        (!entry.written).then_some(LiteralSignature {
            definition,
            lambda,
            parameters,
            result,
            uses: LiteralUses::new(entry, self.program),
            program: self.program,
        })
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

impl LiteralSignature<'_> {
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
            parameter: self
                .program
                .typed
                .bindings
                .get(binder.binding)
                .name()
                .to_string(),
            default: literal.default_type().names().shown().to_string(),
            calls: self.uses.shown_of_kind(generic, UseKind::Call),
            values: self.uses.shown_of_kind(generic, UseKind::Value),
            advice: self.advice(generic),
        })
    }

    fn advice(&self, generic: GenericId) -> SignatureAdvice {
        let signature = self.suggested_signature();
        let needs_type_parameter =
            self.uses.pass_as_value(generic) || self.uses.pass_type_parameter(generic);
        let type_parameter = needs_type_parameter
            .then(|| signature.with_type_parameters())
            .flatten();
        match type_parameter {
            Some(generic) => SignatureAdvice::TypeParameter(generic),
            None => SignatureAdvice::OneType(signature.with_one_type()),
        }
    }

    fn result_default(&self) -> Option<ResultLiteralDefault> {
        let (generic, literal) = self.disagreeing_literal(self.result)?;
        let follows_parameter =
            (self.parameters.iter()).any(|parameter| parameter.mentions(generic));
        if follows_parameter {
            return None;
        }
        let function = self
            .program
            .typed
            .bindings
            .get(self.definition.binding)
            .name();
        Some(ResultLiteralDefault {
            function: function.to_string(),
            default: literal.default_type().names().shown().to_string(),
            signature: self.suggested_signature().with_one_type(),
            use_types: self.uses.shown(generic),
        })
    }

    fn suggested_signature(&self) -> SuggestedSignature<'_> {
        SuggestedSignature::new(self.definition, &self.uses, self.program)
    }

    fn disagreeing_literal(&self, position: &Type) -> Option<(GenericId, LiteralKind)> {
        let Type::Generic(generic) = position else {
            return None;
        };
        let literal = self.program.typed.literal_generics.get(generic)?;
        (self.uses.shown(*generic).len() >= 2).then_some((*generic, *literal))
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
            Self { defaults }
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
}
