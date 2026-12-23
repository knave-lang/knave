use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{
    CopyRules, PatternPartTypes, Type, TypedBinder, TypedMatch, TypedPattern, TypedPatternKind,
    TypedProgram,
};

pub struct TakenParts<'a> {
    program: &'a TypedProgram,
    copy: &'a CopyRules<'a>,
    destroyed: &'a FxHashSet<BindingId>,
}

pub struct MovedBinder<'t> {
    pub binder: &'t TypedBinder,
    pub owner: BindingId,
}

impl<'a> TakenParts<'a> {
    pub fn new(
        program: &'a TypedProgram,
        copy: &'a CopyRules<'a>,
        destroyed: &'a FxHashSet<BindingId>,
    ) -> Self {
        Self {
            program,
            copy,
            destroyed,
        }
    }

    pub fn of<'t>(&self, matched: &'t TypedMatch) -> Vec<MovedBinder<'t>> {
        (matched.arms.iter())
            .flat_map(|arm| self.of_pattern(&arm.pattern, &matched.value.ty, None))
            .collect()
    }

    fn of_pattern<'t>(
        &self,
        pattern: &'t TypedPattern,
        ty: &Type,
        destroyed_owner: Option<BindingId>,
    ) -> Vec<MovedBinder<'t>> {
        match (&pattern.kind, ty) {
            (TypedPatternKind::Bind(binder), _) => (destroyed_owner.into_iter())
                .filter(|_| !self.copy.is_copy(&binder.ty))
                .map(|owner| MovedBinder { binder, owner })
                .collect(),
            (
                TypedPatternKind::Variant(_, parts) | TypedPatternKind::Struct(_, parts),
                Type::Named(head, arguments),
            ) => {
                let owner = destroyed_owner.or_else(|| self.destroyed.get(head).copied());
                let types = PatternPartTypes::new(self.program).of(pattern, arguments);
                (parts.iter().zip(&types))
                    .flat_map(|(part, ty)| self.of_pattern(part, ty, owner))
                    .collect()
            }
            _ => Vec::new(),
        }
    }
}
