use std::rc::Rc;

use super::graph::Definition;
use super::schemes::Schemes;
use super::ty::Scheme;
use super::typed::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf};
use crate::core::{BindingId, ExprKind, Leaf, RustTemplate};

pub(super) struct RustDefinition<'d> {
    member: &'d Definition<'d>,
    template: &'d Rc<RustTemplate>,
}

impl<'d> RustDefinition<'d> {
    pub(super) fn typed_in(
        member: &'d Definition<'d>,
        schemes: &Schemes,
    ) -> Option<(BindingId, TypedDefinition)> {
        let definition = Self::of(member)?;
        let scheme = schemes.scheme(member.binding)?;
        Some((member.binding, definition.typed(scheme)))
    }

    fn of(member: &'d Definition<'d>) -> Option<Self> {
        match member.value.kind() {
            ExprKind::Leaf(Leaf::Rust(template)) => Some(Self { member, template }),
            _ => None,
        }
    }

    fn typed(&self, scheme: &Scheme) -> TypedDefinition {
        TypedDefinition {
            binding: self.member.binding,
            scheme: scheme.clone(),
            value: self.typed_template(scheme),
            span: self.member.span,
            written_result: false,
        }
    }

    fn typed_template(&self, scheme: &Scheme) -> TypedExpr {
        TypedExpr {
            kind: TypedExprKind::Leaf(TypedLeaf::Rust(Rc::clone(self.template))),
            ty: scheme.body.clone(),
            span: self.member.value.span(),
        }
    }
}
