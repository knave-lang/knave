use std::borrow::Cow;

use rustc_hash::FxHashMap;

use super::held_closure_kinds::HeldClosureKinds;
use super::inline_signature::InlineSignature;
use crate::core::BindingId;
use crate::types::{
    ClosureKind, TemplateBorrows, Type, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf,
    TypedModule,
};

pub struct CallSignatures<'a> {
    declared: FxHashMap<BindingId, Type>,
    templates: &'a TemplateBorrows,
}

impl<'a> CallSignatures<'a> {
    pub(in crate::ownership) fn of(
        modules: &[TypedModule],
        templates: &'a TemplateBorrows,
    ) -> Self {
        let declared = (modules.iter())
            .flat_map(|module| &module.definitions)
            .filter(|definition| Self::is_generic_or_template(definition))
            .map(|definition| (definition.binding, definition.scheme.body.clone()))
            .collect();
        Self {
            declared,
            templates,
        }
    }

    fn is_generic_or_template(definition: &TypedDefinition) -> bool {
        !definition.scheme.params.is_empty()
            || matches!(
                definition.value.kind,
                TypedExprKind::Leaf(TypedLeaf::Rust(_))
            )
    }

    pub(in crate::ownership) fn signature(&self, callee: &TypedExpr) -> Option<Cow<'_, Type>> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => {
                self.declared.get(function).map(Cow::Borrowed)
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                match self.templates.inline().carried_scheme(template) {
                    Some(scheme) => Some(Cow::Borrowed(&scheme.body)),
                    None => InlineSignature::of(template, &callee.ty).map(Cow::Owned),
                }
            }
            _ => None,
        }
    }

    pub(in crate::ownership) fn is_generic(&self, callee: &TypedExpr, position: usize) -> bool {
        self.signature(callee).is_some_and(|signature| {
            matches!(
                Self::parameter(&signature, position),
                Some(Type::Generic(_))
            )
        })
    }

    pub(in crate::ownership) fn parameter_kind(
        &self,
        callee: &TypedExpr,
        position: usize,
    ) -> ClosureKind {
        self.signature(callee)
            .and_then(|signature| {
                Self::parameter(&signature, position).map(HeldClosureKinds::outermost)
            })
            .unwrap_or(ClosureKind::Fn)
    }

    fn parameter(signature: &Type, position: usize) -> Option<&Type> {
        signature.parameters()?.get(position)
    }
}
