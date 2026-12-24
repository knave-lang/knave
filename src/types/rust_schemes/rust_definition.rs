use std::rc::Rc;

use crate::core::{BindingId, ExprKind, Leaf, RustTemplate};
use crate::types::graph::Definition;
use crate::types::schemes::Schemes;
use crate::types::ty::Scheme;
use crate::types::typed::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf};

pub(in crate::types) struct RustDefinition<'d> {
    member: &'d Definition<'d>,
    template: &'d Rc<RustTemplate>,
}

impl<'d> RustDefinition<'d> {
    pub(in crate::types) fn typed_in(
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
