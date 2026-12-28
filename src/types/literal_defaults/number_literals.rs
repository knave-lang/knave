use crate::core::PrimitiveType;
use crate::reader::Number;
use crate::source::Span;
use crate::types::admissible::Admissible;
use crate::types::finalizer_sources::FinalizerSources;
use crate::types::finalizer_state::FinalizerState;
use crate::types::literal_fit::LiteralFit;
use crate::types::problems::TypeProblems;
use crate::types::ty::{GenericId, Type, TypeVar};
use crate::types::type_variables::TypeVariables;
use crate::types::unifier::LiteralKind;

pub(in crate::types) struct NumberLiterals<'s, 'c> {
    state: &'s mut FinalizerState<'c>,
    sources: FinalizerSources<'c>,
}

impl<'s, 'c> NumberLiterals<'s, 'c> {
    pub(in crate::types) fn new(
        state: &'s mut FinalizerState<'c>,
        sources: FinalizerSources<'c>,
    ) -> Self {
        Self { state, sources }
    }

    pub(in crate::types) fn holds_open_literal(&self, value: &Type) -> bool {
        match value {
            Type::Var(_) => match self.state.unifier.shallow(value) {
                Type::Var(last) => self.state.unifier.literal_kind(last).is_some(),
                bound => self.holds_open_literal(&bound),
            },
            Type::Named(_, parts) | Type::Function(_, parts, _) => {
                parts.iter().any(|part| self.holds_open_literal(part))
            }
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.holds_open_literal(inner),
            _ => false,
        }
    }

    pub(in crate::types) fn default_literals(&mut self, ty: &Type, span: Span) {
        for var in TypeVariables::new(self.state.unifier).free_in(ty) {
            if let Some(kind) = self.state.unifier.literal_kind(var) {
                self.default_literal(var, kind, span);
            }
        }
    }

    pub(in crate::types) fn default_literal(
        &mut self,
        var: TypeVar,
        kind: LiteralKind,
        span: Span,
    ) {
        let default = match kind {
            LiteralKind::Integer => PrimitiveType::I64,
            LiteralKind::Float => PrimitiveType::F64,
        };
        let defaulted = self
            .state
            .unifier
            .unify(&Type::Var(var), &Type::Primitive(default), span);
        debug_assert!(
            defaulted.is_ok(),
            "a literal variable accepts its default type"
        );
    }

    pub(in crate::types) fn check_range(&mut self, number: &Number, ty: &Type, span: Span) {
        match ty {
            _ if !LiteralFit::is_representable(number.value()) => {
                let widest = PrimitiveType::F64.names().shown();
                let diagnostic = TypeProblems::out_of_range(number.text(), widest, span);
                self.state.reports.diagnostics.push(diagnostic);
            }
            Type::Generic(generic)
                if !self
                    .state
                    .generics
                    .origins()
                    .literals()
                    .contains_key(generic) =>
            {
                self.check_generic_literal(number, *generic, span);
            }
            Type::Primitive(primitive) if !LiteralFit::fits(number.value(), ty) => {
                let diagnostic =
                    TypeProblems::out_of_range(number.text(), primitive.names().shown(), span);
                self.state.reports.diagnostics.push(diagnostic);
            }
            _ => {}
        }
    }

    fn check_generic_literal(&mut self, number: &Number, generic: GenericId, span: Span) {
        let display = self.sources.display(self.state.generics);
        let parameter = display.show(&Type::Generic(generic));
        let diagnostic = match self
            .sources
            .admissible_types(self.state.generics)
            .of(generic)
        {
            Admissible::Unbounded => Some(TypeProblems::literal_of_any_type(
                number.text(),
                &parameter,
                span,
            )),
            Admissible::Open(types) | Admissible::Closed(types) => types
                .iter()
                .find(|candidate| !LiteralFit::fits(number.value(), candidate))
                .map(|misfit| {
                    let names: Vec<String> = types
                        .iter()
                        .map(|candidate| display.show(candidate))
                        .collect();
                    TypeProblems::literal_misfit(
                        number.text(),
                        &parameter,
                        &display.show(misfit),
                        &names,
                        span,
                    )
                }),
        };
        if let Some(diagnostic) = diagnostic {
            self.state.reports.diagnostics.push(diagnostic);
        }
    }
}
