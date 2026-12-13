use rustc_hash::FxHashMap;

use super::display::TypeDisplay;
use super::other_type_uses::OtherTypeUses;
use super::pasted_type::PastedType;
use super::pinning::{FunctionUses, InstantiationReport, UseKind, UseTypes};
use super::result_literal_default::ResultLiteralDefault;
use super::result_literal_default_problems::ResultLiteralDefaultProblems;
use super::ty::{Bound, GenericId, GenericParam, Scheme, Type};
use super::typed::{TypedDefinition, TypedExprKind, TypedLambda, TypedProgram};
use crate::core::{BindingId, PrimitiveType};
use crate::diagnostic::{Diagnostic, DiagnosticCode};

#[derive(Clone, Default)]
pub struct LiteralDefaults {
    entries: FxHashMap<(BindingId, usize), LiteralDefault>,
    results: Vec<ResultLiteralDefault>,
}

#[derive(Clone)]
pub struct LiteralDefault {
    pub parameter: String,
    pub default: String,
    pub calls: Vec<PastedType>,
    pub values: Vec<PastedType>,
    pub signature: PastedType,
    pub generic_signature: PastedType,
}

impl LiteralDefaults {
    pub fn of(report: &InstantiationReport, typed: &TypedProgram) -> Self {
        let display = TypeDisplay::new(&typed.bindings, &typed.generics)
            .with_projections(typed.declarations.traits().table().projections());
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

    pub fn get(&self, binding: BindingId, position: usize) -> Option<&LiteralDefault> {
        self.entries.get(&(binding, position))
    }

    pub fn explain_result_defaults(&self, diagnostic: Diagnostic) -> Diagnostic {
        if diagnostic.code() != Some(&DiagnosticCode::MISMATCHED_TYPES) {
            return diagnostic;
        }
        let mismatch = diagnostic.primary().span();
        self.results
            .iter()
            .filter(|default| {
                default
                    .mismatch_spans
                    .iter()
                    .any(|span| span.contains(mismatch))
            })
            .fold(diagnostic, |diagnostic, default| {
                diagnostic
                    .with_note(ResultLiteralDefaultProblems::note(default))
                    .with_help(ResultLiteralDefaultProblems::help(default))
            })
    }

    fn collect(&mut self, signature: &LiteralSignature<'_>) {
        let binding = signature.definition.binding;
        for (position, default) in signature.parameter_defaults() {
            self.entries.insert((binding, position), default);
        }
        self.results.extend(signature.result_default());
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
        let entry = self.report.uses_of(definition.binding)?;
        (!entry.written).then_some(LiteralSignature {
            definition,
            lambda,
            parameters,
            result,
            entry,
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
    entry: &'a FunctionUses,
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
        let generic_index = self.disagreeing_literal(&self.parameters[position])?;
        let binder = self.lambda.params.get(position)?;
        Some(LiteralDefault {
            parameter: self.typed.bindings.get(binder.binding).name().to_string(),
            default: self.default_name(generic_index),
            calls: self.kind_types(generic_index, UseKind::Call),
            values: self.kind_types(generic_index, UseKind::Value),
            generic_signature: self.generic(),
            signature: self.concrete(),
        })
    }

    fn result_default(&self) -> Option<ResultLiteralDefault> {
        let generic_index = self.disagreeing_literal(self.result)?;
        let generic = self.generic_at(generic_index);
        if self
            .parameters
            .iter()
            .any(|parameter| parameter.mentions(generic))
        {
            return None;
        }
        let function = self.typed.bindings.get(self.definition.binding).name();
        Some(ResultLiteralDefault {
            function: function.to_string(),
            default: self.default_name(generic_index),
            use_types: self.distinct_use_types(generic_index),
            signature: self.concrete(),
            mismatch_spans: self
                .other_type_uses(generic_index)
                .mismatch_spans(self.typed),
        })
    }

    fn other_type_uses(&self, generic_index: usize) -> OtherTypeUses {
        let default = Type::Primitive(self.default_type(generic_index));
        OtherTypeUses::new(self.definition.binding, default)
    }

    fn disagreeing_literal(&self, shown: &Type) -> Option<usize> {
        let Type::Generic(generic) = shown else {
            return None;
        };
        self.typed.literal_generics.get(generic)?;
        let generic_index = self.generic_index(*generic)?;
        (self.distinct_use_types(generic_index).len() >= 2).then_some(generic_index)
    }

    fn default_name(&self, generic_index: usize) -> String {
        let default = self.default_type(generic_index);
        default.names().shown().to_string()
    }

    fn default_type(&self, generic_index: usize) -> PrimitiveType {
        let generic = self.generic_at(generic_index);
        self.typed.literal_generics[&generic].default_type()
    }

    fn generic_at(&self, generic_index: usize) -> GenericId {
        self.definition.scheme.params[generic_index].id
    }

    fn generic_index(&self, generic: GenericId) -> Option<usize> {
        self.definition
            .scheme
            .params
            .iter()
            .position(|param| param.id == generic)
    }

    fn distinct_use_types(&self, generic_index: usize) -> Vec<PastedType> {
        let values = self
            .entry
            .uses
            .iter()
            .filter(|used| used.kind == UseKind::Value);
        let calls = self
            .entry
            .uses
            .iter()
            .filter(|used| used.kind == UseKind::Call);
        self.distinct_types(values.chain(calls), generic_index)
    }

    fn kind_types(&self, generic_index: usize, kind: UseKind) -> Vec<PastedType> {
        let uses = self.entry.uses.iter().filter(|used| used.kind == kind);
        self.distinct_types(uses, generic_index)
    }

    fn distinct_types<'b>(
        &self,
        uses: impl Iterator<Item = &'b UseTypes>,
        generic_index: usize,
    ) -> Vec<PastedType> {
        let mut types = Vec::new();
        for used in uses {
            let Some(Some(ty)) = used.types.get(generic_index) else {
                continue;
            };
            let shown = PastedType::of(self.display, ty);
            if !types.contains(&shown) {
                types.push(shown);
            }
        }
        types
    }

    fn concrete(&self) -> PastedType {
        let parameters: Vec<PastedType> = self
            .parameters
            .iter()
            .map(|parameter| self.shown_type(parameter))
            .collect();
        PastedType::function(&parameters, &self.shown_type(self.result))
    }

    fn generic(&self) -> PastedType {
        let scheme = Scheme {
            params: self
                .definition
                .scheme
                .params
                .iter()
                .map(|param| self.with_literal_bound(param))
                .collect(),
            ..self.definition.scheme.clone()
        };
        PastedType::of_scheme(self.display, &scheme)
    }

    fn with_literal_bound(&self, param: &GenericParam) -> GenericParam {
        let mut bounded = param.clone();
        let literal_bound = self.literal_bound(param.id).filter(|bound| {
            !param
                .bounds
                .iter()
                .any(|known| known.binding == bound.binding)
        });
        bounded.bounds.extend(literal_bound);
        bounded
    }

    fn literal_bound(&self, generic: GenericId) -> Option<Bound> {
        let literal = self.typed.literal_generics.get(&generic)?;
        let accepted: Vec<Type> = PrimitiveType::all()
            .filter(|primitive| literal.accepts(*primitive))
            .map(Type::Primitive)
            .collect();
        let traits = self.typed.declarations.traits().table();
        traits.implemented_exactly_by(&accepted).map(Bound::plain)
    }

    fn shown_type(&self, shown: &Type) -> PastedType {
        let Type::Generic(generic) = shown else {
            return PastedType::of(self.display, shown);
        };
        let Some(literal) = self.typed.literal_generics.get(generic) else {
            return PastedType::of(self.display, shown);
        };
        let Some(generic_index) = self.generic_index(*generic) else {
            return PastedType::of(self.display, shown);
        };
        self.distinct_use_types(generic_index)
            .first()
            .cloned()
            .unwrap_or_else(|| {
                PastedType::of(self.display, &Type::Primitive(literal.default_type()))
            })
    }
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use rustc_hash::FxHashMap;

    use super::LiteralDefaults;
    use crate::core::{BindingArena, PrimitiveType};
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
    use crate::source::{SourceId, Span};
    use crate::types::display::TypeDisplay;
    use crate::types::pasted_type::PastedType;
    use crate::types::result_literal_default::ResultLiteralDefault;
    use crate::types::{GenericId, GenericParam, Type};

    const CALL_HOLDING_THE_USE: Range<usize> = 10..30;
    const INSIDE_THE_CALL: Range<usize> = 20..25;
    const AFTER_THE_CALL: Range<usize> = 40..45;

    struct ResultDefaultFixture {
        defaults: LiteralDefaults,
    }

    impl ResultDefaultFixture {
        fn new() -> Self {
            let bindings = BindingArena::default();
            let generics: FxHashMap<GenericId, GenericParam> = FxHashMap::default();
            let display = TypeDisplay::new(&bindings, &generics);
            let int = PastedType::of(&display, &Type::Primitive(PrimitiveType::I64));
            let narrow = PastedType::of(&display, &Type::Primitive(PrimitiveType::I32));
            let mut defaults = LiteralDefaults::default();
            defaults.results.push(ResultLiteralDefault {
                function: "zero".to_string(),
                default: "int".to_string(),
                use_types: vec![int.clone(), narrow],
                signature: PastedType::function(&[], &int),
                mismatch_spans: vec![Self::span(CALL_HOLDING_THE_USE)],
            });
            Self { defaults }
        }

        fn explained(&self, mismatch: Range<usize>, code: DiagnosticCode) -> Diagnostic {
            let label = Label::new(Self::span(mismatch), "here");
            let diagnostic = Diagnostic::error(code, "fake", label);
            self.defaults.explain_result_defaults(diagnostic)
        }

        fn span(range: Range<usize>) -> Span {
            Span::new(SourceId::new(0), range)
        }
    }

    #[test]
    fn a_mismatch_inside_the_call_holding_the_use_gets_the_help() {
        let fixture = ResultDefaultFixture::new();
        let explained = fixture.explained(INSIDE_THE_CALL, DiagnosticCode::MISMATCHED_TYPES);
        assert_eq!(explained.helps().len(), 1);
    }

    #[test]
    fn a_mismatch_outside_the_call_holding_the_use_gets_no_help() {
        let fixture = ResultDefaultFixture::new();
        let explained = fixture.explained(AFTER_THE_CALL, DiagnosticCode::MISMATCHED_TYPES);
        assert!(explained.helps().is_empty());
    }

    #[test]
    fn another_error_inside_the_call_holding_the_use_gets_no_help() {
        let fixture = ResultDefaultFixture::new();
        let explained = fixture.explained(INSIDE_THE_CALL, DiagnosticCode::INFINITE_TYPE);
        assert!(explained.helps().is_empty());
    }
}
