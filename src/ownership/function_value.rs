use super::parameter_adjustments::Adjustment;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::{
    ClosureKind, ImplSelection, NamedFunction, Type, TypeBorrows, TypeDeclarations, TypedExpr,
    TypedExprKind, TypedLeaf,
};

pub(super) struct FunctionParts {
    binding: BindingId,
    selected: Option<ImplSelection>,
    parameters: Vec<Type>,
    result: Type,
}

impl FunctionParts {
    pub(super) fn new(named: NamedFunction, parameters: Vec<Type>, result: Type) -> Self {
        Self {
            binding: named.binding,
            selected: named.selected,
            parameters,
            result,
        }
    }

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

    pub(super) fn binding(&self) -> BindingId {
        self.binding
    }

    pub(super) fn parameters(&self) -> &[Type] {
        &self.parameters
    }

    pub(super) fn result(&self) -> &Type {
        &self.result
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

    pub(super) fn may_return_a_borrow(&self, types: &TypeDeclarations) -> bool {
        TypeBorrows::new(types).type_holds_borrow(&self.result)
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
