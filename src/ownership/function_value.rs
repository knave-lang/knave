use super::parameter_adjustments::Adjustment;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::{
    ClosureKind, ImplSelection, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub(super) struct FunctionParts {
    pub(super) binding: BindingId,
    pub(super) selected: Option<ImplSelection>,
    pub(super) parameters: Vec<Type>,
    pub(super) result: Type,
}

impl FunctionParts {
    fn without_written_lifetimes(self) -> Self {
        Self {
            binding: self.binding,
            selected: self.selected,
            parameters: (self.parameters.iter())
                .map(Type::without_written_lifetimes)
                .collect(),
            result: self.result.without_written_lifetimes(),
        }
    }

    pub(super) fn ty(&self) -> Type {
        Type::Function(
            ClosureKind::Fn,
            self.parameters.clone(),
            Box::new(self.result.clone()),
        )
    }

    pub(super) fn value(&self, span: Span) -> TypedExpr {
        TypedExpr {
            kind: TypedExprKind::Leaf(TypedLeaf::Global(self.binding, self.selected)),
            ty: self.ty(),
            span,
        }
    }

    pub(super) fn may_return_a_borrow(&self, program: &TypedProgram) -> bool {
        program.type_holds_borrow(&self.result)
    }
}

pub(super) enum FunctionValue {
    Named(FunctionParts),
    Template(FunctionParts),
}

impl FunctionValue {
    pub(super) fn parts(&self) -> &FunctionParts {
        match self {
            Self::Named(parts) | Self::Template(parts) => parts,
        }
    }

    pub(super) fn without_written_lifetimes(self) -> Self {
        match self {
            Self::Named(parts) => Self::Named(parts.without_written_lifetimes()),
            Self::Template(_) => self,
        }
    }

    pub(super) fn needs_wrapper(&self, expected: &Type, adjustments: &[Adjustment]) -> bool {
        match self {
            Self::Named(parts) => *expected != parts.ty(),
            Self::Template(_) => adjustments.iter().any(|adjustment| adjustment.changes()),
        }
    }

    pub(super) fn reports_mismatch(&self) -> bool {
        matches!(self, Self::Named(_))
    }
}
