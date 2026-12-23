use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{
    CopyRules, EnumCases, Type, TypedBinder, TypedMatch, TypedPattern, TypedPatternKind,
    TypedProgram,
};

pub struct TakenParts<'a> {
    program: &'a TypedProgram,
    copy: &'a CopyRules<'a>,
    destroyed: &'a FxHashSet<BindingId>,
}

pub struct TakenPart<'t> {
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

    pub fn of<'t>(&self, matched: &'t TypedMatch) -> Vec<TakenPart<'t>> {
        (matched.arms.iter())
            .flat_map(|arm| self.of_pattern(&arm.pattern, &matched.value.ty, None))
            .collect()
    }

    fn of_pattern<'t>(
        &self,
        pattern: &'t TypedPattern,
        ty: &Type,
        destroyed_owner: Option<BindingId>,
    ) -> Vec<TakenPart<'t>> {
        match (&pattern.kind, ty) {
            (TypedPatternKind::Bind(binder), _) => (destroyed_owner.into_iter())
                .filter(|_| !self.copy.is_copy(&binder.ty))
                .map(|owner| TakenPart { binder, owner })
                .collect(),
            (TypedPatternKind::Variant(variant, parts), Type::Named(head, arguments)) => {
                let types = EnumCases::new(self.program).payload_of(*variant, arguments);
                let owner = destroyed_owner.or_else(|| self.destroyed_type(*head));
                self.of_parts(parts, &types, owner)
            }
            (TypedPatternKind::Struct(structure, parts), Type::Named(head, arguments)) => {
                let types = self.field_types(*structure, arguments);
                let owner = destroyed_owner.or_else(|| self.destroyed_type(*head));
                self.of_parts(parts, &types, owner)
            }
            _ => Vec::new(),
        }
    }

    fn of_parts<'t>(
        &self,
        parts: &'t [TypedPattern],
        types: &[Type],
        destroyed_owner: Option<BindingId>,
    ) -> Vec<TakenPart<'t>> {
        (parts.iter().zip(types))
            .flat_map(|(part, ty)| self.of_pattern(part, Self::unboxed(part, ty), destroyed_owner))
            .collect()
    }

    fn destroyed_type(&self, head: BindingId) -> Option<BindingId> {
        self.destroyed.get(&head).copied()
    }

    fn unboxed<'y>(part: &TypedPattern, stored: &'y Type) -> &'y Type {
        match stored {
            Type::Named(_, arguments) if part.boxed => &arguments[0],
            _ => stored,
        }
    }

    fn field_types(&self, structure: BindingId, arguments: &[Type]) -> Vec<Type> {
        let structs = self.program.declarations.types().structs();
        (structs.get(structure).into_iter())
            .flat_map(|definition| definition.instantiated_fields(arguments))
            .map(|(_, field_type)| field_type)
            .collect()
    }
}
