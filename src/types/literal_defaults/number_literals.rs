use crate::core::PrimitiveType;
use crate::source::Span;
use crate::types::finalizer_state::FinalizerState;
use crate::types::ty::{Type, TypeVar};
use crate::types::type_variables::TypeVariables;
use crate::types::unifier::LiteralKind;

pub(in crate::types) struct NumberLiterals<'s, 'c> {
    state: &'s mut FinalizerState<'c>,
}

impl<'s, 'c> NumberLiterals<'s, 'c> {
    pub(in crate::types) fn new(state: &'s mut FinalizerState<'c>) -> Self {
        Self { state }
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
}
