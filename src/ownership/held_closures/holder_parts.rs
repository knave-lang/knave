use std::borrow::Cow;

use rustc_hash::FxHashMap;

use super::held_closure_kinds::HeldClosureKinds;
use super::held_type_arguments::HeldTypeArguments;
use crate::core::{BindingId, FieldLabel};
use crate::types::{
    DeclaredHolders, DeclaredParts, Type, TypedBinder, TypedMatch, TypedPattern, TypedPatternKind,
};

#[derive(Clone, Copy)]
pub(in crate::ownership) struct HolderParts<'a> {
    declared: DeclaredHolders<'a>,
}

impl<'a> HolderParts<'a> {
    pub(in crate::ownership) fn new(declared: DeclaredHolders<'a>) -> Self {
        Self { declared }
    }

    pub(in crate::ownership) fn raise_from_payloads(
        &self,
        holder: &mut Type,
        variant: BindingId,
        payloads: &[Type],
    ) {
        if let Some(declared) = self.declared.payloads(variant) {
            Self::raise_from_parts(holder, &declared, payloads);
        }
    }

    pub(in crate::ownership) fn raise_from_field(
        &self,
        holder: &mut Type,
        label: &FieldLabel,
        value: &Type,
    ) {
        if let Some(declared) = self.field(holder, label) {
            Self::raise_from_parts(holder, &declared, std::slice::from_ref(value));
        }
    }

    fn raise_from_parts(holder: &mut Type, declared: &DeclaredParts<'_>, used: &[Type]) {
        let mut arguments = HeldTypeArguments::default();
        for (declared, used) in declared.types().iter().zip(used) {
            arguments.bind(declared, used);
        }
        arguments.raise_in(holder, &declared.holder());
    }

    pub(in crate::ownership) fn field_type(
        &self,
        holder: &Type,
        label: &FieldLabel,
    ) -> Option<Type> {
        let declared = self.field(holder, label)?;
        Self::held_parts(&declared, holder).pop()
    }

    pub(in crate::ownership) fn types_bound_in<'p>(
        &self,
        matched: &'p TypedMatch,
        holder: Option<&Type>,
    ) -> impl Iterator<Item = Cow<'p, Type>> {
        let mut holding = holder.map_or_else(FxHashMap::default, |holder| {
            self.function_holding_parts(matched, holder)
        });
        (matched.arms.iter())
            .flat_map(|arm| arm.pattern.binders())
            .map(move |binder| match holding.remove(&binder.binding) {
                Some(held) => Cow::Owned(held),
                None => Cow::Borrowed(&binder.ty),
            })
    }

    fn function_holding_parts(
        &self,
        matched: &TypedMatch,
        holder: &Type,
    ) -> FxHashMap<BindingId, Type> {
        (matched.arms.iter())
            .flat_map(|arm| self.bound_by(&arm.pattern, holder))
            .map(|(binder, part)| (binder.binding, part))
            .collect()
    }

    pub(in crate::ownership) fn bound_by<'p>(
        &self,
        pattern: &'p TypedPattern,
        holder: &Type,
    ) -> Vec<(&'p TypedBinder, Type)> {
        if !holder.holds_function() {
            return Vec::new();
        }
        let (declared, patterns) = match &pattern.kind {
            TypedPatternKind::Bind(binder) => return vec![(binder, holder.clone())],
            TypedPatternKind::Variant(variant, parts) => (self.declared.payloads(*variant), parts),
            TypedPatternKind::Struct(structure, parts) => (self.declared.fields(*structure), parts),
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => return Vec::new(),
        };
        let held = declared.map_or_else(Vec::new, |declared| Self::held_parts(&declared, holder));
        (patterns.iter().zip(&held))
            .flat_map(|(pattern, part)| self.bound_by(pattern, part))
            .collect()
    }

    fn held_parts(declared: &DeclaredParts<'_>, holder: &Type) -> Vec<Type> {
        let Type::Named(_, arguments) = holder.referent() else {
            return Vec::new();
        };
        let replacements = declared.arguments(arguments);
        (declared.types().iter())
            .map(|part| HeldClosureKinds::all_fn(part).substitute(&replacements))
            .collect()
    }

    fn field(&self, holder: &Type, label: &FieldLabel) -> Option<DeclaredParts<'a>> {
        match holder.referent() {
            Type::Named(owner, _) => self.declared.field(*owner, label),
            _ => None,
        }
    }
}
