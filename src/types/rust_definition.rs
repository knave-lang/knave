use rustc_hash::FxHashMap;

use super::graph::Definition;
use super::ty::Scheme;
use super::typed::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf};
use crate::core::{BindingId, ExprKind, Leaf};

pub(super) struct RustDefinition<'d> {
    member: &'d Definition<'d>,
}

impl<'d> RustDefinition<'d> {
    pub(super) fn new(member: &'d Definition<'d>) -> Self {
        Self { member }
    }

    pub(super) fn typed(
        &self,
        schemes: &FxHashMap<BindingId, Scheme>,
    ) -> Option<(BindingId, TypedDefinition)> {
        let ExprKind::Leaf(Leaf::Rust(template)) = self.member.value.kind() else {
            return None;
        };
        let binding = self.member.binding;
        let scheme = schemes.get(&binding)?.clone();
        let value = TypedExpr {
            kind: TypedExprKind::Leaf(TypedLeaf::Rust(template.clone())),
            ty: scheme.body.clone(),
            span: self.member.value.span(),
        };
        let definition = TypedDefinition {
            binding,
            scheme,
            value,
            span: self.member.span,
            written_result: false,
        };
        Some((binding, definition))
    }
}
