use std::rc::Rc;

use super::program::Definition;
use super::schemes::Schemes;
use super::ty::Scheme;
use super::typed::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf};
use crate::core::{BindingId, ExprKind, Leaf, RustTemplate};

pub(super) struct RustDefinition<'d> {
    member: &'d Definition<'d>,
    template: &'d Rc<RustTemplate>,
}

impl<'d> RustDefinition<'d> {
    pub(super) fn of(member: &'d Definition<'d>) -> Option<Self> {
        match member.value.kind() {
            ExprKind::Leaf(Leaf::Rust(template)) => Some(Self { member, template }),
            _ => None,
        }
    }

    pub(super) fn binding(&self) -> BindingId {
        self.member.binding
    }

    pub(super) fn template(&self) -> &'d RustTemplate {
        self.template
    }

    pub(super) fn typed_in(&self, schemes: &Schemes) -> Option<(BindingId, TypedDefinition)> {
        let scheme = schemes.scheme(self.binding())?;
        Some((self.binding(), self.typed(scheme)))
    }

    fn typed(&self, scheme: &Scheme) -> TypedDefinition {
        TypedDefinition {
            binding: self.binding(),
            scheme: scheme.clone(),
            value: self.typed_template(scheme),
            span: self.member.span,
            written_result: false,
        }
    }

    fn typed_template(&self, scheme: &Scheme) -> TypedExpr {
        TypedExpr {
            kind: TypedExprKind::Leaf(TypedLeaf::Rust(Rc::clone(self.template).into())),
            ty: scheme.body.clone(),
            span: self.member.value.span(),
        }
    }
}
