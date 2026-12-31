use rustc_hash::{FxBuildHasher, FxHashMap};

use super::literal_default::LiteralDefault;
use super::literal_uses::LiteralUses;
use super::result_literal_default::ResultLiteralDefault;
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::types::display::TypeDisplay;
use crate::types::function_uses::UseKind;
use crate::types::pinning::InstantiationReport;
use crate::types::problems::ResultLiteralDefaultProblems;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{TypedDefinition, TypedExprKind, TypedLambda, TypedProgram};
use crate::types::unifier::LiteralKind;

#[derive(Clone, Default)]
pub struct LiteralDefaults {
    entries: FxHashMap<(BindingId, usize), LiteralDefault>,
    results: FxHashMap<BindingId, ResultLiteralDefault>,
}

impl LiteralDefaults {
    pub fn of(report: &InstantiationReport, typed: &TypedProgram) -> Self {
        let display =
            TypeDisplay::of_declarations(&typed.bindings, &typed.generics, &typed.declarations);
        let program = ProgramUses {
            report,
            typed,
            display: &display,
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
    typed: &'a TypedProgram,
    display: &'a TypeDisplay<'a>,
}

impl<'a> ProgramUses<'a> {
    fn signature(&self, definition: &'a TypedDefinition) -> Option<LiteralSignature<'a>> {
        let TypedExprKind::Fn(lambda) = &definition.value.kind else {
            return None;
        };
        let Type::Function(_, parameters, result) = &definition.scheme.body else {
            return None;
        };
        let entry = self.report.uses().of(definition.binding)?;
        (!entry.target().is_written()).then_some(LiteralSignature {
            definition,
            lambda,
            parameters,
            result,
            uses: LiteralUses::new(entry, self.typed, self.display),
            typed: self.typed,
            display: self.display,
        })
    }
}

struct LiteralSignature<'a> {
    definition: &'a TypedDefinition,
    lambda: &'a TypedLambda,
    parameters: &'a [Type],
    result: &'a Type,
    uses: LiteralUses<'a>,
    typed: &'a TypedProgram,
    display: &'a TypeDisplay<'a>,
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
            parameter: self.name_of(binder.binding),
            default: self.default_name(literal),
            calls: self.uses.shown_of_kind(generic, UseKind::Call),
            values: self.uses.shown_of_kind(generic, UseKind::Value),
        })
    }

    fn result_default(&self) -> Option<ResultLiteralDefault> {
        let (generic, literal) = self.disagreeing_literal(self.result)?;
        let follows_parameter =
            (self.parameters.iter()).any(|parameter| parameter.mentions(generic));
        (!follows_parameter).then(|| ResultLiteralDefault {
            function: self.name_of(self.definition.binding),
            default: self.default_name(literal),
            use_types: self.uses.shown(generic),
        })
    }

    fn disagreeing_literal(&self, shown: &Type) -> Option<(GenericId, LiteralKind)> {
        let Type::Generic(generic) = shown else {
            return None;
        };
        let literal = self.typed.generic_origins.literal(*generic)?;
        (self.uses.disagree(*generic)).then_some((*generic, literal))
    }

    fn default_name(&self, literal: LiteralKind) -> String {
        self.display.show(&literal.default_type())
    }

    fn name_of(&self, binding: BindingId) -> String {
        self.typed.bindings.get(binding).name().to_string()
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
    use crate::types::literal_defaults::ResultLiteralDefault;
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
                use_types: vec![int, narrow],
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
